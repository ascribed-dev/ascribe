//! A project as it is at a git revision.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use ascribe_core::{FileId, RelPath};
use ascribe_model::ContentModel;
use ascribe_model::examples::{EXAMPLES_FILE, OBSERVATIONS_FOLDER};
use ascribe_resolve::{
    FileSystem, Layout, Probe, Sources, in_nested_project, is_skipped_name, is_source_path,
};
use ascribe_workspace::{ModelFile, Workspace};

use crate::DiffError;
use crate::git::{BlobReader, Repository, Tree};

/// The content model's file name.
pub const MODEL_FILE: &str = "ascribe.toml";

/// A project's files at one revision, read from git. It implements
/// [`FileSystem`] with the same rules as `DiskFs`: the same files are
/// sources, and the same folders are other projects' and skipped.
///
/// Every source file is read when it's made, through one `git cat-file
/// --batch`. Other files (images, downloads) are only listed: a probe needs
/// to know they exist, not what they hold. A code file a snippet reads is
/// read when it's first asked for, and kept, all through one `git` process. A symbolic link is listed as a
/// file but never followed, so a source file that's a link isn't a source.
#[derive(Clone, Debug)]
pub struct GitFs {
    tree: Arc<Tree>,
    /// The project's folder, from the repository's root.
    project_dir: RelPath,
    /// The content root, from the repository's root.
    content_dir: RelPath,
    /// The project's own folder below the content root, when the content
    /// root is above it.
    own_folder: Option<RelPath>,
    /// Every source file's contents, by content path.
    contents: BTreeMap<RelPath, Vec<u8>>,
    sources: Sources,
    /// Every file's path from the repository's root, lowercased, to its
    /// real spelling, for the case-mismatch probe.
    folded: HashMap<String, RelPath>,
    /// The code files read so far, by blob, and the `git` that reads them.
    code: Arc<Mutex<CodeFiles>>,
    /// Files whose text is read as other than the revision has it, by path
    /// from the project's folder: `ascribe.addresses`, with the
    /// permalinks the revision's `ascribe.toml` still records.
    replaced: BTreeMap<RelPath, Vec<u8>>,
}

/// The code files a [`GitFs`] has read, and the one `git` process that
/// reads them as snippets ask for them.
struct CodeFiles {
    read: HashMap<String, Vec<u8>>,
    git: BlobReader,
}

impl std::fmt::Debug for CodeFiles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CodeFiles")
            .field("read", &self.read.len())
            .finish_non_exhaustive()
    }
}

/// A project read at a revision: its content model, as text and loaded, and
/// its files.
#[derive(Clone, Debug)]
pub struct Revision {
    /// The content model's text.
    pub model_text: String,
    /// The content model.
    pub model: Arc<ContentModel>,
    /// The files.
    pub fs: Arc<GitFs>,
}

impl Revision {
    /// The project in the repository's project folder at `commit`, or `None`
    /// when there's no `ascribe.toml` there at that commit.
    ///
    /// # Errors
    ///
    /// [`DiffError::BaseModel`] or [`DiffError::BaseModelText`] when the
    /// content model doesn't load, and
    /// [`DiffError::Git`] when git fails.
    pub fn read(repo: &Repository, commit: &str) -> Result<Option<Revision>, DiffError> {
        // The project's folder first, which holds the content model; then
        // whatever else the model says the project reads. Not the whole
        // repository, which can be much larger.
        let project_dir = repo.project_dir();
        let mut tree = repo.tree_in(commit, std::slice::from_ref(&project_dir))?;
        let model_path = project_dir
            .join(MODEL_FILE)
            .map_err(|e| DiffError::Path(e.to_string()))?;
        let Some(entry) = tree.files.get(&model_path).filter(|e| !e.symlink) else {
            return Ok(None);
        };
        let bytes = repo
            .read_blobs(&[entry.object.as_str()])?
            .pop()
            .unwrap_or_default();
        let model_text = String::from_utf8(bytes).map_err(|_| DiffError::BaseModelText {
            commit: commit.to_owned(),
        })?;
        // A revision from before `ascribe.addresses` recorded permalinks
        // (#944a) is read as if `ascribe addresses init` had moved its
        // `[permalinks]` there: what it published is the same.
        let (model_text, moved) = match ascribe_model::permalinks_out(&model_text) {
            Ok(Some((after, moved))) => (after, moved),
            Ok(None) | Err(_) => (model_text, Vec::new()),
        };
        let mut model = ascribe_model::load_str(&model_text, FileId::new(0)).map_err(|issues| {
            DiffError::BaseModel {
                commit: commit.to_owned(),
                text: model_text.clone(),
                issues,
            }
        })?;
        let layout = Layout::from_model(&model);
        let more: Vec<RelPath> = listed(&project_dir, &layout, &model)
            .into_iter()
            .filter(|p| !p.starts_with(&project_dir))
            .collect();
        if !more.is_empty() {
            tree.files.extend(repo.tree_in(commit, &more)?.files);
        }
        let mut fs = GitFs::read(repo, Arc::new(tree), &layout)?;
        if !moved.is_empty() {
            fs.take_permalinks_in(&moved);
        }
        // The lock is in the project's folder, so in the tree read already.
        ascribe_check::type_files::from_lock(&mut model, &fs);
        Ok(Some(Revision {
            model_text,
            model: Arc::new(model),
            fs: Arc::new(fs),
        }))
    }

    /// The project at the revision, loaded once through its files. A
    /// revision has no folder on disk, so its root is empty, and its side
    /// files are the ones its source index reads.
    pub fn workspace(&self) -> Workspace {
        let model = ModelFile {
            root: PathBuf::new(),
            text: self.model_text.clone(),
            model: ContentModel::clone(&self.model),
        };
        let content_root = Layout::from_model(&self.model).content_root;
        Workspace::load_with(&[], model, content_root, self.fs.clone())
    }
}

impl GitFs {
    /// The project in `repo`'s project folder, with `layout`, from `tree`,
    /// reading every source file.
    ///
    /// # Errors
    ///
    /// [`DiffError::OutsideRepository`] when the content root is above the
    /// repository's root, and [`DiffError::Git`] when git fails.
    pub fn read(repo: &Repository, tree: Arc<Tree>, layout: &Layout) -> Result<GitFs, DiffError> {
        let project_dir = repo.project_dir();
        let content_dir = project_dir
            .join(layout.content_root.as_str())
            .map_err(|e| DiffError::Path(e.to_string()))?;
        if !content_dir.is_inside() {
            return Err(DiffError::OutsideRepository(
                layout.content_root.to_string(),
            ));
        }
        let own_folder = project_dir
            .relative_to(&content_dir)
            .filter(|p| !p.is_root());
        let mut fs = GitFs {
            tree,
            project_dir,
            content_dir,
            own_folder,
            contents: BTreeMap::new(),
            sources: Sources::default(),
            folded: HashMap::new(),
            code: Arc::new(Mutex::new(CodeFiles {
                read: HashMap::new(),
                git: repo.blob_reader(),
            })),
            replaced: BTreeMap::new(),
        };
        fs.folded = fs
            .tree
            .files
            .keys()
            .map(|p| (p.as_str().to_lowercase(), p.clone()))
            .collect();
        fs.sources = fs.discover();
        // Each path with its object, so a blob can only land on its own path.
        let wanted: Vec<(RelPath, &str)> = fs
            .sources
            .paths
            .iter()
            .filter_map(|p| fs.entry(p).map(|e| (p.clone(), e.object.as_str())))
            .collect();
        let objects: Vec<&str> = wanted.iter().map(|(_, o)| *o).collect();
        let blobs = repo.read_blobs(&objects)?;
        let contents = wanted.into_iter().map(|(p, _)| p).zip(blobs).collect();
        fs.contents = contents;
        Ok(fs)
    }

    /// Reads `ascribe.addresses` with `moved` recorded in it, as `ascribe
    /// addresses init` would write it; a file that doesn't read is left as
    /// it is.
    fn take_permalinks_in(&mut self, moved: &[ascribe_model::MovedOut]) {
        let Ok(path) = RelPath::parse(ascribe_model::ADDRESSES_FILE) else {
            return;
        };
        let file = match self.read_file(&path) {
            Ok(bytes) => String::from_utf8(bytes)
                .ok()
                .and_then(|text| ascribe_model::AddressFile::parse(&text, FileId::new(0)).ok()),
            Err(_) => Some(ascribe_model::AddressFile::default()),
        };
        if let Some(mut file) = file {
            file.take_in(moved);
            self.replaced.insert(path, file.to_toml().into_bytes());
        }
    }

    /// The blob of the file at a content path, when there's one and it
    /// isn't a symbolic link: images and other files a page uses, which
    /// aren't read when the project is.
    pub fn object(&self, content_path: &RelPath) -> Option<&str> {
        self.entry(content_path)
            .filter(|e| !e.symlink)
            .map(|e| e.object.as_str())
    }

    fn entry(&self, content_path: &RelPath) -> Option<&crate::git::TreeEntry> {
        let path = self.content_dir.join(content_path.as_str()).ok()?;
        self.tree.files.get(&path)
    }

    /// The source files, by the same rule as `DiskFs` and `MemoryFs`.
    fn discover(&self) -> Sources {
        let content: BTreeSet<RelPath> = self
            .tree
            .files
            .iter()
            .filter(|(_, e)| !e.symlink)
            .filter_map(|(p, _)| p.relative_to(&self.content_dir))
            .filter(|p| !p.is_root())
            .collect();
        // The directories below the content root that hold an `ascribe.toml`,
        // outermost first, keeping only those a walk would reach: not hidden,
        // and not inside another one. The project's own folder isn't another
        // project's.
        let mut holding: Vec<RelPath> = content
            .iter()
            .filter(|p| p.file_name() == Some(MODEL_FILE))
            .filter_map(RelPath::parent)
            .filter(|dir| !dir.is_root())
            .filter(|dir| Some(dir) != self.own_folder.as_ref())
            .filter(|dir| !dir.segments().any(is_skipped_name))
            .collect();
        holding.sort_by_key(|dir| dir.segments().count());
        let mut nested: Vec<RelPath> = Vec::new();
        for dir in holding {
            if !in_nested_project(&dir, &nested) {
                nested.push(dir);
            }
        }
        nested.sort();
        let paths = content
            .into_iter()
            .filter(|p| is_source_path(p) && !in_nested_project(p, &nested))
            .collect();
        Sources {
            paths,
            unreadable: Vec::new(),
            nested,
            own_folder: self.own_folder.clone(),
        }
    }
}

/// The folders, from the repository's root, that a project at `project_dir`
/// reads: its own, its content root's, and, for each source, the part of its
/// folder its `include` patterns can reach (the patterns' segments before
/// the first wildcard), with its tested examples' `ascribe.examples.toml` and
/// observations, which are read whatever `include` says; and each declared
/// API's spec. One outside the repository is left out: nothing there can be
/// read.
fn listed(project_dir: &RelPath, layout: &Layout, model: &ContentModel) -> Vec<RelPath> {
    let mut out = vec![project_dir.clone()];
    out.extend(project_dir.join(layout.content_root.as_str()).ok());
    for source in &model.sources {
        let Ok(folder) = project_dir.join(&source.path) else {
            continue;
        };
        if source.include.is_empty() {
            out.push(folder);
            continue;
        }
        out.extend(folder.join(EXAMPLES_FILE).ok());
        out.extend(folder.join(OBSERVATIONS_FOLDER).ok());
        for pattern in &source.include {
            let fixed: Vec<&str> = pattern
                .as_str()
                .split('/')
                .take_while(|s| !s.contains(['*', '?', '[', '{']))
                .collect();
            out.extend(folder.join(&fixed.join("/")).ok());
        }
    }
    // A spec can be outside the project's folder.
    for api in &model.apis {
        out.extend(project_dir.join(&api.spec).ok());
    }
    out.retain(RelPath::is_inside);
    out.sort();
    out.dedup();
    out
}

impl FileSystem for GitFs {
    fn sources(&self) -> Sources {
        self.sources.clone()
    }

    fn read(&self, path: &RelPath) -> io::Result<String> {
        let bytes = self
            .contents
            .get(path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such file"))?;
        String::from_utf8(bytes.clone()).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "stream did not contain valid UTF-8",
            )
        })
    }

    fn probe(&self, project_path: &RelPath) -> Probe {
        if self.replaced.contains_key(project_path) {
            return Probe::File;
        }
        let Ok(path) = self.project_dir.join(project_path.as_str()) else {
            return Probe::Missing;
        };
        if !path.is_inside() || path.is_root() {
            return Probe::Missing;
        }
        if self.tree.files.contains_key(&path) {
            return Probe::File;
        }
        let Some(actual) = self.folded.get(&path.as_str().to_lowercase()) else {
            return Probe::Missing;
        };
        // The same path from the project root, with the real spelling of the
        // segments after its leading `..`s.
        let ups = project_path.up_count();
        let rest = project_path.segments().count() - ups;
        let spelled: Vec<&str> = actual.segments().collect();
        let mut out: Vec<&str> = vec![".."; ups];
        out.extend(&spelled[spelled.len().saturating_sub(rest)..]);
        match RelPath::parse(&out.join("/")) {
            Ok(p) => Probe::CaseMismatch(p),
            Err(_) => Probe::Missing,
        }
    }

    fn read_file(&self, project_path: &RelPath) -> io::Result<Vec<u8>> {
        if let Some(bytes) = self.replaced.get(project_path) {
            return Ok(bytes.clone());
        }
        let missing = || io::Error::new(io::ErrorKind::NotFound, "no such file");
        let path = self
            .project_dir
            .join(project_path.as_str())
            .map_err(|_| missing())?;
        if !path.is_inside() {
            return Err(missing());
        }
        let entry = self
            .tree
            .files
            .get(&path)
            .filter(|e| !e.symlink)
            .ok_or_else(missing)?;
        let mut code = self.code.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(bytes) = code.read.get(&entry.object) {
            return Ok(bytes.clone());
        }
        let bytes = code
            .git
            .read(&entry.object)
            .map_err(|e| io::Error::other(e.to_string()))?;
        code.read.insert(entry.object.clone(), bytes.clone());
        Ok(bytes)
    }

    /// The files the revision has under a folder, as [`crate::git::Tree`]
    /// lists them: a symbolic link is listed, as a file.
    fn files_in(&self, project_dir: &RelPath) -> Vec<RelPath> {
        let Ok(dir) = self.project_dir.join(project_dir.as_str()) else {
            return Vec::new();
        };
        if !dir.is_inside() {
            return Vec::new();
        }
        self.tree
            .files
            .keys()
            .filter(|path| **path != dir)
            .filter_map(|path| path.relative_to(&dir))
            .filter(|rest| !rest.is_root())
            .filter_map(|rest| project_dir.join(rest.as_str()).ok())
            .collect()
    }

    /// git records a link as a file holding its target, and never follows
    /// it: a path with a link on the way isn't read at all.
    fn real_path(&self, project_path: &RelPath) -> Option<RelPath> {
        let path = self.project_dir.join(project_path.as_str()).ok()?;
        if !path.is_inside() {
            return None;
        }
        let segments: Vec<&str> = path.segments().collect();
        let linked = (1..=segments.len()).any(|n| {
            RelPath::parse(&segments[..n].join("/"))
                .ok()
                .and_then(|prefix| self.tree.files.get(&prefix))
                .is_some_and(|e| e.symlink)
        });
        (!linked).then(|| project_path.clone())
    }
}
