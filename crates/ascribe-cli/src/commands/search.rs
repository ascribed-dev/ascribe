//! `ascribe search`: where the pages say something, as their readers read
//! it, and the line to edit for each.

use std::collections::HashMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use ascribe_check::{Scope, ScopeError};
use ascribe_query::{
    Nothing, Order, PAGE_SECTIONS, QueryError, Search, SearchPage, SearchPlace, SearchSection,
    SearchThrough, Searched,
};
use clap::{Args as ClapArgs, ValueEnum};

use crate::answer::{self, Format, Projects, Stop, UntilExit};
use crate::cli::Global;
use crate::context::Failure;
use crate::exit;
use crate::report::text::TALLY_FILES;
use crate::shell::quote;

/// How many places the text lists in path order, unless `--limit` says
/// otherwise.
const TEXT_LIMIT: usize = 50;
/// How many places JSON lists in path order, unless `--limit` says
/// otherwise.
const JSON_LIMIT: usize = 500;
/// How many sections the text lists, best first, unless `--limit` says
/// otherwise.
const TEXT_SECTIONS: usize = 10;
/// How many sections JSON lists, best first, unless `--limit` says
/// otherwise.
const JSON_SECTIONS: usize = 100;

/// The order `ascribe search` lists what it finds in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub enum OrderArg {
    /// Sections, best first: a page's text under one heading, read with
    /// its title and description, ranked by how well it matches.
    #[default]
    Relevance,
    /// Every place, in a fixed order: titles, then headings, then the
    /// rest, each in path order. A place needs every word in one block.
    Path,
}

impl From<OrderArg> for Order {
    fn from(order: OrderArg) -> Order {
        match order {
            OrderArg::Relevance => Order::Relevance,
            OrderArg::Path => Order::Path,
        }
    }
}
/// How many characters of a block a place shows, around the match.
const WIDTH: usize = 80;

/// Arguments of `ascribe search`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// What to find: words, or a phrase in double quotes. Quote several
    /// words together: `ascribe search "rate limit"`, and a phrase inside
    /// them: `ascribe search '"rate limit"'`.
    ///
    /// By default, the sections that have any of the words are listed best
    /// first, and a word scores for itself with a simple English ending
    /// (`sign` for "signs" and "signed"); sections that have the words only
    /// inside longer ones, as `--order path` finds them, come after. With
    /// `--order path`, the words
    /// must all be in one block, apart from common words such as `how` and
    /// `the`, and a word matches inside a longer one unless `--word`. Case
    /// is ignored unless `--case`.
    #[arg(value_name = "QUERY")]
    pub query: String,

    /// Search only the pages in these folders, or these pages, from the
    /// current folder.
    ///
    /// A fragment's text counts for the pages here that show it. By
    /// default, every page.
    #[arg(value_name = "PATHS")]
    pub paths: Vec<PathBuf>,

    /// Search only the pages of this page type.
    #[arg(long = "type", value_name = "NAME")]
    pub page_type: Option<String>,

    /// Match case as written.
    #[arg(long)]
    pub case: bool,

    /// Match a word or a phrase only where it isn't inside a longer word:
    /// where the characters on either side aren't letters, digits, or `_`.
    #[arg(long)]
    pub word: bool,

    /// Show the pages and how many places each has instead of the sections
    /// or places: in the order of their best section, or with `--order
    /// path`, most first.
    #[arg(long)]
    pub summary: bool,

    /// List sections best first (`relevance`), or every place in path
    /// order (`path`).
    #[arg(long, value_enum, default_value_t = OrderArg::Relevance, value_name = "ORDER")]
    pub order: OrderArg,

    /// Search the pages of this build; repeat it for several.
    ///
    /// By default, every build.
    #[arg(long = "build", value_name = "NAME")]
    pub builds: Vec<String>,

    /// List at most this many sections, or with `--order path` places, or
    /// with `--summary` pages.
    ///
    /// By default, 10 sections in text and 100 in JSON; with `--order
    /// path`, 50 places in text and 500 in JSON; or 20 pages.
    #[arg(long, value_name = "N")]
    pub limit: Option<usize>,

    /// How to show the answer.
    #[arg(long, value_enum, default_value_t = Format::Text, value_name = "FORMAT")]
    pub format: Format,
}

/// Runs the command. Exit codes: 0 when something matched, 1 when nothing
/// did, 2 when it couldn't run.
pub fn run(global: &Global, args: Args) -> ExitCode {
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let stderr = io::stderr();
    let mut err = stderr.lock();
    let code = search(global, &args, &mut out, &mut err);
    let _ = out.flush();
    exit::code(code)
}

fn search(global: &Global, args: &Args, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let searched = match answer(&UntilExit, global, args) {
        Ok(answer) => answer,
        Err(stop) => return stop.report(err),
    };
    let written = match args.format {
        Format::Json => answer::write_json(out, &searched),
        Format::Text if args.summary => write_summary(out, &searched),
        Format::Text => write_text(out, &searched),
    };
    if let Some(code) = answer::written(written, err) {
        return code;
    }
    if searched.total > 0 {
        exit::OK
    } else {
        exit::PROBLEMS
    }
}

/// The places the command shows, at most as many as `--limit` (or the
/// format's default) allows, with the command that shows them all when
/// they're cut; with `--summary`, the pages: what `--format json` writes.
///
/// # Errors
///
/// No project, a path that names no page or fragment of it, a query that
/// can't be read, or a build or a type that isn't one.
pub fn answer(projects: &dyn Projects, global: &Global, args: &Args) -> Result<Searched, Stop> {
    let config = answer::locate(global, args.paths.first().map(PathBuf::as_path))
        .map_err(|e| Stop::Load(Failure::Config(e)))?;
    let loaded = projects
        .load(&config)
        .map_err(|e| Stop::Load(Failure::Load(e)))?;
    let scope = if args.paths.is_empty() {
        None
    } else {
        Some(scope(&loaded.project, &config, args)?)
    };
    // The text folds a page's sections after its third, unless the paths
    // name one page, which lists them all (#1559).
    let one_page = scope
        .as_ref()
        .and_then(|s| s.named_sources(&loaded.project))
        .is_some_and(|named| named.len() == 1);
    let fold = args.format == Format::Text
        && args.order == OrderArg::Relevance
        && !args.summary
        && !one_page;
    let mut searched = ascribe_query::search(
        &loaded.project,
        loaded.index(),
        loaded.readings(),
        &Search {
            query: &args.query,
            builds: &args.builds,
            scope: scope.as_ref(),
            page_type: args.page_type.as_deref(),
            case: args.case,
            word: args.word,
            summary: args.summary,
            limit: limit(args),
            order: args.order.into(),
            fold,
        },
    )?;
    // With the folded sections left out, all it can list.
    let all = if args.summary {
        searched.pages_matched
    } else {
        searched.listable
    };
    searched.next_command = searched
        .truncated
        .then(|| command(global, args, &args.paths, Some(all)));
    if fold {
        let mut listed: HashMap<String, usize> = HashMap::new();
        for section in &mut searched.sections {
            let n = listed.entry(section.page.clone()).or_default();
            *n += 1;
            if *n == PAGE_SECTIONS && section.page_sections > PAGE_SECTIONS {
                let page = PathBuf::from(answer::from_here(loaded.project.root(), &section.file));
                section.page_command = Some(command(global, args, &[page], None));
            }
        }
    }
    Ok(searched)
}

/// The same search as a command, each word quoted as a shell needs it,
/// with `paths` in place of those given, and `--limit` when `limit` says.
fn command(global: &Global, args: &Args, paths: &[PathBuf], limit: Option<usize>) -> String {
    let mut words = vec![
        "ascribe".to_owned(),
        "search".to_owned(),
        quote(&args.query),
    ];
    words.extend(paths.iter().map(|p| quote(&p.to_string_lossy())));
    for build in &args.builds {
        words.extend(["--build".to_owned(), quote(build)]);
    }
    if let Some(name) = &args.page_type {
        words.extend(["--type".to_owned(), quote(name)]);
    }
    for (on, flag) in [
        (args.case, "--case"),
        (args.word, "--word"),
        (args.summary, "--summary"),
    ] {
        if on {
            words.push(flag.to_owned());
        }
    }
    if args.order == OrderArg::Path {
        words.extend(["--order".to_owned(), "path".to_owned()]);
    }
    if let Some(limit) = limit {
        words.extend(["--limit".to_owned(), limit.to_string()]);
    }
    if let Some(config) = &global.config {
        words.extend(["--config".to_owned(), quote(&config.to_string_lossy())]);
    }
    if args.format == Format::Json {
        words.extend(["--format".to_owned(), "json".to_owned()]);
    }
    words.join(" ")
}

/// The folders and pages the paths after the query name, each of which
/// must have a page or a fragment of the project at it or under it.
fn scope(project: &ascribe_check::Project, config: &Path, args: &Args) -> Result<Scope, Stop> {
    // Words meant for the query, not paths: say to quote them with it.
    let query = args
        .paths
        .iter()
        .all(|p| p.to_str().is_some_and(is_plain_word))
        .then(|| {
            let words: Vec<String> = std::iter::once(args.query.clone())
                .chain(args.paths.iter().map(|p| p.to_string_lossy().into_owned()))
                .collect();
            quote(&words.join(" "))
        });
    let scope = Scope::of_paths(project, config, &args.paths, true).map_err(|e| match e {
        ScopeError::Missing { path } => QueryError::NoSource {
            path: path.display().to_string(),
            missing: true,
            query: query.clone(),
        },
        e => QueryError::Scope(e),
    })?;
    for (given, path) in args.paths.iter().zip(scope.paths()) {
        if Scope::new([path.clone()]).sources(project).is_empty() {
            return Err(QueryError::NoSource {
                path: given.display().to_string(),
                missing: false,
                query,
            }
            .into());
        }
    }
    Ok(scope)
}

/// The most places, or with `--summary` pages, the command lists.
fn limit(args: &Args) -> usize {
    args.limit.unwrap_or(match args.format {
        _ if args.summary => TALLY_FILES,
        Format::Text if args.order == OrderArg::Path => TEXT_LIMIT,
        Format::Json if args.order == OrderArg::Path => JSON_LIMIT,
        Format::Text => TEXT_SECTIONS,
        Format::Json => JSON_SECTIONS,
    })
}

/// Whether an argument reads as a word, not a path: letters, digits, `-`,
/// and `'`.
fn is_plain_word(arg: &str) -> bool {
    !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '\'')
}

/// Writes the sections as text, best first: each `file:line:` with the
/// page's title, the heading and its id, then its places. In path order,
/// the places: each `file:line:` and its block as a reader reads it, cut
/// around the match, then where a reader meets it.
pub fn write_text(out: &mut dyn Write, s: &Searched) -> io::Result<()> {
    if let Some(nothing) = &s.nothing {
        return write_nothing(out, nothing, s);
    }
    if s.order == Order::Relevance {
        return write_sections(out, s);
    }
    if s.unranked {
        writeln!(
            out,
            "No section has these words as words of its own. In path order, these places have them:"
        )?;
    }
    for place in &s.places {
        writeln!(out, "{}:{}: {}", place.file, place.line, excerpt(place))?;
        let about = about(place, &s.builds, true);
        if !about.is_empty() {
            writeln!(out, "    {}", about.join(" · "))?;
        }
    }
    writeln!(out)?;
    write_total(out, s)?;
    if let Some(next) = &s.next_command {
        writeln!(out, "Showing {} of them; for all: `{next}`", s.places.len())?;
    }
    Ok(())
}

/// Writes the pages that show a place and how many each shows, most first,
/// then the total, and the command that lists them all when they're cut:
/// what `--summary` shows.
pub fn write_summary(out: &mut dyn Write, s: &Searched) -> io::Result<()> {
    if let Some(nothing) = &s.nothing {
        return write_nothing(out, nothing, s);
    }
    let pages = s.pages.as_deref().unwrap_or_default();
    let width = pages
        .iter()
        .map(|p| p.places.to_string().len())
        .max()
        .unwrap_or(1);
    if s.order == Order::Relevance {
        writeln!(out, "By page, best first, with the places in its sections:")?;
    } else {
        writeln!(out, "By page:")?;
    }
    let line_at = after_start(pages.iter().map(|p| p.after));
    for (at, page) in pages.iter().enumerate() {
        if line_at == Some(at) {
            let types = pages[at..]
                .iter()
                .filter(|p| p.after)
                .map(|p| p.page_type.as_deref());
            writeln!(out, "{}", after_line(types))?;
        }
        writeln!(out, "  {:>width$}  {}", page.places, page.page)?;
    }
    if let Some(next) = &s.next_command {
        let more = s.pages_matched - pages.len();
        let pages = if more == 1 { "page" } else { "pages" };
        writeln!(out, "  and {more} more {pages}: `{next}`")?;
    }
    writeln!(out)?;
    write_total(out, s)
}

/// Writes the sections, best first, each `file:line:` with the page's
/// title, its heading and id, and its builds when it isn't in all of them;
/// for the first of a page, its description; then the places in it that
/// have a word, at most three, each with where a reader meets it.
fn write_sections(out: &mut dyn Write, s: &Searched) -> io::Result<()> {
    let mut described: Vec<&str> = Vec::new();
    let line_at = after_start(s.sections.iter().map(|s| s.after));
    for (at, section) in s.sections.iter().enumerate() {
        if line_at == Some(at) {
            let types = s.sections[at..]
                .iter()
                .filter(|s| s.after)
                .map(|s| s.page_type.as_deref());
            writeln!(out, "{}", after_line(types))?;
        }
        writeln!(out, "{}", section_line(section, &s.builds))?;
        if !section.lacks.is_empty() {
            writeln!(out, "    lacks: {}", section.lacks.join(", "))?;
        }
        if !described.contains(&section.page.as_str()) {
            described.push(&section.page);
            if let Some(description) = &section.description {
                let (cut, _) = ascribe_query::excerpt(description, [0, 0], WIDTH);
                writeln!(out, "    > {cut}")?;
            }
        }
        for place in &section.places {
            writeln!(out, "    {}:{}: {}", place.file, place.line, excerpt(place))?;
            let about = about(place, &s.builds, false);
            if !about.is_empty() {
                writeln!(out, "        {}", about.join(" · "))?;
            }
        }
        let more = section.places_total - section.places.len();
        if more > 0 {
            let places = if more == 1 { "place" } else { "places" };
            writeln!(out, "    and {more} more {places}")?;
        }
        if let Some(command) = &section.page_command {
            let more = section.page_sections - PAGE_SECTIONS;
            let sections = if more == 1 { "section" } else { "sections" };
            writeln!(out, "    {more} more {sections} on this page: `{command}`")?;
        }
    }
    writeln!(out)?;
    write_total(out, s)?;
    if let Some(next) = &s.next_command {
        let shown = s.sections.len();
        if s.listable < s.total {
            // The rest are behind the lines after each page's third.
            writeln!(
                out,
                "Showing {shown} of the {} it lists, three a page; for them all: `{next}`",
                s.listable
            )?;
        } else {
            writeln!(out, "Showing {shown} of them; for all: `{next}`")?;
        }
    }
    Ok(())
}

/// Where the line naming the types that come after the others goes: before
/// the run of sections, or with `--summary` pages, of such a type that ends
/// the list, when one of another type comes before that run. `None` when
/// the list doesn't end with one, or has no other type before it, so that
/// nothing of another type is ever listed under the line; a section of
/// such a type that its words or its heading keep among the others has no
/// line (decisions #1568, #1632).
fn after_start(after: impl DoubleEndedIterator<Item = bool> + ExactSizeIterator) -> Option<usize> {
    let len = after.len();
    let run = after.rev().take_while(|after| *after).count();
    (run > 0 && run < len).then(|| len - run)
}

/// `From pages of type `record`:`, before the first section, or with
/// `--summary` page, of the run of a type that comes after the others that
/// ends the list, naming the types of that run, in the order they first
/// come (decisions #1568, #1632).
fn after_line<'a>(types: impl Iterator<Item = Option<&'a str>>) -> String {
    format!("From pages of {}:", type_names(types.flatten()))
}

/// `type `record`` or `types `record` and `study``: the types, each once,
/// in the order they first come.
fn type_names<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let mut types: Vec<String> = Vec::new();
    for name in names {
        let name = format!("`{name}`");
        if !types.contains(&name) {
            types.push(name);
        }
    }
    match types.as_slice() {
        [one] => format!("type {one}"),
        [rest @ .., last] => format!("types {} and {last}", rest.join(", ")),
        [] => "type".to_owned(),
    }
}

/// `docs/keys.md:10: API keys › Create a key #create-key`: where a section
/// starts, the page's title, the headings it's under, and its heading and
/// id (decision #1602).
fn section_line(section: &SearchSection, searched: &[String]) -> String {
    let mut line = format!("{}:{}:", section.file, section.line);
    let mut names: Vec<&str> = Vec::new();
    names.extend(section.title.as_deref());
    names.extend(section.parents.iter().map(String::as_str));
    names.extend(section.heading.as_deref());
    if !names.is_empty() {
        line.push(' ');
        line.push_str(&names.join(" › "));
    }
    if let Some(id) = &section.id {
        line.push_str(&format!(" #{id}"));
    }
    if section.builds != searched {
        let builds = if section.builds.len() == 1 {
            "build"
        } else {
            "builds"
        };
        line.push_str(&format!(" · in {builds} {}", section.builds.join(", ")));
    }
    line
}

/// `12 sections match, on 5 pages, best first.` or `79 places match, on
/// 28 pages.`
fn write_total(out: &mut dyn Write, s: &Searched) -> io::Result<()> {
    if s.order == Order::Relevance {
        let sections = if s.total == 1 {
            "section matches"
        } else {
            "sections match"
        };
        let pages = if s.pages_matched == 1 {
            "page"
        } else {
            "pages"
        };
        writeln!(
            out,
            "{} {sections}, on {} {pages}, best first; `--order path` lists every place.",
            s.total, s.pages_matched
        )?;
        write_after_cut(out, s)?;
        write_corrected(out, s)?;
        return write_stop_words(out, s);
    }
    let places = if s.total == 1 {
        "place matches"
    } else {
        "places match"
    };
    let pages = if s.pages_matched == 1 {
        "page"
    } else {
        "pages"
    };
    writeln!(out, "{} {places}, on {} {pages}.", s.total, s.pages_matched)?;
    write_stop_words(out, s)
}

/// `4 of them are on pages of type `record`, which come after the others.`,
/// when some match but the list shows none of them because `--limit` cut
/// them off (decision #1568).
fn write_after_cut(out: &mut dyn Write, s: &Searched) -> io::Result<()> {
    let shown = match &s.pages {
        Some(pages) => pages.iter().any(|p| p.after),
        None => s.sections.iter().any(|s| s.after),
    };
    if s.after.sections == 0 || shown {
        return Ok(());
    }
    let types = type_names(s.after.types.iter().map(String::as_str));
    if s.after.sections == 1 {
        writeln!(
            out,
            "1 of them is on a page of {types}, which comes after the others."
        )
    } else {
        writeln!(
            out,
            "{} of them are on pages of {types}, which come after the others.",
            s.after.sections
        )
    }
}

/// `No section has isntall: searched for install in its place.`, for each
/// word read as a typo.
fn write_corrected(out: &mut dyn Write, s: &Searched) -> io::Result<()> {
    for corrected in &s.corrected {
        writeln!(
            out,
            "No section has {}: searched for {} in its place.",
            corrected.word,
            or_list(&corrected.read_as)
        )?;
    }
    Ok(())
}

/// `a`, `a or b`, or `a, b, or c`.
fn or_list(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} or {b}"),
        [rest @ .., last] => format!("{}, or {last}", rest.join(", ")),
    }
}

/// `A place needn't have the common words how, do, I.`, when the query
/// has some.
fn write_stop_words(out: &mut dyn Write, s: &Searched) -> io::Result<()> {
    if s.stop_words.is_empty() {
        return Ok(());
    }
    let what = if s.order == Order::Relevance {
        "A section needn't have the common words"
    } else {
        "A place needn't have the common words"
    };
    writeln!(out, "{what} {}.", s.stop_words.join(", "))
}

/// Writes that no place matches, what the source says about the words,
/// and the places that have some of them: when the source doesn't have
/// them all together either, those places say so in its place.
fn write_nothing(out: &mut dyn Write, nothing: &Nothing, s: &Searched) -> io::Result<()> {
    writeln!(out, "No place matches.")?;
    let Some(first) = s.partial_places.first() else {
        writeln!(out, "{}", nothing.said())?;
        return write_stop_words(out, s);
    };
    if *nothing != Nothing::Unwritten {
        writeln!(out, "{}", nothing.said())?;
    }
    let words = first.has + first.lacks.len();
    let all = if words == 2 {
        "both words".to_owned()
    } else {
        format!("all {words} words")
    };
    let fewer = if s.partial_places.iter().all(|p| p.has == first.has) {
        ""
    } else {
        "at most "
    };
    writeln!(
        out,
        "No block has {all}. These have {fewer}{} of {words}:",
        first.has
    )?;
    for partial in &s.partial_places {
        let place = &partial.place;
        writeln!(out, "{}:{}: {}", place.file, place.line, excerpt(place))?;
        let mut about = about(place, &s.builds, true);
        about.push(format!("lacks {}", partial.lacks.join(", ")));
        writeln!(out, "    {}", about.join(" · "))?;
    }
    write_stop_words(out, s)
}

/// Where a reader meets a place: the heading it's under, unless not
/// `heading`, its arm, what it reads through, and its builds when it isn't
/// in all of them; for a phrase, how many places use it; for a fragment's
/// or a snippet's, the pages that show it.
fn about(place: &SearchPlace, searched: &[String], heading: bool) -> Vec<String> {
    let mut parts = Vec::new();
    let page = place
        .pages
        .first()
        .filter(|_| heading && !place.shared && place.kind != "phrase");
    if let Some((text, id)) = page.and_then(|p| p.heading.as_ref().zip(p.id.as_ref())) {
        parts.push(if place.kind == "heading" {
            format!("#{id}")
        } else {
            format!("{text} #{id}")
        });
    }
    if let Some(arm) = &place.arm {
        parts.push(format!("{arm} arm"));
    }
    let mut phrase = None;
    for through in &place.through {
        if let SearchThrough::Phrase(key) = through {
            phrase.get_or_insert(key);
            if place.kind == "phrase" {
                parts.push(format!("phrase {key}"));
            } else {
                parts.push(format!("through phrase {key}"));
            }
        }
    }
    for through in &place.through {
        if let SearchThrough::Title(title) = through {
            parts.push(format!("through {title}'s title"));
        }
    }
    for through in &place.through {
        if let SearchThrough::Code(address) = through {
            parts.push(format!("through {address}"));
            if place.end_line.is_some() {
                parts.push("at the first line it shows".to_owned());
            }
        }
    }
    if let (true, Some(key)) = (place.kind == "phrase", phrase) {
        let uses = place.pages_total;
        let places = if uses == 1 { "place" } else { "places" };
        parts.push(format!(
            "{uses} {places} use it: `ascribe refs phrase:{key}`"
        ));
    }
    if !place.builds.is_empty() {
        let builds = if place.builds.len() == 1 {
            "build"
        } else {
            "builds"
        };
        parts.push(format!("in {builds} {}", place.builds.join(", ")));
    }
    if place.shared && !place.pages.is_empty() {
        parts.push(pages(place, searched));
    }
    parts
}

/// The pages that show a place: the first few, each with the heading it's
/// under and its builds when they aren't all the place's, then how many
/// more and the command that lists them.
fn pages(place: &SearchPlace, searched: &[String]) -> String {
    let count = place.pages_total;
    let noun = if count == 1 { "page" } else { "pages" };
    let named: Vec<String> = place
        .pages
        .iter()
        .map(|p| page(place, p, searched))
        .collect();
    let mut text = format!("on {count} {noun}: {}", named.join(", "));
    if count > place.pages.len() {
        text.push_str(&format!(", and {} more", count - place.pages.len()));
        if let Some(refs) = &place.refs_command {
            text.push_str(&format!(": `{refs}`"));
        }
    }
    text
}

fn page(place: &SearchPlace, shown: &SearchPage, searched: &[String]) -> String {
    let mut text = shown.page.clone();
    if let Some(id) = &shown.id {
        text.push_str(&format!(" #{id}"));
    }
    // A place in every build searched names none.
    let builds = if place.builds.is_empty() {
        searched
    } else {
        &place.builds
    };
    if shown.builds != builds {
        let builds = if shown.builds.len() == 1 {
            "build"
        } else {
            "builds"
        };
        text.push_str(&format!(" (in {builds} {})", shown.builds.join(", ")));
    }
    text
}

/// The block's text, cut to about [`WIDTH`] characters around the match's
/// first character at word boundaries, with `…` where it's cut.
fn excerpt(place: &SearchPlace) -> String {
    ascribe_query::excerpt(&place.text, place.matched, WIDTH).0
}
