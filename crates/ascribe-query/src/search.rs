//! Where a project's pages say something, as their readers read it: each
//! place a line of the source to edit (`ascribe_resolve::reading`), found in
//! every page each build publishes and listed once however many pages or
//! builds show it.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::{Arc, Mutex};

use ascribe_check::prompt::shell_word;
use ascribe_check::{Project, Scope, select_builds};
use ascribe_core::RelPath;
use ascribe_core::{LineIndex, WideEncoding};
use ascribe_model::{Build, SearchRank};
use ascribe_resolve::build::SharedTargets;
use ascribe_resolve::reading::{self, At, In, Nothing, Query, ReadBlock, Reading, Through};
use ascribe_resolve::{AstroRouter, Usable};
use serde::Serialize;

use crate::lines::project_path;
use crate::rank::{self, Term};
use crate::{ASCRIBE_VERSION, QueryError};

/// The version of `ascribe search`'s JSON schema. 2 since it ranks by
/// relevance by default, and `places` is empty unless the order is `path`
/// (decision #1465).
pub const SEARCH_SCHEMA_VERSION: u32 = 2;

/// The order `ascribe search` lists what it finds in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Order {
    /// Sections, best first: any of the query's words is a match.
    #[default]
    Relevance,
    /// Places, in a fixed order: titles, then headings, then the rest,
    /// each in path order; a place needs every word in one block.
    Path,
}

/// What `ascribe search` is asked.
#[derive(Clone, Copy, Debug)]
pub struct Search<'a> {
    /// The query, as given.
    pub query: &'a str,
    /// The builds to search; every build when none is named.
    pub builds: &'a [String],
    /// The folders and pages to keep to, from the project root; every page
    /// when `None`.
    pub scope: Option<&'a Scope>,
    /// The content type to keep to.
    pub page_type: Option<&'a str>,
    /// Whether case is matched as written.
    pub case: bool,
    /// Whether a word or a phrase matches only where it isn't inside a
    /// longer word.
    pub word: bool,
    /// Whether to list the pages and how many places each shows, instead
    /// of the places.
    pub summary: bool,
    /// The most sections, or in path order places, or with `summary`,
    /// pages, to give.
    pub limit: usize,
    /// The order to list them in.
    pub order: Order,
    /// In `relevance` order, whether to leave out the sections that are
    /// [`SearchSection::folded`], as the text does, so that they don't count
    /// toward `limit` (#1559).
    pub fold: bool,
}

/// How many sections of one page are listed before the rest are
/// [`SearchSection::folded`] (#1559).
pub const PAGE_SECTIONS: usize = 3;

/// What `ascribe search <QUERY>` answers: what `--format json` writes.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Searched {
    /// The version of this schema. It changes only when a field is removed
    /// or changes meaning.
    pub schema_version: u32,
    /// The release of Ascribe that wrote it, as `0.4.5`.
    pub ascribe_version: &'static str,
    /// The query, as given.
    pub query: String,
    /// The builds searched, in the content model's order.
    pub builds: Vec<String>,
    /// The order of what's listed: `relevance`, `sections` best first, or
    /// `path`, `places` in a fixed order. A search asked for relevance
    /// that finds no section is in `path` order, with what that says.
    pub order: Order,
    /// In `relevance` order, the sections that have any of the words a
    /// match needs, best first, then, with a `score` of 0 and in path
    /// order, those where path order's matching finds a block; at most
    /// `shown` of them. Empty in `path` order, and with `--summary`.
    pub sections: Vec<SearchSection>,
    /// In `path` order, the places, at most `shown` of them: titles, then
    /// headings, then the rest; in each, the places written in pages, then
    /// those in fragments and code files, each in path order and in order
    /// within a file. Empty in `relevance` order, and with `--summary`.
    pub places: Vec<SearchPlace>,
    /// With `--summary`, in place of the sections or places: each page that
    /// shows a place and how many it shows; in `relevance` order, the pages
    /// in the order of their best section, and in `path` order most places
    /// first, then in path order; at most `shown` of them. `null` without
    /// it.
    pub pages: Option<Vec<PageCount>>,
    /// How many pages show a section, or in `path` order, a place.
    pub pages_matched: usize,
    /// How many sections match, or in `path` order, places.
    pub total: usize,
    /// How many sections are listed, or in `path` order, places, or with
    /// `--summary`, pages.
    pub shown: usize,
    /// Whether the list was cut: `shown` is less than `total`, or with
    /// `--summary`, than `pages_matched`. When the text leaves out the
    /// folded sections, whether one it doesn't leave out was cut.
    pub truncated: bool,
    /// The command that lists them all, when the list was cut.
    pub next_command: Option<String>,
    /// When nothing matched, the first places the source writes the words
    /// as given, at most three, though no build searched publishes them
    /// there; empty when something matched, or when the words aren't
    /// written.
    pub source_places: Vec<SourcePlace>,
    /// When nothing matched, the builds that weren't searched that publish
    /// the words, in the content model's order; empty otherwise.
    pub not_searched_builds: Vec<String>,
    /// The query's stop words, as written: common English words, such as
    /// `how`, `do`, and `the`, that a place or a section doesn't need to
    /// have, though a section that has them ranks higher. Empty when every
    /// word is one, since then a match needs them all.
    pub stop_words: Vec<String>,
    /// When nothing matched and a place needs two or more words or
    /// phrases, the places that have some of them, at most 10: those that
    /// have the most first, then those with the most stop words, then in
    /// the order of `places`. Each is a place as in `places`, its `match`
    /// covering the words it has, with how many it `has` and what it
    /// `lacks`. Empty when something matched.
    pub partial_places: Vec<PartialPlace>,
    /// In `relevance` order, the query's words that no section has and
    /// that were read as typos, each with the words searched for in its
    /// place, in the query's order; empty in `path` order.
    pub corrected: Vec<Corrected>,
    /// When nothing matched, what the source says: `None` when something
    /// did.
    #[serde(skip)]
    pub nothing: Option<Nothing>,
    /// Whether relevance was asked for and found no section, so the
    /// answer is in path order.
    #[serde(skip)]
    pub unranked: bool,
    /// How many of the `total` the list could give with no limit: in
    /// `relevance` order, when the folded sections are left out, those not
    /// folded; otherwise `total`.
    #[serde(skip)]
    pub listable: usize,
    /// In relevance order, the matching sections on pages of a type that
    /// comes after the others: how many of the `total`, and their types,
    /// in the order they first come (decision #1568).
    #[serde(skip)]
    pub after: AfterCount,
}

/// How many matching sections are on pages of a type that comes after the
/// others, and their types (decision #1568).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct AfterCount {
    /// How many sections.
    pub sections: usize,
    /// Their types, in the order they first come.
    pub types: Vec<String>,
}

/// A word of the query that no section has, read as a typo.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Corrected {
    /// The word, as the query writes it.
    pub word: String,
    /// The words searched for in its place, as the pages first write them:
    /// at most three, those in the most sections first, each within one
    /// edit of it, or two from eight characters.
    pub read_as: Vec<String>,
}

/// A section that matches: a page's text under one heading, or before its
/// first heading.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct SearchSection {
    /// The page's file, from the project root, as `ascribe check` reports
    /// it.
    pub file: String,
    /// The line of the section's heading, from 1, in the file it's written
    /// in, which is `file` unless a fragment writes it; for the text before
    /// the first heading, the title's line.
    pub line: u32,
    /// The page's content path.
    pub page: String,
    /// The heading's id on the page, or `null` for the text before the
    /// first heading.
    pub id: Option<String>,
    /// The section as `ascribe resolve` reads it: `file#id`, or `file` for
    /// the text before the first heading.
    pub address: String,
    /// The page's title, as a reader reads it.
    pub title: Option<String>,
    /// The section's heading, as a reader reads it; `null` for the text
    /// before the first heading.
    pub heading: Option<String>,
    /// The headings the section is under, outermost first, as a reader
    /// reads them: those between the page's title and its own heading. A
    /// heading that opens the page with every other under it names the page
    /// as its title does, and isn't one of them (decision #1602).
    pub parents: Vec<String>,
    /// The page's description: the field its type marks `role =
    /// "description"`.
    pub description: Option<String>,
    /// How well it matches: higher is better. It orders the sections of
    /// one search, and means nothing beside another's.
    pub score: f64,
    /// The query's words and phrases it has, as the query writes them, a
    /// phrase in its quotes, its stop words included, in the query's order.
    pub has: Vec<String>,
    /// The words and phrases a match needs that it lacks, in the query's
    /// order.
    pub lacks: Vec<String>,
    /// The places in its text that have a word a match needs, in the
    /// order of the page, at most three, each a place as in `places`: not
    /// its title, description, or heading, which the section names. A
    /// section that matches through those alone has none.
    pub places: Vec<SearchPlace>,
    /// How many places in its text have a word a match needs.
    pub places_total: usize,
    /// The builds that publish it, in the content model's order.
    pub builds: Vec<String>,
    /// The type of its page (decision #1568).
    #[serde(rename = "type")]
    pub page_type: Option<String>,
    /// Whether its page's type sets `search = "after"`, so it comes after
    /// every section of the types that don't (decision #1568).
    #[serde(skip)]
    pub after: bool,
    /// Whether the text leaves it out: its page has three sections before
    /// it in this order. The text lists a page's first three sections, and
    /// after the third, how many more the page has (#1559).
    pub folded: bool,
    /// How many sections of its page match.
    #[serde(skip)]
    pub page_sections: usize,
    /// For the last section of its page the text lists, when the page has
    /// more, the command that lists them all; set by the command.
    #[serde(skip)]
    pub page_command: Option<String>,
}

/// How many places that have some of the words it lists.
const PARTIAL: usize = 10;

/// How many places [`Nothing::Unpublished`] names.
const WRITTEN: usize = 3;

/// How many of the pages that show a place it names.
const PAGES: usize = 3;

/// How many places a section names.
const SECTION_PLACES: usize = 3;

/// How many characters of a block's text a place gives, around the match:
/// a code block or a table row is one block, and can be thousands.
const EXCERPT: usize = 240;

/// A place a query matches: a line of the source to edit.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct SearchPlace {
    /// The file, from the project root, as `ascribe check` reports it: a
    /// page, a fragment, a snippet's code file, or `ascribe.toml` for a
    /// phrase.
    pub file: String,
    /// The line, from 1.
    pub line: u32,
    /// The column of the match's first character, from 1, in Unicode
    /// characters.
    pub column: u32,
    /// For a snippet's code that can't be lined up with its file, the last
    /// line the snippet shows: the place is its lines, from `line`, and
    /// not the line the match is on. `null` for every other place.
    pub end_line: Option<u32>,
    /// What it is: `title`, `description`, `heading`, `text`, `table`,
    /// `code`, or `phrase`, a phrase's value at its line in `ascribe.toml`.
    #[serde(rename = "in")]
    pub kind: &'static str,
    /// The block's text as a reader reads it, or for a phrase, its value:
    /// whole when it's at most 240 characters, and otherwise cut to about
    /// that many around the match's first character, at words, with `…`
    /// where it's cut. `line` and `column` say where to read the rest.
    pub text: String,
    /// Where the match is in `text`: its first character and the one after
    /// its last, in Unicode characters; when `text` is cut before the
    /// match's last character, the end ends where it's cut, before the `…`.
    #[serde(rename = "match")]
    pub matched: [usize; 2],
    /// What the match reads through that the line doesn't spell, in order.
    pub through: Vec<SearchThrough>,
    /// The arm of a group the block is written in, as its attributes are
    /// written (`deployment=cloud`), or else its title.
    pub arm: Option<String>,
    /// The pages that show it, in path order, at most three.
    pub pages: Vec<SearchPage>,
    /// How many pages show it; for a phrase, how many places in the source
    /// use it.
    pub pages_total: usize,
    /// The `ascribe refs` command that lists where it's used, for a phrase,
    /// and for a fragment's place when `pages` was cut.
    pub refs_command: Option<String>,
    /// Whether it's written where other pages can show it too: in a
    /// fragment, or in a snippet's code file.
    #[serde(skip)]
    pub shared: bool,
    /// The builds it's in, when it isn't in every build searched.
    #[serde(skip)]
    pub builds: Vec<String>,
}

/// A place that has some of the words and phrases a place needs, not all
/// of them.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct PartialPlace {
    /// The place, as in `places`.
    #[serde(flatten)]
    pub place: SearchPlace,
    /// How many of the words and phrases a place needs it has.
    pub has: usize,
    /// The words and phrases it lacks, as the query writes them, a phrase
    /// in its quotes, in the query's order.
    pub lacks: Vec<String>,
}

/// What a match reads through that its line doesn't spell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum SearchThrough {
    /// A phrase's value, by its key.
    Phrase(String),
    /// The title of a page a link with no text takes, or the text of the
    /// heading it names: `page.md` or `page.md#id`.
    Title(String),
    /// A snippet's code: its address, as written (`code:app.py#main`).
    Code(String),
}

/// A page that shows a place.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct SearchPage {
    /// The page's content path.
    pub page: String,
    /// Its title, as a reader reads it in the first build searched that
    /// publishes the page.
    pub title: Option<String>,
    /// The heading the place is under there, as a reader reads it; for a
    /// heading, the heading itself.
    pub heading: Option<String>,
    /// That heading's id.
    pub id: Option<String>,
    /// The builds that show it there, in the content model's order.
    pub builds: Vec<String>,
}

/// A page and how many places it shows: what `--summary` lists.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct PageCount {
    /// The page, from the project root.
    pub page: String,
    /// How many places it shows.
    pub places: usize,
    /// Its type, in relevance order (decision #1568).
    #[serde(skip)]
    pub page_type: Option<String>,
    /// Whether its type comes after the others in relevance order, so the
    /// text marks where such pages start (decision #1568).
    #[serde(skip)]
    pub after: bool,
}

/// A place the source writes words no build searched publishes.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct SourcePlace {
    /// The file, from the project root.
    pub file: String,
    /// The line, from 1.
    pub line: u32,
}

/// Each build's readings of its pages, made when a search first asks for
/// the build and kept, so a second search is the scan alone. A project
/// kept loaded keeps them with it, and drops them with it.
#[derive(Debug, Default)]
pub struct Readings {
    builds: Mutex<HashMap<String, Arc<[Read]>>>,
}

/// A page's reading, with what a search keeps to.
#[derive(Debug)]
struct Read {
    reading: Reading,
    /// The page's content path in the project's index.
    path: Option<RelPath>,
    /// The page's content type.
    page_type: Option<String>,
    /// Whether its type's pages come after the others' in relevance order
    /// (`[types.<name>] search = "after"`, decision #1568).
    after: bool,
}

impl Readings {
    /// The readings of every page `build` publishes, made the first time.
    fn of(&self, index: &ascribe_resolve::Project, build: &Build) -> Arc<[Read]> {
        let mut builds = match self.builds.lock() {
            Ok(builds) => builds,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(kept) = builds.get(&build.name) {
            return Arc::clone(kept);
        }
        // An older line's addresses are under its folder, as its output's are.
        let lined = index.for_build(build);
        let lined = lined.as_ref();
        let pages: Vec<&RelPath> = lined
            .pages()
            .filter(|page| lined.dropped(&page.path, build).is_none())
            .map(|page| &page.path)
            .collect();
        // The pages are read a few at a time on each core, each run with a
        // resolver of its own, and each page as soon as it's resolved:
        // neither the build's resolved pages nor a resolver's are all kept
        // at once. A resolver works out a page the same way whatever else
        // it has resolved, so the readings are the same, in path order.
        let shared = SharedTargets::default();
        let read: Arc<[Read]> = ascribe_core::parallel::map_runs(&pages, PAGES_A_RUN, |run| {
            read_pages(index, lined, build, &shared, run)
        })
        .into();
        builds.insert(build.name.clone(), Arc::clone(&read));
        read
    }

    /// The builds read so far, by name, in no order.
    pub fn kept(&self) -> Vec<String> {
        match self.builds.lock() {
            Ok(builds) => builds.keys().cloned().collect(),
            Err(poisoned) => poisoned.into_inner().keys().cloned().collect(),
        }
    }
}

/// How many pages a resolver reads before the next run starts afresh: few
/// enough that what it keeps of the pages it has resolved stays small, and
/// enough that it seldom works out the pages they link to again.
const PAGES_A_RUN: usize = 16;

/// The readings of `pages`, in order: the pages of `build` as `lined`, the
/// project as the build routes it, resolves them, each with what `index`
/// says of it.
fn read_pages(
    index: &ascribe_resolve::Project,
    lined: &ascribe_resolve::Project,
    build: &Build,
    shared: &SharedTargets,
    pages: &[&RelPath],
) -> Vec<Read> {
    let router = AstroRouter::from_consumer(&lined.model().consumer);
    let resolver = lined.resolver_sharing(build, &router, shared);
    pages
        .iter()
        .filter_map(|path| resolver.page(path))
        .map(|page| {
            let content_type = lined
                .file_by_id(page.file)
                .and_then(|file| file.content_type(lined.model()));
            Read {
                reading: Reading::of(lined, &page),
                path: index.path_of(page.file).cloned(),
                page_type: content_type.map(|t| t.name.clone()),
                after: content_type.is_some_and(|t| t.search == SearchRank::After),
            }
        })
        .collect()
}

/// The places in `project` that `asked` matches, at most as many as it
/// asks for, and when there are none, what the source says. `index` is the
/// project's source index, and `readings` the readings of its builds made
/// so far, which it adds to.
///
/// # Errors
///
/// The query can't be read, a build isn't one of the model's, or a type
/// isn't one of its types.
pub fn search(
    project: &Project,
    index: &ascribe_resolve::Project,
    readings: &Readings,
    asked: &Search<'_>,
) -> Result<Searched, QueryError> {
    let parsed = Query::parse(asked.query)?
        .matching_case(asked.case)
        .whole_words(asked.word);
    let builds = select_builds(project, asked.builds)?;
    if let Some(name) = asked.page_type {
        known_type(project, name)?;
    }
    let read: Vec<Arc<[Read]>> = builds.iter().map(|b| readings.of(index, b)).collect();
    let names: Vec<String> = builds.iter().map(|b| b.name.clone()).collect();
    if asked.order == Order::Relevance
        && let Some(ranked) = ranked(project, index, &read, &names, &parsed, asked)
    {
        return Ok(ranked);
    }
    let found = reading::find(index, kept(index, &read, asked), &parsed);
    let nothing = found
        .places
        .is_empty()
        .then(|| nothing(project, index, readings, &builds, &parsed, asked));
    // Each page's title, as the first build that publishes it reads it.
    let mut titles: HashMap<&RelPath, &str> = HashMap::new();
    for page in read.iter().flat_map(|r| r.iter()).map(|r| &r.reading) {
        if let Some(title) = page.blocks.iter().find(|b| b.kind == In::Title) {
            titles.entry(&page.page).or_insert(&title.text);
        }
    }
    let model_lines = LineIndex::new(project.model_text());
    let partial_places = if found.places.is_empty() {
        reading::closest(index, kept(index, &read, asked), &parsed)
            .iter()
            .take(PARTIAL.min(asked.limit))
            .map(|closest| PartialPlace {
                place: place_of(index, &model_lines, &titles, names.len(), &closest.place),
                has: closest.has,
                lacks: closest.lacks.clone(),
            })
            .collect()
    } else {
        Vec::new()
    };
    let limit = if asked.summary { 0 } else { asked.limit };
    let places: Vec<SearchPlace> = found
        .places
        .iter()
        .take(limit)
        .map(|place| place_of(index, &model_lines, &titles, names.len(), place))
        .collect();
    let mut by_page: Vec<PageCount> = Vec::new();
    for shown in found.places.iter().flat_map(|p| &p.shown) {
        let page = project_path(index, &shown.page);
        match by_page.iter_mut().find(|p| p.page == page) {
            Some(count) => count.places += 1,
            None => by_page.push(PageCount {
                page,
                places: 1,
                page_type: None,
                after: false,
            }),
        }
    }
    by_page.sort_by(|a, b| b.places.cmp(&a.places).then_with(|| a.page.cmp(&b.page)));
    let (shown, all, pages) = if asked.summary {
        let all = by_page.len();
        by_page.truncate(asked.limit);
        (by_page.len(), all, Some(by_page))
    } else {
        (places.len(), found.places.len(), None)
    };
    let (source_places, not_searched_builds) = match &nothing {
        Some(Nothing::Unpublished { written, .. }) => (
            written
                .iter()
                .map(|(file, line)| SourcePlace {
                    file: file.clone(),
                    line: *line,
                })
                .collect(),
            Vec::new(),
        ),
        Some(Nothing::OtherBuilds(builds)) => (Vec::new(), builds.clone()),
        Some(Nothing::Unwritten) | None => (Vec::new(), Vec::new()),
    };
    Ok(Searched {
        schema_version: SEARCH_SCHEMA_VERSION,
        ascribe_version: ASCRIBE_VERSION,
        query: asked.query.to_owned(),
        builds: names,
        order: Order::Path,
        sections: Vec::new(),
        places,
        pages,
        pages_matched: found.pages,
        total: found.places.len(),
        shown,
        truncated: shown < all,
        next_command: None,
        source_places,
        not_searched_builds,
        stop_words: parsed.stop_words(),
        partial_places,
        corrected: Vec::new(),
        nothing,
        unranked: asked.order == Order::Relevance,
        listable: found.places.len(),
        after: AfterCount::default(),
    })
}

/// A section of a page, as ranking reads it.
struct Section<'r> {
    /// The reading it was first read in.
    reading: &'r Reading,
    /// The page's content type.
    page_type: Option<&'r str>,
    /// Whether its page's type comes after the others (decision #1568).
    after: bool,
    /// The heading's id, or `None` before the first heading.
    id: Option<&'r str>,
    /// The heading's block.
    heading: Option<&'r ReadBlock>,
    /// The headings it's under, outermost first ([`parents`]).
    parents: Vec<&'r ReadBlock>,
    /// The blocks whose places it names: the page's title and description
    /// for the text before the first heading, then its heading and the
    /// rest.
    blocks: Vec<&'r ReadBlock>,
    /// The builds that publish it, in the order searched.
    builds: Vec<String>,
}

/// A section of a page as one reading of it reads it, before it's known
/// whether another build's reading read it first: its fields' words,
/// numbered by the run's [`rank::Vocabulary`], and their texts.
struct SectionRead<'r> {
    section: Section<'r>,
    /// Whether it has no heading and no text, so it isn't a section,
    /// though it still says another build publishes the section it is.
    empty: bool,
    fields: rank::Fields<Vec<u32>>,
    texts: rank::Fields<Vec<&'r str>>,
}

/// How many characters of text a page has past which it's long, and each of
/// its sections also scores the headings it's under and the opening of its
/// subject (decision #1584).
pub const LONG_PAGE: usize = 20_000;

/// How many words of its subject's opening a section on a long page scores.
pub const OPENING_WORDS: usize = 40;

/// How many readings a core reads the words of before it takes the next.
const READINGS_A_RUN: usize = 32;

/// The sections of the pages `asked` keeps to, each read once however
/// many builds publish it, and the index that ranks them. The pages' words
/// are read on every core, a few pages at a time, and the sections are
/// added in the readings' order.
fn sections<'r>(
    index: &'r ascribe_resolve::Project,
    read: &'r [Arc<[Read]>],
    asked: &'r Search<'_>,
    case: bool,
) -> (Vec<Section<'r>>, rank::Index<'r>) {
    let readings: Vec<&'r Read> = kept_reads(index, read, asked).collect();
    let runs = ascribe_core::parallel::map_runs(&readings, READINGS_A_RUN, |run| {
        let mut vocabulary = rank::Vocabulary::default();
        let read: Vec<SectionRead<'r>> = run
            .iter()
            .flat_map(|reading| page_sections(reading, case, &mut vocabulary))
            .collect();
        vec![(vocabulary, read)]
    });
    let mut sections: Vec<Section<'r>> = Vec::new();
    let mut ranking = rank::Index::new();
    let mut known: HashMap<(&RelPath, Option<&str>), usize> = HashMap::new();
    for (vocabulary, read) in runs {
        let numbers = ranking.absorb(&vocabulary);
        let renumber = |words: Vec<u32>| -> Vec<u32> {
            words
                .into_iter()
                .filter_map(|n| numbers.get(n as usize).copied())
                .collect()
        };
        for SectionRead {
            section,
            empty,
            fields,
            texts,
        } in read
        {
            let key = (&section.reading.page, section.id);
            if let Some(&i) = known.get(&key) {
                if let Some(first) = sections.get_mut(i)
                    && !first.builds.contains(&section.reading.build)
                {
                    first.builds.push(section.reading.build.clone());
                }
                continue;
            }
            // Nothing under no heading: no section.
            if empty {
                continue;
            }
            ranking.add(fields.map(&renumber), texts);
            known.insert(key, sections.len());
            sections.push(section);
        }
    }
    (sections, ranking)
}

/// The sections of one reading of a page, with their words numbered in
/// `vocabulary`. On a long page, each section also has the headings it's
/// under and the opening of its subject ([`long_page_fields`]).
fn page_sections<'r>(
    read: &'r Read,
    case: bool,
    vocabulary: &mut rank::Vocabulary,
) -> Vec<SectionRead<'r>> {
    let reading = &read.reading;
    let of = |kind: In| reading.blocks.iter().find(|b| b.kind == kind);
    let (title, description) = (of(In::Title), of(In::Description));
    let title_words = title
        .map(|b| vocabulary.words(&b.text, case))
        .unwrap_or_default();
    let description_words = description
        .map(|b| vocabulary.words(&b.text, case))
        .unwrap_or_default();
    let mut here: Vec<Section<'r>> = Vec::new();
    let mut text: Vec<Vec<u32>> = Vec::new();
    let mut texts: Vec<Vec<&'r str>> = Vec::new();
    // The characters of the page's text, past its title, description, and
    // headings.
    let mut length = 0;
    for block in reading
        .blocks
        .iter()
        .filter(|b| b.kind.searched() && !matches!(b.kind, In::Title | In::Description))
    {
        let id = block.under.as_ref().map(|u| u.id.as_str());
        if here.last().is_none_or(|s| s.id != id) {
            let opening = id.is_none();
            here.push(Section {
                reading,
                page_type: read.page_type.as_deref(),
                after: read.after,
                id,
                heading: None,
                parents: Vec::new(),
                blocks: [title, description]
                    .into_iter()
                    .flatten()
                    .filter(|_| opening)
                    .collect(),
                builds: vec![reading.build.clone()],
            });
            text.push(Vec::new());
            texts.push(Vec::new());
        }
        let (Some(section), Some(words), Some(blocks)) =
            (here.last_mut(), text.last_mut(), texts.last_mut())
        else {
            continue;
        };
        if block.kind == In::Heading && section.heading.is_none() {
            section.heading = Some(block);
        } else {
            length += block.text.chars().count();
            words.extend(vocabulary.words(&block.text, case));
            blocks.push(block.text.as_str());
        }
        section.blocks.push(block);
    }
    let above = parents(&here);
    for (section, above) in here.iter_mut().zip(above) {
        section.parents = above;
    }
    let mut long = if length > LONG_PAGE {
        long_page_fields(&here, &texts, case, vocabulary)
    } else {
        Vec::new()
    }
    .into_iter();
    let page_texts =
        [title, description].map(|b| b.map(|b| vec![b.text.as_str()]).unwrap_or_default());
    let mut out = Vec::new();
    for ((section, text), body) in here.into_iter().zip(text).zip(texts) {
        let empty = section.heading.is_none() && text.is_empty();
        let heading = section
            .heading
            .map(|b| vocabulary.words(&b.text, case))
            .unwrap_or_default();
        let [title_text, description_text] = page_texts.clone();
        let heading_text = section
            .heading
            .map(|b| vec![b.text.as_str()])
            .unwrap_or_default();
        let LongFields {
            parents,
            parents_text,
            opening,
            opening_text,
        } = long.next().unwrap_or_default();
        out.push(SectionRead {
            section,
            empty,
            fields: [
                title_words.clone(),
                description_words.clone(),
                heading,
                text,
                parents,
                opening,
            ],
            texts: [
                title_text,
                description_text,
                heading_text,
                body,
                parents_text,
                opening_text,
            ],
        });
    }
    out
}

/// The two fields a section of a long page scores that a section of any
/// other page has empty: the headings it's under, and its subject's opening.
#[derive(Default)]
struct LongFields<'r> {
    parents: Vec<u32>,
    parents_text: Vec<&'r str>,
    opening: Vec<u32>,
    opening_text: Vec<&'r str>,
}

/// For each of a page's sections, in order, the sections whose headings
/// it's under, outermost first, by place. A section under no heading, or
/// under none but its own, has none. A heading that opens the page and that
/// every other is under, as a file's one H1 is, names the page as a title
/// does, and isn't one of them (decisions #1584 and #1602).
fn parent_places(sections: &[Section<'_>]) -> Vec<Vec<usize>> {
    let level = |section: &Section<'_>| {
        section
            .heading
            .and_then(|h| h.under.as_ref())
            .map(|u| u.level)
    };
    let levels: Vec<Option<u8>> = sections.iter().map(level).collect();
    // The heading that names the page: the first, when no other is at its
    // level or above it.
    let named = levels.iter().position(Option::is_some).filter(|&first| {
        let top = levels.get(first).copied().flatten();
        levels
            .iter()
            .enumerate()
            .all(|(i, l)| i == first || l.is_none() || *l > top)
    });
    // The sections whose headings the one being read is under, by place.
    let mut above: Vec<(u8, usize)> = Vec::new();
    let mut out = Vec::with_capacity(sections.len());
    for (i, level) in levels.iter().enumerate() {
        let Some(level) = *level else {
            out.push(Vec::new());
            continue;
        };
        if Some(i) == named {
            out.push(Vec::new());
            continue;
        }
        while above.last().is_some_and(|(l, _)| *l >= level) {
            above.pop();
        }
        out.push(above.iter().map(|&(_, at)| at).collect());
        above.push((level, i));
    }
    out
}

/// The heading blocks of the sections [`parent_places`] finds each section
/// under.
fn parents<'r>(sections: &[Section<'r>]) -> Vec<Vec<&'r ReadBlock>> {
    parent_places(sections)
        .into_iter()
        .map(|places| {
            places
                .into_iter()
                .filter_map(|at| sections.get(at).and_then(|s| s.heading))
                .collect()
        })
        .collect()
}

/// For each of a long page's sections, in order, the headings it's under,
/// outermost first ([`parent_places`]), and the first [`OPENING_WORDS`]
/// words of the text under the outermost of them: the subject the section
/// is part of (decision #1584).
fn long_page_fields<'r>(
    sections: &[Section<'r>],
    texts: &[Vec<&'r str>],
    case: bool,
    vocabulary: &mut rank::Vocabulary,
) -> Vec<LongFields<'r>> {
    let mut out = Vec::with_capacity(sections.len());
    for places in parent_places(sections) {
        let mut fields = LongFields::default();
        for &at in &places {
            if let Some(parent) = sections.get(at).and_then(|s| s.heading) {
                fields.parents.extend(vocabulary.words(&parent.text, case));
                fields.parents_text.push(parent.text.as_str());
            }
        }
        if let Some(body) = places.first().and_then(|&at| texts.get(at)) {
            let mut left = OPENING_WORDS;
            for text in body {
                if left == 0 {
                    break;
                }
                let tokens = rank::tokens(text, case);
                let part = match tokens.get(left) {
                    Some(next) => &text[..next.range.start],
                    None => text,
                };
                left -= tokens.len().min(left);
                fields.opening.extend(vocabulary.words(part, case));
                fields.opening_text.push(part);
            }
        }
        out.push(fields);
    }
    out
}

/// The sections `parsed` matches, best first, as the command gives them;
/// `None` when none has a word a match needs, and path order finds none.
fn ranked(
    project: &Project,
    index: &ascribe_resolve::Project,
    read: &[Arc<[Read]>],
    names: &[String],
    parsed: &Query,
    asked: &Search<'_>,
) -> Option<Searched> {
    let case = parsed.case();
    let mut terms = rank::terms(&parsed.words(), case, asked.word);
    let (sections, mut ranking) = sections(index, read, asked, case);
    rank::synonyms(&mut terms, &index.model().search.synonyms, case);
    ranking.correct(&mut terms, case);
    let scored = ranking.score(&terms);
    let scored = ordered(&sections, &ranking, scored, &terms, parsed, asked.word);
    if scored.is_empty() {
        return None;
    }
    let mut titles: HashMap<&RelPath, &str> = HashMap::new();
    for section in &sections {
        if let Some(title) = section.reading.blocks.iter().find(|b| b.kind == In::Title) {
            titles.entry(&section.reading.page).or_insert(&title.text);
        }
    }
    let model_lines = LineIndex::new(project.model_text());
    let mut pages: Vec<PageCount> = Vec::new();
    let mut listed = Vec::new();
    let limit = if asked.summary { 0 } else { asked.limit };
    // Each section's places, worked out on every core: every section's
    // count, though only the first few are listed.
    let places = ascribe_core::parallel::map_runs(&scored, SECTIONS_A_RUN, |run| {
        run.iter()
            .map(|scored| {
                sections
                    .get(scored.section)
                    .map(|section| section_places(section, &terms, parsed, case))
                    .unwrap_or_default()
            })
            .collect()
    });
    let (folds, unfolded) = folds(&scored, &sections);
    let listable = if asked.fold { unfolded } else { scored.len() };
    let after = after_count(&scored, &sections);
    let mut counted = 0;
    let mut unshown = false;
    let mut page_at: HashMap<String, usize> = HashMap::new();
    for ((scored, matched), (folded, of_page)) in scored.iter().zip(places).zip(folds) {
        let Some(section) = sections.get(scored.section) else {
            continue;
        };
        let page = project_path(index, &section.reading.page);
        match page_at.get(&page).and_then(|&i| pages.get_mut(i)) {
            Some(count) => count.places += matched.len(),
            None => {
                page_at.insert(page.clone(), pages.len());
                pages.push(PageCount {
                    page: page.clone(),
                    places: matched.len(),
                    page_type: section.page_type.map(str::to_owned),
                    after: section.after,
                });
            }
        }
        if asked.fold && folded {
            continue;
        }
        if counted >= limit {
            unshown = true;
            continue;
        }
        counted += 1;
        let place = |block: &ReadBlock, range: Range<usize>| {
            let mut place = reading::place_in(index, section.reading, block, range);
            place.builds.clone_from(&section.builds);
            if let Some(shown) = place.shown.first_mut() {
                shown.builds.clone_from(&section.builds);
            }
            let mut place = place_of(index, &model_lines, &titles, names.len(), &place);
            // The section names its builds.
            place.builds.clear();
            place
        };
        let anchor = section.heading.or_else(|| section.blocks.first().copied());
        let line = anchor.map_or(1, |b| place(b, 0..0).line);
        let written = |t: &Term| t.written.clone();
        listed.push(SearchSection {
            address: match section.id {
                Some(id) => format!("{page}#{id}"),
                None => page.clone(),
            },
            file: page,
            line,
            page: section.reading.page.to_string(),
            id: section.id.map(str::to_owned),
            title: titles.get(&section.reading.page).map(|t| (*t).to_owned()),
            heading: section.heading.map(|b| b.text.clone()),
            parents: section.parents.iter().map(|b| b.text.clone()).collect(),
            description: section
                .reading
                .blocks
                .iter()
                .find(|b| b.kind == In::Description)
                .map(|b| b.text.clone()),
            score: (scored.score * 100.0).round() / 100.0,
            has: terms
                .iter()
                .zip(&scored.has)
                .filter(|(_, has)| **has)
                .map(|(t, _)| written(t))
                .collect(),
            lacks: terms
                .iter()
                .zip(&scored.has)
                .filter(|(t, has)| t.needed && !**has)
                .map(|(t, _)| written(t))
                .collect(),
            places_total: matched.len(),
            places: best_places(&matched)
                .into_iter()
                .map(|i| place(matched[i].0, matched[i].1.clone()))
                .collect(),
            builds: section.builds.clone(),
            page_type: section.page_type.map(str::to_owned),
            after: section.after,
            folded,
            page_sections: of_page,
            page_command: None,
        });
    }
    let pages_matched = pages.len();
    let (shown, truncated, pages) = if asked.summary {
        pages.truncate(asked.limit);
        (pages.len(), pages.len() < pages_matched, Some(pages))
    } else {
        // A folded section isn't cut: the line after its page's third
        // says how to list it.
        (listed.len(), unshown, None)
    };
    Some(Searched {
        schema_version: SEARCH_SCHEMA_VERSION,
        ascribe_version: ASCRIBE_VERSION,
        query: asked.query.to_owned(),
        builds: names.to_vec(),
        order: Order::Relevance,
        sections: listed,
        places: Vec::new(),
        pages,
        pages_matched,
        total: scored.len(),
        shown,
        truncated,
        next_command: None,
        source_places: Vec::new(),
        not_searched_builds: Vec::new(),
        stop_words: parsed.stop_words(),
        partial_places: Vec::new(),
        corrected: corrected(&terms),
        nothing: None,
        unranked: false,
        listable,
        after,
    })
}

/// The sections in the order they're listed: those `scored`, best first,
/// then those path order's matching finds that the scorer doesn't, as where
/// `rule` is only inside "rules", in path order with a score of 0; the
/// sections with more of the query's words as written, where ranking's
/// reading of them drops something, before those with fewer (decision
/// #1619); among those, the sections whose heading or title is the whole
/// query before the rest (decision #1608); and, among the rest, each
/// section of a type that comes after the others below every section of
/// the other types with at least as many of the query's words, in the same
/// order among themselves (decisions #1568, #1632).
fn ordered(
    sections: &[Section<'_>],
    ranking: &rank::Index<'_>,
    mut scored: Vec<rank::Scored>,
    terms: &[Term],
    parsed: &Query,
    word: bool,
) -> Vec<rank::Scored> {
    let case = parsed.case();
    let ranked: HashSet<usize> = scored.iter().map(|s| s.section).collect();
    for i in path_order_only(sections, &ranked, parsed) {
        scored.push(rank::Scored {
            section: i,
            score: 0.0,
            has: terms.iter().map(|t| t.needed).collect(),
        });
    }
    let whole = whole_query(sections, &scored, parsed, case);
    let written = as_written(ranking, &scored, parsed, case, word);
    let tier = |s: &rank::Scored| {
        let written = written.get(&s.section).copied().unwrap_or(0);
        (std::cmp::Reverse(written), !whole.contains(&s.section))
    };
    // A stable sort keeps each tier's order.
    scored.sort_by_key(tier);
    let mut listed = Vec::with_capacity(scored.len());
    let mut rest = scored.into_iter().peekable();
    while let Some(first) = rest.next() {
        let key = tier(&first);
        let mut run = vec![first];
        while let Some(next) = rest.next_if(|s| tier(s) == key) {
            run.push(next);
        }
        // A section whose heading or title is the whole query isn't moved.
        let (_, moved) = key;
        if moved {
            run = after_below(run, sections, terms);
        }
        listed.append(&mut run);
    }
    listed
}

/// The sections of `run`, best first, with each on a page of a type that
/// comes after the others moved below every section of the other types that
/// has at least as many of the query's needed words, and no further; the
/// others keep their order among themselves (decisions #1568, #1632).
fn after_below(
    run: Vec<rank::Scored>,
    sections: &[Section<'_>],
    terms: &[Term],
) -> Vec<rank::Scored> {
    let words = |s: &rank::Scored| {
        terms
            .iter()
            .zip(&s.has)
            .filter(|(t, has)| t.needed && **has)
            .count()
    };
    let after = |s: &rank::Scored| sections.get(s.section).is_some_and(|s| s.after);
    // Each section's place to sort by: an "after" section's is just past
    // the last of the others with as many words, when that's below it.
    let places: Vec<(usize, bool, usize)> = run
        .iter()
        .enumerate()
        .map(|(at, s)| {
            if !after(s) {
                return (at, false, at);
            }
            let needs = words(s);
            let below = run
                .iter()
                .enumerate()
                .rev()
                .find(|(_, other)| !after(other) && words(other) >= needs)
                .map(|(i, _)| i);
            match below {
                Some(i) if i > at => (i, true, at),
                _ => (at, false, at),
            }
        })
        .collect();
    let mut placed: Vec<((usize, bool, usize), rank::Scored)> =
        places.into_iter().zip(run).collect();
    placed.sort_by_key(|(place, _)| *place);
    placed.into_iter().map(|(_, s)| s).collect()
}

/// For each of the `scored` sections, by its place, how many of the
/// query's words it has as written ([`rank::written`]), matched as a phrase
/// in quotes is: inside longer words too, unless `word`, case folded unless
/// `case`. A section with none isn't listed (decision #1619).
fn as_written(
    ranking: &rank::Index<'_>,
    scored: &[rank::Scored],
    parsed: &Query,
    case: bool,
    word: bool,
) -> HashMap<usize, usize> {
    let mut sought: Vec<String> = Vec::new();
    for word in parsed.words() {
        if let Some(written) = rank::written(&word)
            && !sought.contains(&written)
        {
            sought.push(written);
        }
    }
    let phrases: Vec<Query> = sought
        .iter()
        .filter_map(|w| Query::parse(&format!("\"{w}\"")).ok())
        .map(|q| q.matching_case(case).whole_words(word))
        .collect();
    let mut counts = HashMap::new();
    if phrases.is_empty() {
        return counts;
    }
    for s in scored {
        let n = phrases
            .iter()
            .filter(|p| ranking.has_phrase(s.section, p))
            .count();
        if n > 0 {
            counts.insert(s.section, n);
        }
    }
    counts
}

/// Those of the `scored` sections, by their place in `sections`, whose own
/// heading is the whole query, word for word as ranking reads words
/// ([`rank::whole_words`]), and the first section of each page whose title
/// is (decision #1608).
fn whole_query(
    sections: &[Section<'_>],
    scored: &[rank::Scored],
    parsed: &Query,
    case: bool,
) -> HashSet<usize> {
    let written: Vec<String> = parsed.words().into_iter().map(|w| w.text).collect();
    let query = rank::whole_words(&written.join(" "), case);
    let mut whole = HashSet::new();
    if query.is_empty() {
        return whole;
    }
    let is_query = |block: Option<&ReadBlock>| {
        block.is_some_and(|b| rank::whole_words(&b.text, case) == query)
    };
    // Each page's first section, which its title names.
    let mut first: HashMap<&RelPath, usize> = HashMap::new();
    for (i, section) in sections.iter().enumerate() {
        first.entry(&section.reading.page).or_insert(i);
    }
    for s in scored {
        let Some(section) = sections.get(s.section) else {
            continue;
        };
        let title = || {
            first.get(&section.reading.page) == Some(&s.section)
                && is_query(section.reading.blocks.iter().find(|b| b.kind == In::Title))
        };
        if is_query(section.heading) || title() {
            whole.insert(s.section);
        }
    }
    whole
}

/// How many of the sections `scored` are on pages of a type that comes
/// after the others, and their types, in the order they first come.
fn after_count(scored: &[rank::Scored], sections: &[Section<'_>]) -> AfterCount {
    let mut after = AfterCount::default();
    for section in scored
        .iter()
        .filter_map(|s| sections.get(s.section))
        .filter(|s| s.after)
    {
        after.sections += 1;
        if let Some(name) = section.page_type
            && !after.types.iter().any(|t| t == name)
        {
            after.types.push(name.to_owned());
        }
    }
    after
}

/// For each of the `scored` sections, whether it's folded, its page having
/// [`PAGE_SECTIONS`] sections before it, and how many sections its page has;
/// then how many aren't folded.
fn folds(scored: &[rank::Scored], sections: &[Section<'_>]) -> (Vec<(bool, usize)>, usize) {
    let page = |scored: &rank::Scored| sections.get(scored.section).map(|s| &s.reading.page);
    let mut of_page: HashMap<&RelPath, usize> = HashMap::new();
    let mut before: Vec<usize> = Vec::with_capacity(scored.len());
    for scored in scored {
        let n = page(scored).map_or(0, |p| *of_page.entry(p).or_default());
        before.push(n);
        if let Some(p) = page(scored) {
            *of_page.entry(p).or_default() += 1;
        }
    }
    let folds: Vec<(bool, usize)> = scored
        .iter()
        .zip(before)
        .map(|(scored, n)| {
            let total = page(scored).and_then(|p| of_page.get(p)).copied();
            (n >= PAGE_SECTIONS, total.unwrap_or_default())
        })
        .collect();
    let unfolded = folds.iter().filter(|(folded, _)| !folded).count();
    (folds, unfolded)
}

/// The sections, by their place in `sections`, that aren't `ranked` and
/// that path order's matching finds, in order, worked out on every core.
fn path_order_only(
    sections: &[Section<'_>],
    ranked: &HashSet<usize>,
    parsed: &Query,
) -> Vec<usize> {
    let unranked: Vec<usize> = (0..sections.len())
        .filter(|i| !ranked.contains(i))
        .collect();
    let matched = ascribe_core::parallel::map_runs(&unranked, SECTIONS_A_RUN, |run| {
        run.iter()
            .map(|&i| {
                sections.get(i).is_some_and(|section| {
                    section
                        .blocks
                        .iter()
                        .any(|block| parsed.find_in(&block.text).is_some())
                })
            })
            .collect()
    });
    unranked
        .into_iter()
        .zip(matched)
        .filter_map(|(i, matched)| matched.then_some(i))
        .collect()
}

/// How many sections a core works out before it takes the next ones.
const SECTIONS_A_RUN: usize = 64;

/// A section's places: each of its blocks, past its title, description,
/// and heading, that has a word it needs or that path order matches, with
/// the part of it to show and how many of the words it needs that part has.
fn section_places<'r>(
    section: &Section<'r>,
    terms: &[Term],
    parsed: &Query,
    case: bool,
) -> Vec<(&'r ReadBlock, Range<usize>, usize)> {
    section
        .blocks
        .iter()
        .filter(|block| !matches!(block.kind, In::Title | In::Description | In::Heading))
        .filter_map(|block| {
            let at = rank::found(&block.text, &rank::tokens(&block.text, case), terms);
            let found: Vec<(usize, Range<usize>)> = at
                .iter()
                .filter(|(t, _)| terms.get(**t).is_some_and(|t| t.needed))
                .flat_map(|(t, r)| r.iter().map(|r| (*t, r.clone())))
                // Where path order matches it, too.
                .chain(parsed.find_in(&block.text).map(|r| (terms.len(), r)))
                .collect();
            let (range, has) = best_part(&block.text, &found)?;
            Some((*block, range, has))
        })
        .collect()
}

/// The words of `terms` read as typos, each with the words read in its
/// place.
fn corrected(terms: &[Term]) -> Vec<Corrected> {
    terms
        .iter()
        .filter(|t| !t.near.is_empty())
        .map(|t| Corrected {
            word: t.written.clone(),
            read_as: t.near.iter().map(|n| n.written.clone()).collect(),
        })
        .collect()
}

/// Which of a section's places it shows, `matched` each with how many of
/// the words it has: the [`SECTION_PLACES`] with the most, in the page's
/// order.
fn best_places<B, R>(matched: &[(B, R, usize)]) -> Vec<usize> {
    let mut best: Vec<usize> = (0..matched.len()).collect();
    best.sort_by_key(|&i| std::cmp::Reverse(matched.get(i).map_or(0, |m| m.2)));
    best.truncate(SECTION_PLACES);
    best.sort_unstable();
    best
}

/// The part of `text` a section's place shows, from `found`, each word of
/// the query it has by its term and where it is: the run of them with the
/// most different words in [`EXCERPT`]'s first three quarters, the part
/// an excerpt shows after the match's first character, or, when the whole
/// text is shown, from the first to the last. With how many different
/// words the text has. `None` when it has none.
fn best_part(text: &str, found: &[(usize, Range<usize>)]) -> Option<(Range<usize>, usize)> {
    let first = found.iter().map(|(_, r)| r.start).min()?;
    let last = found.iter().map(|(_, r)| r.end).max()?;
    let mut has: Vec<usize> = found.iter().map(|(t, _)| *t).collect();
    has.sort_unstable();
    has.dedup();
    if text.chars().count() <= EXCERPT {
        return Some((first..last, has.len()));
    }
    let mut found = found.to_vec();
    found.sort_by_key(|(_, r)| (r.start, r.end));
    // Each byte's character, from 0.
    let mut at = vec![0; text.len() + 1];
    for (n, (byte, c)) in text.char_indices().enumerate() {
        for slot in at.iter_mut().skip(byte).take(c.len_utf8()) {
            *slot = n;
        }
    }
    at[text.len()] = text.chars().count();
    let chars = |byte: usize| at.get(byte).copied().unwrap_or(0);
    let mut best = (0, first..first);
    for (i, (_, start)) in found.iter().enumerate() {
        let from = chars(start.start);
        let mut words: Vec<usize> = Vec::new();
        let mut end = start.end;
        for (t, range) in &found[i..] {
            if chars(range.end) - from > EXCERPT * 3 / 4 {
                break;
            }
            if !words.contains(t) {
                words.push(*t);
            }
            end = end.max(range.end);
        }
        if words.len() > best.0 {
            best = (words.len(), start.start..end);
        }
    }
    Some((best.1, has.len()))
}

/// `text` cut to about `width` characters around `matched`'s first
/// character, at words, with `…` where it's cut, and where `matched` is in
/// what's left; `text` and `matched` as they are when it's no longer.
/// `matched` is in Unicode characters, and the excerpt keeps its first
/// character however far its last is: a match of several words can span a
/// block.
pub fn excerpt(text: &str, matched: [usize; 2], width: usize) -> (String, [usize; 2]) {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    if len <= width {
        return (text.to_owned(), matched);
    }
    let first = matched[0].min(len);
    let last = matched[1].clamp(first, len);
    // Start at a word, a quarter of the width before the match.
    let mut start = first.saturating_sub(width / 4);
    while start > 0 && start < first && chars.get(start - 1).is_some_and(|c| !c.is_whitespace()) {
        start += 1;
    }
    // End before a word that doesn't fit, unless that would cut the match's
    // first word: then in the word.
    let mut end = (start + width).min(len);
    if end < len
        && let Some(space) = (first + 1..=end).rev().find(|&e| chars[e].is_whitespace())
    {
        end = space;
    }
    let lead = chars[start..end]
        .iter()
        .take_while(|c| c.is_whitespace())
        .count();
    let body: String = chars[start + lead..end].iter().collect();
    let body = body.trim_end();
    let before = usize::from(start > 0);
    let shown = body.chars().count();
    let at = |n: usize| (n - start).saturating_sub(lead).min(shown) + before;
    let mut cut = String::with_capacity(body.len() + 6);
    if start > 0 {
        cut.push('…');
    }
    cut.push_str(body);
    if end < len {
        cut.push('…');
    }
    (cut, [at(first), at(last.min(end))])
}

/// What a place `find` found is, as the command gives it. `titles` are the
/// pages' titles, and `builds` how many builds were searched.
fn place_of(
    index: &ascribe_resolve::Project,
    model_lines: &LineIndex,
    titles: &HashMap<&RelPath, &str>,
    builds: usize,
    place: &reading::Place,
) -> SearchPlace {
    let (file, line, column) = match &place.at {
        At::Source {
            file, line, column, ..
        } => (
            index
                .path_of(*file)
                .map(|p| project_path(index, p))
                .unwrap_or_default(),
            *line,
            *column,
        ),
        At::Code {
            path, line, column, ..
        } => (path.clone(), *line, *column),
        At::Phrase { span, .. } => {
            let (line, column) = model_lines
                .wide_line_col(WideEncoding::Utf32, span.start())
                .map_or((1, 1), |p| (p.line + 1, p.col + 1));
            (ascribe_check::MODEL_FILE.to_owned(), line, column)
        }
    };
    let chars = |byte: usize| place.text[..byte].chars().count();
    let (text, matched) = excerpt(
        &place.text,
        [chars(place.matched.start), chars(place.matched.end)],
        EXCERPT,
    );
    let through = place
        .through
        .iter()
        .map(|through| match through {
            Through::Phrase(key) => SearchThrough::Phrase(key.clone()),
            Through::Title { page, id } => SearchThrough::Title(match id {
                Some(id) => format!("{page}#{id}"),
                None => page.to_string(),
            }),
            Through::Code(address) => SearchThrough::Code(address.clone()),
        })
        .collect();
    let pages = place
        .shown
        .iter()
        .take(PAGES)
        .map(|shown| SearchPage {
            page: shown.page.to_string(),
            title: titles.get(&shown.page).map(|t| (*t).to_owned()),
            heading: shown.under.as_ref().map(|u| u.text.clone()),
            id: shown.under.as_ref().map(|u| u.id.clone()),
            builds: shown.builds.clone(),
        })
        .collect();
    let (pages_total, refs_command) = match &place.at {
        At::Phrase { key, .. } => (
            index.uses(&Usable::Phrase(key.clone())).len(),
            Some(format!(
                "ascribe refs {}",
                shell_word(&format!("phrase:{key}"))
            )),
        ),
        At::Source { file, .. } if place.shared && place.shown.len() > PAGES => (
            place.shown.len(),
            index
                .path_of(*file)
                .map(|path| format!("ascribe refs {}", shell_word(path.as_str()))),
        ),
        At::Source { .. } | At::Code { .. } => (place.shown.len(), None),
    };
    SearchPlace {
        file,
        line,
        column,
        end_line: place.end_line,
        kind: place.kind.as_str(),
        text,
        matched,
        through,
        arm: place.arm.clone(),
        pages,
        pages_total,
        refs_command,
        shared: place.shared && place.kind != In::Phrase,
        builds: if place.builds.len() == builds {
            Vec::new()
        } else {
            place.builds.clone()
        },
    }
}

/// The pages of `read`, each build's readings, that `asked` keeps to.
fn kept<'r>(
    index: &'r ascribe_resolve::Project,
    read: &'r [Arc<[Read]>],
    asked: &'r Search<'_>,
) -> impl Iterator<Item = &'r Reading> {
    kept_reads(index, read, asked).map(|r| &r.reading)
}

/// The readings of `read` that `asked` keeps to, with what's known of
/// each page.
fn kept_reads<'r>(
    index: &'r ascribe_resolve::Project,
    read: &'r [Arc<[Read]>],
    asked: &'r Search<'_>,
) -> impl Iterator<Item = &'r Read> {
    read.iter().flat_map(|r| r.iter()).filter(move |r| {
        asked.scope.is_none_or(|scope| {
            r.path
                .as_ref()
                .is_some_and(|path| scope.contains(&index.layout().project_path(path)))
        }) && asked
            .page_type
            .is_none_or(|name| r.page_type.as_deref() == Some(name))
    })
}

/// What the source says about words no build searched publishes: the
/// builds not searched that publish them, when there are some, or else
/// where the source writes them.
fn nothing(
    project: &Project,
    index: &ascribe_resolve::Project,
    readings: &Readings,
    searched: &[&Build],
    query: &Query,
    asked: &Search<'_>,
) -> Nothing {
    let others: Vec<&Build> = project
        .model()
        .builds
        .iter()
        .filter(|b| !searched.iter().any(|s| s.name == b.name))
        .collect();
    if !others.is_empty() {
        let read: Vec<Arc<[Read]>> = others.iter().map(|b| readings.of(index, b)).collect();
        let found = reading::find(index, kept(index, &read, asked), query);
        let mut publish: Vec<String> = Vec::new();
        for build in &others {
            if found.places.iter().any(|p| p.builds.contains(&build.name)) {
                publish.push(build.name.clone());
            }
        }
        if !publish.is_empty() {
            return Nothing::OtherBuilds(publish);
        }
    }
    let only = narrowed(index, asked);
    let written = reading::scan(index, project.model_text(), query, only.as_ref());
    if written.is_empty() {
        return Nothing::Unwritten;
    }
    Nothing::Unpublished {
        total: written.len(),
        written: written
            .into_iter()
            .take(WRITTEN)
            .map(|w| (w.file.to_string(), w.line))
            .collect(),
    }
}

/// When `asked` keeps to paths or a type, the content paths of the pages it
/// keeps to and of the fragments they include, at any depth: what the scan
/// of the source reads, so it says nothing about words written elsewhere.
fn narrowed(index: &ascribe_resolve::Project, asked: &Search<'_>) -> Option<HashSet<RelPath>> {
    if asked.scope.is_none() && asked.page_type.is_none() {
        return None;
    }
    let mut kept = HashSet::new();
    let mut next: Vec<&ascribe_resolve::FileIndex> = index
        .pages()
        .filter(|page| {
            asked
                .scope
                .is_none_or(|scope| scope.contains(&index.layout().project_path(&page.path)))
        })
        .filter(|page| {
            asked.page_type.is_none_or(|name| {
                page.content_type(index.model())
                    .is_some_and(|t| t.name == name)
            })
        })
        .collect();
    while let Some(file) = next.pop() {
        if !kept.insert(file.path.clone()) {
            continue;
        }
        next.extend(
            file.includes
                .iter()
                .filter_map(|include| include.target.as_ref())
                .filter_map(|target| index.files().find(|f| &f.path == target)),
        );
    }
    Some(kept)
}

/// Checks that `name` is one of the content model's types.
fn known_type(project: &Project, name: &str) -> Result<(), QueryError> {
    let types: Vec<&str> = project
        .model()
        .types
        .iter()
        .map(|t| t.name.as_str())
        .collect();
    if types.contains(&name) {
        return Ok(());
    }
    Err(QueryError::UnknownType {
        given: name.to_owned(),
        closest: ascribe_model::suggest(name, types.iter().copied()).map(str::to_owned),
        types: types.iter().map(|t| (*t).to_owned()).collect(),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::path::Path;

    use super::*;

    fn quill() -> Project {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quill");
        ascribe_check::load(&root.join("ascribe.toml"))
            .map(|w| Project::new(w.snapshot()))
            .expect("Quill loads")
    }

    fn asked<'a>(query: &'a str, builds: &'a [String], limit: usize) -> Search<'a> {
        Search {
            query,
            builds,
            scope: None,
            page_type: None,
            case: false,
            word: false,
            summary: false,
            limit,
            order: Order::Path,
            fold: false,
        }
    }

    fn quill_search(query: &str, builds: &[&str], limit: usize) -> Result<Searched, QueryError> {
        let project = quill();
        let builds: Vec<String> = builds.iter().map(|b| (*b).to_owned()).collect();
        search(
            &project,
            project.index(),
            &Readings::default(),
            &asked(query, &builds, limit),
        )
    }

    #[test]
    fn an_excerpt_is_bounded_around_the_match_s_first_character() {
        let short = "Add --deny-warnings to fail on warnings too.";
        assert_eq!(excerpt(short, [20, 43], 240), (short.to_owned(), [20, 43]));

        let words: Vec<String> = (0..2000).map(|n| format!("w{n}")).collect();
        let text = words.join(" ");
        let first = text.find("w1000").unwrap();
        let (cut, [at, end]) = excerpt(&text, [first, text.len()], 240);
        let chars: Vec<char> = cut.chars().collect();
        assert!(chars.len() <= 242, "{cut}");
        assert!(cut.starts_with('…') && cut.ends_with('…'), "{cut}");
        assert!(cut[..cut.len() - '…'.len_utf8()].ends_with(|c: char| c.is_alphanumeric()));
        assert_eq!(chars[at..at + 5].iter().collect::<String>(), "w1000");
        assert_eq!(end, chars.len() - 1);
        // A word just after `…`: cut at words.
        assert!(chars[1].is_alphanumeric() && chars[1] == 'w', "{cut}");

        // Near the start, nothing is cut before it.
        let (cut, [at, _]) = excerpt(&text, [3, 5], 240);
        assert!(cut.starts_with("w0 w1 "), "{cut}");
        assert_eq!(at, 3);

        // One word longer than the width is cut in the word.
        let long = "x".repeat(1000);
        let (cut, [at, end]) = excerpt(&long, [500, 520], 240);
        assert_eq!(cut.chars().count(), 242);
        assert_eq!([at, end], [1, 21], "it starts at the match");
    }

    fn scope(paths: &[&str]) -> Scope {
        Scope::new(paths.iter().map(|p| RelPath::parse(p).unwrap()))
    }

    fn summarized(
        project: &Project,
        index: &ascribe_resolve::Project,
        kept: &Scope,
        query: &str,
    ) -> Searched {
        search(
            project,
            index,
            &Readings::default(),
            &Search {
                scope: Some(kept),
                summary: true,
                ..asked(query, &[], 50)
            },
        )
        .unwrap()
    }

    /// Quill with a second page that includes its prerequisites.
    fn quill_with_second_page() -> Project {
        quill().with_source(
            &RelPath::parse("setup.md").unwrap(),
            "---\ntype: page\ntitle: Set up\n---\n\n## Before\n\n@include: _fragments/prerequisites.md\n"
                .to_owned(),
        )
    }

    fn files(found: &Searched) -> Vec<(&str, u32)> {
        found
            .places
            .iter()
            .map(|p| (p.file.as_str(), p.line))
            .collect()
    }

    #[test]
    fn the_thread_query_names_line_62_through_the_phrase() {
        let found = quill_search("\"sign in to quill cloud\"", &[], 50).unwrap();
        let first = &found.places[0];
        assert_eq!(
            (first.file.as_str(), first.line),
            ("docs/install-agent.md", 62)
        );
        assert_eq!(first.through, [SearchThrough::Phrase("cloud".into())]);
        assert_eq!(first.arm.as_deref(), Some("deployment=cloud"));
        assert!(first.builds.is_empty(), "every build has it");
        assert_eq!(&first.text[..22], "Sign in to Quill Cloud");
        assert_eq!(first.matched, [0, 22]);
    }

    #[test]
    fn a_match_wholly_in_a_value_is_the_phrase_line_with_its_uses() {
        let found = quill_search("\"quill cloud\"", &[], 50).unwrap();
        let phrase = found.places.iter().find(|p| p.kind == "phrase").unwrap();
        assert_eq!(phrase.file, "ascribe.toml");
        assert_eq!(phrase.line, 34);
        assert!(phrase.pages_total > 1);
        assert_eq!(
            phrase.refs_command.as_deref(),
            Some("ascribe refs phrase:cloud")
        );
    }

    #[test]
    fn the_limit_cuts_the_places_but_not_the_total() {
        let found = quill_search("quill", &["cloud"], 3).unwrap();
        assert_eq!(found.places.len(), 3);
        assert!(found.total > 3, "{}", found.total);
        assert_eq!(found.builds, ["cloud"]);
    }

    #[test]
    fn a_fragment_line_is_one_place_with_the_pages_that_show_it() {
        let found = quill_search("docs repository", &[], 50).unwrap();
        let places: Vec<(&str, u32)> = found
            .places
            .iter()
            .map(|p| (p.file.as_str(), p.line))
            .collect();
        assert_eq!(
            places,
            [
                ("docs/install-agent.md", 8),
                ("docs/_fragments/prerequisites.md", 4)
            ]
        );
        let fragment = &found.places[1];
        assert!(fragment.shared);
        assert_eq!(fragment.refs_command, None, "every page is named");
        let pages: Vec<(&str, Option<&str>)> = fragment
            .pages
            .iter()
            .map(|p| (p.page.as_str(), p.id.as_deref()))
            .collect();
        assert_eq!(pages, [("install-agent.md", Some("prerequisites"))]);
        assert_eq!(fragment.pages_total, 1);
        assert!(!found.places[0].shared);
        assert_eq!(found.pages_matched, 1);
    }

    #[test]
    fn a_title_comes_first_at_its_key() {
        let found = quill_search("\"install the quill agent\"", &[], 50).unwrap();
        let first = &found.places[0];
        assert_eq!(
            (first.file.as_str(), first.line, first.kind),
            ("docs/install-agent.md", 3, "title")
        );
    }

    #[test]
    fn a_snippet_match_is_at_the_code_file_line() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tested");
        let project = ascribe_check::load(&root.join("ascribe.toml"))
            .map(|w| Project::new(w.snapshot()))
            .expect("the example loads");
        let found = search(
            &project,
            project.index(),
            &Readings::default(),
            &asked("\"hello, \"", &[], 50),
        )
        .unwrap();
        let code = found
            .places
            .iter()
            .find(|p| p.file.ends_with("greet.ts"))
            .unwrap();
        assert_eq!(
            (code.file.as_str(), code.line),
            ("code/examples/greet.ts", 3)
        );
        assert_eq!(
            code.through,
            [SearchThrough::Code("code:examples/greet.ts#greet".into())]
        );
        assert_eq!(code.end_line, None);
        assert_eq!(code.pages[0].page, "index.md");
    }

    #[test]
    fn nothing_matched_is_an_answer_and_a_bad_query_an_error() {
        assert_eq!(quill_search("zebra", &[], 50).unwrap().total, 0);
        assert!(matches!(
            quill_search("\"open", &[], 50),
            Err(QueryError::BadQuery(_))
        ));
        assert!(matches!(
            quill_search("quill", &["nope"], 50),
            Err(QueryError::UnknownBuild(_))
        ));
    }

    #[test]
    fn a_folder_or_a_page_keeps_the_search_to_its_pages() {
        let project = quill();
        let index = project.index();
        let all = search(
            &project,
            index,
            &Readings::default(),
            &asked("quill", &[], 500),
        )
        .unwrap();
        let kept = scope(&["docs/keys.md"]);
        let keys = search(
            &project,
            index,
            &Readings::default(),
            &Search {
                scope: Some(&kept),
                ..asked("quill", &[], 500)
            },
        )
        .unwrap();
        assert!(keys.total > 0 && keys.total < all.total);
        assert!(
            keys.places
                .iter()
                .all(|p| p.file == "docs/keys.md" || p.file == "ascribe.toml"),
            "{:?}",
            files(&keys)
        );
        assert_eq!(keys.pages_matched, 1);
        let folder = scope(&["docs"]);
        let docs = search(
            &project,
            index,
            &Readings::default(),
            &Search {
                scope: Some(&folder),
                ..asked("quill", &[], 500)
            },
        )
        .unwrap();
        assert_eq!(docs.total, all.total);
    }

    #[test]
    fn a_fragment_counts_only_for_the_pages_in_the_scope_that_show_it() {
        let project = quill_with_second_page();
        let index = project.index();
        let everywhere = search(
            &project,
            index,
            &Readings::default(),
            &asked("\"node.js 20\"", &[], 50),
        )
        .unwrap();
        let pages: Vec<&str> = everywhere.places[0]
            .pages
            .iter()
            .map(|p| p.page.as_str())
            .collect();
        assert_eq!(pages, ["install-agent.md", "setup.md"]);
        let kept = scope(&["docs/setup.md"]);
        let one = search(
            &project,
            index,
            &Readings::default(),
            &Search {
                scope: Some(&kept),
                ..asked("\"node.js 20\"", &[], 50)
            },
        )
        .unwrap();
        assert_eq!(files(&one), [("docs/_fragments/prerequisites.md", 3)]);
        let pages: Vec<&str> = one.places[0]
            .pages
            .iter()
            .map(|p| p.page.as_str())
            .collect();
        assert_eq!(pages, ["setup.md"]);
        assert_eq!(
            summarized(&project, index, &kept, "\"node.js 20\"").pages,
            Some(vec![PageCount {
                page: "docs/setup.md".to_owned(),
                places: 1,
                page_type: None,
                after: false,
            }])
        );
    }

    #[test]
    fn a_type_keeps_to_its_pages_and_an_unknown_one_names_the_closest() {
        let project = quill();
        let index = project.index();
        let typed = search(
            &project,
            index,
            &Readings::default(),
            &Search {
                page_type: Some("page"),
                ..asked("quill", &[], 500)
            },
        )
        .unwrap();
        assert_eq!(typed.total, quill_search("quill", &[], 500).unwrap().total);
        let error = search(
            &project,
            index,
            &Readings::default(),
            &Search {
                page_type: Some("pgae"),
                ..asked("quill", &[], 50)
            },
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "no content type is `pgae`; did you mean page?"
        );
        let error = search(
            &project,
            index,
            &Readings::default(),
            &Search {
                page_type: Some("tutorial"),
                ..asked("quill", &[], 50)
            },
        )
        .unwrap_err();
        assert_eq!(
            error.to_string(),
            "no content type is `tutorial`; the types are page"
        );
    }

    #[test]
    fn case_and_whole_words_narrow_what_matches() {
        let project = quill();
        let index = project.index();
        let any = search(
            &project,
            index,
            &Readings::default(),
            &asked("key", &[], 500),
        )
        .unwrap();
        let word = search(
            &project,
            index,
            &Readings::default(),
            &Search {
                word: true,
                ..asked("key", &[], 500)
            },
        )
        .unwrap();
        assert!(word.total < any.total, "`keys` matches only without --word");
        assert!(
            word.places.iter().all(|p| {
                let text: Vec<char> = p.text.chars().collect();
                text.get(p.matched[1]).is_none_or(|c| !c.is_alphanumeric())
            }),
            "every match ends a word"
        );
        let lower = search(
            &project,
            index,
            &Readings::default(),
            &Search {
                case: true,
                ..asked("quill", &[], 500)
            },
        )
        .unwrap();
        let folded = quill_search("quill", &[], 500).unwrap();
        assert!(lower.total > 0 && lower.total < folded.total);
        assert!(lower.places.iter().all(|p| {
            let text: String = p.text.chars().skip(p.matched[0]).take(5).collect();
            text == "quill"
        }));
    }

    #[test]
    fn pages_are_counted_most_first_then_by_path() {
        let project = quill();
        let index = project.index();
        let found = search(
            &project,
            index,
            &Readings::default(),
            &Search {
                summary: true,
                ..asked("quill", &[], 500)
            },
        )
        .unwrap();
        assert!(found.places.is_empty(), "a summary lists no places");
        let pages = found.pages.unwrap();
        assert_eq!(pages.len(), found.pages_matched);
        assert_eq!((found.shown, found.truncated), (pages.len(), false));
        assert!(
            pages.windows(2).all(|w| w[0].places > w[1].places
                || (w[0].places == w[1].places && w[0].page < w[1].page)),
            "{pages:?}"
        );
        assert!(pages.iter().map(|p| p.places).sum::<usize>() >= found.total);
    }

    #[test]
    fn nothing_written_is_in_no_page() {
        let found = quill_search("zebra", &[], 50).unwrap();
        assert_eq!(found.nothing, Some(Nothing::Unwritten));
        assert_eq!(quill_search("quill", &[], 50).unwrap().nothing, None);
    }

    #[test]
    fn words_only_in_a_memo_are_in_no_page() {
        let found = quill_search("revocation", &[], 50).unwrap();
        assert_eq!(found.nothing, Some(Nothing::Unwritten));
    }

    #[test]
    fn words_no_build_publishes_are_written_at_their_lines() {
        // The source spells the phrase's key, not its value.
        let found = quill_search("\"{cloud}\"", &[], 50).unwrap();
        let Some(Nothing::Unpublished { written, total }) = found.nothing else {
            panic!("{:?}", found.nothing);
        };
        assert!(total > 3, "{total}");
        assert_eq!(written.len(), 3);
        assert!(written.windows(2).all(|w| w[0] <= w[1]), "{written:?}");
    }

    #[test]
    fn words_another_build_publishes_name_it() {
        let found = quill_search("\"point the agent at your server\"", &["cloud"], 50).unwrap();
        assert_eq!(found.total, 0);
        assert_eq!(
            found.nothing,
            Some(Nothing::OtherBuilds(vec![
                "site".to_owned(),
                "site@3.4".to_owned()
            ]))
        );
    }

    fn scoped(query: &str, paths: &[&str]) -> Searched {
        let project = quill();
        let kept = scope(paths);
        search(
            &project,
            project.index(),
            &Readings::default(),
            &Search {
                scope: Some(&kept),
                ..asked(query, &[], 50)
            },
        )
        .unwrap()
    }

    #[test]
    fn a_narrowed_search_says_nothing_of_words_written_outside_it() {
        // Published on other pages, which the paths leave out.
        let found = scoped("webhook", &["docs/install-agent.md"]);
        assert_eq!(found.total, 0);
        assert_eq!(found.nothing, Some(Nothing::Unwritten));
        // Written in the page kept to, and on others, which aren't named.
        let found = scoped("\"{cloud}\"", &["docs/keys.md"]);
        assert_eq!(
            found.nothing,
            Some(Nothing::Unpublished {
                written: vec![("docs/keys.md".to_owned(), 12)],
                total: 1
            })
        );
    }

    #[test]
    fn a_narrowed_search_reads_the_fragments_its_pages_include() {
        let found = scoped("\"{product} can read\"", &["docs/install-agent.md"]);
        assert_eq!(
            found.nothing,
            Some(Nothing::Unpublished {
                written: vec![("docs/_fragments/prerequisites.md".to_owned(), 4)],
                total: 1
            })
        );
        let found = scoped("\"{product} can read\"", &["docs/keys.md"]);
        assert_eq!(found.nothing, Some(Nothing::Unwritten));
    }

    #[test]
    fn the_thread_query_is_the_proposals_document() {
        let found = quill_search("\"sign in to quill cloud\"", &[], 500).unwrap();
        let json = serde_json::to_value(&found).unwrap();
        assert_eq!(json["schema_version"], 2);
        assert_eq!(json["order"], "path");
        assert_eq!(json["sections"], serde_json::json!([]));
        assert_eq!(json["query"], "\"sign in to quill cloud\"");
        assert_eq!(
            (&json["total"], &json["shown"], &json["truncated"]),
            (&2.into(), &2.into(), &false.into())
        );
        assert_eq!(json["pages_matched"], 2, "keys.md says it too");
        assert_eq!(json["pages"], serde_json::Value::Null);
        assert_eq!(json["source_places"], serde_json::json!([]));
        let place = &json["places"][0];
        assert_eq!(place["file"], "docs/install-agent.md");
        assert_eq!(place["line"], 62);
        assert_eq!(place["column"], 1);
        assert_eq!(place["end_line"], serde_json::Value::Null);
        assert_eq!(place["in"], "text");
        assert_eq!(place["match"], serde_json::json!([0, 22]));
        assert_eq!(place["through"], serde_json::json!([{ "phrase": "cloud" }]));
        assert_eq!(place["arm"], "deployment=cloud");
        assert_eq!(place["pages_total"], 1);
        assert_eq!(place["refs_command"], serde_json::Value::Null);
        let page = &place["pages"][0];
        assert_eq!(page["page"], "install-agent.md");
        assert_eq!(page["title"], "Install the Quill agent");
        assert_eq!(page["heading"], "Connect to Quill");
        assert_eq!(page["id"], "connect");
        assert_eq!(page["builds"], serde_json::json!(found.builds));
        let keys: Vec<&String> = place.as_object().unwrap().keys().collect();
        assert!(
            !keys.iter().any(|k| *k == "shared" || *k == "builds"),
            "{keys:?}"
        );
    }

    #[test]
    fn nothing_matched_says_where_the_words_are_written() {
        let found = quill_search("\"{cloud}\"", &[], 500).unwrap();
        let json = serde_json::to_value(&found).unwrap();
        assert_eq!(json["source_places"].as_array().unwrap().len(), 3);
        assert_eq!(json["not_searched_builds"], serde_json::json!([]));
        let found = quill_search("\"point the agent at your server\"", &["cloud"], 500).unwrap();
        let json = serde_json::to_value(&found).unwrap();
        assert_eq!(json["source_places"], serde_json::json!([]));
        assert_eq!(json["not_searched_builds"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn words_no_block_has_together_list_the_closest_places() {
        let found = quill_search("webhook signature", &[], 50).unwrap();
        assert_eq!(found.total, 0, "no full match, so `ascribe search` exits 1");
        assert!(found.places.is_empty());
        let sign = found
            .partial_places
            .iter()
            .find(|p| p.place.pages.first().and_then(|p| p.id.as_deref()) == Some("sign-webhooks"))
            .expect("keys.md#sign-webhooks is a partial match");
        assert_eq!(sign.place.file, "docs/keys.md");
        assert_eq!(
            (sign.has, sign.lacks.as_slice()),
            (1, ["signature".to_owned()].as_slice())
        );
        assert!(found.partial_places.len() <= PARTIAL);
        let json = serde_json::to_value(&found).unwrap();
        let first = &json["partial_places"][0];
        assert_eq!(first["has"], 1);
        assert_eq!(first["lacks"], serde_json::json!(["signature"]));
        assert!(
            first["file"].is_string() && first["match"].is_array(),
            "{first}"
        );
        assert_eq!(json["places"], serde_json::json!([]));
        // A full match lists none.
        let found = quill_search("webhook sign", &[], 50).unwrap();
        assert!(found.total > 0 && found.partial_places.is_empty());
        // Nor does a query that needs one word.
        assert!(
            quill_search("signature", &[], 50)
                .unwrap()
                .partial_places
                .is_empty()
        );
    }

    #[test]
    fn a_partial_place_with_more_words_comes_first() {
        let found = quill_search("webhook events zebra", &[], 50).unwrap();
        let has: Vec<usize> = found.partial_places.iter().map(|p| p.has).collect();
        assert_eq!(has.first(), Some(&2), "{has:?}");
        assert!(has.windows(2).all(|w| w[0] >= w[1]), "{has:?}");
        assert_eq!(found.partial_places[0].lacks, ["zebra"]);
    }

    #[test]
    fn a_question_in_natural_words_matches_as_its_other_words_do() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
        let project = ascribe_check::load(&root.join("ascribe.toml"))
            .map(|w| Project::new(w.snapshot()))
            .expect("the docs load");
        let index = project.index();
        let readings = Readings::default();
        let asked_for =
            |query| search(&project, index, &readings, &asked(query, &[], 500)).unwrap();
        let question = asked_for("how do I publish llms.txt");
        let words = asked_for("publish llms.txt");
        assert_eq!(question.stop_words, ["how", "do", "I"]);
        assert!(words.stop_words.is_empty());
        assert_eq!(question.total, words.total);
        assert!(question.total > 1, "{}", question.total);
        assert!(
            question
                .places
                .iter()
                .any(|p| p.file == "content/astro/agents.md"),
            "the page titled Publish for AI agents: {:?}",
            files(&question)
        );
    }

    #[test]
    fn a_query_of_only_stop_words_needs_them_all() {
        let found = quill_search("to the", &[], 50).unwrap();
        assert!(found.total > 0);
        assert!(found.stop_words.is_empty());
        let found = quill_search("how to", &[], 50).unwrap();
        assert_eq!(found.total, 0);
        assert!(found.partial_places.iter().all(|p| p.lacks == ["how"]));
        assert!(!found.partial_places.is_empty());
    }

    #[test]
    fn a_second_search_reads_no_build_again() {
        let project = quill();
        let index = project.index();
        let readings = Readings::default();
        let cloud = vec!["cloud".to_owned()];
        search(&project, index, &readings, &asked("quill", &cloud, 50)).unwrap();
        assert_eq!(readings.kept(), ["cloud"]);
        let build = project
            .model()
            .builds
            .iter()
            .find(|b| b.name == "cloud")
            .unwrap();
        let first = readings.of(index, build);
        search(&project, index, &readings, &asked("agent", &cloud, 50)).unwrap();
        assert!(Arc::ptr_eq(&first, &readings.of(index, build)), "kept");
        search(&project, index, &readings, &asked("agent", &[], 50)).unwrap();
        assert_eq!(readings.kept().len(), project.model().builds.len());
    }

    fn ranked(query: &str) -> Searched {
        let project = quill();
        search(
            &project,
            project.index(),
            &Readings::default(),
            &Search {
                order: Order::Relevance,
                ..asked(query, &[], 50)
            },
        )
        .unwrap()
    }

    #[test]
    fn sections_come_best_first_with_any_word() {
        let found = ranked("how do I sign webhooks");
        assert_eq!(found.order, Order::Relevance);
        assert!(found.places.is_empty());
        let first = &found.sections[0];
        assert_eq!(
            (first.page.as_str(), first.id.as_deref()),
            ("keys.md", Some("sign-webhooks"))
        );
        assert_eq!(first.file, "docs/keys.md");
        assert_eq!(first.address, "docs/keys.md#sign-webhooks");
        assert_eq!(first.heading.as_deref(), Some("Sign webhook events"));
        assert_eq!(first.title.as_deref(), Some("API keys"));
        assert!(first.description.is_some());
        assert_eq!(first.has, ["sign", "webhooks"]);
        assert!(first.lacks.is_empty());
        assert_eq!(first.places[0].line, 29, "signs, webhooks");
        assert!(
            found.sections.windows(2).all(|w| w[0].score >= w[1].score),
            "best first"
        );
        assert_eq!(found.total, found.sections.len());
        assert_eq!(found.stop_words, ["how", "do", "I"]);
        // A section with one of the words is a match.
        assert!(found.sections.iter().any(|s| s.lacks == ["sign"]));
    }

    #[test]
    fn a_section_is_listed_once_with_the_builds_that_publish_it() {
        let found = ranked("upgrade");
        let mut seen = HashSet::new();
        for section in &found.sections {
            assert!(
                seen.insert((&section.page, &section.id)),
                "{}",
                section.address
            );
        }
        let upgrade = found
            .sections
            .iter()
            .find(|s| s.page == "upgrade.md" && s.id.is_none())
            .unwrap();
        assert_eq!(upgrade.builds, ["site", "site@3.4"]);
    }

    #[test]
    fn words_only_inside_longer_ones_are_listed_after_the_ranked_sections() {
        // `webho` is no word of Quill's, but path order finds it in
        // "webhooks": those sections are listed, after any that score.
        let found = ranked("webho");
        assert_eq!(found.order, Order::Relevance);
        assert!(!found.sections.is_empty());
        assert!(found.sections.iter().all(|s| s.score == 0.0));
        assert!(found.sections.iter().any(|s| s.page == "webhooks.md"));
        assert!(found.sections.iter().all(|s| s.lacks.is_empty()));
    }

    #[test]
    fn nothing_matched_either_way_is_path_order_s_answer() {
        let found = ranked("zebra");
        assert_eq!(found.order, Order::Path);
        assert!(found.unranked);
        assert_eq!(found.total, 0);
        assert_eq!(found.nothing, Some(Nothing::Unwritten));
    }

    /// Every page path order lists for `query` on the docs, and every
    /// page ranking lists, best first.
    fn both_orders(project: &Project, query: &str) -> (HashSet<String>, Vec<String>) {
        let readings = Readings::default();
        let asked_in = |order| Search {
            order,
            ..asked(query, &[], usize::MAX)
        };
        let path = search(project, project.index(), &readings, &asked_in(Order::Path)).unwrap();
        let ranked = search(
            project,
            project.index(),
            &readings,
            &asked_in(Order::Relevance),
        )
        .unwrap();
        assert_eq!(ranked.order, Order::Relevance, "{query}");
        let listed: HashSet<String> = path
            .places
            .iter()
            .flat_map(|p| p.pages.iter().map(|p| p.page.clone()))
            .collect();
        let pages = ranked.sections.iter().map(|s| s.page.clone()).collect();
        (listed, pages)
    }

    #[test]
    fn a_word_finds_every_page_path_order_finds_it_on() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
        let project = ascribe_check::load(&root.join("ascribe.toml"))
            .map(|w| Project::new(w.snapshot()))
            .expect("the docs load");
        // `rule` is in "rules", which the scorer reads as `rul`, and the
        // phrase `"page type"` is in "page types".
        for query in ["rule", "\"page type\"", "pages"] {
            let (path, ranked) = both_orders(&project, query);
            assert!(!path.is_empty(), "{query}");
            let missing: Vec<&String> = path.iter().filter(|p| !ranked.contains(p)).collect();
            assert!(missing.is_empty(), "{query}: {missing:?}");
        }
    }

    #[test]
    fn a_summary_lists_pages_in_the_order_of_their_best_section() {
        let project = quill();
        let found = search(
            &project,
            project.index(),
            &Readings::default(),
            &Search {
                order: Order::Relevance,
                summary: true,
                ..asked("sign webhooks", &[], 50)
            },
        )
        .unwrap();
        let pages = found.pages.unwrap();
        assert_eq!(pages[0].page, "docs/keys.md");
        assert_eq!(pages.len(), found.pages_matched);
        assert!(found.sections.is_empty());
    }

    #[test]
    fn a_misspelt_word_finds_the_sections_of_the_word_it_s_near() {
        let found = ranked("webhoks");
        assert_eq!(
            found.corrected,
            [Corrected {
                word: "webhoks".to_owned(),
                read_as: vec!["webhook".to_owned()],
            }]
        );
        assert!(
            found.sections.iter().any(|s| s.page == "webhooks.md"),
            "{:?}",
            found.sections
        );
        assert_eq!(found.sections[0].has, ["webhoks"]);
        // Its places show the word it's read as.
        let place = &found.sections[0].places[0];
        let shown: String = place
            .text
            .chars()
            .skip(place.matched[0])
            .take(place.matched[1] - place.matched[0])
            .collect();
        assert!(shown.to_lowercase().starts_with("webhook"), "{shown}");
    }

    #[test]
    fn a_word_the_sections_have_is_never_read_as_another() {
        assert!(ranked("agent").corrected.is_empty());
        assert!(ranked("agents keys").corrected.is_empty());
        let misspelt = ranked("agnet");
        assert_eq!(misspelt.corrected[0].read_as, ["agent"]);
        assert_eq!(
            ranked("agent").sections.len(),
            misspelt.sections.len(),
            "the same sections"
        );
        // Three letters are too few to read as a typo.
        assert!(ranked("kye").corrected.is_empty());
        // Path order reads no typo.
        let project = quill();
        let path = search(
            &project,
            project.index(),
            &Readings::default(),
            &asked("agnet", &[], 50),
        )
        .unwrap();
        assert!(path.corrected.is_empty());
        assert!(path.places.is_empty());
    }

    #[test]
    fn a_long_block_s_part_is_where_most_of_the_words_are_together() {
        let filler = "lorem ipsum dolor sit amet ".repeat(20);
        let text = format!("install first. {filler} on windows, install it with the installer.");
        let at = |word: &str, from: usize| {
            let start = text[from..].find(word).unwrap() + from;
            start..start + word.len()
        };
        let late = text.find("on windows").unwrap();
        let found = [
            (0, at("install", 0)),
            (1, at("windows", 0)),
            (0, at("install", late)),
        ];
        let (range, has) = best_part(&text, &found).unwrap();
        assert_eq!(has, 2);
        assert_eq!(&text[range], "windows, install");
        // A block short enough to show whole is marked from the first to the
        // last.
        let short = "install on windows";
        let found = [(0, 0..7), (1, 11..18)];
        assert_eq!(best_part(short, &found), Some((0..18, 2)));
        assert_eq!(best_part(short, &[]), None);
    }

    #[test]
    fn the_docs_install_page_is_first_for_install_windows() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs");
        let project = ascribe_check::load(&root.join("ascribe.toml"))
            .map(|w| Project::new(w.snapshot()))
            .expect("the docs load");
        let found = search(
            &project,
            project.index(),
            &Readings::default(),
            &Search {
                order: Order::Relevance,
                ..asked("install windows", &[], 5)
            },
        )
        .unwrap();
        assert_eq!(found.sections[0].page, "install.md");
        assert_eq!(found.shown, 5);
        assert!(found.truncated);
    }

    #[test]
    fn a_page_after_its_third_section_is_folded() {
        let project = quill();
        let ranked = |fold, limit| {
            search(
                &project,
                project.index(),
                &Readings::default(),
                &Search {
                    order: Order::Relevance,
                    fold,
                    ..asked("sync", &[], limit)
                },
            )
            .unwrap()
        };
        // Unfolded, as JSON lists them: every section in its place, the
        // fourth and later of a page marked.
        let all = ranked(false, 100);
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for section in &all.sections {
            let n = seen.entry(section.page.as_str()).or_default();
            *n += 1;
            assert_eq!(section.folded, *n > PAGE_SECTIONS, "{}", section.address);
        }
        assert!(all.sections.iter().any(|s| s.folded));
        // Folded, as the text lists them: the marked ones left out, the
        // others in the same order, and nothing counted as cut.
        let text = ranked(true, 100);
        let kept: Vec<&str> = all
            .sections
            .iter()
            .filter(|s| !s.folded)
            .map(|s| s.address.as_str())
            .collect();
        let listed: Vec<&str> = text.sections.iter().map(|s| s.address.as_str()).collect();
        assert_eq!(listed, kept);
        assert_eq!((text.total, text.truncated), (all.total, false));
        let install = text
            .sections
            .iter()
            .find(|s| s.page == "install-agent.md")
            .unwrap();
        assert!(install.page_sections > PAGE_SECTIONS);
        // A folded section doesn't take a place under the limit.
        let two = ranked(true, kept.len() - 1);
        assert_eq!(two.sections.len(), kept.len() - 1);
        assert!(two.truncated);
    }
}

#[cfg(test)]
mod after {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use ascribe_core::FileId;

    use super::*;

    /// A project whose `record` pages come after the others in search
    /// (decision #1568): an old study that speaks of budgets at length, and
    /// a live page that names them once.
    fn project() -> Project {
        project_of(&[
            (
                "decisions.md",
                "---\ntype: live\ntitle: Decisions\n---\n\n## Spending\n\nThe budget is set each spring.\n",
            ),
            (
                "study.md",
                "---\ntype: record\ntitle: Budget study\n---\n\n## Budget history\n\nThe budget, the budget, and the budget again.\n\n## Budget review\n\nA budget reviewed.\n\n## Archive\n\nOld archive notes.\n",
            ),
        ])
    }

    /// A project of `pages`, each a path and its text, whose `record`
    /// pages come after the others in search.
    fn project_of(pages: &[(&str, &str)]) -> Project {
        let model_text = "spec = \"0.1\"\n\n[types.live]\n\n[types.record]\nsearch = \"after\"\n";
        let model = ascribe_model::load_str(model_text, FileId::new(0)).expect("a model");
        let root = std::env::temp_dir().join("ascribe-search-after-unwritten");
        Project::new(
            ascribe_check::in_memory(
                root,
                RelPath::root(),
                model,
                model_text.to_owned(),
                pages
                    .iter()
                    .map(|(path, text)| (RelPath::parse(path).unwrap(), (*text).to_owned())),
            )
            .snapshot(),
        )
    }

    fn addresses(found: &Searched) -> Vec<&str> {
        found.sections.iter().map(|s| s.address.as_str()).collect()
    }

    /// Three guides that each say one of the query's words in passing, and
    /// a record whose section has all three (#1632).
    const RETIRED: [(&str, &str); 4] = [
        (
            "guides/setup.md",
            "---\ntype: live\ntitle: Setup\n---\n\nInstall the app, then turn on offline mode if you travel.\n",
        ),
        (
            "guides/accounts.md",
            "---\ntype: live\ntitle: Accounts\n---\n\nAn account can sync its settings between devices.\n",
        ),
        (
            "guides/export.md",
            "---\ntype: live\ntitle: Export\n---\n\nThe old CSV export was retired last year.\n",
        ),
        (
            "records/retired.md",
            "---\ntype: record\ntitle: What we retired\n---\n\n## Offline sync\n\nWe retired offline sync: few used it, and it kept data stale.\n",
        ),
    ];

    fn found(project: &Project, query: &str, order: Order) -> Searched {
        search(
            project,
            project.index(),
            &Readings::default(),
            &Search {
                query,
                builds: &[],
                scope: None,
                page_type: None,
                case: false,
                word: false,
                summary: false,
                limit: 50,
                order,
                fold: false,
            },
        )
        .unwrap()
    }

    #[test]
    fn the_model_reads_where_a_type_comes_in_search() {
        let project = project();
        let rank = |name: &str| {
            project
                .model()
                .types
                .iter()
                .find(|t| t.name == name)
                .map(|t| t.search)
        };
        assert_eq!(rank("live"), Some(SearchRank::Normal));
        assert_eq!(rank("record"), Some(SearchRank::After));
    }

    #[test]
    fn a_type_that_comes_after_is_listed_after_every_other_match() {
        let project = project();
        let ranked = found(&project, "budget", Order::Relevance);
        let listed: Vec<(&str, Option<&str>, bool)> = ranked
            .sections
            .iter()
            .map(|s| (s.address.as_str(), s.page_type.as_deref(), s.after))
            .collect();
        // The study scores higher, with the word in its title and headings,
        // and still comes after the live page; its own sections keep their
        // order, best first.
        assert_eq!(
            listed,
            [
                ("decisions.md#spending", Some("live"), false),
                ("study.md#budget-history", Some("record"), true),
                ("study.md#budget-review", Some("record"), true),
                ("study.md#archive", Some("record"), true),
            ],
            "{:?}",
            ranked.sections
        );
        let scores: Vec<f64> = ranked.sections.iter().map(|s| s.score).collect();
        assert!(scores[1] > scores[0], "{scores:?}");
        assert!(
            scores[1] >= scores[2] && scores[2] >= scores[3],
            "{scores:?}"
        );
        // The summary's pages follow their best sections.
        let summary = search(
            &project,
            project.index(),
            &Readings::default(),
            &Search {
                query: "budget",
                builds: &[],
                scope: None,
                page_type: None,
                case: false,
                word: false,
                summary: true,
                limit: 50,
                order: Order::Relevance,
                fold: false,
            },
        )
        .unwrap();
        let pages: Vec<&str> = summary
            .pages
            .iter()
            .flatten()
            .map(|p| p.page.as_str())
            .collect();
        assert_eq!(pages, ["decisions.md", "study.md"]);
    }

    #[test]
    fn a_section_with_more_of_the_words_is_not_moved_below_fewer() {
        let project = project_of(&RETIRED);
        let ranked = found(&project, "offline sync retired", Order::Relevance);
        let listed = addresses(&ranked);
        assert_eq!(listed[0], "records/retired.md#offline-sync", "{listed:?}");
        assert_eq!(listed.len(), 4, "{listed:?}");
        assert!(ranked.sections[0].after);
        assert!(ranked.sections[0].lacks.is_empty());
    }

    #[test]
    fn a_section_moves_below_those_with_as_many_of_the_words() {
        // A guide with all three words too keeps the record below it, and
        // the guides with one word stay below the record.
        let mut pages = RETIRED.to_vec();
        pages.push((
            "guides/changes.md",
            "---\ntype: live\ntitle: Changes\n---\n\nWhat changed when offline sync was retired.\n",
        ));
        let project = project_of(&pages);
        let ranked = found(&project, "offline sync retired", Order::Relevance);
        let listed = addresses(&ranked);
        assert_eq!(
            &listed[..2],
            ["guides/changes.md", "records/retired.md#offline-sync"],
            "{listed:?}"
        );
        assert!(
            ranked.sections[2..]
                .iter()
                .all(|s| !s.after && !s.lacks.is_empty())
        );
    }

    #[test]
    fn a_heading_that_is_the_whole_query_is_not_moved() {
        let project = project_of(&[
            (
                "guides/setup.md",
                "---\ntype: live\ntitle: Setup\n---\n\nSetup can send webhooks, and webhooks retry.\n",
            ),
            (
                "guides/alerts.md",
                "---\ntype: live\ntitle: Alerts\n---\n\nAlerts may go out as webhooks too.\n",
            ),
            (
                "records/old-api.md",
                "---\ntype: record\ntitle: Old API\n---\n\n## Webhooks\n\nThe old API sent webhooks once.\n\n## Polling\n\nClients polled where webhooks failed.\n",
            ),
        ]);
        let ranked = found(&project, "webhooks", Order::Relevance);
        assert_eq!(
            addresses(&ranked),
            [
                "records/old-api.md#webhooks",
                "guides/setup.md",
                "guides/alerts.md",
                "records/old-api.md#polling",
            ],
            "{:?}",
            ranked.sections
        );
    }

    #[test]
    fn a_type_that_comes_after_is_still_found_alone() {
        let project = project();
        let ranked = found(&project, "archive", Order::Relevance);
        let listed: Vec<&str> = ranked.sections.iter().map(|s| s.address.as_str()).collect();
        assert_eq!(listed, ["study.md#archive"]);
        assert!(ranked.sections[0].after);
    }

    #[test]
    fn path_order_is_unchanged() {
        let project = project();
        let places = found(&project, "budget", Order::Path);
        // Titles first, so the study's, though its type comes after in
        // relevance order.
        assert_eq!(places.places[0].file, "study.md");
        assert_eq!(places.places[0].kind, "title");
    }
}

#[cfg(test)]
mod long_pages {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use ascribe_core::FileId;

    use super::*;

    /// A project of one page: `body` under a title, then enough sections
    /// of other words to make the page as long as `filler` says.
    fn project(body: &str, filler: usize) -> Project {
        let model_text = "spec = \"0.1\"\n";
        let model = ascribe_model::load_str(model_text, FileId::new(0)).expect("a model");
        let mut text = format!("---\ntitle: Handbook\n---\n\n{body}\n");
        let mut n = 0;
        while text.len() < filler {
            n += 1;
            text.push_str(&format!(
                "\n## Gardening {n}\n\nAssorted remarks on hedges, weather, and travel plans for the season ahead, kept here for later.\n"
            ));
        }
        let root = std::env::temp_dir().join("ascribe-search-long-pages");
        Project::new(
            ascribe_check::in_memory(
                root,
                RelPath::root(),
                model,
                model_text.to_owned(),
                [(RelPath::parse("handbook.md").unwrap(), text)],
            )
            .snapshot(),
        )
    }

    fn first(project: &Project, query: &str) -> SearchSection {
        let found = search(
            project,
            project.index(),
            &Readings::default(),
            &Search {
                order: Order::Relevance,
                ..Search {
                    query,
                    builds: &[],
                    scope: None,
                    page_type: None,
                    case: false,
                    word: false,
                    summary: false,
                    limit: 50,
                    order: Order::Relevance,
                    fold: false,
                }
            },
        )
        .unwrap();
        found.sections.into_iter().next().unwrap()
    }

    const LOCKERS: &str = "## Storage lockers\n\nEach visitor could keep a bag in a locker by the door.\n\n### Why we dropped them\n\nThey cost more to run than they saved.\n";

    #[test]
    fn a_subsection_of_a_long_page_is_found_by_its_parent_heading_s_words() {
        let long = project(LOCKERS, 2 * LONG_PAGE);
        let section = first(&long, "why were the storage lockers dropped");
        assert_eq!(
            section.heading.as_deref(),
            Some("Why we dropped them"),
            "{section:?}"
        );
        assert_eq!(section.has, ["why", "the", "storage", "lockers", "dropped"]);
        assert!(section.lacks.is_empty());
        // On a short page, the same subsection has only its own words, and
        // the section with more of them comes first.
        let short = project(LOCKERS, 0);
        let section = first(&short, "why were the storage lockers dropped");
        assert_eq!(section.heading.as_deref(), Some("Storage lockers"));
    }

    #[test]
    fn a_subsection_of_a_long_page_is_found_by_its_subject_s_opening() {
        let body = "## Storage lockers\n\nEach visitor could keep a bag in a locker by the door.\n\n### Costs\n\nThey cost more to run than they saved.\n";
        let long = project(body, 2 * LONG_PAGE);
        let section = first(&long, "visitor bag costs");
        assert_eq!(section.heading.as_deref(), Some("Costs"));
        assert_eq!(section.has, ["visitor", "bag", "costs"]);
    }

    #[test]
    fn a_heading_every_other_is_under_names_the_page_and_isn_t_a_subject() {
        let body =
            format!("# Handbook of the house\n\nThe opening of the whole file.\n\n{LOCKERS}");
        let long = project(&body, 2 * LONG_PAGE);
        // Under the H1 alone, `## Storage lockers` has no parent heading and
        // no subject but itself.
        let section = first(&long, "house opening lockers");
        assert_ne!(
            section.heading.as_deref(),
            Some("Storage lockers"),
            "{section:?}"
        );
    }

    #[test]
    fn a_section_names_the_headings_it_s_under_on_any_page() {
        let body =
            format!("# Handbook of the house\n\nThe opening of the whole file.\n\n{LOCKERS}");
        for filler in [0, 2 * LONG_PAGE] {
            let page = project(&body, filler);
            let section = first(&page, "dropped them cost");
            assert_eq!(section.heading.as_deref(), Some("Why we dropped them"));
            // The H1 names the page, so it isn't one of them.
            assert_eq!(section.parents, ["Storage lockers"], "{filler}");
            let lockers = first(&page, "storage lockers");
            assert_eq!(lockers.heading.as_deref(), Some("Storage lockers"));
            assert!(lockers.parents.is_empty(), "{lockers:?}");
        }
    }
}

#[cfg(test)]
mod whole_query {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use ascribe_core::FileId;

    use super::*;

    /// A project of the pages `pages`, each a path and its text.
    fn project(pages: &[(&str, String)]) -> Project {
        let model_text = "spec = \"0.1\"\n";
        let model = ascribe_model::load_str(model_text, FileId::new(0)).expect("a model");
        let root = std::env::temp_dir().join("ascribe-search-whole-query");
        Project::new(
            ascribe_check::in_memory(
                root,
                RelPath::root(),
                model,
                model_text.to_owned(),
                pages
                    .iter()
                    .map(|(path, text)| (RelPath::parse(path).unwrap(), text.clone())),
            )
            .snapshot(),
        )
    }

    fn found(project: &Project, query: &str, case: bool) -> Vec<SearchSection> {
        search(
            project,
            project.index(),
            &Readings::default(),
            &Search {
                query,
                builds: &[],
                scope: None,
                page_type: None,
                case,
                word: false,
                summary: false,
                limit: 50,
                order: Order::Relevance,
                fold: false,
            },
        )
        .unwrap()
        .sections
    }

    /// A page with one section whose heading is "Save and restore", and a
    /// page whose title shares its words, with seven sections that say them
    /// over and over: the shape of the report on #1608.
    fn snapshots() -> Project {
        let basics = "---\ntitle: Basics\n---\n\n## Getting set up\n\nInstall the tool and open a session.\n\n## Save and restore\n\nA session can be written to a file and read back later.\n".to_owned();
        let mut snapshots =
            "---\ntitle: \"Session snapshots: save, tag and restore\"\n---\n\nSnapshots save a session and restore it.\n".to_owned();
        for heading in [
            "Taking a snapshot",
            "Tagging saves",
            "Restoring a tag",
            "Saves on a timer",
            "Restoring after a crash",
            "Sharing saves",
            "Pruning old restores",
        ] {
            snapshots.push_str(&format!(
                "\n## {heading}\n\nEach save is a file to restore: restore a save, or save over it and restore it later.\n"
            ));
        }
        project(&[("basics.md", basics), ("snapshots.md", snapshots)])
    }

    fn first(sections: &[SearchSection]) -> (&str, Option<&str>) {
        let first = &sections[0];
        (first.page.as_str(), first.heading.as_deref())
    }

    #[test]
    fn a_heading_that_is_the_whole_query_comes_first() {
        let project = snapshots();
        for query in [
            "save and restore",
            "Save and Restore",
            "save restore",
            "save, and restore!",
        ] {
            let sections = found(&project, query, false);
            assert_eq!(
                first(&sections),
                ("basics.md", Some("Save and restore")),
                "{query}: {:?}",
                sections.iter().map(|s| &s.heading).collect::<Vec<_>>()
            );
        }
        // Its words in another order, or with another word, aren't the
        // heading: the scores order them.
        for query in ["restore and save", "save and restore sessions"] {
            let sections = found(&project, query, false);
            assert_eq!(sections[0].page, "snapshots.md", "{query}");
            assert!(
                sections.windows(2).all(|w| w[0].score >= w[1].score),
                "{query}: best first"
            );
        }
    }

    #[test]
    fn a_title_that_is_the_whole_query_puts_its_page_s_first_section_first() {
        let snapshots = snapshots();
        let sections = found(&snapshots, "session snapshots save, tag and restore", false);
        let first = &sections[0];
        assert_eq!(
            (first.page.as_str(), first.id.as_deref()),
            ("snapshots.md", None)
        );
        // Only the first section: the page's next one is ordered by its
        // score.
        let basics = project(&[(
            "basics.md",
            "---\ntitle: Save and restore\n---\n\n## Setting up\n\nNothing to save.\n\n## Other\n\nSave and restore, save and restore, save and restore.\n".to_owned(),
        )]);
        let sections = found(&basics, "save and restore", false);
        assert_eq!(sections[0].heading.as_deref(), Some("Setting up"));
    }

    #[test]
    fn with_case_matched_the_heading_s_case_is_the_query_s() {
        let project = snapshots();
        let sections = found(&project, "Save and restore", true);
        assert_eq!(first(&sections), ("basics.md", Some("Save and restore")));
        let sections = found(&project, "save and restore", true);
        assert_ne!(first(&sections), ("basics.md", Some("Save and restore")));
    }

    #[test]
    fn whole_words_leave_out_the_stop_words_unless_all_are() {
        assert_eq!(
            rank::whole_words("How to Save and restore", false),
            ["save", "restore"]
        );
        assert_eq!(rank::whole_words("How to", false), ["how", "to"]);
        assert!(rank::whole_words("", false).is_empty());
    }
}

#[cfg(test)]
mod as_written {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use ascribe_core::FileId;

    use super::*;

    /// A project of the pages `pages`, each a path and its text.
    fn project(pages: &[(String, String)]) -> Project {
        let model_text = "spec = \"0.1\"\n";
        let model = ascribe_model::load_str(model_text, FileId::new(0)).expect("a model");
        let root = std::env::temp_dir().join("ascribe-search-as-written");
        Project::new(
            ascribe_check::in_memory(
                root,
                RelPath::root(),
                model,
                model_text.to_owned(),
                pages
                    .iter()
                    .map(|(path, text)| (RelPath::parse(path).unwrap(), text.clone())),
            )
            .snapshot(),
        )
    }

    fn found(project: &Project, query: &str) -> Vec<SearchSection> {
        found_with(project, query, false)
    }

    fn found_with(project: &Project, query: &str, word: bool) -> Vec<SearchSection> {
        search(
            project,
            project.index(),
            &Readings::default(),
            &Search {
                query,
                builds: &[],
                scope: None,
                page_type: None,
                case: false,
                word,
                summary: false,
                limit: 50,
                order: Order::Relevance,
                fold: false,
            },
        )
        .unwrap()
        .sections
    }

    /// The shape of the report on #1619: one page whose one paragraph of
    /// about 760 words names `depth=` once among 56 options, and 15 pages of
    /// about 125 words that each say "the depth" once.
    fn options() -> Project {
        let mut options = String::new();
        for n in 0..56 {
            let name = if n == 30 {
                "depth".to_owned()
            } else {
                format!("option{n}")
            };
            options.push_str(&format!(
                "`{name}=` sets how the render tool lays out its output, and its default is the value the tool was built with. "
            ));
        }
        let mut pages = vec![(
            "render-tools.md".to_owned(),
            format!("---\ntitle: Render tools\n---\n\n{options}\n"),
        )];
        for n in 0..15 {
            let filler = "A page about something else entirely, written so that it runs on for a while with ordinary words in it. ".repeat(6);
            pages.push((
                format!("other-{n}.md"),
                format!("---\ntitle: Other page {n}\n---\n\n{filler}It mentions the depth once.\n"),
            ));
        }
        project(&pages)
    }

    #[test]
    fn a_word_written_with_punctuation_finds_it_as_written_first() {
        let project = options();
        let plain = found(&project, "depth");
        assert_eq!(plain.len(), 16);
        assert_ne!(
            plain[0].page, "render-tools.md",
            "the shape the report gives: the long section scores lowest"
        );
        for query in ["depth=", "`depth=`", "depth= option", "depth=.", "DEPTH="] {
            let sections = found(&project, query);
            assert_eq!(sections[0].page, "render-tools.md", "{query}");
            assert_eq!(sections.len(), 16, "{query}: the rest still match");
        }
        // A plain word, or one that ends a sentence, orders as before, and
        // so does a word in backticks every section has as written.
        for query in ["depth?", "depth.", "depth,", "`depth`"] {
            let sections = found(&project, query);
            let pages: Vec<_> = sections.iter().map(|s| &s.page).collect();
            let plain: Vec<_> = plain.iter().map(|s| &s.page).collect();
            assert_eq!(pages, plain, "{query}");
        }
    }

    #[test]
    fn among_sections_with_it_as_written_the_scores_order_them() {
        let project = project(&[
            (
                "a.md".to_owned(),
                "---\ntitle: A\n---\n\nSet `depth=` here, then depth again: depth.\n".to_owned(),
            ),
            (
                "b.md".to_owned(),
                "---\ntitle: B\n---\n\nA long paragraph that sets `depth=` once among many other words that say nothing much at all about it.\n".to_owned(),
            ),
            (
                "c.md".to_owned(),
                "---\ntitle: C\n---\n\nDepth, depth, depth.\n".to_owned(),
            ),
        ]);
        let sections = found(&project, "depth=");
        let pages: Vec<_> = sections.iter().map(|s| s.page.as_str()).collect();
        assert_eq!(pages, ["a.md", "b.md", "c.md"]);
    }

    #[test]
    fn with_whole_words_it_is_found_as_written_only_as_a_whole_word() {
        let project = project(&[
            (
                "a.md".to_owned(),
                "---\ntitle: A\n---\n\nSet `maxdepth=` here. The depth is one of many settings this long paragraph names, with other words that say nothing much about it.\n".to_owned(),
            ),
            (
                "b.md".to_owned(),
                "---\ntitle: B\n---\n\nThe depth.\n".to_owned(),
            ),
        ]);
        let pages = |sections: Vec<SearchSection>| -> Vec<String> {
            sections.into_iter().map(|s| s.page).collect()
        };
        // Inside a longer word, `maxdepth=` has `depth=` as written.
        assert_eq!(
            pages(found_with(&project, "depth=", false)),
            ["a.md", "b.md"]
        );
        // With `--word`, it doesn't, and the scores order them.
        assert_eq!(
            pages(found_with(&project, "depth=", true)),
            ["b.md", "a.md"]
        );
    }

    #[test]
    fn with_whole_words_a_phrase_matches_only_as_whole_words() {
        let project = project(&[
            (
                "a.md".to_owned(),
                "---\ntitle: A\n---\n\nThe page types list, with page types again and page types once more.\n".to_owned(),
            ),
            (
                "b.md".to_owned(),
                "---\ntitle: B\n---\n\nA page type.\n".to_owned(),
            ),
        ]);
        let pages = |sections: &[SearchSection]| -> Vec<String> {
            sections.iter().map(|s| s.page.clone()).collect()
        };
        // Without `--word`, the phrase is found inside "page types" too.
        let inside = found_with(&project, "\"page type\"", false);
        assert_eq!(pages(&inside), ["a.md", "b.md"]);
        // With it, only where it's whole: as path order lists it.
        let whole = found_with(&project, "\"page type\"", true);
        assert_eq!(pages(&whole), ["b.md"]);
        assert!(whole[0].lacks.is_empty());
        let lines: Vec<u32> = whole[0].places.iter().map(|p| p.line).collect();
        assert_eq!(lines, [5], "the place path order lists");
        assert_eq!(whole[0].places_total, 1);
    }

    #[test]
    fn written_is_the_word_as_typed_when_ranking_drops_something() {
        let word = |text: &str| reading::Word {
            text: text.to_owned(),
            phrase: false,
            needed: true,
        };
        let written = |text: &str| rank::written(&word(text));
        assert_eq!(written("depth=").as_deref(), Some("depth="));
        assert_eq!(written("--depth").as_deref(), Some("--depth"));
        assert_eq!(written("depth()").as_deref(), Some("depth()"));
        assert_eq!(written("llms.txt").as_deref(), Some("llms.txt"));
        assert_eq!(written("llms.txt?").as_deref(), Some("llms.txt"));
        assert_eq!(written("`depth`").as_deref(), Some("depth"));
        assert_eq!(written("`depth.`").as_deref(), Some("depth."));
        for plain in [
            "depth",
            "depth?",
            "depth.",
            "what's",
            "it\u{2019}s",
            "--",
            "``",
        ] {
            assert_eq!(written(plain), None, "{plain}");
        }
        let phrase = reading::Word {
            text: "depth=".to_owned(),
            phrase: true,
            needed: true,
        };
        assert_eq!(rank::written(&phrase), None);
    }
}
