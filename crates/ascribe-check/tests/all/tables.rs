//! `@table` at file level (SPEC §4.14): each problem is reported at the
//! address, or at the attribute it's about, and one about the data points
//! into the data file. Which variant each problem takes is tested in
//! `ascribe-resolve`, where the rules are.

#![allow(clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;

use ascribe_check::{Diagnostic, Project, check_files};
use ascribe_core::{FileId, RelPath};
use ascribe_resolve::{Layout, MemoryFs};

const MODEL: &str = r#"
spec = "0.1"

[project]
content-root = "docs"

[sources.data]
path = "data"
include = ["**/*.json"]

[sources.vendor]
git = "https://github.com/acme/vendor.git"

# The pages here open with a table.
[checks]
page-opening-missing = "off"
"#;

const ROWS: (&str, &str) = (
    "data/rows.json",
    r#"{"rows": [{"name": "a", "more": {"x": 1}}], "groups": [[{"name": "b"}]]}"#,
);

/// Cells with raw HTML and links, both in the project's own data and in
/// another repository's (SPEC §7.4), at `data:cells.json` and
/// `vendor:cells.json`.
const CELLS: &str = r#"{"rows": [
        {"name": "a", "help": "Runs <script>x()</script> or [this](javascript:x())"},
        {"name": "b", "help": "Goes to [the site](https://example.com) and [a page](index.md)"},
        {"name": "c", "help": "Shows ![a picture](data:image/png;base64,AAAA)"}
    ]}"#;

/// The lock that pins `vendor`'s copy of `cells.json`.
fn lock() -> String {
    use sha2::{Digest, Sha256};
    let hash: String = Sha256::digest(CELLS.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!(
        "version = 1\n\n[[source]]\nname = \"vendor\"\n\
         git = \"https://github.com/acme/vendor.git\"\n\
         commit = \"9f2c41d0e0c4a1b2c3d4e5f60718293a4b5c6d7e\"\n\n\
         [source.files]\n\"cells.json\" = \"sha256:{hash}\"\n"
    )
}

fn check(page: &str) -> (Project, Vec<Diagnostic>) {
    let model = ascribe_model::load_str(MODEL, FileId::new(0)).expect("a model");
    let layout = Layout::from_model(&model);
    let mut fs = MemoryFs::new(&layout)
        .with_file(ROWS.0, ROWS.1)
        .with_file("data/cells.json", CELLS);
    // A copy no page uses is a problem of its own.
    if page.contains("vendor:") {
        fs = fs
            .with_file("sources/vendor/cells.json", CELLS)
            .with_file("ascribe.lock", &lock());
    }
    let text = format!("---\ntitle: T\n---\n{page}");
    let sources = vec![(RelPath::parse("index.md").expect("a path"), text)];
    let project = Project::new(
        ascribe_check::in_memory_with(
            PathBuf::from("/no/such/project"),
            RelPath::parse("docs").expect("a path"),
            model,
            MODEL.to_owned(),
            sources,
            Arc::new(fs),
        )
        .snapshot(),
    );
    let found = check_files(&project);
    (project, found)
}

/// Each problem's slug, and the text it's reported at.
fn at(page: &str) -> Vec<(&'static str, String)> {
    let (project, found) = check(page);
    let text = &project.sources()[0].text;
    found
        .iter()
        .map(|d| (d.slug.as_str(), text[d.location.span.range()].to_owned()))
        .collect()
}

#[test]
fn a_table_that_reads_has_no_problem() {
    assert!(at("@table {columns=\"name: Name\"}: data:rows.json#/rows\n").is_empty());
}

#[test]
fn each_problem_is_reported_at_the_address_or_the_attribute() {
    let page = "@table {columns=\"name\"}: rows.json\n\
                @table {columns=\"name\"}: data:gone.json\n\
                @table {columns=\"nme\"}: data:rows.json#/rows\n\
                @table {columns=\"name, name\"}: data:rows.json#/rows\n\
                @table {columns=\"name\", code=more}: data:rows.json#/rows\n";
    assert_eq!(
        at(page),
        [
            ("table-address", "rows.json".to_owned()),
            ("table-file", "data:gone.json".to_owned()),
            ("table-column-missing", "data:rows.json#/rows".to_owned()),
            ("table-columns", "\"name, name\"".to_owned()),
            ("table-columns", "more".to_owned()),
        ]
    );
}

#[test]
fn a_cell_that_cant_be_shown_points_into_the_data_file() {
    let (project, found) = check("@table {columns=\"more\"}: data:rows.json#/rows\n");
    assert_eq!(found.len(), 1);
    let d = &found[0];
    assert_eq!(d.slug.as_str(), "table-cell");
    let at = d.related[0].location;
    let data = project.code_file(at.file).expect("the data file");
    assert_eq!(data.path.as_str(), "data/rows.json");
    assert_eq!(&data.text[at.span.range()], r#"{"x": 1}"#);
}

#[test]
fn a_step_by_position_is_advice_and_the_table_still_reads() {
    let (_, found) = check("@table {columns=\"name\"}: data:rows.json#/groups/0\n");
    let slugs: Vec<&str> = found.iter().map(|d| d.slug.as_str()).collect();
    assert_eq!(slugs, ["table-pointer-position"]);
}

#[test]
fn another_repositorys_cell_that_shows_html_or_a_script_link_as_text_is_a_warning() {
    let (project, found) =
        check("@table {columns=\"name, help\", markdown=help}: vendor:cells.json#/rows\n");
    let text = &project.sources()[0].text;
    let found: Vec<(&str, &str, String)> = found
        .iter()
        .map(|d| {
            (
                d.slug.as_str(),
                &text[d.location.span.range()],
                d.message.clone(),
            )
        })
        .collect();
    let line = "@table {columns=\"name, help\", markdown=help}: vendor:cells.json#/rows";
    assert_eq!(
        found,
        [
            (
                "table-cell-shown-as-text",
                line,
                "the `help` of row 1 in `vendor:cells.json` comes from another repository, \
                 so it shows `<script>`, `</script>`, and a link to `javascript:x()` as text"
                    .to_owned()
            ),
            (
                "table-cell-shown-as-text",
                line,
                "the `help` of row 3 in `vendor:cells.json` comes from another repository, \
                 so it shows an image from `data:image/png;base64,AAAA` as text"
                    .to_owned()
            ),
        ]
    );
}

#[test]
fn the_projects_own_cell_is_read_as_prose_with_no_warning() {
    let (_, found) =
        check("@table {columns=\"name, help\", markdown=help}: data:cells.json#/rows\n");
    assert!(found.is_empty(), "{found:?}");
}
