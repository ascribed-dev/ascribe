//! `ascribe export`: one build rendered once into a folder of HTML that
//! needs nothing else, for documentation read from a disk or a file share
//! and never published (decision #1426).
//!
//! The build is checked as `ascribe build` checks it, and with an error
//! nothing is written. Then its pages are rendered with the archive's
//! renderer ([`ascribe_emit::export`]), with no statement, into the folder
//! `--to` names, through the store's rules for an archive's folder, with
//! `export` for its manifest's `emitter`
//! ([`ascribe_emit::OutputDir::replace_export`]): a folder that isn't
//! empty and isn't an export is refused, an archive's included.

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ascribe_check::{Checked, Request, Severity, diagnose_with};
use ascribe_emit::OutputDir;
use clap::Args as ClapArgs;
use serde::Serialize;

use crate::answer::{self, Format};
use crate::cli::Global;
use crate::commands::versions::{UnlinkedJson, unlinked_json, write_folder};
use crate::context::{checked, load_project, stdout_is_terminal, use_color};
use crate::exit;
use crate::report::{Counts, FileTable, text};
use crate::shell::quote;

/// Arguments of `ascribe export`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The build to export.
    ///
    /// Needed when `ascribe.toml` has more than one build. Of a versioned
    /// build, its current line.
    #[arg(long, value_name = "NAME")]
    pub build: Option<String>,

    /// The folder to write the pages in, from the current folder: an empty
    /// one, or one an export was written in, whose files it replaces.
    #[arg(long, value_name = "DIR")]
    pub to: PathBuf,

    /// How to show what was written.
    #[arg(long, value_enum, default_value_t = Format::Text, value_name = "FORMAT")]
    pub format: Format,
}

/// What `ascribe export --format json` writes: the build, the folder, and
/// what's in it.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub(crate) struct ExportJson {
    /// The version of this schema. It changes only when a field is removed
    /// or changes meaning.
    schema_version: u32,
    /// The release of Ascribe that wrote it, as `0.4.5`.
    ascribe_version: &'static str,
    /// The build exported, as it's declared.
    build: String,
    /// The documentation's name, which each page's title ends with: the
    /// root page's title, or the build's name when it has none.
    name: String,
    /// The folder written, from the current folder, with `/`.
    folder: String,
    /// The contents page, from the folder: `index.html`, or
    /// `contents.html` when the build's root page is `index.html`.
    contents: String,
    /// How many pages the folder has.
    pages: usize,
    /// How many copies of images and files they use it has.
    assets: usize,
    /// How many files of an export written there before it no longer has,
    /// removed.
    removed: usize,
    /// The size of the search index, `search-index.js`, in bytes.
    search_index_bytes: usize,
    /// Whether the search index is large enough that a reader's first
    /// search waits for it to load.
    search_index_large: bool,
    /// Each link written as its text: a link to another line of a
    /// versioned build, or to an address no page of the build has.
    unlinked: Vec<UnlinkedJson>,
}

/// The version of the export's JSON.
const EXPORT_SCHEMA_VERSION: u32 = 1;

/// Runs the command. Exit codes: 0 when the folder is written; 1 when the
/// checks find errors in the build, and nothing is written; 2 when it
/// can't do its work: no project, a content model with errors, a build that
/// isn't the model's or none named where one is needed, or a folder that
/// isn't empty and isn't an export Ascribe wrote.
pub fn run(global: &Global, args: Args) -> ExitCode {
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let stderr = io::stderr();
    let mut err = stderr.lock();
    let code = export(global, &args, &mut out, &mut err);
    let _ = out.flush();
    exit::code(code)
}

fn export(global: &Global, args: &Args, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let project = match load_project(global) {
        Ok(workspace) => checked(&workspace),
        Err(failure) => return answer::report_failure(err, &failure),
    };
    let model = project.model();
    let build = match answer::one_build(model, args.build.as_deref()) {
        Ok(build) => build.clone(),
        Err(e) => return answer::fail(err, &e),
    };
    // The checks of the build, as `ascribe build --build` runs them, before
    // anything is written.
    let names = [build.name.clone()];
    let request = Request {
        builds: &names,
        baseline: true,
        ..Request::default()
    };
    let Checked {
        reported,
        acknowledged,
        baselined,
        ..
    } = match diagnose_with(&project, &request) {
        Ok(found) => found,
        Err(e) => return exit::fail(err, &e),
    };
    let mut diagnostics: Vec<_> = reported.into_iter().map(|r| r.diagnostic).collect();
    diagnostics.sort_by_key(|d| d.severity == Severity::Advice);
    let errors = Counts::of(&diagnostics).errors;
    if args.format == Format::Text {
        let color = use_color(global, stdout_is_terminal());
        let written = text::write_build(
            out,
            &FileTable::of_project(&project),
            &diagnostics,
            project.sources().len(),
            &text::Covered::Named(&names),
            acknowledged.len(),
            baselined.len(),
            &check_command(global, &build.name),
            color,
        );
        if let Some(code) = answer::written(written, err) {
            return code;
        }
    }
    if errors > 0 {
        let _ = writeln!(
            err,
            "error: build `{}` has {errors} error{}, so nothing was exported; `{}` lists {}",
            build.name,
            if errors == 1 { "" } else { "s" },
            check_command(global, &build.name),
            if errors == 1 { "it" } else { "them" }
        );
        return exit::PROBLEMS;
    }
    let index = project.index();
    let folder = match ascribe_emit::export(index, project.root(), &build) {
        Ok(folder) => folder,
        Err(e) => return answer::fail(err, &e),
    };
    let replaced = match OutputDir::lock_archive(&args.to)
        .and_then(|dir| dir.replace_export(&build.name, &folder.files))
    {
        Ok(replaced) => replaced,
        Err(e) => return answer::fail(err, &e),
    };
    let json = ExportJson {
        schema_version: EXPORT_SCHEMA_VERSION,
        ascribe_version: env!("CARGO_PKG_VERSION"),
        build: build.declared_name().to_owned(),
        name: folder.name.clone(),
        folder: answer::path_from_here(&args.to),
        contents: folder.contents.to_string(),
        pages: folder.pages,
        assets: folder
            .files
            .iter()
            .filter(|f| f.kind == ascribe_emit::FileKind::Asset)
            .count(),
        removed: replaced.removed,
        search_index_bytes: folder.search_index,
        search_index_large: folder.search_index > ascribe_emit::archive::LARGE_SEARCH_INDEX,
        unlinked: unlinked_json(&folder, project.content_root()),
    };
    let result = match args.format {
        Format::Json => answer::write_json(out, &json),
        Format::Text => write_export(out, &json, project.root()),
    };
    answer::written(result, err).unwrap_or(exit::OK)
}

fn write_export(out: &mut dyn Write, a: &ExportJson, root: &Path) -> io::Result<()> {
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
        "the build",
    )
}

/// The `ascribe check` command that lists each of the build's problems:
/// this run's `--config`, and the build.
fn check_command(global: &Global, build: &str) -> String {
    let mut words = vec!["ascribe".to_owned(), "check".to_owned()];
    if let Some(config) = &global.config {
        words.push("--config".to_owned());
        words.push(quote(&config.to_string_lossy()));
    }
    words.push("--build".to_owned());
    words.push(quote(build));
    words.join(" ")
}
