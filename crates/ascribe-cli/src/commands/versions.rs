//! `ascribe versions`: a project's release lines. `list` shows them,
//! `changes` says what differs between two from the marks alone,
//! `release` makes a line live, rewriting the marks that named it through
//! a feature, `export` renders a line into a folder of HTML that needs
//! nothing else, its archive, and `retire` takes the oldest live line out
//! of the window, rewriting the marks it made dead.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ascribe_core::availability::parse_version;
use ascribe_core::{Coded, RelPath};
use ascribe_diff::{DiffError, Repository};
use ascribe_edit::{Redirect, RedirectWhy, Released, Releasing, RetiredLine, RetiringLine, Unused};
use ascribe_emit::{ArchiveOptions, OutputDir};
use ascribe_model::LineStatus;
use ascribe_query::versions::{LineChange, VersionChanges, VersionsList};
use clap::{Args as ClapArgs, Subcommand, ValueEnum};
use serde::Serialize;

use crate::answer::{self, Format};
use crate::cli::Global;
use crate::context::{checked, load_project};
use crate::exit;

/// Arguments of `ascribe versions`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    #[command(subcommand)]
    pub command: Command,
}

/// The subcommands of `ascribe versions`.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Show each target's release lines, newest first: each one's status,
    /// the output and pages of each live line, when its support ends, and
    /// where an archived line can be read.
    #[command(after_help = docs_link!("cli-versions-list"))]
    List(ListArgs),
    /// Say what differs between two lines of a target, from the marks
    /// alone: the pages, sections, blocks, and rows one line has and the
    /// other doesn't, and those whose state differs.
    #[command(after_help = docs_link!("cli-versions-changes"))]
    Changes(ChangesArgs),
    /// Release a line: rewrite every mark that writes `planned` for the
    /// target to the line's version, and move the line from planned to
    /// live. Where no build is
    /// versioned by the target, the line that was current moves to
    /// archived, and the marks for the target that then say nothing are
    /// removed or rewritten.
    ///
    /// Writes only files git can put back: each must be tracked and
    /// unchanged, unless --force.
    #[command(after_help = docs_link!("cli-versions-release"))]
    Release(ReleaseArgs),
    /// Render a line into a folder of HTML that needs nothing else: every
    /// page, with a statement of what it is, a sidebar, a contents page,
    /// and a print stylesheet, marked so crawlers leave it alone, working
    /// from a disk with no server.
    ///
    /// Writes nothing into the project: the text says what to add to
    /// [releases] once the folder is hosted.
    #[command(after_help = docs_link!("cli-versions-export"))]
    Export(ExportArgs),
    /// The old name of `export`, kept for a release (decision #950).
    #[command(hide = true)]
    Archive(ExportArgs),
    /// Retire the oldest live line, once its archive is hosted: move it to
    /// archived with its address, rewrite every mark for its target to the
    /// simplest spec that means the same in every line still live, list
    /// what no line has any more, and say where each of its addresses
    /// should go.
    ///
    /// Writes only files git can put back: each must be tracked and
    /// unchanged, unless --force.
    #[command(after_help = docs_link!("cli-versions-retire"))]
    Retire(RetireArgs),
}

/// Arguments of `ascribe versions list`.
#[derive(Debug, ClapArgs)]
pub struct ListArgs {
    /// How to show the lines.
    #[arg(long, value_enum, default_value_t = Format::Text, value_name = "FORMAT")]
    pub format: Format,
}

/// Arguments of `ascribe versions changes`.
#[derive(Debug, ClapArgs)]
pub struct ChangesArgs {
    /// The line compared from, named as a mark names it:
    /// "self-managed 3.4".
    #[arg(value_name = "FROM")]
    pub from: String,

    /// The line compared to, of the same target: 3.5.
    #[arg(value_name = "TO")]
    pub to: String,

    /// How to show what differs.
    #[arg(long, value_enum, default_value_t = ChangesFormat::Text, value_name = "FORMAT")]
    pub format: ChangesFormat,
}

/// The formats of `ascribe versions changes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ChangesFormat {
    /// What was added, removed, and changed, for people.
    #[value(alias = "concise")]
    Text,
    /// One JSON document, for tools.
    Json,
    /// A first draft of release notes, with a heading for each page.
    Markdown,
}

/// Arguments of `ascribe versions release`.
#[derive(Debug, ClapArgs)]
pub struct ReleaseArgs {
    /// The line to release, named as a mark names it: "ascribe 0.4.0".
    #[arg(value_name = "LINE")]
    pub line: String,

    /// The line planned after the released one, added to planned, so that
    /// `planned` names it from then on.
    #[arg(long, value_name = "LINE")]
    pub next: Option<String>,

    /// Say what the release would do, and write nothing.
    #[arg(long)]
    pub dry_run: bool,

    /// Write the files even when git can't put them back: untracked or
    /// changed files, or no repository at all.
    #[arg(long)]
    pub force: bool,

    /// How to show what the release did.
    #[arg(long, value_enum, default_value_t = Format::Text, value_name = "FORMAT")]
    pub format: Format,
}

/// Arguments of `ascribe versions export`.
#[derive(Debug, ClapArgs)]
pub struct ExportArgs {
    /// The line to export, named as a mark names it: "self-managed 3.4".
    /// It's live or planned.
    #[arg(value_name = "LINE")]
    pub line: String,

    /// The folder to write the archive in, from the current folder: an
    /// empty one, or one an archive was written in, whose files it
    /// replaces.
    #[arg(long, value_name = "DIR")]
    pub to: PathBuf,

    /// The versioned build to export the line of, when two builds are
    /// versioned by the line's target.
    #[arg(long, value_name = "NAME")]
    pub build: Option<String>,

    /// The address of the current documentation, which the statement at
    /// the top of every page links to.
    #[arg(long, value_name = "URL")]
    pub current: Option<String>,

    /// How to show what was written.
    #[arg(long, value_enum, default_value_t = Format::Text, value_name = "FORMAT")]
    pub format: Format,
}

/// Arguments of `ascribe versions retire`.
#[derive(Debug, ClapArgs)]
pub struct RetireArgs {
    /// The line to retire, named as a mark names it: "self-managed 3.4".
    /// It's the oldest live line.
    #[arg(value_name = "LINE")]
    pub line: String,

    /// The address the line's archive is read at, recorded as its `url`
    /// in [releases].
    #[arg(long, value_name = "URL")]
    pub url: Option<String>,

    /// Say what the retirement would do, and write nothing.
    #[arg(long)]
    pub dry_run: bool,

    /// Write the files even when git can't put them back, and rewrite the
    /// marks even when a build that isn't a line of the target changes.
    #[arg(long)]
    pub force: bool,

    /// List each block, row, section, and page no live or planned line
    /// has, and each mark that says nothing once rewritten, with its page
    /// and first line. Works on a line retired already.
    #[arg(long)]
    pub show_unused: bool,

    /// Delete what --show-unused lists. Works on a line retired already.
    #[arg(long)]
    pub remove_unused: bool,

    /// How to show what the retirement did.
    #[arg(long, value_enum, default_value_t = Format::Text, value_name = "FORMAT")]
    pub format: Format,
}

/// Why `ascribe versions release` wrote nothing, apart from the line.
#[derive(Debug, thiserror::Error)]
pub enum VersionsError {
    /// The line isn't named as a mark names one.
    #[error(
        "`{0}` isn't a line: name one as a mark does, with its target, such as \"self-managed 3.4\""
    )]
    BadLine(String),
    /// `--next` isn't a version.
    #[error("--next {0} isn't a version, such as 3.6")]
    BadNext(String),
    /// git can't say whether the files can be put back.
    #[error(
        "the {command} rewrites files that only git could put back, and {why}; run it in a repository, or pass --force"
    )]
    NoGit {
        /// The command's work: `release`, or `retirement`.
        command: &'static str,
        /// Why git can't.
        why: String,
    },
    /// Files the command would write aren't tracked, or have changes.
    #[error(
        "the {command} would write files git can't put back as they are: {}; commit or stash them, or pass --force",
        .files.join(", ")
    )]
    NotRestorable {
        /// The command's work: `release`, or `retirement`.
        command: &'static str,
        /// The files, from the current folder.
        files: Vec<String>,
    },
    /// No build is versioned by the line's target.
    #[error(
        "no build is versioned by {target}, so it has no line to export: set `versions = \"{target}\"` on a build"
    )]
    ArchiveNoBuild {
        /// The target.
        target: String,
    },
    /// Several builds are versioned by the line's target, and none was
    /// named.
    #[error("several builds are versioned by {target}, so name one with --build: {}", .builds.join(", "))]
    ArchiveBuildRequired {
        /// The target.
        target: String,
        /// The builds.
        builds: Vec<String>,
    },
    /// `--build` names no build versioned by the line's target.
    #[error("--build {build} isn't a build versioned by {target}; those are {}", .builds.join(", "))]
    ArchiveUnknownBuild {
        /// The build, as given.
        build: String,
        /// The target.
        target: String,
        /// The builds versioned by it.
        builds: Vec<String>,
    },
    /// The line is archived already, so it has no output to render.
    #[error("{target} {line} is archived; only a live or planned line can be exported")]
    ArchiveLineArchived {
        /// The target.
        target: String,
        /// The line.
        line: String,
    },
    /// The checks found errors in the build.
    #[error(
        "the checks found {count} error{} in build `{build}`, so nothing was written; {listed}",
        if *.count == 1 { "" } else { "s" }
    )]
    ArchiveErrors {
        /// How many.
        count: usize,
        /// The build checked.
        build: String,
        /// What lists them.
        listed: String,
    },
    /// A file can't be written.
    #[error("can't write {}: {message}", path.display())]
    Unwritable {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        message: String,
    },
}

impl Coded for VersionsError {
    fn code(&self) -> &'static str {
        match self {
            VersionsError::BadLine(_) => "release_bad_line",
            VersionsError::BadNext(_) => "release_next_bad",
            VersionsError::NoGit { .. } => "release_without_git",
            VersionsError::NotRestorable { .. } => "release_files_unrestorable",
            VersionsError::Unwritable { .. } => "release_unwritable",
            VersionsError::ArchiveNoBuild { .. } => "archive_no_build",
            VersionsError::ArchiveBuildRequired { .. } => "build_required",
            VersionsError::ArchiveUnknownBuild { .. } => "unknown_build",
            VersionsError::ArchiveLineArchived { .. } => "archive_line_archived",
            VersionsError::ArchiveErrors { .. } => "archive_has_errors",
        }
    }
}

/// Runs the command.
pub fn run(global: &Global, args: Args) -> ExitCode {
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let stderr = io::stderr();
    let mut err = stderr.lock();
    let code = match args.command {
        Command::List(args) => run_list(global, &args, &mut out, &mut err),
        Command::Changes(args) => run_changes(global, &args, &mut out, &mut err),
        Command::Release(args) => run_release(global, &args, &mut out, &mut err),
        Command::Export(args) => run_export(global, &args, &mut out, &mut err),
        Command::Archive(args) => {
            let _ = writeln!(
                err,
                "warning: `ascribe versions archive` is now `ascribe versions export`, and the old name goes in the next release"
            );
            run_export(global, &args, &mut out, &mut err)
        }
        Command::Retire(args) => run_retire(global, &args, &mut out, &mut err),
    };
    let _ = out.flush();
    exit::code(code)
}

/// Exit codes: 0 whatever the lists say; 2 when the project doesn't load.
fn run_list(global: &Global, args: &ListArgs, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let project = match load_project(global) {
        Ok(workspace) => checked(&workspace),
        Err(failure) => return answer::report_failure(err, &failure),
    };
    let listed = ascribe_query::versions::list(project.index());
    let result = match args.format {
        Format::Json => answer::write_json(out, &listed),
        Format::Text => write_list(out, &listed),
    };
    answer::written(result, err).unwrap_or(exit::OK)
}

fn write_list(out: &mut dyn Write, listed: &VersionsList) -> io::Result<()> {
    if listed.targets.is_empty() {
        return writeln!(
            out,
            "The project lists no release lines: [releases.<target>] in ascribe.toml declares them."
        );
    }
    for (i, target) in listed.targets.iter().enumerate() {
        if i > 0 {
            writeln!(out)?;
        }
        match target.builds.as_slice() {
            [] => writeln!(out, "{}", target.target)?,
            builds => writeln!(
                out,
                "{}, versioning {}",
                target.target,
                builds
                    .iter()
                    .map(|b| format!("`{b}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            )?,
        }
        let width = target.lines.iter().map(|l| l.line.len()).max().unwrap_or(0);
        for line in &target.lines {
            let mut about: Vec<String> = line
                .outputs
                .iter()
                .map(|o| {
                    let pages = if o.pages == 1 { "page" } else { "pages" };
                    format!("{} at {}, {} {pages}", o.build, o.base, o.pages)
                })
                .collect();
            if let Some(ends) = &line.ends {
                about.push(format!("support ends {ends}"));
            }
            if let Some(ended) = &line.ended {
                about.push(format!("support ended {ended}"));
            }
            if line.status == "archived" {
                about.push(match &line.url {
                    Some(url) => format!("at {url}"),
                    None => "readable nowhere".to_owned(),
                });
            }
            let about = if about.is_empty() {
                String::new()
            } else {
                format!("  {}", about.join("; "))
            };
            let row = format!("  {:width$}  {:8}{about}", line.line, line.status);
            writeln!(out, "{}", row.trim_end())?;
        }
    }
    Ok(())
}

/// Exit codes: 0 whatever differs; 2 when the project doesn't load, or a
/// line isn't declared.
fn run_changes(
    global: &Global,
    args: &ChangesArgs,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let project = match load_project(global) {
        Ok(workspace) => checked(&workspace),
        Err(failure) => return answer::report_failure(err, &failure),
    };
    let changes = match ascribe_query::versions::changes(project.index(), &args.from, &args.to) {
        Ok(changes) => changes,
        Err(e) => return answer::fail(err, &e),
    };
    let result = match args.format {
        ChangesFormat::Json => answer::write_json(out, &changes),
        ChangesFormat::Text => write_changes(out, &changes, project.root()),
        ChangesFormat::Markdown => write_notes(out, &changes, project.root()),
    };
    answer::written(result, err).unwrap_or(exit::OK)
}

/// The text of `changes`, each path from the folder it was run in; `root`
/// is the project's folder, which the report's paths are from.
fn write_changes(out: &mut dyn Write, c: &VersionChanges, root: &Path) -> io::Result<()> {
    let (target, from, to) = (&c.target, &c.from, &c.to);
    if c.added.is_empty() && c.removed.is_empty() && c.changed.is_empty() {
        return writeln!(
            out,
            "Nothing differs between {target} {from} and {to}, by the marks."
        );
    }
    let groups = [
        (format!("In {to} and not {from}:"), &c.added),
        (format!("In {from} and not {to}:"), &c.removed),
        ("In both, in another state:".to_owned(), &c.changed),
    ];
    let mut first = true;
    for (title, entries) in groups {
        if entries.is_empty() {
            continue;
        }
        if !first {
            writeln!(out)?;
        }
        first = false;
        writeln!(out, "{title}")?;
        for e in entries {
            let state = match (&e.from_state, &e.to_state) {
                (Some(a), Some(b)) => format!(" ({a} in {from}, {b} in {to})"),
                _ => String::new(),
            };
            let place = match &e.in_place_of {
                Some(old) => format!(
                    ", in place of \"{}\" at {}:{}",
                    old.page,
                    answer::path_from_here(&root.join(&old.file)),
                    old.line
                ),
                None => String::new(),
            };
            writeln!(
                out,
                "  {}:{}: {}{state}{place}",
                answer::path_from_here(&root.join(&e.file)),
                e.line,
                described(e)
            )?;
        }
    }
    Ok(())
}

/// A change as a phrase: `the page "Webhooks"`, `a section "Rotate keys"`.
fn described(e: &LineChange) -> String {
    match e.kind {
        "page" => format!("the page \"{}\"", e.page),
        "section" => format!("the section \"{}\"", e.text),
        "row" => format!("a row: {}", e.text),
        _ => match &e.heading {
            Some(heading) => format!("a block under \"{heading}\": {}", e.text),
            None => format!("a block: {}", e.text),
        },
    }
}

/// The Markdown draft of release notes: a heading for each page, and a
/// line for each change on it.
fn write_notes<'a>(out: &mut dyn Write, c: &'a VersionChanges, root: &Path) -> io::Result<()> {
    let (target, from, to) = (&c.target, &c.from, &c.to);
    writeln!(out, "## {target} {to}, since {from}")?;
    let mut pages: BTreeMap<(&str, &str), Vec<String>> = BTreeMap::new();
    let mut note = |e: &'a LineChange, line: String| {
        pages.entry((&e.file, &e.page)).or_default().push(line);
    };
    for e in &c.added {
        let place = match &e.in_place_of {
            Some(old) => format!(
                ", in place of \"{}\" in `{}`",
                old.page,
                answer::path_from_here(&root.join(&old.file))
            ),
            None => String::new(),
        };
        note(e, format!("- New: {}{place}", noted(e)));
    }
    for e in &c.removed {
        note(e, format!("- Removed: {}", noted(e)));
    }
    for e in &c.changed {
        let state = match (&e.from_state, &e.to_state) {
            (Some(a), Some(b)) => format!(", now {b}, was {a}"),
            _ => String::new(),
        };
        note(e, format!("- Changed: {}{state}", noted(e)));
    }
    if pages.is_empty() {
        writeln!(out)?;
        return writeln!(out, "Nothing differs, by the marks.");
    }
    for ((file, page), lines) in pages {
        writeln!(out)?;
        writeln!(out, "### {page}")?;
        writeln!(out)?;
        writeln!(out, "In `{}`.", answer::path_from_here(&root.join(file)))?;
        writeln!(out)?;
        for line in lines {
            writeln!(out, "{line}")?;
        }
    }
    Ok(())
}

fn noted(e: &LineChange) -> String {
    match e.kind {
        "page" => "the page".to_owned(),
        "section" => format!("the section \"{}\"", e.text),
        "row" => format!("a row, `{}`", e.text),
        _ => match &e.heading {
            Some(heading) => format!("under \"{heading}\", {}", e.text),
            None => e.text.clone(),
        },
    }
}

/// What `ascribe versions release --format json` writes: the line released,
/// the files and marks rewritten, the features moved, and what the release
/// changes in the outputs.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub(crate) struct ReleaseJson {
    /// The version of this schema. It changes only when a field is removed
    /// or changes meaning.
    schema_version: u32,
    /// The release of Ascribe that wrote it, as `0.4.5`.
    ascribe_version: &'static str,
    /// Whether the files were written: false with `--dry-run`.
    written: bool,
    /// The target.
    target: String,
    /// The line released, as given.
    line: String,
    /// Whether the line was in `planned`; a line that wasn't is a release
    /// nobody planned, such as a patch.
    was_planned: bool,
    /// The line planned after the released one, from `--next`.
    next: Option<String>,
    /// Whether `next` was added to `planned`, from `--next`.
    next_added: bool,
    /// The line that was current, moved to `archived` with no address,
    /// because no build is versioned by the target.
    archived: Option<String>,
    /// Each source file whose marks are rewritten, from the project root.
    files: Vec<FileJson>,
    /// Each source file with marks for the target that say nothing once
    /// `archived` is, removed or rewritten, from the project root.
    cleared: Vec<ClearedFileJson>,
    /// Each feature whose spec says nothing for the target once `archived`
    /// is, rewritten.
    cleared_features: Vec<FeatureJson>,
    /// What the release changes in the builds' outputs, by build and
    /// output.
    outputs: Vec<OutputJson>,
    /// The `ascribe.toml` the target's lines are written in, from the
    /// current folder, when the project's `[from]` takes them from another
    /// project's: the release is made in that project, and `files` are from
    /// its root. `null` when they're written in the project's own.
    from: Option<String>,
}

/// A feature moved by the release.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
struct FeatureJson {
    /// Its key.
    key: String,
    /// Its spec before.
    from: String,
    /// Its spec after.
    to: String,
    /// The other targets its spec names, left as they were.
    kept: Vec<String>,
}

/// A source file the release rewrites.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
struct FileJson {
    /// The file, from the project root.
    file: String,
    /// Each mark rewritten.
    marks: Vec<MarkJson>,
}

/// A mark the release rewrites.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
struct MarkJson {
    /// Its line, from 1.
    line: u32,
    /// The spec as written.
    from: String,
    /// The spec as rewritten.
    to: String,
}

/// A source file with marks that say nothing once the line that was
/// current is archived.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
struct ClearedFileJson {
    /// The file, from the project root.
    file: String,
    /// Each mark removed or rewritten.
    marks: Vec<ClearedMarkJson>,
}

/// A mark that says nothing, removed or rewritten.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
struct ClearedMarkJson {
    /// Its line, from 1, before the release.
    line: u32,
    /// Its entry for the target, as written.
    from: String,
    /// The entry as rewritten; null when the mark is removed.
    to: Option<String>,
}

/// One output the release changes.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
struct OutputJson {
    /// The build: `site`, or an older line's, `site@3.4`. Empty for the
    /// file the lines share.
    build: String,
    /// The output: `site`, `plain`, or `json`, or `_ascribe` for the file
    /// the lines share.
    output: String,
    /// The files it gains, by their path in the output.
    added: Vec<String>,
    /// The files it loses.
    removed: Vec<String>,
    /// The files that change.
    changed: Vec<String>,
}

impl OutputJson {
    fn new(o: &ascribe_edit::ChangedOutput) -> OutputJson {
        OutputJson {
            build: o.build.clone(),
            output: o.output.clone(),
            added: o.added.clone(),
            removed: o.removed.clone(),
            changed: o.changed.clone(),
        }
    }
}

/// The version of the release's JSON.
const RELEASE_SCHEMA_VERSION: u32 = 2;

impl ReleaseJson {
    fn new(
        r: &Released,
        written: bool,
        layout: &ascribe_resolve::Layout,
        from: Option<&Path>,
    ) -> ReleaseJson {
        ReleaseJson {
            from: from.map(answer::path_from_here),
            schema_version: RELEASE_SCHEMA_VERSION,
            ascribe_version: env!("CARGO_PKG_VERSION"),
            written,
            target: r.target.clone(),
            line: r.line.clone(),
            was_planned: r.was_planned,
            next: r.next.clone(),
            next_added: r.next_added,
            archived: r.archived.clone(),
            files: r
                .files
                .iter()
                .map(|f| FileJson {
                    file: layout.project_path(&f.path).to_string(),
                    marks: f
                        .marks
                        .iter()
                        .map(|m| MarkJson {
                            line: m.line,
                            from: m.from.clone(),
                            to: m.to.clone(),
                        })
                        .collect(),
                })
                .collect(),
            cleared: r
                .cleared
                .iter()
                .map(|f| ClearedFileJson {
                    file: layout.project_path(&f.path).to_string(),
                    marks: f
                        .marks
                        .iter()
                        .map(|m| ClearedMarkJson {
                            line: m.line,
                            from: m.from.clone(),
                            to: m.to.clone(),
                        })
                        .collect(),
                })
                .collect(),
            cleared_features: r
                .cleared_features
                .iter()
                .map(|f| FeatureJson {
                    key: f.key.clone(),
                    from: f.from.clone(),
                    to: f.to.clone(),
                    kept: f.kept.clone(),
                })
                .collect(),
            outputs: r.outputs.iter().map(OutputJson::new).collect(),
        }
    }
}

/// Exit codes: 0 when the line is released, or with `--dry-run` would be;
/// 2 when it can't be: the line isn't one to release, a mark can't be
/// rewritten, a file can't be put back or written, or a step that should
/// change no output would.
fn run_release(
    global: &Global,
    args: &ReleaseArgs,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let Some((target, line)) = ascribe_model::named_line(&args.line) else {
        return answer::fail(err, &VersionsError::BadLine(args.line.clone()));
    };
    let next = match &args.next {
        Some(next) => match parse_version(next.trim(), 0) {
            Ok(next) => Some(next),
            Err(_) => return answer::fail(err, &VersionsError::BadNext(next.clone())),
        },
        None => None,
    };
    let config = match crate::context::locate(global) {
        Ok(config) => config,
        Err(e) => return answer::fail(err, &e),
    };
    let project = match load_project(global) {
        Ok(workspace) => checked(&workspace),
        Err(failure) => return answer::report_failure(err, &failure),
    };
    let (config, project, from) = match lines_project(config, project, &target) {
        Ok(found) => found,
        Err(failure) => return answer::report_failure(err, &failure),
    };
    let releasing = Releasing {
        target: &target,
        line: &line,
        next: next.as_ref(),
    };
    let released = match ascribe_edit::release(&project, &releasing) {
        Ok(released) => released,
        Err(e) => return answer::fail(err, &e),
    };
    let content = project.root().join(project.content_root().as_str());
    let mut writes: Vec<(PathBuf, &str)> = vec![(config.clone(), released.model_text.as_str())];
    writes.extend(
        released
            .files
            .iter()
            .map(|f| (content.join(f.path.as_str()), f.text.as_str())),
    );
    // A cleared file's text is after its planned marks are rewritten too.
    for f in &released.cleared {
        let path = content.join(f.path.as_str());
        writes.retain(|(p, _)| *p != path);
        writes.push((path, f.text.as_str()));
    }
    if !args.dry_run {
        let mut paths: Vec<&RelPath> = released.files.iter().map(|f| &f.path).collect();
        paths.extend(released.cleared.iter().map(|f| &f.path));
        paths.sort();
        paths.dedup();
        if !args.force
            && let Err(e) = restorable(&project, &config, &[], &paths, "release")
        {
            return answer::fail(err, &e);
        }
        for (path, text) in &writes {
            if let Err(e) = std::fs::write(path, text) {
                let error = VersionsError::Unwritable {
                    path: answer::path_from_here(path).into(),
                    message: e.to_string(),
                };
                return answer::fail(err, &error);
            }
        }
    }
    let result = match args.format {
        Format::Json => answer::write_json(
            out,
            &ReleaseJson::new(&released, !args.dry_run, project.layout(), from.as_deref()),
        ),
        Format::Text => write_release(out, &released, args.dry_run, &content, from.as_deref()),
    };
    answer::written(result, err).unwrap_or(exit::OK)
}

/// Whether git can put back every file a command writes: `ascribe.toml`,
/// each file `beside` names beside it, and each source file in `files`, by
/// content path. Each is in a
/// repository, tracked, and unchanged.
fn restorable(
    project: &ascribe_check::Project,
    config: &Path,
    beside: &[&str],
    files: &[&RelPath],
    command: &'static str,
) -> Result<(), VersionsError> {
    let repo = Repository::discover(project.root()).map_err(|e| VersionsError::NoGit {
        command,
        why: match e {
            DiffError::GitNotFound => "git can't be run".to_owned(),
            DiffError::NotARepository { .. } => format!(
                "{} isn't in a git repository",
                answer::path_from_here(project.root())
            ),
            other => other.to_string(),
        },
    })?;
    let model_file = config
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| RelPath::parse(n).ok());
    let mut paths: Vec<RelPath> = model_file.into_iter().collect();
    paths.extend(beside.iter().filter_map(|name| RelPath::parse(name).ok()));
    paths.extend(files.iter().map(|f| project.layout().project_path(f)));
    let found = repo
        .not_restorable(&paths)
        .map_err(|e| VersionsError::NoGit {
            command,
            why: e.to_string(),
        })?;
    if found.is_empty() {
        return Ok(());
    }
    let root = Path::new(&repo.root);
    Err(VersionsError::NotRestorable {
        command,
        files: found
            .iter()
            .map(|p| answer::path_from_here(&root.join(p.as_str())))
            .collect(),
    })
}

fn write_release(
    out: &mut dyn Write,
    r: &Released,
    dry_run: bool,
    content: &Path,
    from: Option<&Path>,
) -> io::Result<()> {
    let (target, line) = (&r.target, &r.line);
    let (is, rewrote, moved) = if dry_run {
        ("would be", "Would rewrite", "would move")
    } else {
        ("is", "Rewrote", "moved")
    };
    if let Some(from) = from {
        write_lines_from(out, target, from)?;
    }
    writeln!(out, "{target} {line} {is} live, and current.")?;
    let marks: usize = r.files.iter().map(|f| f.marks.len()).sum();
    if marks > 0 {
        let mut by: BTreeMap<(&str, &str), usize> = BTreeMap::new();
        for mark in r.files.iter().flat_map(|f| &f.marks) {
            *by.entry((&mark.from, &mark.to)).or_default() += 1;
        }
        for ((from, to), count) in by {
            let files = r
                .files
                .iter()
                .filter(|f| f.marks.iter().any(|m| m.from == from))
                .count();
            writeln!(
                out,
                "{rewrote} {count} mark{} from `{from}` to `{to}`, in {files} file{}.",
                if count == 1 { "" } else { "s" },
                if files == 1 { "" } else { "s" }
            )?;
        }
    }
    if let Some(next) = &r.next
        && r.next_added
    {
        writeln!(out, "{target} {next} {is} planned.")?;
    }
    if let Some(archived) = &r.archived {
        writeln!(
            out,
            "{target} {archived} {moved} to archived, with no address: no build is versioned by {target}."
        )?;
    }
    write_cleared(out, r, dry_run, content)?;
    if r.outputs.is_empty() {
        writeln!(out, "No output changed.")?;
    } else {
        writeln!(out, "What a reader sees changes in:")?;
        for o in &r.outputs {
            let mut parts = Vec::new();
            for (count, word) in [
                (o.changed.len(), "changed"),
                (o.added.len(), "added"),
                (o.removed.len(), "removed"),
            ] {
                if count > 0 {
                    parts.push(format!(
                        "{count} file{} {word}",
                        if count == 1 { "" } else { "s" }
                    ));
                }
            }
            let name = if o.build.is_empty() {
                "the file the lines share".to_owned()
            } else {
                format!("{}'s {} output", o.build, o.output)
            };
            writeln!(out, "  {name}: {}", parts.join(", "))?;
        }
    }
    if dry_run {
        let mut paths: Vec<&RelPath> = r.files.iter().map(|f| &f.path).collect();
        paths.extend(r.cleared.iter().map(|f| &f.path));
        paths.sort();
        paths.dedup();
        let files = paths.len() + 1;
        let model = from.map_or_else(|| "ascribe.toml".to_owned(), answer::path_from_here);
        writeln!(
            out,
            "Dry run: nothing written. It would write {model}{}.",
            if files > 1 {
                format!(
                    " and {} file{} under {}",
                    files - 1,
                    if files == 2 { "" } else { "s" },
                    answer::path_from_here(content)
                )
            } else {
                String::new()
            }
        )?;
    }
    Ok(())
}

/// The marks and features that say nothing once the line that was current
/// is archived: how many are removed and rewritten, and each one.
fn write_cleared(
    out: &mut dyn Write,
    r: &Released,
    dry_run: bool,
    content: &Path,
) -> io::Result<()> {
    let marks: Vec<(&ascribe_edit::ClearedFile, &ascribe_edit::ClearedMark)> = r
        .cleared
        .iter()
        .flat_map(|f| f.marks.iter().map(move |m| (f, m)))
        .collect();
    let (Some(archived), false) = (
        &r.archived,
        marks.is_empty() && r.cleared_features.is_empty(),
    ) else {
        return Ok(());
    };
    let target = &r.target;
    let removed = marks.iter().filter(|(_, m)| m.to.is_none()).count();
    let rewritten = marks.len() - removed + r.cleared_features.len();
    let plural = |n: usize| if n == 1 { "" } else { "s" };
    let (remove, rewrite) = if dry_run {
        ("Would remove", "would rewrite")
    } else {
        ("Removed", "rewrote")
    };
    writeln!(
        out,
        "With {target} {archived} archived, {} mark{} say{} nothing: {}.",
        marks.len() + r.cleared_features.len(),
        plural(marks.len() + r.cleared_features.len()),
        if marks.len() + r.cleared_features.len() == 1 {
            "s"
        } else {
            ""
        },
        [
            (removed > 0).then(|| format!("{} {removed}", remove.to_lowercase())),
            (rewritten > 0).then(|| format!("{rewrite} {rewritten}")),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(", ")
    )?;
    for (file, mark) in marks {
        let at = answer::path_from_here(&content.join(file.path.as_str()));
        match &mark.to {
            Some(to) => writeln!(out, "  {at}:{}: `{}` to `{to}`", mark.line, mark.from)?,
            None => writeln!(out, "  {at}:{}: `{}`, removed", mark.line, mark.from)?,
        }
    }
    for f in &r.cleared_features {
        writeln!(out, "  feature {}: `{}` to `{}`", f.key, f.from, f.to)?;
    }
    Ok(())
}

/// What `ascribe versions export --format json` writes: the line, the
/// folder, and what's in it.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub(crate) struct ExportJson {
    /// The version of this schema. It changes only when a field is removed
    /// or changes meaning.
    schema_version: u32,
    /// The release of Ascribe that wrote it, as `0.4.5`.
    ascribe_version: &'static str,
    /// The target.
    target: String,
    /// The line exported, as `[releases.<target>]` writes it.
    line: String,
    /// The line's status: `current`, `live`, or `planned`.
    status: &'static str,
    /// The build the line is a line of, as it's declared.
    build: String,
    /// The folder written, from the current folder, with `/`.
    folder: String,
    /// The contents page, from the folder: `index.html`, or
    /// `contents.html` when the line's root page is `index.html`.
    contents: String,
    /// How many pages the archive has.
    pages: usize,
    /// How many copies of images and files they use it has.
    assets: usize,
    /// How many files of an archive written there before it no longer
    /// has, removed.
    removed: usize,
    /// The size of the search index, `search-index.js`, in bytes.
    search_index_bytes: usize,
    /// Whether the search index is large enough that a reader's first
    /// search waits for it to load.
    search_index_large: bool,
    /// Each link written as its text: a link out of the line, or to an
    /// address no page of the line has.
    unlinked: Vec<UnlinkedJson>,
}

/// A link an archive writes as its text.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub(crate) struct UnlinkedJson {
    /// The page it's on, from the project root.
    file: String,
    /// Its text.
    text: String,
    /// Where it led.
    href: String,
    /// For a link out of the line, the line it led to.
    line: Option<String>,
}

/// The version of the export's JSON.
const EXPORT_SCHEMA_VERSION: u32 = 1;

/// Exit codes: 0 when the archive is written; 2 when it can't be: the line
/// isn't declared, live, or planned, no build or more than one is
/// versioned by its target, the checks find errors, or the folder isn't
/// empty and isn't an archive Ascribe wrote.
fn run_export(global: &Global, args: &ExportArgs, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let project = match load_project(global) {
        Ok(workspace) => checked(&workspace),
        Err(failure) => return answer::report_failure(err, &failure),
    };
    let index = project.index();
    let model = index.model();
    let (target, line) = match ascribe_query::versions::declared_line(model, &args.line) {
        Ok(found) => found,
        Err(e) => return answer::fail(err, &e),
    };
    let status = model.releases_of(&target).and_then(|r| r.status_of(&line));
    if status == Some(LineStatus::Archived) {
        let error = VersionsError::ArchiveLineArchived {
            target,
            line: line.text,
        };
        return answer::fail(err, &error);
    }
    let mut declared: Vec<String> = Vec::new();
    for build in &model.builds {
        if build.versions.as_deref() == Some(target.as_str())
            && !declared.iter().any(|d| d == build.declared_name())
        {
            declared.push(build.declared_name().to_owned());
        }
    }
    let declared_build = match (&args.build, declared.as_slice()) {
        (_, []) => return answer::fail(err, &VersionsError::ArchiveNoBuild { target }),
        (Some(name), builds) if !builds.contains(name) => {
            let error = VersionsError::ArchiveUnknownBuild {
                build: name.clone(),
                target,
                builds: declared,
            };
            return answer::fail(err, &error);
        }
        (Some(name), _) => name.clone(),
        (None, [one]) => one.clone(),
        (None, _) => {
            let error = VersionsError::ArchiveBuildRequired {
                target,
                builds: declared,
            };
            return answer::fail(err, &error);
        }
    };
    let Some(build) = model.line_build(&declared_build, &line) else {
        let error = VersionsError::ArchiveLineArchived {
            target,
            line: line.text,
        };
        return answer::fail(err, &error);
    };
    // The checks of the line's own build, as `ascribe build` runs them,
    // before anything is written.
    let errors = ascribe_check::count_errors_in(&project, &build);
    if errors > 0 {
        let listed = if model.builds.iter().any(|b| b.name == build.name) {
            format!("`ascribe check --build {}` lists them", build.name)
        } else {
            // A planned line's build is made for the archive alone.
            "`ascribe check` checks the live lines, so it lists those they share with this one"
                .to_owned()
        };
        let error = VersionsError::ArchiveErrors {
            count: errors,
            build: build.name.clone(),
            listed,
        };
        return answer::fail(err, &error);
    }
    let options = ArchiveOptions {
        current: args.current.clone(),
    };
    let archive = match ascribe_emit::archive(index, project.root(), &build, &options) {
        Ok(archive) => archive,
        Err(e) => return answer::fail(err, &e),
    };
    let replaced = match OutputDir::lock_archive(&args.to)
        .and_then(|dir| dir.replace_archive(&build.name, &archive.files))
    {
        Ok(replaced) => replaced,
        Err(e) => return answer::fail(err, &e),
    };
    let status = match status {
        Some(LineStatus::Current) => "current",
        Some(LineStatus::Planned) => "planned",
        _ => "live",
    };
    let content = project.content_root();
    let json = ExportJson {
        schema_version: EXPORT_SCHEMA_VERSION,
        ascribe_version: env!("CARGO_PKG_VERSION"),
        target,
        line: line.text,
        status,
        build: declared_build,
        folder: answer::path_from_here(&args.to),
        contents: archive.contents.to_string(),
        pages: archive.pages,
        assets: archive
            .files
            .iter()
            .filter(|f| f.kind == ascribe_emit::FileKind::Asset)
            .count(),
        removed: replaced.removed,
        search_index_bytes: archive.search_index,
        search_index_large: archive.search_index > ascribe_emit::archive::LARGE_SEARCH_INDEX,
        unlinked: unlinked_json(&archive, content),
    };
    let result = match args.format {
        Format::Json => answer::write_json(out, &json),
        Format::Text => write_export(out, &json, project.root()),
    };
    answer::written(result, err).unwrap_or(exit::OK)
}

/// A size in bytes, as a person reads it: `12 KB`, `3.4 MB`.
pub(crate) fn size(bytes: usize) -> String {
    let kilobytes = bytes.div_ceil(1_000).max(1);
    if kilobytes < 1_000 {
        format!("{kilobytes} KB")
    } else {
        #[allow(clippy::cast_precision_loss)] // A size shown to one decimal.
        let megabytes = bytes as f64 / 1_000_000.0;
        format!("{megabytes:.1} MB")
    }
}

fn write_export(out: &mut dyn Write, a: &ExportJson, root: &Path) -> io::Result<()> {
    let (target, line) = (&a.target, &a.line);
    match a.status {
        "current" => writeln!(
            out,
            "{target} {line} is the current line: an archive is usually of a line that's leaving."
        )?,
        "planned" => writeln!(out, "{target} {line} is planned, and not released yet.")?,
        _ => {}
    }
    writeln!(
        out,
        "Wrote {} page{} to {}. Open {}/{}.",
        a.pages,
        if a.pages == 1 { "" } else { "s" },
        a.folder,
        a.folder,
        a.contents
    )?;
    write_folder(
        out,
        a.search_index_bytes,
        a.search_index_large,
        &a.unlinked,
        root,
        "the line",
    )?;
    writeln!(out, "Host the folder, then record its address:")?;
    writeln!(out, "  [releases.{target}.archived]")?;
    writeln!(out, "  \"{line}\" = {{ url = \"…\" }}")
}

/// Writes what an archive's or an export's text says after the pages: the
/// search index's size, and each link written as its text, which leads out
/// of `whole`, "the line" or "the build".
pub(crate) fn write_folder(
    out: &mut dyn Write,
    search_index_bytes: usize,
    large: bool,
    unlinked: &[UnlinkedJson],
    root: &Path,
    whole: &str,
) -> io::Result<()> {
    if large {
        writeln!(
            out,
            "Its search index is {}, so a reader's first search waits while it loads.",
            size(search_index_bytes)
        )?;
    } else {
        writeln!(out, "Its search index is {}.", size(search_index_bytes))?;
    }
    if !unlinked.is_empty() {
        writeln!(
            out,
            "{} written as text, since the page {} to isn't in {whole}:",
            if unlinked.len() == 1 {
                "A link is".to_owned()
            } else {
                format!("{} links are", unlinked.len())
            },
            if unlinked.len() == 1 {
                "it leads"
            } else {
                "each leads"
            }
        )?;
        for u in unlinked {
            let to = match &u.line {
                Some(l) => format!("{} in {l}", u.href),
                None => u.href.clone(),
            };
            writeln!(
                out,
                "  {}: \"{}\" led to {to}",
                answer::path_from_here(&root.join(&u.file)),
                u.text
            )?;
        }
    }
    Ok(())
}

/// Each link an archive or an export wrote as its text, its page from the
/// project's root.
pub(crate) fn unlinked_json(
    archive: &ascribe_emit::Archive,
    content: &RelPath,
) -> Vec<UnlinkedJson> {
    archive
        .unlinked
        .iter()
        .map(|u| UnlinkedJson {
            file: content
                .join(u.page.as_str())
                .map_or_else(|_| u.page.to_string(), |p| p.to_string()),
            text: u.text.clone(),
            href: u.href.clone(),
            line: u.line.clone(),
        })
        .collect()
}

/// What `ascribe versions retire --format json` writes: the line, its
/// address, the marks rewritten, what no line has any more, and where each
/// of the line's addresses should go.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub(crate) struct RetireJson {
    /// The version of this schema. It changes only when a field is removed
    /// or changes meaning.
    schema_version: u32,
    /// The release of Ascribe that wrote it, as `0.4.5`.
    ascribe_version: &'static str,
    /// Whether the files were written: false with `--dry-run`.
    written: bool,
    /// Whether this run retired the line: false when it was archived
    /// already, and the run only listed or removed what it left.
    retired: bool,
    /// The target.
    target: String,
    /// The line, as `[releases.<target>]` writes it.
    line: String,
    /// Where the line's archive is read.
    url: Option<String>,
    /// The day the line's support ended: its `ends`, or the day it was
    /// retired.
    ended: Option<String>,
    /// Each feature whose spec is rewritten.
    features: Vec<FeatureJson>,
    /// Each source file whose marks are rewritten, from the project root.
    files: Vec<FileJson>,
    /// What no live or planned line has, and the marks that say nothing
    /// once rewritten, by file and line.
    unused: Vec<UnusedJson>,
    /// Whether what `unused` lists was deleted, with `--remove-unused`.
    removed: bool,
    /// Where each address the line published should go, by address: the
    /// same page in the current line, the page that replaces it there, or
    /// its page in the archive.
    redirects: Vec<RedirectJson>,
    /// Whether `ascribe.addresses` records the redirects that go to a page
    /// in the current line, in `[moved]` keyed by the address, so the build
    /// writes them: true when the project has the file and the line has
    /// one. With `--dry-run`, whether it would. Those to the archive are
    /// never recorded.
    recorded: bool,
    /// The outputs of builds that aren't lines of the target that the
    /// rewrite changes, by build and output: they need `--force`, and a dry
    /// run lists them.
    outputs: Vec<OutputJson>,
    /// The outputs of builds that aren't lines of the target whose pages
    /// change only in the target's part of their availability lines, by
    /// build and output: expected, so they need no `--force`.
    expected: Vec<OutputJson>,
    /// The `ascribe.toml` the target's lines are written in, from the
    /// current folder, when the project's `[from]` takes them from another
    /// project's: the retirement is made in that project, and `files` are
    /// from its root. `null` when they're written in the project's own.
    from: Option<String>,
}

/// Content no line has, or a mark that says nothing.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
struct UnusedJson {
    /// The file, from the project root.
    file: String,
    /// The mark's line, from 1.
    line: u32,
    /// `page`, `section`, `block`, `row`, or `mark`, for a mark that says
    /// nothing and can go while its content stays.
    kind: &'static str,
    /// Its first line: a page's title, a section's heading, a block's or a
    /// row's first line, or the mark.
    text: String,
}

/// An address and where it should go, as the headers list writes a path.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
struct RedirectJson {
    /// The address, from the site's root.
    from: String,
    /// Where it should go: a path from the site's root, or the archive's
    /// full address.
    to: String,
}

/// The version of the retirement's JSON.
const RETIRE_SCHEMA_VERSION: u32 = 1;

fn unused_json(unused: &[Unused], layout: &ascribe_resolve::Layout) -> Vec<UnusedJson> {
    unused
        .iter()
        .map(|u| UnusedJson {
            file: layout.project_path(&u.path).to_string(),
            line: u.line,
            kind: u.kind,
            text: u.text.clone(),
        })
        .collect()
}

impl RetireJson {
    fn new(r: &RetiredLine, written: bool, layout: &ascribe_resolve::Layout) -> RetireJson {
        RetireJson {
            from: None,
            schema_version: RETIRE_SCHEMA_VERSION,
            ascribe_version: env!("CARGO_PKG_VERSION"),
            written,
            retired: true,
            target: r.target.clone(),
            line: r.line.clone(),
            url: Some(r.url.clone()),
            ended: r.ended.clone(),
            features: r
                .features
                .iter()
                .map(|f| FeatureJson {
                    key: f.key.clone(),
                    from: f.from.clone(),
                    to: f.to.clone(),
                    kept: f.kept.clone(),
                })
                .collect(),
            files: r
                .files
                .iter()
                .map(|f| FileJson {
                    file: layout.project_path(&f.path).to_string(),
                    marks: f
                        .marks
                        .iter()
                        .map(|m| MarkJson {
                            line: m.line,
                            from: m.from.clone(),
                            to: m.to.clone(),
                        })
                        .collect(),
                })
                .collect(),
            unused: unused_json(&r.unused, layout),
            removed: !r.removals.is_empty(),
            redirects: r
                .redirects
                .iter()
                .map(|d| RedirectJson {
                    from: d.from.clone(),
                    to: d.to.clone(),
                })
                .collect(),
            recorded: r.recorded > 0,
            outputs: r.builds_changed.iter().map(OutputJson::new).collect(),
            expected: r.expected.iter().map(OutputJson::new).collect(),
        }
    }
}

/// Exit codes: 0 when the line is retired, or with `--dry-run` would be,
/// and when what a retired line left is listed or removed; 2 when it
/// can't be: the line isn't the oldest live one, it has no address, no
/// build is versioned by its target, a file can't be put back or written,
/// or the rewrite would change a live line's output, or, without
/// `--force`, another build's.
fn run_retire(global: &Global, args: &RetireArgs, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let Some((target, line)) = ascribe_model::named_line(&args.line) else {
        return answer::fail(err, &VersionsError::BadLine(args.line.clone()));
    };
    let config = match crate::context::locate(global) {
        Ok(config) => config,
        Err(e) => return answer::fail(err, &e),
    };
    let project = match load_project(global) {
        Ok(workspace) => checked(&workspace),
        Err(failure) => return answer::report_failure(err, &failure),
    };
    let (config, project, from) = match lines_project(config, project, &target) {
        Ok(found) => found,
        Err(failure) => return answer::report_failure(err, &failure),
    };
    let releases = project.model().releases_of(&target);
    let archived = releases.and_then(|r| {
        r.archived
            .iter()
            .find(|a| a.line.components == line.components)
    });
    // A line retired already: what it left, listed or removed.
    if let Some(archived) = archived
        && (args.show_unused || args.remove_unused)
    {
        let (unused, removals) = ascribe_edit::unused_in(&project, &target, args.remove_unused);
        if !args.dry_run
            && let Some(code) = write_files(
                &project,
                &config,
                (None, None),
                &[],
                &removals,
                args.force,
                err,
            )
        {
            return code;
        }
        let json = RetireJson {
            schema_version: RETIRE_SCHEMA_VERSION,
            ascribe_version: env!("CARGO_PKG_VERSION"),
            written: !args.dry_run && !removals.is_empty(),
            retired: false,
            target: target.clone(),
            line: archived.line.text.clone(),
            url: archived.url.clone(),
            ended: archived.ended.map(|d| d.to_string()),
            features: Vec::new(),
            files: Vec::new(),
            unused: unused_json(&unused, project.layout()),
            removed: !removals.is_empty(),
            redirects: Vec::new(),
            recorded: false,
            outputs: Vec::new(),
            expected: Vec::new(),
            from: from.as_deref().map(answer::path_from_here),
        };
        let result = match args.format {
            Format::Json => answer::write_json(out, &json),
            Format::Text => write_unused(out, &json, args, project.root()),
        };
        return answer::written(result, err).unwrap_or(exit::OK);
    }
    let retiring = RetiringLine {
        target: &target,
        line: &line,
        url: args.url.as_deref(),
        // A dry run says what --force would let through.
        force: args.force || args.dry_run,
        remove_unused: args.remove_unused,
    };
    let retired = match ascribe_edit::retire_line(&project, &retiring) {
        Ok(retired) => retired,
        Err(e) => return answer::fail(err, &e),
    };
    if !args.dry_run {
        let rewritten: Vec<(&RelPath, &str)> = retired
            .files
            .iter()
            .map(|f| (&f.path, f.text.as_str()))
            .collect();
        if let Some(code) = write_files(
            &project,
            &config,
            (Some(&retired.model_text), retired.addresses_text.as_deref()),
            &rewritten,
            &retired.removals,
            args.force,
            err,
        ) {
            return code;
        }
    }
    let result = match args.format {
        Format::Json => {
            let mut json = RetireJson::new(&retired, !args.dry_run, project.layout());
            json.from = from.as_deref().map(answer::path_from_here);
            answer::write_json(out, &json)
        }
        Format::Text => match from.as_deref().map(|f| write_lines_from(out, &target, f)) {
            Some(Err(e)) => Err(e),
            _ => write_retire(out, &retired, args, project.root(), project.layout()),
        },
    };
    answer::written(result, err).unwrap_or(exit::OK)
}

/// The project whose `ascribe.toml` writes the lines of `target`, with that
/// file's path: the project of `config`, or, when its `[from]` takes the
/// lines from another project's `ascribe.toml`, that project, where a
/// release or a retirement is made, its marks rewritten and its outputs
/// compared (SPEC §7.9). The third is `Some` in that case: the path of that
/// project's `ascribe.toml` again.
fn lines_project(
    config: PathBuf,
    project: ascribe_check::Project,
    target: &str,
) -> Result<(PathBuf, ascribe_check::Project, Option<PathBuf>), crate::context::Failure> {
    let Some(taken) = project.model().taken_at(&["releases", target]) else {
        return Ok((config, project, None));
    };
    let holder = ascribe_core::path::normalize(&project.root().join(&taken.file));
    let other = crate::context::checked(
        &ascribe_check::load(&holder).map_err(crate::context::Failure::Load)?,
    );
    Ok((holder.clone(), other, Some(holder)))
}

/// Says that the lines of `target` are written in `from`, another project's
/// `ascribe.toml`, so the command changed that project.
fn write_lines_from(out: &mut dyn Write, target: &str, from: &Path) -> io::Result<()> {
    writeln!(
        out,
        "The lines of {target} are written in {}, which [from] takes them from: this changes that project.",
        answer::path_from_here(from)
    )
}

/// Writes `ascribe.toml`'s new text, `ascribe.addresses`', each rewritten
/// file, and then each removal, a deletion for `None`, once git says each
/// can be put back, unless `force`. `Some` is the exit code of a failure,
/// reported.
fn write_files(
    project: &ascribe_check::Project,
    config: &Path,
    (model_text, addresses_text): (Option<&str>, Option<&str>),
    rewritten: &[(&RelPath, &str)],
    removals: &[(RelPath, Option<String>)],
    force: bool,
    err: &mut dyn Write,
) -> Option<u8> {
    let mut paths: Vec<&RelPath> = rewritten.iter().map(|(p, _)| *p).collect();
    paths.extend(removals.iter().map(|(p, _)| p));
    paths.sort();
    paths.dedup();
    if paths.is_empty() && model_text.is_none() && addresses_text.is_none() {
        return None;
    }
    let beside: &[&str] = if addresses_text.is_some() {
        &[ascribe_model::ADDRESSES_FILE]
    } else {
        &[]
    };
    if !force && let Err(e) = restorable(project, config, beside, &paths, "retirement") {
        return Some(answer::fail(err, &e));
    }
    let content = project.root().join(project.content_root().as_str());
    let mut writes: Vec<(PathBuf, Option<&str>)> = Vec::new();
    if let Some(text) = model_text {
        writes.push((config.to_path_buf(), Some(text)));
    }
    if let Some(text) = addresses_text {
        writes.push((
            config.with_file_name(ascribe_model::ADDRESSES_FILE),
            Some(text),
        ));
    }
    for (path, text) in rewritten {
        if !removals.iter().any(|(p, _)| p == *path) {
            writes.push((content.join(path.as_str()), Some(text)));
        }
    }
    for (path, text) in removals {
        writes.push((content.join(path.as_str()), text.as_deref()));
    }
    for (path, text) in writes {
        let result = match text {
            Some(text) => std::fs::write(&path, text),
            None => std::fs::remove_file(&path),
        };
        if let Err(e) = result {
            let error = VersionsError::Unwritable {
                path: answer::path_from_here(&path).into(),
                message: e.to_string(),
            };
            return Some(answer::fail(err, &error));
        }
    }
    None
}

/// "1 page and 2 blocks", in the order the kinds are listed.
fn counted(unused: &[UnusedJson], mark_kind: bool) -> String {
    let mut parts = Vec::new();
    for (kind, one, many) in [
        ("page", "page", "pages"),
        ("section", "section", "sections"),
        ("block", "block", "blocks"),
        ("row", "row", "rows"),
        ("mark", "mark", "marks"),
    ] {
        if (kind == "mark") != mark_kind {
            continue;
        }
        let n = unused.iter().filter(|u| u.kind == kind).count();
        if n > 0 {
            parts.push(format!("{n} {}", if n == 1 { one } else { many }));
        }
    }
    match parts.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The command that runs `flag` next. After a dry run the line is still
/// live, and the command needs its `--url`: listing stays a dry run, and
/// removing retires it. Once it's retired, the flag alone.
fn retire_with(json: &RetireJson, args: &RetireArgs, flag: &str) -> String {
    let named = format!("ascribe versions retire \"{} {}\"", json.target, json.line);
    match &json.url {
        Some(url) if args.dry_run && json.retired && flag == "--show-unused" => {
            format!("{named} --dry-run --url {url} {flag}")
        }
        Some(url) if args.dry_run && json.retired => format!("{named} --url {url} {flag}"),
        _ => format!("{named} {flag}"),
    }
}

/// What's left in no line, and the marks that say nothing: counted, or,
/// with `--show-unused` or `--remove-unused`, each listed.
fn write_unused_lines(
    out: &mut dyn Write,
    json: &RetireJson,
    args: &RetireArgs,
    root: &Path,
) -> io::Result<()> {
    let content = counted(&json.unused, false);
    let marks = counted(&json.unused, true);
    let n = |kind: bool| {
        json.unused
            .iter()
            .filter(|u| (u.kind == "mark") == kind)
            .count()
    };
    let listed = args.show_unused || args.remove_unused;
    let removed = json.removed && json.written;
    if !content.is_empty() {
        let verb = if n(false) == 1 && !content.contains(" and ") {
            "is"
        } else {
            "are"
        };
        if removed {
            writeln!(out, "Removed {content}, in no live line.")?;
        } else if listed {
            writeln!(out, "{content} {verb} in no live line:")?;
        } else {
            writeln!(
                out,
                "{content} {verb} in no live line. Review each: {}",
                retire_with(json, args, "--show-unused")
            )?;
        }
    }
    if !marks.is_empty() {
        let verb = if n(true) == 1 { "says" } else { "say" };
        if removed {
            writeln!(out, "Removed {marks} that said nothing.")?;
        } else if listed {
            writeln!(out, "{marks} {verb} nothing once rewritten, and can go:")?;
        } else {
            writeln!(
                out,
                "{marks} {verb} nothing once rewritten, and can go. Review each: {}",
                retire_with(json, args, "--show-unused")
            )?;
        }
    }
    if listed {
        for u in &json.unused {
            let what = match u.kind {
                "page" => format!("the page \"{}\"", u.text),
                "section" => format!("the section \"{}\"", u.text),
                "mark" => format!("the mark `{}`", u.text),
                "row" => format!("a row: {}", u.text),
                _ => format!("a block: {}", u.text),
            };
            writeln!(
                out,
                "  {}:{}: {what}",
                answer::path_from_here(&root.join(&u.file)),
                u.line
            )?;
        }
        if !json.unused.is_empty() && !removed {
            writeln!(
                out,
                "Delete {} with: {}",
                if json.unused.len() == 1 { "it" } else { "them" },
                retire_with(json, args, "--remove-unused")
            )?;
        }
    }
    Ok(())
}

fn write_unused(
    out: &mut dyn Write,
    json: &RetireJson,
    args: &RetireArgs,
    root: &Path,
) -> io::Result<()> {
    if json.unused.is_empty() {
        return writeln!(
            out,
            "Every block, row, section, and page is in a live or planned line of {}, and every mark says something.",
            json.target
        );
    }
    write_unused_lines(out, json, args, root)?;
    if args.dry_run && args.remove_unused {
        writeln!(out, "Dry run: nothing written.")?;
    }
    Ok(())
}

/// Each output, with the pages it adds, removes, and changes.
fn write_outputs(out: &mut dyn Write, outputs: &[ascribe_edit::ChangedOutput]) -> io::Result<()> {
    for o in outputs {
        let parts: Vec<String> = [
            ("adds", &o.added),
            ("removes", &o.removed),
            ("changes", &o.changed),
        ]
        .into_iter()
        .filter(|(_, files)| !files.is_empty())
        .map(|(verb, files)| {
            let mut files: Vec<&str> = files.iter().map(String::as_str).collect();
            files.sort_unstable();
            format!("{verb} {}", files.join(", "))
        })
        .collect();
        writeln!(
            out,
            "  {}'s {} output {}",
            o.build,
            o.output,
            parts.join("; ")
        )?;
    }
    Ok(())
}

fn write_retire(
    out: &mut dyn Write,
    r: &RetiredLine,
    args: &RetireArgs,
    root: &Path,
    layout: &ascribe_resolve::Layout,
) -> io::Result<()> {
    let dry = args.dry_run;
    let (target, line) = (&r.target, &r.line);
    writeln!(
        out,
        "{target} {line} {} archived, at {}.",
        if dry { "would be" } else { "is" },
        r.url
    )?;
    let marks: usize = r.files.iter().map(|f| f.marks.len()).sum();
    let rewrote = if dry { "Would rewrite" } else { "Rewrote" };
    if marks == 0 {
        writeln!(out, "No mark needed rewriting.")?;
    } else {
        writeln!(
            out,
            "{rewrote} {marks} mark{} in {} file{}. No live line's output {}.",
            if marks == 1 { "" } else { "s" },
            r.files.len(),
            if r.files.len() == 1 { "" } else { "s" },
            if dry { "would change" } else { "changed" }
        )?;
    }
    for f in &r.features {
        writeln!(
            out,
            "{rewrote} the feature `{}` from `{}` to `{}`.",
            f.key, f.from, f.to
        )?;
    }
    if !r.expected.is_empty() {
        writeln!(
            out,
            "Expected: builds that aren't lines of {target} change only {target}'s part of their availability lines:"
        )?;
        write_outputs(out, &r.expected)?;
    }
    if !r.builds_changed.is_empty() {
        writeln!(
            out,
            "Builds that aren't lines of {target} change what they show:"
        )?;
        write_outputs(out, &r.builds_changed)?;
        if !args.force {
            writeln!(out, "Rewriting them needs --force.")?;
        }
    }
    let json = RetireJson::new(r, !dry, layout);
    write_unused_lines(out, &json, args, root)?;
    let replaced: Vec<&Redirect> = r
        .redirects
        .iter()
        .filter(|d| d.why == RedirectWhy::Replaced)
        .collect();
    if !replaced.is_empty() {
        writeln!(
            out,
            "{}",
            if replaced.len() == 1 {
                "1 page was replaced by another. Its old address, and where it should go:"
                    .to_owned()
            } else {
                format!(
                    "{} pages were replaced by others. Their old addresses, and where each should go:",
                    replaced.len()
                )
            }
        )?;
        let width = replaced.iter().map(|d| d.from.len()).max().unwrap_or(0);
        for d in replaced {
            writeln!(out, "  {:width$}  →  {}", d.from, d.to)?;
        }
    }
    let rest = r.redirects.len()
        - r.redirects
            .iter()
            .filter(|d| d.why == RedirectWhy::Replaced)
            .count();
    if rest > 0 {
        writeln!(
            out,
            "{} other address{} of {line} go{} to the same page in the current line, or in the archive: --format json lists each.",
            rest,
            if rest == 1 { "" } else { "es" },
            if rest == 1 { "es" } else { "" }
        )?;
    }
    if r.recorded > 0 {
        writeln!(
            out,
            "{} {} address{} in {}, each to its page in the current line, so the build redirects {}.",
            if dry { "Would record" } else { "Recorded" },
            r.recorded,
            if r.recorded == 1 { "" } else { "es" },
            ascribe_model::ADDRESSES_FILE,
            if r.recorded == 1 { "it" } else { "them" }
        )?;
        let archived = r.redirects.len() - r.recorded;
        if archived > 0 {
            writeln!(
                out,
                "{} that go{} to the archive {} your host's to redirect.",
                if archived == 1 {
                    "The one".to_owned()
                } else {
                    format!("The {archived}")
                },
                if archived == 1 { "es" } else { "" },
                if archived == 1 { "is" } else { "are" }
            )?;
        }
    }
    if dry {
        writeln!(out, "Dry run: nothing written.")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::size;

    #[test]
    fn a_size_is_in_kilobytes_rounded_up_then_megabytes() {
        assert_eq!(size(0), "1 KB");
        assert_eq!(size(3_501), "4 KB");
        assert_eq!(size(999_000), "999 KB");
        assert_eq!(size(999_001), "1.0 MB");
        assert_eq!(size(8_250_000), "8.2 MB");
    }
}
