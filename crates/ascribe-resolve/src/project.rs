//! The project: every source file's index, what the references in them name,
//! the edges between files, and the problems found on the way.

use ascribe_core::{FileId, Issue, Location, RelPath, Slugger, Span, diagnostics};
use ascribe_model::{AddressFile, ContentModel, NavFile, RecordedPermalinks};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use crate::closest::offer_closest;
use crate::expand::{ExpandedPage, Expander, IncludeSite};
use crate::fs::FileSystem;
use crate::incremental::FileIds;
use crate::index::{FileIndex, FileKind, Heading, Include, RefKind, Reference, index_file};
use crate::layout::Layout;
use crate::navigation::Navigation;
use crate::openapi::{ApiSpecs, operation_issue};
use crate::references::{SourceSet, include_issue, reference_issue, resolve_reference};
use crate::side_file::Indexed;
use crate::slug::{default_slugger, slugger_by_name};
use crate::snippet::{CodeFiles, Snippet, resolve_snippet};
use crate::table::{DataTable, read_table};

/// A link in a `@table`'s Markdown cell (SPEC §4.14), with what it names.
/// The link is in the data file, not the page, so its spans are the
/// `@table` directive line's, and it has no destination span.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableLink {
    /// The link, resolved from the file the `@table` is written in.
    pub reference: Reference,
    /// What it names.
    pub resolution: Resolution,
}

/// What a link or image names, once the project's files are known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// A URL with a scheme. Nothing to check or copy.
    External,
    /// A source file of the project: a page or a fragment.
    Source {
        /// The file's content path.
        target: RelPath,
        /// The heading source id after `#`, if any.
        id: Option<String>,
        /// Whether the file is a fragment, which a link can't target.
        fragment: bool,
    },
    /// A `.md` file inside the content root that isn't in the project.
    SourceMissing {
        /// The path a file with different case has, if one does.
        actual: Option<RelPath>,
    },
    /// A local file a build copies: an image source, or a link target that
    /// isn't a source file. It exists, with exactly this name, and is inside
    /// the boundary.
    Asset {
        /// Its content path, starting with `..` when it's outside the content
        /// root.
        path: RelPath,
        /// The part after `#`, kept after the rewritten reference.
        fragment: Option<String>,
    },
    /// A local file that doesn't exist, or that a build may not copy.
    AssetMissing(Missing),
    /// A link that looks like a published route rather than a file path, and
    /// names no file (SPEC §5.2).
    Route {
        /// The page it probably means, as a content path.
        page: String,
        /// The link to write instead, as a file path.
        suggestion: String,
        /// Whether that page is a source file of the project, so the
        /// suggestion can be offered as a fix.
        page_exists: bool,
    },
    /// A link to an operation of a declared API (`[apis.<name>]`): a link
    /// to its spec with a fragment, the operation's `operationId`, or its
    /// method and path, `get/users/{id}`. The spec may be outside the
    /// project's folder (SPEC §9.4). Whether the spec has the operation is
    /// [`crate::openapi::ApiSpecs`]'s to say ([`crate::openapi::Spec::named`]).
    Operation {
        /// The API's name.
        api: String,
        /// The fragment, percent-decoded: the `operationId` it names, or the
        /// method and path.
        id: String,
    },
    /// A link with no fragment to a declared spec outside the project's
    /// folder, which no output has a place to copy to.
    SpecOutside {
        /// The API's name.
        api: String,
    },
    /// A link to a file through a source the content model declares,
    /// `<source>:<path>` (SPEC §5.2, §7.3). Whether the file is there, and
    /// has the heading, is the file-level check's to say
    /// ([`crate::sourced::sourced_link_issue`]): what the link becomes
    /// depends on the address alone.
    Sourced {
        /// The source's name.
        source: String,
        /// The file's path relative to the source's folder, percent-decoded.
        path: String,
        /// The heading id after `#`, if any.
        id: Option<String>,
    },
    /// A link to a page or folder of another project nested in the content
    /// root ([`Project::nested_projects`]), none of whose files is this
    /// project's.
    Nested {
        /// The other project's folder, relative to the project root.
        project: RelPath,
        /// The same file through a source the content model declares,
        /// `<source>:<path>`, when a source in this repository reads it.
        address: Option<String>,
    },
    /// A link to a folder that exists, which no output can link to (SPEC
    /// §5.2).
    Folder {
        /// Its `index.md`, as a content path.
        page: String,
        /// The link to its `index.md` to write instead.
        suggestion: String,
        /// Whether the folder has an `index.md` that is a source file of the
        /// project, so the suggestion can be offered as a fix.
        page_exists: bool,
    },
}

/// Why a local file isn't found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    /// No such file.
    Absent,
    /// A file exists whose name differs only in case. Names match exactly on
    /// every platform (SPEC §9.4). Holds the real path, as a content path.
    Case(RelPath),
    /// The file is outside the project, or inside the output directory, so it
    /// is treated as not existing (SPEC §9.4).
    Outside,
    /// The file is under a `.git` folder: the repository's own, never an
    /// asset (decision #1222).
    Git,
}

/// A source file, or a directory, the project couldn't read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreadable {
    /// The file's content path.
    pub path: RelPath,
    /// The operating system's reason.
    pub reason: String,
}

/// A file that includes another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IncludeEdge {
    /// The including file.
    pub file: RelPath,
    /// The `@include` directive there.
    pub span: Span,
    /// The section it includes, by source id; `None` for the whole file.
    pub section: Option<String>,
}

/// A file that links to another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkSite {
    /// The linking file.
    pub file: RelPath,
    /// The link.
    pub span: Span,
    /// The source id it names in the target, if any.
    pub id: Option<String>,
}

/// A file that uses an asset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssetSite {
    /// The file the reference is written in.
    pub file: RelPath,
    /// The link or image.
    pub span: Span,
    /// Whether it's an image or a link.
    pub kind: RefKind,
}

/// The edges between files, in the reverse direction: who points here.
#[derive(Clone, Debug, Default)]
pub(crate) struct ReverseEdges {
    includes: BTreeMap<RelPath, Vec<IncludeEdge>>,
    links: BTreeMap<RelPath, Vec<LinkSite>>,
    assets: BTreeMap<RelPath, Vec<AssetSite>>,
    /// The files with a link to a page that doesn't exist, whose message
    /// names the page it most likely meant, wherever that is.
    missing: BTreeSet<RelPath>,
}

impl ReverseEdges {
    /// Records what one file contributes: its includes whose target is in
    /// `files`, the links that name a source file, and its asset references.
    /// Each list stays sorted by the linking file and the span, so the result
    /// doesn't depend on the order files were added in.
    fn add_file<'r>(
        &mut self,
        files: &BTreeMap<RelPath, Arc<FileIndex>>,
        index: &FileIndex,
        references: impl Iterator<Item = (&'r Reference, &'r Resolution)>,
    ) {
        for include in &index.includes {
            let Some(target) = &include.target else {
                continue;
            };
            if files.contains_key(target) {
                insert_sorted(
                    self.includes.entry(target.clone()).or_default(),
                    IncludeEdge {
                        file: index.path.clone(),
                        span: include.span,
                        section: include.section.clone(),
                    },
                    |e| (e.file.clone(), e.span),
                );
            }
        }
        for (reference, resolution) in references {
            match resolution {
                Resolution::Source { target, id, .. } => insert_sorted(
                    self.links.entry(target.clone()).or_default(),
                    LinkSite {
                        file: index.path.clone(),
                        span: reference.span,
                        id: id.clone(),
                    },
                    |e| (e.file.clone(), e.span),
                ),
                Resolution::Asset { path, .. } => insert_sorted(
                    self.assets.entry(path.clone()).or_default(),
                    AssetSite {
                        file: index.path.clone(),
                        span: reference.span,
                        kind: reference.kind,
                    },
                    |e| (e.file.clone(), e.span),
                ),
                Resolution::SourceMissing { .. } => {
                    self.missing.insert(index.path.clone());
                }
                _ => {}
            }
        }
    }

    /// Forgets everything a file contributed (given what it was, before).
    fn remove_file<'r>(
        &mut self,
        index: &FileIndex,
        resolutions: impl Iterator<Item = &'r Resolution>,
    ) {
        let path = &index.path;
        self.missing.remove(path);
        for include in &index.includes {
            if let Some(target) = &include.target {
                retain_edges(&mut self.includes, target, |e| &e.file != path);
            }
        }
        for resolution in resolutions {
            match resolution {
                Resolution::Source { target, .. } => {
                    retain_edges(&mut self.links, target, |e| &e.file != path);
                }
                Resolution::Asset { path: asset, .. } => {
                    retain_edges(&mut self.assets, asset, |e| &e.file != path);
                }
                _ => {}
            }
        }
    }
}

fn insert_sorted<T>(list: &mut Vec<T>, item: T, key: impl Fn(&T) -> (RelPath, Span)) {
    let at = key(&item);
    let position = list.partition_point(|e| key(e) <= at);
    list.insert(position, item);
}

fn retain_edges<T>(map: &mut BTreeMap<RelPath, Vec<T>>, key: &RelPath, keep: impl Fn(&T) -> bool) {
    if let Some(list) = map.get_mut(key) {
        list.retain(keep);
        if list.is_empty() {
            map.remove(key);
        }
    }
}

/// An asset a page uses, with where the reference is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageAsset {
    /// The asset's source path: its content path, starting with `..` when
    /// it's outside the content root.
    pub path: RelPath,
    /// Whether it's an image source or a link target.
    pub kind: RefKind,
    /// The part after `#`, kept after the rewritten reference.
    pub fragment: Option<String>,
    /// The file the reference is written in: the fragment, for included
    /// content. The reference resolves from here.
    pub written_in: RelPath,
    /// The reference there.
    pub location: Location,
    /// The includes it came through, outermost first (in the page's own
    /// file); empty for the page's own content.
    pub via: Arc<[IncludeSite]>,
}

/// The folders below the content root that [`FileSystem::sources`] found
/// holding an `ascribe.toml`: other projects', and the project's own.
pub(crate) struct Folders {
    nested: Vec<RelPath>,
    own: Option<RelPath>,
}

/// The source index of a project: independent of any build.
///
/// It holds one [`FileIndex`] per source file, what every link and image
/// names, the edges between files in both directions, and the includes'
/// expansion on demand ([`Project::expand`]).
#[derive(Debug)]
pub struct Project {
    pub(crate) model: Arc<ContentModel>,
    pub(crate) layout: Layout,
    pub(crate) files: BTreeMap<RelPath, Arc<FileIndex>>,
    by_id: HashMap<FileId, RelPath>,
    resolutions: BTreeMap<RelPath, Arc<Vec<Resolution>>>,
    /// Each file's snippets, in the order of [`FileIndex::snippets`]: the code
    /// block each becomes, or `None` when it can't (the file-level checks
    /// report why).
    snippets: BTreeMap<RelPath, Arc<Vec<Option<Arc<Snippet>>>>>,
    /// Each file's tables, in the order of [`FileIndex::tables`]: the table
    /// each shows, or `None` when an error keeps it from showing one (the
    /// file-level checks report why).
    tables: BTreeMap<RelPath, Arc<Vec<Option<Arc<DataTable>>>>>,
    /// Each file's links in its tables' Markdown cells, in the order of
    /// [`FileIndex::tables`] and then [`DataTable::links`].
    table_links: BTreeMap<RelPath, Arc<Vec<TableLink>>>,
    edges: ReverseEdges,
    unreadable: Vec<Unreadable>,
    nested: Vec<RelPath>,
    own_folder: Option<RelPath>,
    /// The side files the index reads (`ascribe.nav`, SPEC §7.8, and
    /// `ascribe.addresses`, SPEC §7.10), as they were when the project was
    /// loaded or as the last change gave them.
    side: Indexed,
    /// Each declared API's spec (`[apis.<name>]`), read with the project.
    apis: Arc<ApiSpecs>,
    /// Expansions worked out so far, by page. `None` records a path that
    /// isn't a file. Filled on demand; the incremental update drops the
    /// entries a change can affect (`crate::incremental`).
    expansions: Mutex<HashMap<RelPath, Option<Arc<ExpandedPage>>>>,
}

impl Clone for Project {
    fn clone(&self) -> Project {
        Project {
            model: self.model.clone(),
            layout: self.layout.clone(),
            files: self.files.clone(),
            by_id: self.by_id.clone(),
            resolutions: self.resolutions.clone(),
            snippets: self.snippets.clone(),
            tables: self.tables.clone(),
            table_links: self.table_links.clone(),
            edges: self.edges.clone(),
            unreadable: self.unreadable.clone(),
            nested: self.nested.clone(),
            own_folder: self.own_folder.clone(),
            side: self.side.clone(),
            apis: self.apis.clone(),
            expansions: Mutex::new(self.expansion_cache().clone()),
        }
    }
}

/// How many files a core parses before it takes the next ones.
const FILES_A_RUN: usize = 16;

impl Project {
    /// Indexes every `.md` file under the content root.
    ///
    /// Each file gets a [`FileId`], in path order, from 1 (id 0 is
    /// `ascribe.toml`). A file that can't be read is left out and listed in
    /// [`Project::unreadable`].
    pub fn load(model: Arc<ContentModel>, layout: Layout, fs: &dyn FileSystem) -> Project {
        Project::load_with_ids(model, layout, fs, &mut FileIds::default())
    }

    /// Like [`Project::load`], with ids from `ids`: a file whose path the
    /// table knows keeps its id, and any other gets the next free one, in path
    /// order. The table is updated. An [`IncrementalProject`](crate::IncrementalProject)
    /// numbers files this way, so a from-scratch load with its table is what
    /// its updates must equal.
    pub fn load_with_ids(
        model: Arc<ContentModel>,
        layout: Layout,
        fs: &dyn FileSystem,
        ids: &mut FileIds,
    ) -> Project {
        let slugger: Box<dyn Slugger> =
            slugger_by_name(&model.consumer.slugger).unwrap_or_else(default_slugger);
        let found = fs.sources();
        let mut paths = found.paths;
        paths.sort();
        paths.dedup();
        // `[project] exclude` leaves its files out (SPEC §2.1).
        paths.retain(|path| !model.is_excluded(path.as_str()));

        let mut files = BTreeMap::new();
        let mut by_id = HashMap::new();
        let mut unreadable = found.unreadable;
        let mut nested = found.nested;
        nested.sort();
        nested.dedup();
        let mut read = Vec::new();
        for path in paths {
            match fs.read(&path) {
                Ok(text) => {
                    let id = ids.assign(&path);
                    read.push((id, path, text));
                }
                Err(err) => unreadable.push(Unreadable {
                    path,
                    reason: err.to_string(),
                }),
            }
        }
        // Each file is parsed and indexed on its own, so a large project's
        // are shared among the cores.
        let indexed = ascribe_core::parallel::map_runs(&read, FILES_A_RUN, |run| {
            run.iter()
                .map(|(id, path, text)| index_file(*id, path, text, &model, slugger.as_ref()))
                .collect()
        });
        for ((id, path, _), index) in read.into_iter().zip(indexed) {
            by_id.insert(id, path.clone());
            files.insert(path, Arc::new(index));
        }
        let folders = Folders {
            nested,
            own: found.own_folder,
        };
        let code = CodeFiles::with_ids(std::mem::take(&mut ids.code));
        let project =
            Project::assemble(model, layout, files, by_id, unreadable, folders, fs, &code);
        ids.code = code.into_ids();
        project
    }

    /// A project from indexed files: resolves every reference and builds the
    /// edges.
    #[allow(clippy::too_many_arguments)] // A project's parts, each needed.
    pub(crate) fn assemble(
        model: Arc<ContentModel>,
        layout: Layout,
        files: BTreeMap<RelPath, Arc<FileIndex>>,
        by_id: HashMap<FileId, RelPath>,
        unreadable: Vec<Unreadable>,
        folders: Folders,
        fs: &dyn FileSystem,
        code: &CodeFiles,
    ) -> Project {
        let apis = Arc::new(ApiSpecs::read(&model, fs));
        let mut project = Project {
            model,
            layout,
            files,
            by_id,
            resolutions: BTreeMap::new(),
            snippets: BTreeMap::new(),
            tables: BTreeMap::new(),
            table_links: BTreeMap::new(),
            edges: ReverseEdges::default(),
            unreadable,
            nested: folders.nested,
            own_folder: folders.own,
            side: Indexed::read(fs),
            apis,
            expansions: Mutex::new(HashMap::new()),
        };
        project.resolutions = project
            .files
            .values()
            .map(|index| {
                (
                    index.path.clone(),
                    Arc::new(project.resolve_file(index, fs)),
                )
            })
            .collect();
        // Each code file is read once, however many snippets use it.
        project.snippets = project
            .files
            .values()
            .filter(|index| !index.snippets.is_empty())
            .map(|index| {
                (
                    index.path.clone(),
                    Arc::new(project.resolve_snippets(index, fs, code)),
                )
            })
            .collect();
        project.tables = project
            .files
            .values()
            .filter(|index| !index.tables.is_empty())
            .map(|index| {
                (
                    index.path.clone(),
                    Arc::new(project.resolve_tables(index, fs, code)),
                )
            })
            .collect();
        project.table_links = project
            .files
            .values()
            .map(|index| (index.path.clone(), project.resolve_table_links(index, fs)))
            .filter(|(_, links)| !links.is_empty())
            .map(|(path, links)| (path, Arc::new(links)))
            .collect();
        project.edges = project.build_edges();
        project
    }

    /// `ascribe.nav`, when the project has one and it reads; a file that
    /// doesn't is `nav-invalid`, and the project has the default order.
    pub fn nav_file(&self) -> Option<&NavFile> {
        self.side.nav.as_deref()
    }

    /// `ascribe.addresses`, when the project has one and it reads; a file
    /// that doesn't is `addresses-file-invalid`, and the project records no
    /// addresses. As it was when the project was loaded, or as the last
    /// [`crate::incremental::Change::SideFiles`] gave it.
    pub fn addresses_file(&self) -> Option<&AddressFile> {
        self.side.addresses.as_deref()
    }

    /// What `ascribe.addresses` records of permalinks (SPEC §7.6): each
    /// name it moves or retires. Nothing without the file.
    pub fn recorded_permalinks(&self) -> RecordedPermalinks {
        self.addresses_file()
            .map(AddressFile::permalinks)
            .unwrap_or_default()
    }

    /// Each declared API's spec (`[apis.<name>]`), as read when the project
    /// was loaded or its content model last changed.
    pub fn apis(&self) -> &ApiSpecs {
        &self.apis
    }

    /// Keeps where each `operationId` was in a base revision's specs, so a
    /// link to one renamed since is offered the operation in its place
    /// ([`ApiSpecs::renamed`]).
    pub fn remember_base_apis(&mut self, base: &ApiSpecs) {
        Arc::make_mut(&mut self.apis).remember(base);
    }

    /// The project's navigation (SPEC §7.8): `ascribe.nav`'s order over the
    /// default ([`Navigation::of`]).
    pub fn navigation(&self) -> Navigation {
        Navigation::of(self, self.nav_file())
    }

    /// The content model the project was indexed with.
    pub fn model(&self) -> &ContentModel {
        &self.model
    }

    /// The project as a build's pages are routed and written: the same
    /// index, with [`ContentModel::for_build`]'s model, so an older line's
    /// addresses are under its folder. A clone that shares what's indexed.
    pub fn for_build(&self, build: &ascribe_model::Build) -> std::borrow::Cow<'_, Project> {
        match self.model.for_build(build) {
            std::borrow::Cow::Borrowed(_) => std::borrow::Cow::Borrowed(self),
            std::borrow::Cow::Owned(model) => {
                let mut project = self.clone();
                project.model = Arc::new(model);
                std::borrow::Cow::Owned(project)
            }
        }
    }

    /// Where the content root and the output directory are.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Every source file's index, in path order.
    pub fn files(&self) -> impl Iterator<Item = &FileIndex> {
        self.files.values().map(|f| &**f)
    }

    /// The pages: every source file that isn't a fragment, in path order.
    pub fn pages(&self) -> impl Iterator<Item = &FileIndex> {
        self.files().filter(|f| f.kind == FileKind::Page)
    }

    /// The fragments, in path order.
    pub fn fragments(&self) -> impl Iterator<Item = &FileIndex> {
        self.files().filter(|f| f.kind == FileKind::Fragment)
    }

    /// One file's index, by content path.
    pub fn file(&self, path: &RelPath) -> Option<&FileIndex> {
        self.files.get(path).map(|f| &**f)
    }

    /// The path of a file, by id.
    pub fn path_of(&self, file: FileId) -> Option<&RelPath> {
        self.by_id.get(&file)
    }

    /// The index of a file, by id.
    pub fn file_by_id(&self, file: FileId) -> Option<&FileIndex> {
        self.path_of(file)
            .and_then(|p| self.files.get(p))
            .map(|f| &**f)
    }

    /// Source files and directories that couldn't be read. They're never
    /// skipped silently.
    pub fn unreadable(&self) -> &[Unreadable] {
        &self.unreadable
    }

    /// The folders of other projects nested in the content root: the
    /// directories below it that hold an `ascribe.toml`, as content paths, in
    /// path order ([`Sources::nested`](crate::Sources::nested)). Nothing in
    /// them is a source of this project.
    pub fn nested_projects(&self) -> &[RelPath] {
        &self.nested
    }

    /// The project's own folder as a content path, when it's below the content
    /// root ([`Sources::own_folder`](crate::Sources::own_folder)): its
    /// `ascribe.toml` is the project's own, not a nested project's.
    pub fn own_folder(&self) -> Option<&RelPath> {
        self.own_folder.as_ref()
    }

    /// Whether a content path names a source file of this project, whether or
    /// not a file is there: [`is_source_path`](crate::is_source_path), not
    /// inside a nested project's folder ([`Project::nested_projects`]), and
    /// not left out by `[project] exclude`.
    pub fn is_source(&self, path: &RelPath) -> bool {
        crate::is_source_path(path)
            && !crate::in_nested_project(path, &self.nested)
            && !self.model.is_excluded(path.as_str())
    }

    /// The title of a file (its frontmatter `title`), or, with an id, of the
    /// heading with that source id: the text a link with no text shows
    /// (SPEC §5.2).
    pub fn title_for(&self, path: &RelPath, id: Option<&str>) -> Option<&str> {
        match id {
            Some(id) => self.page_heading(path, id).map(|(_, h)| h.text.as_str()),
            None => self.files.get(path)?.title.as_deref(),
        }
    }

    /// The heading with this source id in a file.
    pub fn heading(&self, path: &RelPath, id: &str) -> Option<&Heading> {
        self.files.get(path)?.heading_by_id(id)
    }

    /// The heading a link's `#id` names on a page (SPEC §4.2, §5.2): one of
    /// the page's own headings, or else one from a fragment the page
    /// includes, with the path of the file it's written in.
    pub fn page_heading(&self, page: &RelPath, id: &str) -> Option<(RelPath, &Heading)> {
        let file = self.files.get(page)?;
        if let Some(heading) = file.heading_by_id(id) {
            return Some((page.clone(), heading));
        }
        self.expansion(page)?
            .headings(self)
            .into_iter()
            .find(|(path, heading)| path != page && heading.source_id == id)
    }

    /// What every link and image in a file names, in the order of
    /// [`FileIndex::references`].
    pub fn resolutions(&self, path: &RelPath) -> &[Resolution] {
        self.resolutions.get(path).map_or(&[], |r| r.as_slice())
    }

    /// The code block a file's `@snippet` at `span` becomes, when its address
    /// gives one (SPEC §4.8).
    pub fn snippet_at(&self, path: &RelPath, span: Span) -> Option<&Arc<Snippet>> {
        let file = self.files.get(path)?;
        let at = file.snippets.iter().position(|s| s.span == span)?;
        self.snippets.get(path)?.get(at)?.as_ref()
    }

    /// The table a file's `@table` at `span` shows, when it has no error
    /// (SPEC §4.14).
    pub fn table_at(&self, path: &RelPath, span: Span) -> Option<&Arc<DataTable>> {
        let file = self.files.get(path)?;
        let at = file.tables.iter().position(|t| t.span == span)?;
        self.tables.get(path)?.get(at)?.as_ref()
    }

    /// The links in a file's `@table`s' Markdown cells, with what each
    /// names (SPEC §4.14).
    pub fn table_links(&self, path: &RelPath) -> &[TableLink] {
        self.table_links.get(path).map_or(&[], |l| l.as_slice())
    }

    /// Every link and image a file holds, its own and its tables', with what
    /// each names.
    pub(crate) fn all_references<'a>(
        &'a self,
        index: &'a FileIndex,
    ) -> impl Iterator<Item = (&'a Reference, &'a Resolution)> {
        let own = index.references.iter().zip(self.resolutions(&index.path));
        let tables = self
            .table_links(&index.path)
            .iter()
            .map(|l| (&l.reference, &l.resolution));
        own.chain(tables)
    }

    /// The keys of the phrases the `@table`s' Markdown cells use (SPEC
    /// §4.14), which are uses of those phrases though no page's source
    /// holds them.
    pub fn table_phrases(&self) -> BTreeSet<String> {
        let mut keys = BTreeSet::new();
        for table in self.tables.values().flat_map(|t| t.iter().flatten()) {
            for cell in table.rows.iter().flatten() {
                if let crate::table::Cell::Markdown(text) = cell {
                    phrase_keys(&table.markdown(text, Span::new(0, 0)).0, &mut keys);
                }
            }
        }
        keys
    }

    /// The files that include this one, and where.
    pub fn includers(&self, target: &RelPath) -> &[IncludeEdge] {
        self.edges.includes.get(target).map_or(&[], Vec::as_slice)
    }

    /// The pages that include this file, directly or through other files
    /// that include it. An include of a section counts as including the file.
    pub fn including_pages(&self, target: &RelPath) -> Vec<RelPath> {
        let mut seen: BTreeSet<RelPath> = BTreeSet::new();
        let mut queue = vec![target.clone()];
        while let Some(next) = queue.pop() {
            for edge in self.includers(&next) {
                if seen.insert(edge.file.clone()) {
                    queue.push(edge.file.clone());
                }
            }
        }
        seen.into_iter()
            .filter(|p| self.files.get(p).is_some_and(|f| f.kind == FileKind::Page))
            .collect()
    }

    /// The links to a source file, from every file.
    pub fn links_to(&self, target: &RelPath) -> &[LinkSite] {
        self.edges.links.get(target).map_or(&[], Vec::as_slice)
    }

    /// The files with a link to a page that doesn't exist.
    pub fn files_linking_missing_pages(&self) -> &BTreeSet<RelPath> {
        &self.edges.missing
    }

    /// The links that name this source id in a file.
    pub fn links_to_id<'a>(
        &'a self,
        target: &RelPath,
        id: &'a str,
    ) -> impl Iterator<Item = &'a LinkSite> {
        self.links_to(target)
            .iter()
            .filter(move |l| l.id.as_deref() == Some(id))
    }

    /// Every asset a reference resolves to, by its content path, with the
    /// files that use it.
    pub(crate) fn used_assets(&self) -> impl Iterator<Item = (&RelPath, &[AssetSite])> {
        self.edges
            .assets
            .iter()
            .map(|(path, sites)| (path, sites.as_slice()))
    }

    /// The files that use an asset, by its source path.
    pub fn asset_users(&self, asset: &RelPath) -> &[AssetSite] {
        self.edges.assets.get(asset).map_or(&[], Vec::as_slice)
    }

    /// Expands a file's includes. `None` if the file isn't in the project.
    ///
    /// The expansion is kept: asking again for the same file costs a copy,
    /// and an incremental update ([`crate::IncrementalProject`]) keeps the
    /// expansions of the pages a change can't reach. [`Project::expansion`]
    /// shares it instead of copying.
    pub fn expand(&self, path: &RelPath) -> Option<ExpandedPage> {
        self.expansion(path).map(|page| (*page).clone())
    }

    /// The expansion of a file, shared with the project's cache: the same
    /// value as [`Project::expand`] without copying it.
    pub fn expansion(&self, path: &RelPath) -> Option<Arc<ExpandedPage>> {
        if let Some(hit) = self.expansion_cache().get(path) {
            return hit.clone();
        }
        // Expanding doesn't hold the lock: it may ask for other expansions.
        let page = Expander::new(self).expand(path).map(Arc::new);
        self.expansion_cache().insert(path.clone(), page.clone());
        page
    }

    fn expansion_cache(
        &self,
    ) -> std::sync::MutexGuard<'_, HashMap<RelPath, Option<Arc<ExpandedPage>>>> {
        // A poisoned lock only means another thread panicked while holding
        // it; the map is still a valid cache.
        self.expansions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The assets a page uses: every image, and every link to a file that
    /// isn't a source file, in the page after its includes are expanded,
    /// resolved from the file each reference is written in, in document
    /// order. Build modes aren't applied: a build keeps only the references
    /// that survive it.
    ///
    /// A reference to a file that doesn't exist is a problem, not an asset.
    pub fn assets(&self, page: &RelPath) -> Vec<PageAsset> {
        self.expansion(page)
            .map(|expanded| self.page_assets(&expanded))
            .unwrap_or_default()
    }

    /// The assets of an already expanded page.
    pub(crate) fn page_assets(&self, page: &ExpandedPage) -> Vec<PageAsset> {
        let mut out = Vec::new();
        page.visit(&mut |block| {
            let Some(index) = self.file_by_id(block.file) else {
                return;
            };
            for range in block.own_ranges() {
                for (at, reference) in index.references.iter().enumerate() {
                    if reference.example || !range.contains_span(reference.span) {
                        continue;
                    }
                    let resolution = self.resolutions.get(&index.path).and_then(|r| r.get(at));
                    if let Some(Resolution::Asset { path, fragment }) = resolution {
                        out.push(PageAsset {
                            path: path.clone(),
                            kind: reference.kind,
                            fragment: fragment.clone(),
                            written_in: index.path.clone(),
                            location: Location::new(index.file, reference.span),
                            via: block.via.clone(),
                        });
                    }
                }
            }
            if block.table.is_some() {
                for link in self.table_links(&index.path) {
                    if !block.span.contains_span(link.reference.span) {
                        continue;
                    }
                    if let Resolution::Asset { path, fragment } = &link.resolution {
                        out.push(PageAsset {
                            path: path.clone(),
                            kind: link.reference.kind,
                            fragment: fragment.clone(),
                            written_in: index.path.clone(),
                            location: Location::new(index.file, link.reference.span),
                            via: block.via.clone(),
                        });
                    }
                }
            }
        });
        out
    }

    /// The problems in one file that follow from the source alone, in source
    /// order: includes of files that don't exist, links and images to files
    /// that don't exist or can't be copied, links to fragments, links that
    /// look like routes, and links to ids the target page doesn't have.
    ///
    /// Include cycles and includes of ids that don't exist are found while
    /// expanding ([`ExpandedPage::problems`]). Each issue is located in the
    /// file where it's written, and none is reported here at an include site
    /// of a page: that is for the page-level checks.
    pub fn problems(&self, path: &RelPath) -> Vec<Issue> {
        let Some(index) = self.files.get(path) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for include in &index.includes {
            if let Some(issue) = self.include_problem(index, include) {
                out.push(issue);
            }
        }
        for (reference, resolution) in self.all_references(index) {
            out.extend(self.reference_problem(index, reference, resolution));
        }
        let resolutions = self.resolutions(path);
        out.extend(crate::openapi::examples::problems(self, index, resolutions));
        out.sort_by_key(|i| (i.location.span, i.slug));
        out
    }

    /// The problems with one file's code blocks marked as examples of an
    /// operation's request or response: their links', and their checks
    /// against the bodies' schemas ([`crate::openapi::examples`]), in source
    /// order. [`Project::problems`] has them too.
    pub fn example_problems(&self, path: &RelPath) -> Vec<Issue> {
        let Some(index) = self.files.get(path) else {
            return Vec::new();
        };
        if index.examples.is_empty() {
            return Vec::new();
        }
        let resolutions = self.resolutions(path);
        let mut out = Vec::new();
        for (reference, resolution) in index.references.iter().zip(resolutions) {
            if reference.example {
                out.extend(self.reference_problem(index, reference, resolution));
            }
        }
        out.extend(crate::openapi::examples::problems(self, index, resolutions));
        out.sort_by_key(|i| (i.location.span, i.slug));
        out
    }

    /// Headings with no `@id` whose slug is empty (SPEC §5.5): a heading made
    /// only of punctuation or emoji. Nothing can link to it usefully.
    /// `ascribe check` reports them as `heading-empty-slug` (SPEC §5.5).
    pub fn empty_slug_headings(&self) -> Vec<(RelPath, &Heading)> {
        self.files()
            .flat_map(|f| {
                f.headings
                    .iter()
                    .filter(|h| h.empty_slug && h.explicit_id.is_none())
                    .map(|h| (f.path.clone(), h))
            })
            .collect()
    }

    // -- Resolution ---------------------------------------------------------

    pub(crate) fn resolve_file(&self, index: &FileIndex, fs: &dyn FileSystem) -> Vec<Resolution> {
        index
            .references
            .iter()
            .map(|r| {
                resolve_reference(
                    r.kind,
                    &r.target,
                    &index.path,
                    &self.model,
                    self,
                    fs,
                    &self.layout,
                )
            })
            .collect()
    }

    /// What each of a file's snippets becomes, read through `fs`.
    pub(crate) fn resolve_snippets(
        &self,
        index: &FileIndex,
        fs: &dyn FileSystem,
        code: &CodeFiles,
    ) -> Vec<Option<Arc<Snippet>>> {
        index
            .snippets
            .iter()
            .map(|snippet| {
                let address = snippet.address.as_ref()?.as_ref().ok()?;
                resolve_snippet(snippet, address, &self.model, fs, code)
                    .ok()
                    .map(Arc::new)
            })
            .collect()
    }

    fn build_edges(&self) -> ReverseEdges {
        let mut edges = ReverseEdges::default();
        for index in self.files.values() {
            edges.add_file(&self.files, index, self.all_references(index));
        }
        edges
    }

    // -- Updates (crate::incremental) --------------------------------------

    /// Swaps the content model. Nothing is re-indexed or re-resolved here.
    pub(crate) fn set_model(&mut self, model: Arc<ContentModel>) {
        self.model = model;
    }

    pub(crate) fn set_apis(&mut self, apis: ApiSpecs) {
        self.apis = Arc::new(apis);
    }

    /// The side files the index reads, as they were when the project was
    /// loaded or as the last change gave them.
    pub(crate) fn side_files(&self) -> &Indexed {
        &self.side
    }

    pub(crate) fn set_side_files(&mut self, side: Indexed) {
        self.side = side;
    }

    pub(crate) fn set_unreadable(&mut self, unreadable: Vec<Unreadable>) {
        self.unreadable = unreadable;
    }

    /// Forgets what a file contributed to the edges, and its resolutions.
    pub(crate) fn detach_file(&mut self, path: &RelPath) {
        if let Some(index) = self.files.get(path).cloned() {
            let resolutions = self.resolutions.get(path).cloned().unwrap_or_default();
            let tables = self.table_links.get(path).cloned().unwrap_or_default();
            let table_resolutions = tables.iter().map(|l| &l.resolution);
            self.edges
                .remove_file(&index, resolutions.iter().chain(table_resolutions));
        }
    }

    /// Puts a file's index in place (replacing any before it; call
    /// [`Project::detach_file`] first) without touching its edges.
    pub(crate) fn put_index(&mut self, index: Arc<FileIndex>) {
        self.by_id.insert(index.file, index.path.clone());
        self.files.insert(index.path.clone(), index);
    }

    /// What each of a file's tables shows, read through `fs`.
    pub(crate) fn resolve_tables(
        &self,
        index: &FileIndex,
        fs: &dyn FileSystem,
        code: &CodeFiles,
    ) -> Vec<Option<Arc<DataTable>>> {
        index
            .tables
            .iter()
            .map(|table| {
                read_table(table, &self.model, fs, code, index.file)
                    .table
                    .map(Arc::new)
            })
            .collect()
    }

    /// What the links in a file's tables' Markdown cells name, from the
    /// tables [`Project::put_tables`] put in place, read through `fs`.
    pub(crate) fn resolve_table_links(
        &self,
        index: &FileIndex,
        fs: &dyn FileSystem,
    ) -> Vec<TableLink> {
        let Some(tables) = self.tables.get(&index.path) else {
            return Vec::new();
        };
        let mut references = Vec::new();
        for (table, shown) in index.tables.iter().zip(tables.iter()) {
            if let Some(shown) = shown {
                crate::index::collect_references(
                    &shown.links(table.span),
                    "",
                    &index.path,
                    &self.model,
                    &[],
                    &mut references,
                );
            }
        }
        references
            .into_iter()
            .map(|mut reference| {
                // The destination is in the data file, not the page.
                reference.destination_span = None;
                let resolution = resolve_reference(
                    reference.kind,
                    &reference.target,
                    &index.path,
                    &self.model,
                    self,
                    fs,
                    &self.layout,
                );
                TableLink {
                    reference,
                    resolution,
                }
            })
            .collect()
    }

    /// Removes a file: its index, its resolutions, and its id's entry.
    pub(crate) fn drop_index(&mut self, path: &RelPath) {
        if let Some(index) = self.files.remove(path) {
            self.by_id.remove(&index.file);
        }
        self.resolutions.remove(path);
        self.snippets.remove(path);
        self.tables.remove(path);
        self.table_links.remove(path);
    }

    pub(crate) fn put_table_links(&mut self, path: &RelPath, links: Vec<TableLink>) {
        if links.is_empty() {
            self.table_links.remove(path);
        } else {
            self.table_links.insert(path.clone(), Arc::new(links));
        }
    }

    pub(crate) fn put_resolutions(&mut self, path: &RelPath, resolutions: Vec<Resolution>) {
        self.resolutions.insert(path.clone(), Arc::new(resolutions));
    }

    pub(crate) fn put_snippets(&mut self, path: &RelPath, snippets: Vec<Option<Arc<Snippet>>>) {
        if snippets.is_empty() {
            self.snippets.remove(path);
        } else {
            self.snippets.insert(path.clone(), Arc::new(snippets));
        }
    }

    pub(crate) fn put_tables(&mut self, path: &RelPath, tables: Vec<Option<Arc<DataTable>>>) {
        if tables.is_empty() {
            self.tables.remove(path);
        } else {
            self.tables.insert(path.clone(), Arc::new(tables));
        }
    }

    /// Adds what a file contributes to the edges, from its current index and
    /// resolutions.
    pub(crate) fn attach_file(&mut self, path: &RelPath) {
        if let Some(index) = self.files.get(path).cloned() {
            let resolutions = self.resolutions.get(path).cloned().unwrap_or_default();
            let tables = self.table_links.get(path).cloned().unwrap_or_default();
            let references = index.references.iter().zip(resolutions.iter());
            let table_references = tables.iter().map(|l| (&l.reference, &l.resolution));
            self.edges
                .add_file(&self.files, &index, references.chain(table_references));
        }
    }

    /// Recomputes the include edges that point at `target`, after a file
    /// appeared or disappeared there. `includers` are the files that write an
    /// `@include` naming it.
    pub(crate) fn refresh_include_edges(&mut self, target: &RelPath, includers: &[RelPath]) {
        self.edges.includes.remove(target);
        if !self.files.contains_key(target) {
            return;
        }
        let mut list = Vec::new();
        for file in includers {
            let Some(index) = self.files.get(file) else {
                continue;
            };
            for include in index
                .includes
                .iter()
                .filter(|i| i.target.as_ref() == Some(target))
            {
                insert_sorted(
                    &mut list,
                    IncludeEdge {
                        file: file.clone(),
                        span: include.span,
                        section: include.section.clone(),
                    },
                    |e| (e.file.clone(), e.span),
                );
            }
        }
        if !list.is_empty() {
            self.edges.includes.insert(target.clone(), list);
        }
    }

    /// Drops the cached expansions of these files, or of all files.
    pub(crate) fn forget_expansions(&self, paths: Option<&BTreeSet<RelPath>>) {
        let mut cache = self.expansion_cache();
        match paths {
            Some(paths) => cache.retain(|path, _| !paths.contains(path)),
            None => cache.clear(),
        }
    }

    pub(crate) fn resolution_list(&self, path: &RelPath) -> Arc<Vec<Resolution>> {
        self.resolutions.get(path).cloned().unwrap_or_default()
    }

    // -- Problems -----------------------------------------------------------

    fn include_problem(&self, index: &FileIndex, include: &Include) -> Option<Issue> {
        let at = Location::new(index.file, include.primary.unwrap_or(include.span));
        include_issue(&include.written, include.target.as_ref(), self, at)
    }

    fn reference_problem(
        &self,
        index: &FileIndex,
        reference: &Reference,
        resolution: &Resolution,
    ) -> Vec<Issue> {
        let at = Location::new(index.file, reference.span);
        let mut out: Vec<Issue> = reference_issue(
            reference.kind,
            &reference.target,
            &reference.destination,
            resolution,
            &index.path,
            at,
            reference.destination_span,
        )
        .into_iter()
        .chain(operation_issue(
            self,
            &index.path,
            &reference.target,
            resolution,
            at,
            reference.destination_span,
        ))
        .collect();
        // A link's `#id` names a heading of its target page, or, for a `#id`
        // alone in a fragment, of the fragment itself (SPEC §5.2, resolved
        let names_itself =
            matches!(&reference.target, crate::index::Target::Local(l) if l.written.is_empty());
        if let Resolution::Source {
            target,
            id: Some(id),
            fragment,
        } = resolution
            && (!fragment || names_itself)
        {
            out.extend(self.link_id_problem(index, reference, resolution, at, target, id));
        }
        out
    }

    /// A link's `#id` must name a heading on the target page: one of its own,
    /// or one from a fragment it includes (SPEC §4.2, §5.2). Whether a build
    /// keeps the heading is the build's check (`link-id-removed`).
    fn link_id_problem(
        &self,
        index: &FileIndex,
        reference: &Reference,
        resolution: &Resolution,
        at: Location,
        target: &RelPath,
        id: &str,
    ) -> Vec<Issue> {
        if !self.files.contains_key(target) || self.page_heading(target, id).is_some() {
            return Vec::new();
        }
        let mut issue = Issue::new(diagnostics::LINK_ID_MISSING, at)
            .with_arg("path", target.to_string())
            .with_arg("id", id);
        // The headings `ascribe link` lists as closest: the target page's,
        // which the problem already depends on. A missing page's closest
        // targets can be any page, so the file-level check offers those.
        offer_closest(
            &mut issue,
            self,
            &index.path,
            &reference.target,
            resolution,
            index.file,
            reference.destination_span,
        );
        vec![issue]
    }
}

impl SourceSet for Project {
    fn contains(&self, path: &RelPath) -> bool {
        self.files.contains_key(path)
    }

    fn case_twin(&self, path: &RelPath) -> Option<RelPath> {
        let folded = path.as_str().to_lowercase();
        self.files
            .keys()
            .find(|p| p.as_str().to_lowercase() == folded)
            .cloned()
    }

    fn pages(&self) -> Vec<RelPath> {
        let mut pages: Vec<RelPath> = self.files.keys().cloned().collect();
        pages.sort();
        pages
    }

    fn nested_projects(&self) -> &[RelPath] {
        &self.nested
    }
}

/// The keys of the phrase candidates in inline content, however deep.
fn phrase_keys(inlines: &[ascribe_syntax::Inline], keys: &mut BTreeSet<String>) {
    use ascribe_syntax::InlineKind;
    for inline in inlines {
        match &inline.kind {
            InlineKind::Phrase(p) => {
                keys.insert(p.key.clone());
            }
            InlineKind::Emphasis(children) | InlineKind::Strong(children) => {
                phrase_keys(children, keys);
            }
            InlineKind::Link(link) => {
                keys.extend(link.destination_phrases.iter().map(|p| p.key.clone()));
                phrase_keys(&link.children, keys);
            }
            InlineKind::Image(image) => {
                keys.extend(image.destination_phrases.iter().map(|p| p.key.clone()));
                phrase_keys(&image.children, keys);
            }
            _ => {}
        }
    }
}
