//! Tables from data files (SPEC §4.14): a `@table` reads a JSON file
//! through a source, as a `@snippet` reads code (SPEC §4.8), and shows the
//! array of objects a JSON Pointer names as a table, one row for each
//! object and one column for each key `columns` names.
//!
//! This is the one implementation of the rules for tables: the source index
//! ([`crate::Project`]) and the file-level checks (`ascribe-check`) both call
//! [`read_table`], so `ascribe check`, the build, and the language server
//! can't disagree about what a table shows. It covers:
//!
//! - reading an address, `<source>:<path>#<pointer>` ([`parse_table_address`]);
//! - the columns, their headers, and how each column's cells are written
//!   ([`Columns`]);
//! - finding the file through its source, as a snippet's is found, and
//!   reading it as JSON;
//! - following the pointer, and turning each object into a row
//!   ([`DataTable`]), or saying why it can't ([`TableReading::issues`]).

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use ascribe_core::{FileId, Issue, Location, RelPath, Span, diagnostics, percent_decode};
use ascribe_model::{ContentModel, suggest};
use ascribe_syntax::{
    Alignment, DirectiveLine, Inline, InlineKind, PrimaryValue, Table, TableCell, TableRow,
    cell_inlines,
};
use serde_json::Value;

use crate::fs::FileSystem;
use crate::json_schema::spans::{Place, places, token};
use crate::snippet::{
    Address, AddressError, CodeFile, CodeFiles, SnippetError, parse_address, source_file,
};

/// A table's address (SPEC §4.14): a file of a source, `<source>:<path>`,
/// and a JSON Pointer to the array of rows after `#`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableAddress {
    /// The file, as a snippet's address names one, with no region.
    pub file: Address,
    /// The JSON Pointer, percent-decoded: `""` for the whole file, or
    /// `/` and each step.
    pub pointer: String,
}

impl TableAddress {
    /// The pointer's steps, with `~1` read as `/` and `~0` as `~`.
    pub fn steps(&self) -> Vec<String> {
        steps(&self.pointer)
    }
}

/// Reads a `@table` primary as an address (SPEC Appendix A
/// `table-address`).
pub fn parse_table_address(primary: &str) -> Result<TableAddress, AddressError> {
    let (file, pointer) = match primary.split_once('#') {
        Some((file, pointer)) => (file, Some(pointer)),
        None => (primary, None),
    };
    let file = parse_address(file)?;
    let pointer = percent_decode(pointer.unwrap_or_default());
    if !pointer.is_empty() && !pointer.starts_with('/') {
        return Err(AddressError::Invalid("a JSON Pointer starts with `/`"));
    }
    let mut rest = pointer.as_str();
    while let Some(at) = rest.find('~') {
        rest = &rest[at + 1..];
        if !rest.starts_with(['0', '1']) {
            return Err(AddressError::Invalid(
                "in a JSON Pointer, `~` is followed by `0` or `1`: `~0` stands for `~` and `~1` for `/`",
            ));
        }
    }
    Ok(TableAddress { file, pointer })
}

fn steps(pointer: &str) -> Vec<String> {
    if pointer.is_empty() {
        return Vec::new();
    }
    pointer
        .split('/')
        .skip(1)
        .map(|s| s.replace("~1", "/").replace("~0", "~"))
        .collect()
}

/// How a column's cells are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellKind {
    /// As literal text, the default.
    Text,
    /// As inline Markdown, with phrases (`markdown=`).
    Markdown,
    /// As code (`code=`).
    Code,
}

/// One column: a key of the rows, and its header.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    /// The key.
    pub key: String,
    /// The header: the label after the colon, or else the key.
    pub header: String,
    /// How its cells are written.
    pub kind: CellKind,
}

/// A `@table` directive (SPEC §4.14), as the index records it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableUse {
    /// The directive line.
    pub span: Span,
    /// The primary, when there is one (the parser reports a missing one).
    pub primary: Option<Span>,
    /// The primary as written.
    pub written: String,
    /// The primary read as an address; `None` without a primary.
    pub address: Option<Result<TableAddress, AddressError>>,
    /// `columns`, as written, and its value's span; `None` without it (the
    /// attribute checks report a missing one).
    pub columns: Option<(String, Span)>,
    /// `markdown`'s members, and its value's span.
    pub markdown: Option<(Vec<String>, Span)>,
    /// `code`'s members, and its value's span.
    pub code: Option<(Vec<String>, Span)>,
}

impl TableUse {
    /// Reads a `@table` directive line.
    pub fn of(line: &DirectiveLine) -> TableUse {
        let value = |key: &str| {
            line.attributes
                .as_ref()
                .and_then(|a| a.get(key))
                .and_then(|a| a.value.as_ref())
        };
        let set = |key: &str| {
            value(key).map(|v| {
                (
                    v.members().into_iter().map(str::to_owned).collect(),
                    v.span(),
                )
            })
        };
        let written = match &line.primary {
            Some(PrimaryValue::Identifier(p)) => Some(p.text.clone()),
            _ => None,
        };
        TableUse {
            span: line.span,
            primary: line.primary.as_ref().map(PrimaryValue::span),
            address: written.as_deref().map(parse_table_address),
            written: written.unwrap_or_default(),
            columns: value("columns").and_then(|v| v.as_text().map(|t| (t.to_owned(), v.span()))),
            markdown: set("markdown"),
            code: set("code"),
        }
    }

    /// The columns, or the issues that keep `columns`, `markdown`, and
    /// `code` from giving them, located in `file`.
    pub fn columns(&self, file: FileId) -> Result<Vec<Column>, Vec<Issue>> {
        let Some((written, at)) = &self.columns else {
            return Err(Vec::new());
        };
        let here = Location::new(file, *at);
        let mut issues = Vec::new();
        let mut columns: Vec<Column> = Vec::new();
        for entry in written.split(',') {
            let (key, header) = match entry.split_once(':') {
                Some((key, header)) => (key.trim(), Some(header.trim())),
                None => (entry.trim(), None),
            };
            if key.is_empty() {
                issues.push(Issue::new(diagnostics::TABLE_COLUMNS, here).with_variant("empty"));
                continue;
            }
            if header == Some("") {
                issues.push(
                    Issue::new(diagnostics::TABLE_COLUMNS, here)
                        .with_variant("header-empty")
                        .with_arg("column", key),
                );
                continue;
            }
            if columns.iter().any(|c| c.key == key) {
                issues.push(
                    Issue::new(diagnostics::TABLE_COLUMNS, here)
                        .with_variant("duplicate")
                        .with_arg("column", key),
                );
                continue;
            }
            columns.push(Column {
                key: key.to_owned(),
                header: header.unwrap_or(key).to_owned(),
                kind: CellKind::Text,
            });
        }
        let listed = columns
            .iter()
            .map(|c| format!("`{}`", c.key))
            .collect::<Vec<_>>()
            .join(", ");
        for (attribute, set, kind) in [
            ("markdown", &self.markdown, CellKind::Markdown),
            ("code", &self.code, CellKind::Code),
        ] {
            let Some((members, at)) = set else { continue };
            for member in members {
                match columns.iter_mut().find(|c| c.key == *member) {
                    Some(column) if column.kind != CellKind::Text && column.kind != kind => {
                        issues.push(
                            Issue::new(diagnostics::TABLE_COLUMNS, Location::new(file, *at))
                                .with_variant("both")
                                .with_arg("column", member.clone()),
                        );
                    }
                    Some(column) => column.kind = kind,
                    None => issues.push(
                        Issue::new(diagnostics::TABLE_COLUMNS, Location::new(file, *at))
                            .with_arg("attribute", attribute)
                            .with_arg("column", member.clone())
                            .with_arg("columns", listed.clone()),
                    ),
                }
            }
        }
        if issues.is_empty() {
            Ok(columns)
        } else {
            Err(issues)
        }
    }
}

/// A table read from a data file: what a `@table` shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataTable {
    /// The address, as written.
    pub address: String,
    /// The data file's path from the project root.
    pub path: RelPath,
    /// The data file's id, as a code file's (SPEC §4.8).
    pub file: FileId,
    /// The data file's text.
    pub text: Arc<str>,
    /// The header of each column.
    pub headers: Vec<String>,
    /// The key of each column.
    pub keys: Vec<String>,
    /// Each row's cells, one for each column.
    pub rows: Vec<Vec<Cell>>,
    /// For a data file of a source in another repository (SPEC §7.4), the
    /// names of the content model's sources, which a link in a Markdown
    /// cell may still name; `None` for the project's own data, whose
    /// Markdown cells are read as prose is (SPEC §4.14).
    pub sourced: Option<Vec<String>>,
}

impl DataTable {
    /// The text of its headers and cells, in bytes, as a page's expansion
    /// counts it.
    pub fn bytes(&self) -> usize {
        let cells: usize = self.rows.iter().flatten().map(|c| c.text().len()).sum();
        self.headers.iter().map(String::len).sum::<usize>() + cells
    }

    /// The table as the page shows it: a table block whose every span is
    /// `at`, the directive's. A text cell is one text node, a code cell a
    /// code span for each value, with `, ` between them, and a Markdown cell
    /// its inline content, phrase candidates included (SPEC §4.14).
    pub fn as_syntax(&self, at: Span) -> Table {
        let text = |text: &str| -> Vec<Inline> {
            if text.is_empty() {
                return Vec::new();
            }
            vec![Inline {
                span: at,
                kind: InlineKind::Text(one_line(text)),
            }]
        };
        let row = |header: bool, cells: Vec<Vec<Inline>>| TableRow {
            span: at,
            header,
            cells: cells
                .into_iter()
                .map(|inlines| TableCell { span: at, inlines })
                .collect(),
            attributes: None,
        };
        let mut rows = vec![row(true, self.headers.iter().map(|h| text(h)).collect())];
        for cells in &self.rows {
            let cells = cells
                .iter()
                .map(|cell| match cell {
                    Cell::Text(t) => text(t),
                    Cell::Markdown(m) => self.markdown(m, at).0,
                    Cell::Code(spans) => {
                        let mut out = Vec::new();
                        for (i, code) in spans.iter().enumerate() {
                            if i > 0 {
                                out.push(Inline {
                                    span: at,
                                    kind: InlineKind::Text(", ".to_owned()),
                                });
                            }
                            out.push(Inline {
                                span: at,
                                kind: InlineKind::Code(one_line(code)),
                            });
                        }
                        out
                    }
                })
                .collect();
            rows.push(row(false, cells));
        }
        Table {
            rows,
            alignments: vec![Alignment::None; self.headers.len()],
        }
    }
}

impl DataTable {
    /// A Markdown cell's inline content (SPEC §4.14), with every span `at`,
    /// and what it shows as text that the cell writes as HTML, a link, or an
    /// image: nothing for the project's own data. In a cell of a data file
    /// from another repository, raw HTML is text, and a link or an image
    /// whose destination has a scheme other than `http`, `https`, or
    /// `mailto`, and isn't a source's name, is its text.
    pub fn markdown(&self, text: &str, at: Span) -> (Vec<Inline>, Vec<String>) {
        let inlines = cell_inlines(text, at);
        let mut shown = Vec::new();
        match &self.sourced {
            None => (inlines, shown),
            Some(sources) => (restrain(inlines, sources, &mut shown), shown),
        }
    }

    /// The Markdown cells that show something as text that the data writes
    /// as HTML, a link, or an image ([`DataTable::markdown`]): each with its
    /// row, from 1, its column's key, and what it shows as text, in the
    /// order the table shows them.
    pub fn shown_as_text(&self) -> Vec<ShownAsText> {
        let mut out = Vec::new();
        if self.sourced.is_none() {
            return out;
        }
        for (n, cells) in self.rows.iter().enumerate() {
            for (cell, key) in cells.iter().zip(&self.keys) {
                let Cell::Markdown(text) = cell else { continue };
                let (_, shown) = self.markdown(text, Span::new(0, 0));
                if !shown.is_empty() {
                    out.push(ShownAsText {
                        row: n + 1,
                        column: key.clone(),
                        shown,
                    });
                }
            }
        }
        out
    }

    /// The links in its Markdown cells, in the order the table shows them,
    /// row by row and cell by cell, each with every span `at`: the links
    /// [`DataTable::as_syntax`] holds, as [`links_mut`] finds them. A link
    /// there is resolved and checked as a link in prose is, from the file
    /// the `@table` is written in (SPEC §4.14, §5.2).
    pub fn links(&self, at: Span) -> Vec<Inline> {
        let mut table = self.as_syntax(at);
        links_mut(&mut table)
            .into_iter()
            .map(|l| l.clone())
            .collect()
    }
}

/// A Markdown cell of a data file from another repository that shows
/// something as text (SPEC §4.14).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownAsText {
    /// The row, from 1.
    pub row: usize,
    /// The column's key.
    pub column: String,
    /// What it shows as text, each as a message names it: raw HTML in a
    /// code span, and a link or an image by its destination.
    pub shown: Vec<String>,
}

/// The schemes a link or an image in a cell of a data file from another
/// repository may have (SPEC §4.14).
const SCHEMES: [&str; 3] = ["http", "https", "mailto"];

/// `inlines` with raw HTML as text, and each link or image whose
/// destination has a scheme other than [`SCHEMES`] and a source's name as
/// its text, with what each shows as text in `shown`.
fn restrain(inlines: Vec<Inline>, sources: &[String], shown: &mut Vec<String>) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::with_capacity(inlines.len());
    let push = |out: &mut Vec<Inline>, inline: Inline| match (out.last_mut(), &inline.kind) {
        // Text that touches is one node, as the parser gives it.
        (
            Some(Inline {
                kind: InlineKind::Text(before),
                ..
            }),
            InlineKind::Text(after),
        ) => before.push_str(after),
        _ => out.push(inline),
    };
    for inline in inlines {
        let span = inline.span;
        match inline.kind {
            InlineKind::Html(html) => {
                shown.push(format!("`{}`", shorten(&html)));
                push(
                    &mut out,
                    Inline {
                        span,
                        kind: InlineKind::Text(html),
                    },
                );
            }
            InlineKind::Link(link) if !allowed(&link.destination, sources) => {
                shown.push(format!("a link to `{}`", shorten(&link.destination)));
                for child in restrain(link.children, sources, shown) {
                    push(&mut out, child);
                }
            }
            // An image never names a file through a source (SPEC §7.3), so
            // `data:` is a URL in an image even with a source named `data`.
            InlineKind::Image(image) if !allowed(&image.destination, &[]) => {
                shown.push(format!("an image from `{}`", shorten(&image.destination)));
                for child in restrain(image.children, sources, shown) {
                    push(&mut out, child);
                }
            }
            InlineKind::Link(mut link) => {
                link.children = restrain(link.children, sources, shown);
                push(
                    &mut out,
                    Inline {
                        span,
                        kind: InlineKind::Link(link),
                    },
                );
            }
            InlineKind::Image(mut image) => {
                image.children = restrain(image.children, sources, shown);
                push(
                    &mut out,
                    Inline {
                        span,
                        kind: InlineKind::Image(image),
                    },
                );
            }
            InlineKind::Emphasis(children) => push(
                &mut out,
                Inline {
                    span,
                    kind: InlineKind::Emphasis(restrain(children, sources, shown)),
                },
            ),
            InlineKind::Strong(children) => push(
                &mut out,
                Inline {
                    span,
                    kind: InlineKind::Strong(restrain(children, sources, shown)),
                },
            ),
            kind => push(&mut out, Inline { span, kind }),
        }
    }
    out
}

/// Whether a link or an image in a cell of a data file from another
/// repository keeps its destination: one with no scheme, a project path or
/// a `#id`, or with `http`, `https`, or `mailto`, or one of `sources`'
/// names, which names a file through it in a link (SPEC §5.2). A browser skips whitespace and
/// control characters in a URL, so `java\tscript:` is read as
/// `javascript:`; they're skipped here too. Anything that ends at a `:`
/// before a `/`, `?`, or `#` is a scheme, even one a URL can't have.
/// A source's name is kept whether the source is a folder or another
/// repository: a link through either shows the file's path as text and
/// links nowhere (SPEC §5.2), and a file it can't read is an error that
/// stops the build.
fn allowed(destination: &str, sources: &[String]) -> bool {
    let read: String = destination
        .chars()
        .filter(|c| !c.is_whitespace() && !c.is_control())
        .collect();
    let Some(end) = read.find([':', '/', '?', '#']) else {
        return true;
    };
    if !read[end..].starts_with(':') {
        return true;
    }
    let scheme = &read[..end];
    SCHEMES.iter().any(|s| s.eq_ignore_ascii_case(scheme)) || sources.iter().any(|s| s == scheme)
}

/// Text as a message quotes it: on one line, and at most 60 characters,
/// since a `data:` URL can run to thousands.
fn shorten(text: &str) -> String {
    let text = one_line(text);
    match text.char_indices().nth(60) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text,
    }
}

/// The links in a table's cells, in order: row by row, cell by cell, and
/// in a cell in the order they're written. The one walk that pairs a
/// table's links with what each resolves to ([`DataTable::links`], and the
/// build's).
pub fn links_mut(table: &mut Table) -> Vec<&mut Inline> {
    let mut out = Vec::new();
    for row in &mut table.rows {
        for cell in &mut row.cells {
            push_links(&mut cell.inlines, &mut out);
        }
    }
    out
}

/// [`links_mut`], read only: the same links in the same order.
pub fn links(table: &Table) -> Vec<&Inline> {
    fn push<'a>(inlines: &'a [Inline], out: &mut Vec<&'a Inline>) {
        for inline in inlines {
            match &inline.kind {
                InlineKind::Link(_) => out.push(inline),
                InlineKind::Emphasis(children) | InlineKind::Strong(children) => {
                    push(children, out);
                }
                InlineKind::Image(image) => push(&image.children, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for row in &table.rows {
        for cell in &row.cells {
            push(&cell.inlines, &mut out);
        }
    }
    out
}

/// The links in `inlines`. A link holds no link (CommonMark), so a link's
/// own text isn't searched.
fn push_links<'a>(inlines: &'a mut [Inline], out: &mut Vec<&'a mut Inline>) {
    for inline in inlines {
        if matches!(inline.kind, InlineKind::Link(_)) {
            out.push(inline);
            continue;
        }
        match &mut inline.kind {
            InlineKind::Emphasis(children) | InlineKind::Strong(children) => {
                push_links(children, out);
            }
            InlineKind::Image(image) => push_links(&mut image.children, out),
            _ => {}
        }
    }
}

/// Text on one line, as a cell holds it: each line break a space.
fn one_line(text: &str) -> String {
    text.replace("\r\n", " ").replace(['\n', '\r'], " ")
}

/// A cell of a [`DataTable`]. An empty cell is `Text` with no text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    /// Literal text.
    Text(String),
    /// Inline Markdown, with phrases.
    Markdown(String),
    /// Code: one code span for a value, one for each item of a list.
    Code(Vec<String>),
}

impl Cell {
    /// The cell's text as a reader sees it, before phrases or markup: its
    /// code spans joined with commas.
    pub fn text(&self) -> String {
        match self {
            Cell::Text(text) | Cell::Markdown(text) => text.clone(),
            Cell::Code(spans) => spans.join(", "),
        }
    }
}

/// What reading a `@table` gives: the table, when it has no error, and its
/// problems, as file-level issues (SPEC §8.2).
#[derive(Clone, Debug, Default)]
pub struct TableReading {
    /// The table; `None` when an error keeps it from being shown.
    pub table: Option<DataTable>,
    /// Its problems: errors, and the advice about a pointer by position.
    pub issues: Vec<Issue>,
}

/// Reads the table `table` names, through `fs` and the model's sources, with
/// its problems located in `file`. `code` holds the files read so far.
pub fn read_table(
    table: &TableUse,
    model: &ContentModel,
    fs: &dyn FileSystem,
    code: &CodeFiles,
    file: FileId,
) -> TableReading {
    let mut reading = TableReading::default();
    let at = Location::new(file, table.primary.unwrap_or(table.span));
    let columns = match table.columns(file) {
        Ok(columns) => Some(columns),
        Err(issues) => {
            reading.issues = issues;
            None
        }
    };
    // A missing primary is the parser's to report.
    let Some(address) = &table.address else {
        return reading;
    };
    let address = match address {
        Ok(address) => address,
        Err(error) => {
            let issue = Issue::new(diagnostics::TABLE_ADDRESS, at)
                .with_arg("address", table.written.clone());
            reading.issues.push(match error {
                AddressError::NoSource => issue.with_variant("no-source"),
                AddressError::Invalid(detail) => issue.with_arg("detail", *detail),
            });
            return reading;
        }
    };
    let data = match data_file(&address.file, model, fs, code) {
        Ok(data) => data,
        Err(issue) => {
            reading.issues.push(issue.at(at));
            return reading;
        }
    };
    let mut read = Reader {
        address,
        data: &data.file,
        places: &data.places,
        at,
        issues: Vec::new(),
    };
    let rows = read.rows(&data.value);
    let table = match (rows, columns) {
        (Some(rows), Some(columns)) => read.table(rows, &columns, &table.written),
        _ => None,
    };
    // A data file from another repository is text its maintainer wrote, not
    // the project's author (SPEC §4.14).
    let sourced = model
        .source(&address.file.source)
        .is_some_and(|s| s.git.is_some())
        .then(|| model.sources.iter().map(|s| s.name.clone()).collect());
    let table = table.map(|t| DataTable { sourced, ..t });
    reading.issues.append(&mut read.issues);
    if !reading
        .issues
        .iter()
        .any(|i| i.slug != diagnostics::TABLE_POINTER_POSITION)
    {
        reading.table = table;
    }
    reading
}

/// The data file a table's address names, and the place in it its pointer
/// names, when the pointer names something: for Go to Definition. `None`
/// when the address names no file that reads as JSON.
pub fn table_target(
    address: &TableAddress,
    model: &ContentModel,
    fs: &dyn FileSystem,
    code: &CodeFiles,
) -> Option<(Arc<CodeFile>, Option<Span>)> {
    let data = data_file(&address.file, model, fs, code).ok()?;
    let pointer = address
        .steps()
        .iter()
        .fold(String::new(), |at, step| format!("{at}/{}", token(step)));
    let place = data
        .places
        .get(&pointer)
        .map(|p| Span::new(p.value.start, p.value.end));
    Some((data.file, place))
}

/// A data file, read and parsed.
struct DataFile {
    file: Arc<CodeFile>,
    value: Value,
    places: HashMap<String, Place>,
}

/// An issue still to be located. Boxed, since it's the error of a
/// `Result` that's otherwise small.
struct Unplaced(Box<Issue>);

impl Unplaced {
    fn new(issue: Issue) -> Unplaced {
        Unplaced(Box::new(issue))
    }

    fn at(self, at: Location) -> Issue {
        Issue {
            location: at,
            ..*self.0
        }
    }
}

/// The data file an address names, read as JSON, or its problem.
fn data_file(
    address: &Address,
    model: &ContentModel,
    fs: &dyn FileSystem,
    code: &CodeFiles,
) -> Result<DataFile, Unplaced> {
    let nowhere = Location::new(FileId::new(0), Span::new(0, 0));
    let file_issue = |variant: Option<&'static str>| {
        let issue = Issue::new(diagnostics::TABLE_FILE, nowhere)
            .with_arg("path", address.path.clone())
            .with_arg("source", address.source.clone());
        match variant {
            Some(v) => issue.with_variant(v),
            None => issue,
        }
    };
    let file = match source_file(address, model, fs, code) {
        Ok((_, file)) => file,
        Err(SnippetError::UnknownSource) => {
            let names: Vec<&str> = model.sources.iter().map(|s| s.name.as_str()).collect();
            let issue = Issue::new(diagnostics::TABLE_ADDRESS, nowhere)
                .with_arg("source", address.source.clone());
            return Err(Unplaced::new(if names.is_empty() {
                issue.with_variant("source-none")
            } else if let Some(s) = suggest(&address.source, names.iter().copied()) {
                issue
                    .with_variant("source-suggestion")
                    .with_arg("suggestion", s)
            } else {
                issue
                    .with_variant("source-unknown")
                    .with_arg("sources", names.join(", "))
            }));
        }
        Err(SnippetError::Missing {
            actual: Some(actual),
        }) => {
            return Err(Unplaced::new(
                file_issue(Some("case")).with_arg("actual", actual),
            ));
        }
        Err(SnippetError::Missing { actual: None }) => {
            let remote = model
                .source(&address.source)
                .is_some_and(|s| s.git.is_some());
            return Err(Unplaced::new(file_issue(remote.then_some("no-copy"))));
        }
        Err(SnippetError::NotIncluded) => {
            return Err(Unplaced::new(file_issue(Some("not-included"))));
        }
        Err(SnippetError::Link) => return Err(Unplaced::new(file_issue(Some("link")))),
        Err(SnippetError::NotText(reason)) => {
            return Err(Unplaced::new(
                file_issue(Some("not-text")).with_arg("reason", reason),
            ));
        }
        // Only a snippet's region and tags give these.
        Err(SnippetError::Tags(file) | SnippetError::RegionMissing(file)) => file,
    };
    if !is_json(&file.path) {
        return Err(Unplaced::new(file_issue(Some("format"))));
    }
    let value: Value = match serde_json::from_str(&file.text) {
        Ok(value) => value,
        Err(e) => {
            return Err(Unplaced::new(
                file_issue(Some("not-json")).with_arg("reason", e.to_string()),
            ));
        }
    };
    let places = places(&file.text).unwrap_or_default();
    Ok(DataFile {
        file,
        value,
        places,
    })
}

/// Whether a file is read as JSON: its name ends in `.json`, in any case.
fn is_json(path: &RelPath) -> bool {
    path.file_name()
        .and_then(|name| name.rsplit_once('.'))
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("json"))
}

/// Follows a pointer, makes the rows, and collects the issues on the way.
struct Reader<'a> {
    address: &'a TableAddress,
    data: &'a CodeFile,
    places: &'a HashMap<String, Place>,
    at: Location,
    issues: Vec<Issue>,
}

impl<'a> Reader<'a> {
    /// The file as the address names it, `<source>:<path>`.
    fn file(&self) -> String {
        self.address.file.file()
    }

    /// Where the rows are, as messages name it.
    fn rows_at(&self) -> String {
        if self.address.pointer.is_empty() {
            format!("`{}`", self.file())
        } else {
            format!("`{}` in `{}`", self.address.pointer, self.file())
        }
    }

    /// The data file's text at a pointer, as related information.
    fn related(&self, pointer: &str) -> Option<Location> {
        let place = self.places.get(pointer)?;
        Some(Location::new(
            self.data.id,
            Span::new(place.value.start, place.value.end),
        ))
    }

    fn push(&mut self, issue: Issue, pointer: &str, label: &str) {
        let issue = match self.related(pointer) {
            Some(here) => issue.with_related(here, label),
            None => issue,
        };
        self.issues.push(issue);
    }

    /// The objects the pointer names, each with its pointer; `None` when
    /// it names nothing, or something other than an array of objects.
    fn rows<'v>(
        &mut self,
        root: &'v Value,
    ) -> Option<Vec<(String, &'v serde_json::Map<String, Value>)>> {
        let mut value = root;
        let mut pointer = String::new();
        for step in self.address.steps() {
            let next = match value {
                Value::Object(map) => match map.get(&step) {
                    Some(next) => next,
                    None => {
                        let keys: Vec<&str> = map.keys().map(String::as_str).collect();
                        let detail = format!("{} has no key `{step}`", self.place_name(&pointer));
                        let issue = self.pointer_missing(detail);
                        let issue = match suggest(&step, keys.iter().copied()) {
                            Some(s) => issue
                                .with_variant("suggestion")
                                .with_arg("suggestion", format!("{pointer}/{}", token(s))),
                            None => issue,
                        };
                        self.push(issue, &pointer.clone(), "here");
                        return None;
                    }
                },
                Value::Array(items) => match index(&step).and_then(|i| items.get(i)) {
                    Some(next) => {
                        self.issues.push(
                            Issue::new(diagnostics::TABLE_POINTER_POSITION, self.at)
                                .with_arg("pointer", self.address.pointer.clone())
                                .with_arg("step", step.clone()),
                        );
                        next
                    }
                    None => {
                        let detail = format!(
                            "{} is an array of {} {}, with no item `{step}`",
                            self.place_name(&pointer),
                            items.len(),
                            if items.len() == 1 { "item" } else { "items" },
                        );
                        let issue = self.pointer_missing(detail);
                        self.push(issue, &pointer.clone(), "here");
                        return None;
                    }
                },
                other => {
                    let detail = format!(
                        "{} is {}, which has nothing inside it",
                        self.place_name(&pointer),
                        describe(other)
                    );
                    let issue = self.pointer_missing(detail);
                    self.push(issue, &pointer.clone(), "here");
                    return None;
                }
            };
            pointer.push('/');
            pointer.push_str(&token(&step));
            value = next;
        }
        let Value::Array(items) = value else {
            let issue = Issue::new(diagnostics::TABLE_NOT_ROWS, self.at)
                .with_arg("at", self.rows_at())
                .with_arg("found", describe(value));
            self.push(issue, &pointer.clone(), "this value");
            return None;
        };
        let mut rows = Vec::with_capacity(items.len());
        for (i, item) in items.iter().enumerate() {
            let here = format!("{pointer}/{i}");
            match item {
                Value::Object(map) => rows.push((here, map)),
                other => {
                    let issue = Issue::new(diagnostics::TABLE_NOT_ROWS, self.at)
                        .with_variant("item")
                        .with_arg("item", i.to_string())
                        .with_arg("at", self.rows_at())
                        .with_arg("found", describe(other));
                    self.push(issue, &here, "this item");
                    return None;
                }
            }
        }
        Some(rows)
    }

    /// A place in the file, as a pointer's problem names it.
    fn place_name(&self, pointer: &str) -> String {
        if pointer.is_empty() {
            "the file's top level".to_owned()
        } else {
            format!("`{pointer}`")
        }
    }

    fn pointer_missing(&self, detail: String) -> Issue {
        Issue::new(diagnostics::TABLE_POINTER_MISSING, self.at)
            .with_arg("pointer", self.address.pointer.clone())
            .with_arg("file", self.file())
            .with_arg("detail", detail)
    }

    /// The table of `rows`, or `None` when a column or a cell can't be
    /// shown.
    fn table(
        &mut self,
        rows: Vec<(String, &serde_json::Map<String, Value>)>,
        columns: &[Column],
        written: &str,
    ) -> Option<DataTable> {
        let before = self.issues.len();
        let keys: BTreeSet<&str> = rows
            .iter()
            .flat_map(|(_, row)| row.keys().map(String::as_str))
            .collect();
        for column in columns {
            if keys.contains(column.key.as_str()) {
                continue;
            }
            let issue = Issue::new(diagnostics::TABLE_COLUMN_MISSING, self.at)
                .with_arg("at", self.rows_at())
                .with_arg("column", column.key.clone());
            let listed = keys
                .iter()
                .map(|k| format!("`{k}`"))
                .collect::<Vec<_>>()
                .join(", ");
            self.issues.push(if keys.is_empty() {
                issue.with_variant("none")
            } else if let Some(s) = suggest(&column.key, keys.iter().copied()) {
                issue.with_variant("suggestion").with_arg("suggestion", s)
            } else {
                issue.with_arg("keys", listed)
            });
        }
        let mut out = Vec::with_capacity(rows.len());
        for (n, (pointer, row)) in rows.iter().enumerate() {
            let mut cells = Vec::with_capacity(columns.len());
            for column in columns {
                let here = format!("{pointer}/{}", token(&column.key));
                let cell = match row.get(&column.key) {
                    None => Some(empty(column.kind)),
                    Some(value) => self.cell(value, column, &here, n + 1),
                };
                cells.extend(cell);
            }
            out.push(cells);
        }
        (self.issues.len() == before).then(|| DataTable {
            address: written.to_owned(),
            path: self.data.path.clone(),
            file: self.data.id,
            text: self.data.text.clone(),
            headers: columns.iter().map(|c| c.header.clone()).collect(),
            keys: columns.iter().map(|c| c.key.clone()).collect(),
            rows: out,
            sourced: None,
        })
    }

    /// One cell, or `None` with its issue when its value can't be shown.
    fn cell(&mut self, value: &Value, column: &Column, pointer: &str, row: usize) -> Option<Cell> {
        let mut parts = Vec::new();
        match value {
            Value::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    match self.scalar(item, &format!("{pointer}/{i}")) {
                        Some(Some(text)) => parts.push(text),
                        Some(None) => {}
                        None => {
                            self.cell_issue(column, pointer, row, Some("list"));
                            return None;
                        }
                    }
                }
            }
            Value::Object(_) => {
                self.cell_issue(column, pointer, row, None);
                return None;
            }
            scalar => parts.extend(self.scalar(scalar, pointer).flatten()),
        }
        Some(match column.kind {
            CellKind::Text => Cell::Text(parts.join(", ")),
            CellKind::Markdown => Cell::Markdown(parts.join(", ")),
            CellKind::Code => Cell::Code(parts),
        })
    }

    /// A plain value as a cell shows it: `Some(None)` for `null`, `None` for
    /// an object or an array.
    fn scalar(&self, value: &Value, pointer: &str) -> Option<Option<String>> {
        Some(match value {
            Value::Null => None,
            Value::Bool(b) => Some(b.to_string()),
            // As the file writes it: `995.0` stays `995.0`.
            Value::Number(n) => Some(
                self.places
                    .get(pointer)
                    .and_then(|p| self.data.text.get(p.value.clone()))
                    .map_or_else(|| n.to_string(), str::to_owned),
            ),
            Value::String(s) => Some(s.clone()),
            Value::Array(_) | Value::Object(_) => return None,
        })
    }

    fn cell_issue(
        &mut self,
        column: &Column,
        pointer: &str,
        row: usize,
        variant: Option<&'static str>,
    ) {
        let issue = Issue::new(diagnostics::TABLE_CELL, self.at)
            .with_arg("column", column.key.clone())
            .with_arg("row", row.to_string())
            .with_arg("at", self.rows_at())
            .with_arg("pointer", pointer.to_owned());
        let issue = match variant {
            Some(v) => issue.with_variant(v),
            None => issue,
        };
        self.push(issue, pointer, "this value");
    }
}

/// An empty cell of a column.
fn empty(kind: CellKind) -> Cell {
    match kind {
        CellKind::Text => Cell::Text(String::new()),
        CellKind::Markdown => Cell::Markdown(String::new()),
        CellKind::Code => Cell::Code(Vec::new()),
    }
}

/// An array index in a pointer: `0`, or digits not starting with `0`.
fn index(step: &str) -> Option<usize> {
    let digits = !step.is_empty() && step.bytes().all(|b| b.is_ascii_digit());
    if !digits || (step.len() > 1 && step.starts_with('0')) {
        return None;
    }
    step.parse().ok()
}

/// A JSON value's kind, as a message names it.
fn describe(value: &Value) -> &'static str {
    match value {
        Value::Null => "`null`",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses() {
        let a =
            parse_table_address("code:data/options.json#/commands/build/options").expect("valid");
        assert_eq!(a.file.source, "code");
        assert_eq!(a.file.path, "data/options.json");
        assert_eq!(a.steps(), ["commands", "build", "options"]);

        let a = parse_table_address("code:rows.json").expect("valid");
        assert!(a.pointer.is_empty() && a.steps().is_empty());
        let a = parse_table_address("code:rows.json#").expect("valid");
        assert!(a.pointer.is_empty());
        let a = parse_table_address("code:r.json#/a~1b/c~0d/a%20b").expect("valid");
        assert_eq!(a.steps(), ["a/b", "c~d", "a b"]);

        assert_eq!(
            parse_table_address("rows.json"),
            Err(AddressError::NoSource)
        );
        for bad in [
            "code:",
            "code:../x.json",
            "code:x.json#options",
            "code:x.json#/a~2",
        ] {
            assert!(
                matches!(parse_table_address(bad), Err(AddressError::Invalid(_))),
                "{bad}"
            );
        }
    }

    #[test]
    fn schemes_another_repositorys_cell_keeps() {
        let sources = ["notes".to_owned()];
        for kept in [
            "guide/keys.md#rotate",
            "#options",
            "/guide/",
            "?q=a:b",
            "a/b:c",
            "https://example.com",
            "HTTP://example.com",
            "mailto:a@example.com",
            "notes:guide.md",
            "",
        ] {
            assert!(allowed(kept, &sources), "{kept}");
        }
        for shown in [
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "java\tscript:alert(1)",
            " javascript:alert(1)",
            "\u{0}javascript:x",
            "data:text/html,x",
            "vbscript:x",
            "file:///etc/passwd",
            "{x}:y",
            "Notes:guide.md",
        ] {
            assert!(!allowed(shown, &sources), "{shown:?}");
        }
    }

    #[test]
    fn indexes() {
        assert_eq!(index("0"), Some(0));
        assert_eq!(index("12"), Some(12));
        assert_eq!(index("012"), None);
        assert_eq!(index("-1"), None);
        assert_eq!(index(""), None);
    }
}
