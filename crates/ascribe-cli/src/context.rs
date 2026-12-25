//! What every subcommand that works on a project does first: find the
//! content model and load the project.

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use ascribe_check::{Diagnostic, Project, Reported};
use ascribe_core::Coded;
use ascribe_model::ContentModel;
use ascribe_workspace::{LoadError, LocateError, ModelFile, Workspace, WorkspaceSnapshot};

use crate::cli::{Color, Global};
use crate::report::{FileTable, concise};

/// Why a project couldn't be loaded, ready to report.
#[derive(Debug, thiserror::Error)]
pub enum Failure {
    /// No `ascribe.toml` was found, or `--config` names none.
    #[error(transparent)]
    Config(LocateError),
    /// Loading failed.
    #[error(transparent)]
    Load(LoadError),
}

impl Coded for Failure {
    fn code(&self) -> &'static str {
        match self {
            Failure::Config(e) => e.code(),
            Failure::Load(e) => e.code(),
        }
    }
}

/// Finds the content model (`--config`, or the nearest `ascribe.toml` in the
/// current directory or a parent) and loads the project, once. Every command
/// that works on a project loads it here, and checks what [`checked`] makes
/// of it; `fmt` takes only the first half, with [`ascribe_check::LOADER`]'s
/// [`load_model`](ascribe_workspace::Loader::load_model).
pub fn load_project(global: &Global) -> Result<Workspace, Failure> {
    let (config, model) = load_model(global)?;
    load_rest(&config, model)
}

/// [`load_project`]'s first half: the content model, found and loaded, with
/// the path it was found at. A command that starts on something beside the
/// load, with the model, loads the rest with [`load_rest`].
pub fn load_model(global: &Global) -> Result<(PathBuf, ModelFile), Failure> {
    let config = locate(global).map_err(Failure::Config)?;
    let model = ascribe_check::LOADER
        .load_model(&config)
        .map_err(Failure::Load)?;
    warn_set_aside(&model.text, &model.model);
    Ok((config, model))
}

/// [`load_project`]'s second half: the project of the content model
/// [`load_model`] loaded from `config`.
pub fn load_rest(config: &Path, model: ModelFile) -> Result<Workspace, Failure> {
    Workspace::from_disk(ascribe_check::LOADER.side_files, config, model).map_err(Failure::Load)
}

/// Whether the command running warns of the errors set aside in
/// `[checks]` as it loads the project: a command that checks reports them
/// as errors instead ([`checks_report_set_aside`]).
static WARNS_OF_SET_ASIDE: AtomicBool = AtomicBool::new(true);

/// Whether they've been warned of: once is enough for a process, however
/// many times it loads the project.
static WARNED_OF_SET_ASIDE: AtomicBool = AtomicBool::new(false);

/// Says the command running checks the project, so it reports the errors
/// set aside in `[checks]` with the rest of its diagnostics, as errors, and
/// [`warn_set_aside`] says nothing.
pub fn checks_report_set_aside() {
    WARNS_OF_SET_ASIDE.store(false, Ordering::Relaxed);
}

/// Warns on standard error, once, of each error in `[checks]` that loading
/// `model` (from `text`) set aside: the entry it's in is ignored, and the
/// command goes on (decision #1473). A command that checks reports them
/// itself.
pub fn warn_set_aside(text: &str, model: &ContentModel) {
    if model.set_aside.is_empty()
        || !WARNS_OF_SET_ASIDE.load(Ordering::Relaxed)
        || WARNED_OF_SET_ASIDE.swap(true, Ordering::Relaxed)
    {
        return;
    }
    warn(FileTable::of_model(text.to_owned()), model);
}

/// [`warn_set_aside_in`] for one of several projects a command loads in
/// turn (`agents sync` above several): each warns of its own mistakes,
/// naming its `ascribe.toml` by `shown`, the path the person can open.
pub fn warn_set_aside_named(snapshot: &WorkspaceSnapshot, shown: &str) {
    let model = snapshot.model();
    if model.set_aside.is_empty() || !WARNS_OF_SET_ASIDE.load(Ordering::Relaxed) {
        return;
    }
    let files = FileTable::of_model_at(shown.to_owned(), snapshot.model_text().to_owned());
    warn(files, model);
}

/// Writes the warning for each error `model` set aside, in `files`.
fn warn(files: FileTable, model: &ContentModel) {
    let diagnostics = model.set_aside.iter().map(Diagnostic::from_issue).collect();
    let mut err = std::io::stderr().lock();
    for reported in Reported::all(diagnostics) {
        let _ = writeln!(
            err,
            "warning: {}; the entry is ignored, and `ascribe check` reports it as an error",
            concise::head(&files, &reported)
        );
    }
}

/// [`warn_set_aside`] for a loaded snapshot of a project.
pub fn warn_set_aside_in(snapshot: &WorkspaceSnapshot) {
    warn_set_aside(snapshot.model_text(), snapshot.model());
}

/// The checks' view of a command's project, on today.
pub fn checked(workspace: &Workspace) -> Project {
    checked_snapshot(workspace.snapshot())
}

/// The checks' view of a snapshot of a project, on today.
pub fn checked_snapshot(snapshot: WorkspaceSnapshot) -> Project {
    Project::new(snapshot)
        .with_today(crate::clock::today())
        .with_plain_markdown(ascribe_emit::plain_markdown)
}

/// The content model `--config` names, or the nearest one.
pub fn locate(global: &Global) -> Result<PathBuf, LocateError> {
    ascribe_workspace::locate(global.config.as_deref())
}

/// Whether to color output written to `stream_is_terminal`.
pub fn use_color(global: &Global, stream_is_terminal: bool) -> bool {
    match global.color {
        Color::Always => true,
        Color::Never => false,
        Color::Auto => stream_is_terminal && std::env::var_os("NO_COLOR").is_none(),
    }
}

/// Whether stdout is a terminal.
pub fn stdout_is_terminal() -> bool {
    std::io::stdout().is_terminal()
}
