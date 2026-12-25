//! Tables from data files (SPEC §4.14): the table a `@table` becomes when a
//! page is expanded, and which problem `read_table` reports.

#![allow(clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use ascribe_core::{DiagnosticSlug, FileId, RelPath, diagnostics};
use ascribe_model::load_str;
use ascribe_resolve::{
    Cell, CodeFiles, ExpandedKind, Layout, MemoryFs, Project, read_table, table_target,
};
use ascribe_syntax::{BlockKind, InlineKind};

const MODEL: &str = r#"
spec = "0.1"

[project]
content-root = "docs"

[sources.data]
path = "../data"
include = ["**/*.json", "**/*.txt"]
"#;

const OPTIONS: &str = r#"{
  "commands": {
    "build": {
      "options": [
        {"name": "--out", "help": "Writes *here*", "default": "dist", "max": 995.0, "values": ["a", null, 2]},
        {"name": "--quiet", "nested": {"a": 1}}
      ]
    }
  }
}"#;

fn load(page: &str) -> (Project, MemoryFs) {
    let model = Arc::new(load_str(MODEL, FileId::new(0)).expect("a model"));
    let layout = Layout::from_model(&model);
    let fs = MemoryFs::new(&layout)
        .with_file("docs/index.md", &format!("---\ntitle: T\n---\n{page}"))
        .with_file("../data/options.json", OPTIONS)
        .with_file("../data/notes.txt", "[]");
    (Project::load(model, layout, &fs), fs)
}

fn index() -> RelPath {
    RelPath::parse("index.md").expect("a path")
}

/// The slugs and variants of the problems of the page's only table.
fn problems(page: &str) -> Vec<(String, Option<&'static str>)> {
    let (project, fs) = load(page);
    let file = project.file(&index()).expect("the page");
    let table = file.tables.first().expect("a table");
    read_table(table, project.model(), &fs, &CodeFiles::new(), file.file)
        .issues
        .iter()
        .map(|i| (i.slug.as_str().to_owned(), i.variant))
        .collect()
}

#[test]
fn a_table_becomes_a_table_block_with_its_cells() {
    let (project, _) = load(
        "@table {columns=\"name: Option, help, max, values, default\", markdown=help, code=default}: data:options.json#/commands/build/options\n",
    );
    let page = project.expand(&index()).expect("expands");
    let block = page.blocks.first().expect("a block");
    let data = block.table.as_ref().expect("a table");
    assert_eq!(data.headers, ["Option", "help", "max", "values", "default"]);
    assert_eq!(
        data.rows[0],
        [
            Cell::Text("--out".into()),
            Cell::Markdown("Writes *here*".into()),
            Cell::Text("995.0".into()),
            Cell::Text("a, 2".into()),
            Cell::Code(vec!["dist".into()]),
        ]
    );
    assert_eq!(data.rows[1][4], Cell::Code(Vec::new()));
    let ExpandedKind::Leaf(leaf) = &block.kind else {
        panic!("a leaf");
    };
    let BlockKind::Table(table) = &leaf.kind else {
        panic!("a table");
    };
    assert_eq!(table.rows.len(), 3);
    assert!(table.rows[0].header);
    // Every span is the directive's.
    assert!(table.rows.iter().all(|r| r.span == block.span));
    let help = &table.rows[1].cells[1].inlines;
    assert!(matches!(help[1].kind, InlineKind::Emphasis(_)));
    assert!(matches!(&table.rows[1].cells[4].inlines[0].kind, InlineKind::Code(c) if c == "dist"));
}

#[test]
fn a_table_with_an_error_stays_its_directive() {
    let (project, _) =
        load("@table {columns=\"name, nested\"}: data:options.json#/commands/build/options\n");
    let page = project.expand(&index()).expect("expands");
    let block = page.blocks.first().expect("a block");
    assert!(block.table.is_none());
    assert!(
        matches!(&block.kind, ExpandedKind::Leaf(b) if matches!(b.kind, BlockKind::Directive(_)))
    );
}

#[test]
fn each_problem_has_its_diagnostic() {
    let at = |rest: &str| format!("@table {{columns=\"name\"}}: {rest}\n");
    let slug = |s: DiagnosticSlug| s.as_str().to_owned();
    assert_eq!(
        problems(&at("options.json")),
        [(slug(diagnostics::TABLE_ADDRESS), Some("no-source"))]
    );
    assert_eq!(
        problems(&at("data:options.json#x")),
        [(slug(diagnostics::TABLE_ADDRESS), None)]
    );
    assert_eq!(
        problems(&at("dat:options.json")),
        [(slug(diagnostics::TABLE_ADDRESS), Some("source-suggestion"))]
    );
    assert_eq!(
        problems(&at("data:nope.json")),
        [(slug(diagnostics::TABLE_FILE), None)]
    );
    assert_eq!(
        problems(&at("data:Options.json")),
        [(slug(diagnostics::TABLE_FILE), Some("case"))]
    );
    assert_eq!(
        problems(&at("data:notes.txt")),
        [(slug(diagnostics::TABLE_FILE), Some("format"))]
    );
    assert_eq!(
        problems(&at("data:options.json#/commands/x")),
        [(slug(diagnostics::TABLE_POINTER_MISSING), None)]
    );
    assert_eq!(
        problems(&at("data:options.json#/commands/build/options/5")),
        [(slug(diagnostics::TABLE_POINTER_MISSING), None)]
    );
    assert_eq!(
        problems(&at("data:options.json#/commands")),
        [(slug(diagnostics::TABLE_NOT_ROWS), None)]
    );
    assert_eq!(
        problems(&at("data:options.json#/commands/build/options/0/values")),
        [
            (slug(diagnostics::TABLE_POINTER_POSITION), None),
            (slug(diagnostics::TABLE_NOT_ROWS), Some("item"))
        ]
    );
    assert_eq!(
        problems("@table {columns=\"nme\"}: data:options.json#/commands/build/options\n"),
        [(slug(diagnostics::TABLE_COLUMN_MISSING), Some("suggestion"))]
    );
    assert_eq!(
        problems("@table {columns=\"nested\"}: data:options.json#/commands/build/options\n"),
        [(slug(diagnostics::TABLE_CELL), None)]
    );
    assert_eq!(
        problems("@table {columns=\"name: \"}: data:options.json#/commands/build/options\n"),
        [(slug(diagnostics::TABLE_COLUMNS), Some("header-empty"))]
    );
}

#[test]
fn definition_finds_the_rows_in_the_file() {
    let (project, fs) =
        load("@table {columns=\"name\"}: data:options.json#/commands/build/options\n");
    let file = project.file(&index()).expect("the page");
    let table = file.tables.first().expect("a table");
    let address = table
        .address
        .clone()
        .expect("a primary")
        .expect("an address");
    let (data, place) =
        table_target(&address, project.model(), &fs, &CodeFiles::new()).expect("a file");
    let place = place.expect("a place");
    assert!(data.text[place.start()..].starts_with("[\n        {\"name\": \"--out\""));
}
