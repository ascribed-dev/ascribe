//! What the commands that answer questions share (`explain`, `model`,
//! `outline`, `link`, `resolve`, and `refs`): their output format, finding the
//! project from a path given on the command line, reading a page argument,
//! and writing the answer. The MCP server's tools answer through the same
//! functions, with a [`Projects`] that keeps projects loaded between calls.

use std::cell::{OnceCell, RefCell};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use ascribe_check::{Found, MODEL_FILE, Project};
use ascribe_core::path::{normalize, relative_path};
use ascribe_core::{Coded, RelPath, diagnostics};
use ascribe_query::QueryError;
use ascribe_workspace::{LoadError, LocateError, WorkspaceSnapshot};
use clap::ValueEnum;
use serde::Serialize;

use crate::cli::Global;
use crate::context::Failure;
use crate::exit;

/// How to show an answer: text, which `concise` names too, since an answer
/// has no one-line form of its own, as CONTRIBUTING.md's command-line
/// conventions say, or JSON.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum Format {
    /// Short text, for people and agents to read.
    #[default]
    #[value(alias = "concise")]
    Text,
    /// One JSON document, for tools.
    Json,
}

/// Finds the content model: `--config`, or else the nearest `ascribe.toml`
/// at or above `path` (a file or folder named on the command line, which
/// need not exist yet), or else at or above the current directory.
pub fn locate(global: &Global, path: Option<&Path>) -> Result<PathBuf, LocateError> {
    if global.config.is_some() {
        return crate::context::locate(global);
    }
    let Some(path) = path else {
        return crate::context::locate(global);
    };
    let cwd = std::env::current_dir().map_err(LocateError::CurrentDir)?;
    let start = normalize(&cwd.join(path));
    ascribe_workspace::find_config(&start).ok_or_else(|| LocateError::not_found(start))
}

/// A snapshot of a loaded project, and what's kept with it between
/// questions: what's kept belongs to the snapshot, and the next snapshot of
/// the same project starts without it.
pub struct Loaded {
    /// The project as it was when this was made.
    snapshot: WorkspaceSnapshot,
    /// The checks' view of it, on today, with any text laid over it
    /// ([`Loaded::with_source`]).
    pub project: Project,
    /// The source index with the base's specs, once a link to a missing
    /// operation asks for it; `None` inside when the base can't be read.
    based_index: OnceCell<Option<Arc<ascribe_resolve::Project>>>,
    /// Each build's readings of its pages, once a search asks for the
    /// build.
    readings: ascribe_query::Readings,
    /// Each check of the whole project so far: the builds asked for, the
    /// diagnostics, and the builds checked. A project kept between calls
    /// checks once for each set of builds.
    checks: RefCell<Vec<Checked>>,
}

/// A check of the whole project, kept.
struct Checked {
    asked: Vec<String>,
    found: Found,
}

impl Loaded {
    /// A snapshot of a project, checked as on today.
    pub fn new(snapshot: WorkspaceSnapshot) -> Loaded {
        let project = crate::context::checked_snapshot(snapshot.clone());
        Loaded::over(snapshot, project)
    }

    /// Whether this is what's kept with `snapshot`.
    pub fn is_of(&self, snapshot: &WorkspaceSnapshot) -> bool {
        self.snapshot.same_as(snapshot)
    }

    /// The same project with the source file at `path` (a content path)
    /// holding `text`: a file checked before it's saved
    /// ([`Project::with_source`]). Nothing kept is shared.
    pub fn with_source(&self, path: &RelPath, text: String) -> Loaded {
        let project = self.project.with_source(path, text);
        Loaded::over(self.snapshot.clone(), project)
    }

    fn over(snapshot: WorkspaceSnapshot, project: Project) -> Loaded {
        Loaded {
            project,
            snapshot,
            based_index: OnceCell::new(),
            readings: ascribe_query::Readings::default(),
            checks: RefCell::new(Vec::new()),
        }
    }

    /// The diagnostics of the builds `asked` names, and the names of the
    /// builds checked: from `check` the first time, and kept for the next.
    ///
    /// # Errors
    ///
    /// What `check` returns, which isn't kept.
    pub fn diagnosed<E>(
        &self,
        asked: &[String],
        check: impl FnOnce(&Project) -> Result<Found, E>,
    ) -> Result<Found, E> {
        if let Some(kept) = self.checks.borrow().iter().find(|c| c.asked == asked) {
            return Ok(kept.found.clone());
        }
        let found = check(&self.project)?;
        self.checks.borrow_mut().push(Checked {
            asked: asked.to_vec(),
            found: found.clone(),
        });
        Ok(found)
    }

    /// Each build's readings of its pages that searches have made, kept
    /// with the project.
    pub fn readings(&self) -> &ascribe_query::Readings {
        &self.readings
    }

    /// The project's source index ([`Project::index`]).
    pub fn index(&self) -> &ascribe_resolve::Project {
        self.project.index()
    }

    /// The project's source index keeping where each `operationId` was in
    /// the specs of the base `ascribe diff` compares with by default
    /// ([`ascribe_diff::base_apis`]), so a link to one renamed since is
    /// offered the operation in its place. Made on first use; `None` when
    /// the base can't be read, as in a shallow clone.
    pub fn index_with_base_apis(&self) -> Option<&ascribe_resolve::Project> {
        self.based_index
            .get_or_init(|| {
                let apis = ascribe_diff::base_apis(self.project.root(), None, false)?;
                let based = self.project.clone().with_base_apis(Arc::new(apis));
                Some(Arc::clone(based.index()))
            })
            .as_deref()
    }
}

/// Where a command gets its project: read from disk for each command, or
/// kept between calls by the MCP server (`crate::mcp`).
pub trait Projects {
    /// The project whose content model is at `config`.
    ///
    /// # Errors
    ///
    /// The project can't be loaded.
    fn load(&self, config: &Path) -> Result<Rc<Loaded>, LoadError>;
}

/// Projects read from disk when they're asked for: the command line's.
pub struct FromDisk;

impl Projects for FromDisk {
    fn load(&self, config: &Path) -> Result<Rc<Loaded>, LoadError> {
        let snapshot = ascribe_check::load(config)?.snapshot();
        crate::context::warn_set_aside_in(&snapshot);
        Ok(Rc::new(Loaded::new(snapshot)))
    }
}

/// Projects read from disk as [`FromDisk`] reads them, and never freed: for
/// a command that answers once and exits. A large project is many small
/// pieces, and freeing them one by one takes longer than the answer did in
/// part; the process's exit frees them all at once.
pub struct UntilExit;

impl Projects for UntilExit {
    fn load(&self, config: &Path) -> Result<Rc<Loaded>, LoadError> {
        let loaded = FromDisk.load(config)?;
        // Kept to the end on purpose: the process exits after one answer.
        std::mem::forget(Rc::clone(&loaded));
        Ok(loaded)
    }
}

/// Finds and loads the project, as [`locate`] finds it.
pub fn load(
    projects: &dyn Projects,
    global: &Global,
    path: Option<&Path>,
) -> Result<Rc<Loaded>, Failure> {
    let config = locate(global, path).map_err(Failure::Config)?;
    projects.load(&config).map_err(Failure::Load)
}

/// Why a command that answers a question couldn't answer it.
#[derive(Debug)]
pub enum Stop {
    /// The project couldn't be found or loaded.
    Load(Failure),
    /// The question can't be answered as asked.
    Query(QueryError),
    /// The arguments don't go together.
    Usage(&'static str),
}

impl From<Failure> for Stop {
    fn from(failure: Failure) -> Stop {
        Stop::Load(failure)
    }
}

impl From<QueryError> for Stop {
    fn from(error: QueryError) -> Stop {
        Stop::Query(error)
    }
}

impl Stop {
    /// What went wrong, as the command reports it after `error: `.
    pub fn message(&self) -> String {
        match self {
            Stop::Load(failure) => failure_message(failure),
            Stop::Query(error) => error.to_string(),
            Stop::Usage(message) => (*message).to_owned(),
        }
    }

    /// Reports it on `err`, and returns the exit code.
    pub fn report(&self, err: &mut dyn Write) -> u8 {
        let _ = writeln!(err, "error: {}", self.message());
        exit::FAILURE
    }
}

/// What a project that couldn't be loaded is reported as.
fn failure_message(failure: &Failure) -> String {
    match failure {
        Failure::Load(LoadError::Model { issues, .. }) => {
            let mut text = format!("{MODEL_FILE} has errors; `ascribe check` lists them");
            // An unknown key's message names this Ascribe's version, which
            // says when the project is written for a newer one: so the
            // first is quoted, where `ascribe check` isn't run.
            if let Some(unknown) = issues
                .iter()
                .find(|i| i.slug == diagnostics::MODEL_UNKNOWN_KEY)
            {
                text.push_str(", among them: ");
                text.push_str(&ascribe_check::Diagnostic::from_issue(unknown).message);
            }
            text
        }
        _ => failure.to_string(),
    }
}

/// Reports a project that couldn't be loaded, and returns the exit code.
pub fn report_failure(err: &mut dyn Write, failure: &Failure) -> u8 {
    let _ = writeln!(err, "error: {}", failure_message(failure));
    exit::of(failure)
}

/// The content path of a source file named on the command line: a path from
/// the current directory into the content root, or else a content path. It
/// must be one of the project's source files.
pub fn source_path(project: &Project, given: &Path) -> Result<RelPath, QueryError> {
    content_paths(project, given)
        .into_iter()
        .find(|path| project.source_at(path).is_some())
        .ok_or_else(|| QueryError::NotASource {
            path: given.display().to_string(),
        })
}

/// `file`, relative to the project root, as a path from the current
/// directory, `/`-separated.
pub fn from_here(root: &Path, file: &str) -> String {
    path_from_here(&root.join(file))
}

/// `target`, absolute or from the current directory, as a path from the
/// current directory, `/`-separated.
pub fn path_from_here(target: &Path) -> String {
    let here = std::env::current_dir().ok();
    let absolute = std::path::absolute(target).unwrap_or_else(|_| target.to_path_buf());
    here.and_then(|here| relative_path(&here, &absolute))
        .map_or_else(
            || absolute.to_string_lossy().replace('\\', "/"),
            |rel| {
                if rel.is_root() {
                    ".".to_owned()
                } else {
                    rel.to_string()
                }
            },
        )
}

/// What a path named on the command line can be as a content path: a path
/// from the current directory into the content root, then the path itself.
/// The file needn't exist: a page `ascribe diff` reports as removed doesn't.
pub fn content_paths(project: &Project, given: &Path) -> Vec<RelPath> {
    content_path_readings(project, given)
        .into_iter()
        .flatten()
        .collect()
}

/// The two readings of [`content_paths`], in its order, each `None` where
/// it reads nothing: so a second path can be read the way a first was.
pub fn content_path_readings(project: &Project, given: &Path) -> [Option<RelPath>; 2] {
    // Absolute, as the current folder is: `--config docs` makes a root
    // that's relative, and no path from `/` is relative to it.
    let content = project.root().join(project.content_root().as_str());
    let content = normalize(&std::path::absolute(&content).unwrap_or(content));
    let from_cwd = std::env::current_dir()
        .ok()
        .and_then(|cwd| relative_path(&content, &normalize(&cwd.join(given))))
        .filter(RelPath::is_inside);
    let as_content = given
        .to_str()
        .map(|s| s.replace('\\', "/"))
        .and_then(|s| RelPath::parse(s.trim_start_matches("./")).ok());
    [from_cwd, as_content]
}

/// Writes an answer as one JSON document and a newline.
pub fn write_json(out: &mut dyn Write, answer: &impl Serialize) -> io::Result<()> {
    serde_json::to_writer_pretty(&mut *out, answer).map_err(io::Error::other)?;
    writeln!(out)
}

/// Writes how `file`'s text would change from `old` to `new`, as a unified
/// diff with three lines of context, as `diff -u` and `git diff` write it:
/// what `--check` prints. A file that isn't there yet is `old`, empty, and
/// nothing is written when the two are the same.
pub fn write_unified_diff(out: &mut dyn Write, file: &str, old: &str, new: &str) -> io::Result<()> {
    if old == new {
        return Ok(());
    }
    let diff = similar::TextDiff::from_lines(old, new);
    let mut unified = diff.unified_diff();
    unified.context_radius(3);
    write!(
        out,
        "{}",
        unified.header(&format!("a/{file}"), &format!("b/{file}"))
    )
}

/// The exit code for an answer that couldn't be written: none for a closed
/// pipe (`| head`), which isn't a problem with the project.
pub fn written(result: io::Result<()>, err: &mut dyn Write) -> Option<u8> {
    match result {
        Err(e) if e.kind() != io::ErrorKind::BrokenPipe => {
            let _ = writeln!(err, "error: can't write the answer: {e}");
            Some(exit::FAILURE)
        }
        _ => None,
    }
}

/// Reports an error that stopped a command, and returns its exit code.
pub fn fail(err: &mut dyn Write, error: &dyn Coded) -> u8 {
    exit::fail(err, error)
}

/// A fence for `text` in Markdown: backticks, one more than the longest run
/// in it, and at least three.
pub fn fence(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    "`".repeat((longest + 1).max(3))
}

/// The build `--build` names, if it names one.
pub fn build<'m>(
    model: &'m ascribe_model::ContentModel,
    name: Option<&str>,
) -> Result<Option<&'m ascribe_model::Build>, QueryError> {
    let Some(name) = name else {
        return Ok(None);
    };
    model
        .builds
        .iter()
        .find(|b| b.name == name)
        .map(Some)
        .ok_or_else(|| {
            QueryError::UnknownBuild(ascribe_check::UnknownBuild {
                name: name.to_owned(),
                known: build_names(model),
            })
        })
}

/// The build `--build` names, or else the model's only build: of a
/// versioned build, its current line, which keeps the build's name.
pub fn one_build<'m>(
    model: &'m ascribe_model::ContentModel,
    name: Option<&str>,
) -> Result<&'m ascribe_model::Build, QueryError> {
    if let Some(build) = build(model, name)? {
        return Ok(build);
    }
    let mut declared = model
        .builds
        .iter()
        .filter(|b| b.line.as_ref().is_none_or(|line| line.current));
    match (declared.next(), declared.next()) {
        (Some(only), None) => Ok(only),
        _ => Err(QueryError::BuildRequired {
            builds: build_names(model),
        }),
    }
}

fn build_names(model: &ascribe_model::ContentModel) -> Vec<String> {
    model.builds.iter().map(|b| b.name.clone()).collect()
}
