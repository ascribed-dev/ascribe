//! `ascribe preview`: one build's pages as a site, with Ascribe alone.
//!
//! The build is checked as `ascribe check --build` checks it, and its
//! problems printed as that prints them; then its pages are rendered with
//! the archive's renderer ([`ascribe_emit::preview`]), errors or not, into
//! `.ascribe/preview/`, which is served at `127.0.0.1` ([`serve`]). The
//! project's files are listed again every few hundred milliseconds, as the
//! MCP server lists them ([`crate::mcp::cache::watched`]), and any change
//! renders the build again. Each render writes the folder's stamp, which
//! the pages' reload script watches, so an open page reloads after it
//! ([`ascribe_emit::RELOAD_STAMP`]). It runs until it's stopped.
//!
//! One preview of a project runs at a time: it takes a lock before it
//! renders, and once it's serving it records where in
//! `.ascribe/preview.json` ([`record`]), which it removes when it's
//! stopped. A second `ascribe preview` of the project reads that, says
//! where, and serves nothing. On a file system that doesn't support locks,
//! it warns that it can't tell whether another preview is running, and
//! goes on ([`warn_unlocked`]). With `--open`, either opens the address in
//! the default browser ([`open`]).

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use ascribe_core::Coded;
use ascribe_emit::OutputDir;
use clap::Args as ClapArgs;

use crate::answer::{self, FromDisk};
use crate::cli::Global;
use crate::commands::check;
use crate::context::{self, stdout_is_terminal, use_color};
use crate::exit;
use crate::mcp::cache::{self, Stamp};

mod open;
mod record;
mod serve;

use record::{Claim, Held, Record};

/// The folder the preview is written in, from the project's root.
pub const FOLDER: &str = ".ascribe/preview";

/// The port asked for without `--port`. When it's taken, the system picks
/// a free one.
pub const PORT: u16 = 4880;

/// How long between two listings of the project's files.
const POLL: Duration = Duration::from_millis(300);

/// Arguments of `ascribe preview`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The build to preview.
    ///
    /// Needed when `ascribe.toml` has more than one build. Of a versioned
    /// build, its current line.
    #[arg(long, value_name = "NAME")]
    pub build: Option<String>,

    /// The port to serve the preview on, at 127.0.0.1.
    ///
    /// By default 4880, or a free port the system picks when 4880 is taken.
    #[arg(long, value_name = "PORT")]
    pub port: Option<u16>,

    /// Open the preview in the default browser once it's serving.
    ///
    /// When the project is already being previewed, opens that preview.
    #[arg(long)]
    pub open: bool,
}

/// Why the preview can't be served.
#[derive(Debug, thiserror::Error)]
pub enum PreviewError {
    /// The port can't be listened on.
    #[error("can't serve the preview at {address}: {message}")]
    Listen {
        /// The address asked for.
        address: String,
        /// Why.
        message: String,
    },
    /// The lock that says a preview of the project is running can't be
    /// made or taken.
    #[error("can't take the lock of the project's preview, {path}: {message}")]
    Lock {
        /// The lock's file.
        path: String,
        /// Why.
        message: String,
    },
    /// A preview of the project took the lock and didn't say where it
    /// serves.
    #[error(
        "another `ascribe preview` of this project started, and hasn't said where it serves; stop it, or try again once it has"
    )]
    Starting,
    /// The project is already being previewed, with another build than the
    /// one asked for.
    #[error(
        "build `{running}` of this project is already being previewed at {url}; stop that preview to preview build `{asked}`"
    )]
    OtherBuild {
        /// The build being previewed.
        running: String,
        /// Its address.
        url: String,
        /// The build asked for.
        asked: String,
    },
}

impl Coded for PreviewError {
    fn code(&self) -> &'static str {
        match self {
            PreviewError::Listen { .. } => "preview_port_unavailable",
            PreviewError::Lock { .. } => "preview_lock_unavailable",
            PreviewError::Starting => "preview_still_starting",
            PreviewError::OtherBuild { .. } => "preview_other_build",
        }
    }
}

/// Runs the command, until it's stopped. Exit codes: 0 when the project is
/// already being previewed, which it says; 2 when it can't start: no
/// project, a content model with errors, a build that isn't the model's or
/// none named where one is needed, another build of the project being
/// previewed, a preview that can't be written, or a port that can't be
/// listened on; 130 once it's stopped. Problems in the pages don't stop it.
pub fn run(global: &Global, args: Args) -> ExitCode {
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let stderr = io::stderr();
    let mut err = stderr.lock();
    exit::code(preview(global, &args, &mut out, &mut err))
}

fn preview(global: &Global, args: &Args, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let color = use_color(global, stdout_is_terminal());
    // Without a project, the render below says so.
    let held = match context::locate(global) {
        Ok(config) => {
            let root = ascribe_workspace::root_of(&config);
            let mut waiting = || {
                let _ = writeln!(
                    out,
                    "another `ascribe preview` of this project is starting; waiting for it to say where it serves"
                );
                let _ = out.flush();
            };
            match record::claim(&root, &mut waiting) {
                Ok(Claim::Ours(held)) => Some(held),
                Ok(Claim::Running(running)) => return already(&running, args, out, err),
                Ok(Claim::Unlocked(held, e)) => {
                    warn_unlocked(&root.join(record::LOCK), &e, err);
                    Some(held)
                }
                Err(e) => return exit::fail(err, &e),
            }
        }
        Err(_) => None,
    };
    let mut rendered = match render(global, args, color, out, err) {
        Ok(rendered) => rendered,
        Err(code) => return code,
    };
    let server = match serve::Server::bind(rendered.folder.clone(), args.port) {
        Ok(server) => server,
        Err(e) => return exit::fail(err, &e),
    };
    let url = server.address();
    if let Some(held) = held {
        recorded(held, &url, &rendered.build, err);
    }
    let _ = writeln!(
        out,
        "previewing build `{}` at {url}\nit renders again as the project's files change; Ctrl-C stops it",
        rendered.build,
    );
    let _ = out.flush();
    server.spawn();
    if args.open {
        open_browser(&url, err);
    }
    loop {
        thread::sleep(POLL);
        let mut listing = cache::watched(rendered.outcome.project());
        if listing == rendered.listing {
            continue;
        }
        // An editor's save can be more than one write: wait for the files
        // to stay as they are for one listing.
        loop {
            thread::sleep(POLL);
            let again = cache::watched(rendered.outcome.project());
            if again == listing {
                break;
            }
            listing = again;
        }
        let _ = writeln!(out);
        match render(global, args, color, out, err) {
            Ok(again) => rendered = again,
            // What's served stays as it was, until the next change.
            Err(_) => rendered.listing = listing,
        }
        let _ = out.flush();
    }
}

/// Says where the project's running preview serves, and opens it with
/// `--open`; or, when `--build` names another build, the error that says so.
fn already(running: &Record, args: &Args, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if let Some(asked) = &args.build
        && *asked != running.build
    {
        return exit::fail(
            err,
            &PreviewError::OtherBuild {
                running: running.build.clone(),
                url: running.url.clone(),
                asked: asked.clone(),
            },
        );
    }
    let _ = writeln!(
        out,
        "build `{}` of this project is already being previewed at {}",
        running.build, running.url
    );
    let _ = out.flush();
    if args.open {
        open_browser(&running.url, err);
    }
    exit::OK
}

/// Writes the record of this preview, and removes it when the preview is
/// stopped: by Ctrl-C, closing its terminal, or a request to end. A preview
/// that can't write it still serves, and says so.
fn recorded(held: Held, url: &str, build: &str, err: &mut dyn Write) {
    let record = Record {
        url: url.to_owned(),
        build: build.to_owned(),
        pid: std::process::id(),
    };
    if let Err(e) = held.write(&record) {
        let _ = writeln!(
            err,
            "warning: can't write {}, which says where the preview serves: {e}",
            record::RECORD
        );
    }
    // Held until the process ends. Without the handler, the record stays
    // when the process is stopped, and the next preview replaces it.
    let _ = HELD.set(held);
    let _ = ctrlc::set_handler(|| {
        if let Some(held) = HELD.get() {
            held.remove();
        }
        std::process::exit(i32::from(STOPPED));
    });
}

/// This process's lock on the project's preview, once it's serving.
static HELD: OnceLock<Held> = OnceLock::new();

/// The exit code once it's stopped: 128 and the number of `SIGINT`, as a
/// shell reports a program Ctrl-C stopped.
const STOPPED: u8 = 130;

/// Warns, once in the process, that the file system doesn't support the
/// lock at `path`, or in the folder it names, so the preview can't tell
/// whether another preview of the project is running, and goes on without
/// it.
fn warn_unlocked(path: &Path, e: &io::Error, err: &mut dyn Write) {
    if WARNED_UNLOCKED.swap(true, Ordering::Relaxed) {
        return;
    }
    let _ = writeln!(
        err,
        "warning: this file system doesn't support file locks ({}: {e}), so `ascribe preview` can't tell whether another preview of this project is running; it goes on without the lock",
        answer::path_from_here(path)
    );
}

/// Whether [`warn_unlocked`] has warned.
static WARNED_UNLOCKED: AtomicBool = AtomicBool::new(false);

/// Opens `url` in the default browser; when it can't, says so, and goes on.
fn open_browser(url: &str, err: &mut dyn Write) {
    if let Err(e) = open::open(url) {
        let _ = writeln!(
            err,
            "warning: can't open the browser: {e}; open {url} in a browser instead"
        );
    }
}

/// A build rendered into the preview's folder.
struct Rendered {
    /// The check of the project it was rendered from.
    outcome: check::Outcome,
    /// The project's files, as they were checked.
    listing: Vec<Stamp>,
    /// The folder it's in.
    folder: PathBuf,
    /// The build.
    build: String,
}

/// Checks the project, prints the problems as `ascribe check` does, and
/// renders the build into the preview's folder; or the exit code of what
/// stopped it, once it's reported.
fn render(
    global: &Global,
    args: &Args,
    color: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<Rendered, u8> {
    let check_args = check_args(args);
    let outcome = check::run_check(&FromDisk, global, &check_args, &mut io::empty())
        .map_err(|stopped| check::report_stopped(stopped, &check_args, color, out, err))?;
    if let Err(e) = check::write(&outcome, global, &check_args, color, out)
        && e.kind() != io::ErrorKind::BrokenPipe
    {
        let _ = writeln!(err, "error: can't write the report: {e}");
        return Err(exit::FAILURE);
    }
    let project = outcome.project();
    let build = answer::one_build(project.model(), args.build.as_deref())
        .map_err(|e| answer::fail(err, &e))?;
    let index = project.index();
    let preview =
        ascribe_emit::preview(index, project.root(), build).map_err(|e| exit::fail(err, &e))?;
    let folder = project.root().join(FOLDER);
    OutputDir::lock_archive_where_supported(&folder)
        .and_then(|dir| {
            if let Some(e) = dir.unlocked() {
                warn_unlocked(&folder, e, err);
            }
            dir.replace_archive(&build.name, &preview.files)
        })
        .map_err(|e| exit::fail(err, &e))?;
    let assets = preview
        .files
        .iter()
        .filter(|f| f.kind == ascribe_emit::FileKind::Asset)
        .count();
    let _ = writeln!(
        out,
        "rendered build `{}`: {} page{}, {assets} asset{}, in {}",
        build.name,
        preview.pages,
        plural(preview.pages),
        plural(assets),
        answer::path_from_here(&folder)
    );
    let build = build.name.clone();
    let listing = cache::watched(project);
    Ok(Rendered {
        outcome,
        listing,
        folder,
        build,
    })
}

/// The arguments of the `ascribe check` the preview runs: `ascribe check
/// --build <NAME>`, or of every build without `--build`.
fn check_args(args: &Args) -> check::Args {
    check::Args {
        paths: Vec::new(),
        stdin: false,
        path: None,
        build: args.build.iter().cloned().collect(),
        editor_build: false,
        code: Vec::new(),
        summary: false,
        format: check::Format::Text,
        limit: None,
        exit_code: None,
        deny_warnings: false,
        base: None,
        base_exact: false,
        addresses: check::Addresses::NotCompared,
        fix: false,
        type_name: None,
        guard: crate::guard::Options::default(),
        vale: false,
        no_baseline: false,
        vale_timeout: None,
        vale_runs: check::ValeRuns::Any,
    }
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}
