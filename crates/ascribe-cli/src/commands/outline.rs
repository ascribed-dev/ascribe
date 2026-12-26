//! `ascribe outline`: a page's title, type, and headings, with their ids and
//! lines, so a `page.md#id` link is right the first time; with a folder,
//! the outlines of the pages in it, and with no page, every page's, in the
//! order its readers meet them. `--depth` cuts any of them down.

use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use ascribe_core::RelPath;
use ascribe_query::{Outline, OutlineDepth, OutlineMemo, OutlineMemoState, ProjectOutline};
use clap::Args as ClapArgs;
use serde::Serialize;

use crate::answer::{self, Format, FromDisk, Projects, Stop};
use crate::cli::Global;
use crate::exit;

/// Arguments of `ascribe outline`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// The page or fragment, or a folder for the pages in it and under it:
    /// a path from the current folder, or from the content root. Without
    /// one, every page, in the navigation's order.
    #[arg(value_name = "PATH")]
    pub page: Option<PathBuf>,

    /// Show headings down to this level only: 1 is each page's title
    /// alone, and 2 adds its `##` headings.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u8).range(1..=6))]
    pub depth: Option<u8>,

    /// Show only the pages and headings this build publishes.
    #[arg(long, value_name = "NAME")]
    pub build: Option<String>,

    /// How to show the answer.
    #[arg(long, value_enum, default_value_t = Format::Text, value_name = "FORMAT")]
    pub format: Format,
}

/// Runs the command. Exit codes: 0 with the outline, 1 when `--build`
/// doesn't publish the page, 2 when it couldn't run: no project, or a path
/// that isn't one of its pages, fragments, or folders. The outline of a
/// folder or the project exits with 0 or 2.
pub fn run(global: &Global, args: Args) -> ExitCode {
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let stderr = io::stderr();
    let mut err = stderr.lock();
    let code = outline(global, &args, &mut out, &mut err);
    let _ = out.flush();
    exit::code(code)
}

/// What the command answers: one page's outline, or the project's.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Answer {
    /// `ascribe outline <PAGE>`.
    Page(Outline),
    /// `ascribe outline <FOLDER>`, or `ascribe outline` with no page.
    Project(ProjectOutline),
}

/// The outline the command shows, a page's, a folder's, or with no page the
/// project's: what `--format json` writes.
///
/// # Errors
///
/// No project, or a page, folder, or build that isn't one of its own.
pub fn answer(projects: &dyn Projects, global: &Global, args: &Args) -> Result<Answer, Stop> {
    scoped(projects, global, args).map(|(answer, _)| answer)
}

/// [`answer`], with the folder it's limited to: `None` for a page's or the
/// whole project's.
fn scoped(
    projects: &dyn Projects,
    global: &Global,
    args: &Args,
) -> Result<(Answer, Option<RelPath>), Stop> {
    let depth = args.depth.map_or(OutlineDepth::ALL, OutlineDepth::to);
    let build = args.build.as_deref();
    let loaded = answer::load(projects, global, args.page.as_deref())?;
    let project = &loaded.project;
    let Some(given) = &args.page else {
        let build = answer::build(project.model(), build)?;
        let outline = ascribe_query::project_outline(
            loaded.index(),
            &RelPath::root(),
            build,
            depth,
            project.all_memos(),
        );
        return Ok((Answer::Project(outline), None));
    };
    let path = match answer::source_path(project, given) {
        Ok(path) => path,
        Err(not_a_source) => {
            // Not a page or fragment: a folder, or the error.
            let folder = answer::content_paths(project, given)
                .into_iter()
                .find(|path| ascribe_query::is_folder(loaded.index(), path))
                .ok_or(not_a_source)?;
            let build = answer::build(project.model(), build)?;
            let outline = ascribe_query::project_outline(
                loaded.index(),
                &folder,
                build,
                depth,
                project.all_memos(),
            );
            let folder = (!folder.is_root()).then_some(folder);
            return Ok((Answer::Project(outline), folder));
        }
    };
    let build = answer::build(project.model(), build)?;
    let outline = ascribe_query::outline(loaded.index(), &path, build, depth, project.all_memos())?;
    Ok((Answer::Page(outline), None))
}

fn outline(global: &Global, args: &Args, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let outline = match scoped(&FromDisk, global, args) {
        Ok((Answer::Page(outline), _)) => outline,
        Ok((Answer::Project(outline), folder)) => {
            let result = match args.format {
                Format::Json => answer::write_json(out, &outline),
                Format::Text => write_project_text(out, &outline, folder.as_ref()),
            };
            return answer::written(result, err).unwrap_or(exit::OK);
        }
        Err(stop) => return stop.report(err),
    };
    let result = match args.format {
        Format::Json => answer::write_json(out, &outline),
        Format::Text => write_text(out, &outline, args.depth),
    };
    if let Some(code) = answer::written(result, err) {
        return code;
    }
    match &outline.not_published {
        Some(reason) => {
            if args.format == Format::Text {
                let _ = writeln!(err, "error: {reason}");
            }
            exit::PROBLEMS
        }
        None => exit::OK,
    }
}

fn write_text(out: &mut dyn Write, o: &Outline, depth: Option<u8>) -> io::Result<()> {
    if o.not_published.is_some() {
        return Ok(());
    }
    writeln!(out, "{}", o.title.as_deref().unwrap_or("(no title)"))?;
    let what = match (&o.content_type, o.fragment) {
        (_, true) => "a fragment".to_owned(),
        (Some(t), false) => format!("type {t}"),
        (None, false) => "no single type".to_owned(),
    };
    let build = o
        .build
        .as_ref()
        .map_or(String::new(), |b| format!(", as build {b} publishes it"));
    writeln!(out, "{}, {what}{build}", o.file)?;
    write_memos(out, &o.memos)?;
    if o.headings.is_empty() {
        writeln!(out)?;
        return match depth {
            Some(depth) => writeln!(out, "No headings down to level {depth}."),
            None => writeln!(out, "No headings a link can name."),
        };
    }
    writeln!(out)?;
    for h in &o.headings {
        let from = h
            .fragment
            .as_ref()
            .map_or(String::new(), |f| format!("  (from {f})"));
        writeln!(
            out,
            "{}:{}: {} {}  #{}{from}",
            h.file,
            h.line,
            "#".repeat(usize::from(h.level)),
            h.text,
            h.id
        )?;
        write_memos(out, &h.memos)?;
    }
    writeln!(out)?;
    writeln!(out, "Link to a heading as `{}#<id>`.", o.page)
}

/// Each page's title, its file and type, and its headings indented by
/// level. The memos are in the JSON, and in a page's own outline. `folder`
/// is the folder the pages are limited to, if any.
fn write_project_text(
    out: &mut dyn Write,
    o: &ProjectOutline,
    folder: Option<&RelPath>,
) -> io::Result<()> {
    if o.pages.is_empty() {
        let none = match (&o.build, folder) {
            (Some(build), Some(folder)) => {
                format!("Build {build} publishes no pages in {folder}/.")
            }
            (Some(build), None) => format!("Build {build} publishes no pages."),
            (None, Some(folder)) => format!("No pages are in {folder}/."),
            (None, None) => "The project has no pages.".to_owned(),
        };
        return writeln!(out, "{none}");
    }
    for (at, page) in o.pages.iter().enumerate() {
        if at > 0 {
            writeln!(out)?;
        }
        writeln!(out, "{}", page.title.as_deref().unwrap_or("(no title)"))?;
        let what = page
            .content_type
            .as_ref()
            .map_or_else(|| "no single type".to_owned(), |t| format!("type {t}"));
        writeln!(out, "{}, {what}", page.file)?;
        for h in &page.headings {
            writeln!(
                out,
                "{}{} {}  #{}",
                "  ".repeat(usize::from(h.level.saturating_sub(1))),
                "#".repeat(usize::from(h.level)),
                h.text,
                h.id
            )?;
        }
    }
    writeln!(out)?;
    let pages = if o.pages.len() == 1 { "page" } else { "pages" };
    let folder = folder.map_or(String::new(), |f| format!(" in {f}/,"));
    let build = o
        .build
        .as_ref()
        .map_or(String::new(), |b| format!(", as build {b} publishes them"));
    writeln!(
        out,
        "{} {pages}{folder} in the navigation's order{build}. `ascribe outline <page>` shows one with each heading's line.",
        o.pages.len()
    )
}

/// A line for each memo, under the page or heading it's about.
fn write_memos(out: &mut dyn Write, memos: &[OutlineMemo]) -> io::Result<()> {
    for memo in memos {
        let state = match memo.state {
            OutlineMemoState::Placed => "",
            OutlineMemoState::Outdated => " (outdated)",
        };
        let kind = if memo.personal {
            "personal memo"
        } else {
            "memo"
        };
        writeln!(out, "   {kind}{state}  {}  {}", memo.file, memo.first_line)?;
    }
    Ok(())
}
