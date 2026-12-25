//! The JSON that the commands, the JSON output, and the language server write has one home: the
//! Rust types that write it. This test derives a JSON Schema from each
//! (`schemars`, through each crate's `json-schema` feature) and checks three
//! things generated from them:
//!
//! - the schemas, in `schemas/`;
//! - the TypeScript types of the packages that read the JSON, in each one's
//!   `src/shapes.ts`, which replace the types they declared by hand;
//! - the published schemas in the docs, `docs/content/_generated/json-*.md`,
//!   which the JSON reports contract and the JSON output contract include:
//!   each schema's fields as tables (`fields.rs`), with a link to the schema.
//!
//! Each schema's `$id` is its address at the release's tag, written from the
//! crate's version, so a release rewrites it with everything else that names
//! the version (`scripts/release/version.ts`), and `@ascribed/cli` ships the
//! same files.
//!
//! It fails when one is out of date; run it with `ASCRIBE_BLESS=1` to rewrite
//! them. To change what one says, change the Rust type and its doc comments.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod fields;
mod typescript;

use std::collections::BTreeMap;
use std::path::PathBuf;

use schemars::generate::SchemaSettings;
use schemars::{Schema, SchemaGenerator};
use serde_json::Value;

const BLESS: &str = "ASCRIBE_BLESS=1 cargo test -p ascribe-cli shapes";

/// The `$id` of `schemas/<file>.schema.json`: its address at this version's
/// release tag, which never changes once the tag is pushed. The pattern
/// `SCHEMA_ID` in `scripts/release/manifests.ts` reads it back.
fn schema_id(file: &str) -> String {
    format!(
        "https://raw.githubusercontent.com/ascribed-dev/ascribe/v{}/schemas/{file}.schema.json",
        env!("CARGO_PKG_VERSION")
    )
}

/// A JSON document Ascribe writes.
struct Shape {
    /// Its schema's file, `schemas/<file>.schema.json`.
    file: &'static str,
    /// Its schema's title, the name of its type in TypeScript.
    title: &'static str,
    /// What writes it, for the docs.
    written_by: &'static str,
    /// Whether the docs publish its schema: a command's output's, or the JSON
    /// output's.
    published: bool,
    schema: fn(&mut SchemaGenerator) -> Schema,
}

const SHAPES: &[Shape] = &[
    Shape {
        file: "check",
        title: "CheckReport",
        written_by: "`ascribe check --format json` and `ascribe build --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::report::json::Report<'static>>(),
    },
    Shape {
        file: "baseline-write",
        title: "BaselineWriteReport",
        written_by: "`ascribe baseline write --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::baseline::WriteJson>(),
    },
    Shape {
        file: "baseline-prune",
        title: "BaselinePruneReport",
        written_by: "`ascribe baseline prune --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::baseline::PruneJson>(),
    },
    Shape {
        file: "vale-eject",
        title: "ValeEjectReport",
        written_by: "`ascribe vale eject --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::vale::EjectJson<'static>>(),
    },
    Shape {
        file: "diff",
        title: "DiffReport",
        written_by: "`ascribe diff --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_diff::Report>(),
    },
    Shape {
        file: "drift",
        title: "DriftReport",
        written_by: "`ascribe drift --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_diff::DriftReport>(),
    },
    Shape {
        file: "sources-status",
        title: "SourcesStatusReport",
        written_by: "`ascribe sources status --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::sources::StatusJson<'static>>(),
    },
    Shape {
        file: "sources-fetch",
        title: "SourcesFetchReport",
        written_by: "`ascribe sources fetch --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::sources::FetchJson<'static>>(),
    },
    Shape {
        file: "sources-update",
        title: "SourcesUpdateReport",
        written_by: "`ascribe sources update --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::sources::UpdateJson<'static>>(),
    },
    Shape {
        file: "permalinks-sync",
        title: "PermalinksSyncReport",
        written_by: "`ascribe permalinks sync --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::SyncAnswer>(),
    },
    Shape {
        file: "permalinks-list",
        title: "PermalinksListReport",
        written_by: "`ascribe permalinks list --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::PermalinksAnswer>(),
    },
    Shape {
        file: "permalinks-verify",
        title: "PermalinksVerifyReport",
        written_by: "`ascribe permalinks verify --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::VerifyAnswer>(),
    },
    Shape {
        file: "permalinks-retire",
        title: "PermalinksRetireReport",
        written_by: "`ascribe permalinks retire --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::RetireAnswer>(),
    },
    Shape {
        file: "addresses-init",
        title: "AddressesInitReport",
        written_by: "`ascribe addresses init --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::addresses::InitJson>(),
    },
    Shape {
        file: "addresses-record",
        title: "AddressesRecordReport",
        written_by: "`ascribe addresses move --format json` and `ascribe addresses retire --format json`, and the MCP server's `ascribe_addresses_move` and `ascribe_addresses_retire`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::addresses::RecordJson>(),
    },
    Shape {
        file: "addresses-from-git",
        title: "AddressesFromGitReport",
        written_by: "`ascribe addresses move --from-git --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::addresses::FromGitJson>(),
    },
    Shape {
        file: "addresses-list",
        title: "AddressesListReport",
        written_by: "`ascribe addresses list --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::addresses::ListJson>(),
    },
    Shape {
        file: "templates-list",
        title: "TemplatesListReport",
        written_by: "`ascribe templates list --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::templates::ListJson>(),
    },
    Shape {
        file: "templates-eject",
        title: "TemplatesEjectReport",
        written_by: "`ascribe templates eject --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_templates::EjectAnswer>(),
    },
    Shape {
        file: "templates-status",
        title: "TemplatesStatusReport",
        written_by: "`ascribe templates status --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_templates::StatusAnswer>(),
    },
    Shape {
        file: "new",
        title: "NewReport",
        written_by: "`ascribe new --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::new::NewJson>(),
    },
    Shape {
        file: "init",
        title: "InitReport",
        written_by: "`ascribe init --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_templates::InitAnswer>(),
    },
    Shape {
        file: "rename",
        title: "RenameReport",
        written_by: "`ascribe rename --format json`, and the MCP server's `ascribe_rename`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::rename::RenameJson>(),
    },
    Shape {
        file: "fmt",
        title: "FmtReport",
        written_by: "`ascribe fmt --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::fmt::FmtReport>(),
    },
    Shape {
        file: "explain",
        title: "ExplainReport",
        written_by: "`ascribe explain --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::Explanation>(),
    },
    Shape {
        file: "explain-list",
        title: "ExplainListReport",
        written_by: "`ascribe explain --list --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::DiagnosticList>(),
    },
    Shape {
        file: "model",
        title: "ModelReport",
        written_by: "`ascribe model --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::ModelReport>(),
    },
    Shape {
        file: "observe",
        title: "ObserveReport",
        written_by: "`ascribe observe --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::observe::ObserveReport>(),
    },
    Shape {
        file: "outline",
        title: "OutlineReport",
        written_by: "`ascribe outline --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::Outline>(),
    },
    Shape {
        file: "outline-project",
        title: "OutlineProjectReport",
        written_by: "`ascribe outline --format json` with no page",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::ProjectOutline>(),
    },
    Shape {
        file: "link",
        title: "LinkReport",
        written_by: "`ascribe link --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::LinkAnswer>(),
    },
    Shape {
        file: "resolve",
        title: "ResolveReport",
        written_by: "`ascribe resolve --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::Resolved>(),
    },
    Shape {
        file: "resolve-permalink",
        title: "ResolvePermalinkReport",
        written_by: "`ascribe resolve go:<name> --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::ResolvedPermalink>(),
    },
    Shape {
        file: "refs",
        title: "RefsReport",
        written_by: "`ascribe refs --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::Refs>(),
    },
    Shape {
        file: "search",
        title: "SearchReport",
        written_by: "`ascribe search --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::Searched>(),
    },
    Shape {
        file: "agents-index",
        title: "AgentsIndexReport",
        written_by: "`ascribe agents index --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::AgentsIndex>(),
    },
    Shape {
        file: "agents-sync",
        title: "AgentsSyncReport",
        written_by: "`ascribe agents sync --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::agents::SyncJson<'static>>(),
    },
    Shape {
        file: "agents-prompt",
        title: "AgentsPromptReport",
        written_by: "`ascribe agents prompt --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::agents::PromptJson<'static>>(),
    },
    Shape {
        file: "agents-prompt-list",
        title: "AgentsPromptListReport",
        written_by: "`ascribe agents prompt --list --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::agents::PromptListJson>(),
    },
    Shape {
        file: "report",
        title: "ReportReport",
        written_by: "`ascribe report --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::report::json::ReportJson>(),
    },
    Shape {
        file: "versions-list",
        title: "VersionsListReport",
        written_by: "`ascribe versions list --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::VersionsList>(),
    },
    Shape {
        file: "versions-changes",
        title: "VersionsChangesReport",
        written_by: "`ascribe versions changes --format json`",
        published: true,
        schema: |g| g.root_schema_for::<ascribe_query::VersionChanges>(),
    },
    Shape {
        file: "versions-release",
        title: "VersionsReleaseReport",
        written_by: "`ascribe versions release --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::versions::ReleaseJson>(),
    },
    Shape {
        file: "export",
        title: "ExportReport",
        written_by: "`ascribe export --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::export::ExportJson>(),
    },
    Shape {
        file: "versions-export",
        title: "VersionsExportReport",
        written_by: "`ascribe versions export --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::versions::ExportJson>(),
    },
    Shape {
        file: "versions-retire",
        title: "VersionsRetireReport",
        written_by: "`ascribe versions retire --format json`",
        published: true,
        schema: |g| g.root_schema_for::<crate::commands::versions::RetireJson>(),
    },
    Shape {
        file: "json-page",
        title: "JsonPage",
        written_by: "`ascribe build`, for each page of the JSON output",
        published: true,
        schema: ascribe_emit::page_schema,
    },
    Shape {
        file: "diff-html-data",
        title: "ReportData",
        written_by: "`ascribe diff --format html`, for the report's script",
        published: false,
        schema: ascribe_diff::html::data_schema,
    },
    Shape {
        file: "lsp-preview",
        title: "PreviewResult",
        written_by: "the language server, answering `ascribe/preview`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::PreviewResult>(),
    },
    Shape {
        file: "lsp-set-base",
        title: "SetBaseResult",
        written_by: "the language server, answering `ascribe/review/setBase`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::SetBaseResult>(),
    },
    Shape {
        file: "lsp-changes",
        title: "ChangesResult",
        written_by: "the language server, answering `ascribe/review/changes`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::ChangesResult>(),
    },
    Shape {
        file: "lsp-base-file",
        title: "BaseFileResult",
        written_by: "the language server, answering `ascribe/review/baseFile`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::BaseFileResult>(),
    },
    Shape {
        file: "lsp-context",
        title: "ContextResult",
        written_by: "the language server, answering `ascribe/context`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::ContextResult>(),
    },
    Shape {
        file: "lsp-targets",
        title: "TargetsResult",
        written_by: "the language server, answering `ascribe/targets`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::TargetsResult>(),
    },
    Shape {
        file: "lsp-inventory",
        title: "InventoryResult",
        written_by: "the language server, answering `ascribe/inventory`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::InventoryResult>(),
    },
    Shape {
        file: "lsp-page",
        title: "PageResult",
        written_by: "the language server, answering `ascribe/page`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::PageResult>(),
    },
    Shape {
        file: "lsp-edit",
        title: "EditResult",
        written_by: "the language server, answering `ascribe/edit`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::EditResult>(),
    },
    Shape {
        file: "lsp-project-edit",
        title: "ProjectEditResult",
        written_by: "the language server, answering `ascribe/projectEdit`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::ProjectEditResult>(),
    },
    Shape {
        file: "lsp-settings",
        title: "SettingsResult",
        written_by: "the language server, answering `ascribe/settings`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::SettingsResult>(),
    },
    Shape {
        file: "lsp-build-view",
        title: "BuildViewResult",
        written_by: "the language server, answering `ascribe/buildView`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::BuildViewResult>(),
    },
    Shape {
        file: "lsp-search",
        title: "SearchResult",
        written_by: "the language server, answering `ascribe/search`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::SearchResult>(),
    },
    Shape {
        file: "lsp-agent-prompt",
        title: "AgentPromptResult",
        written_by: "the language server, answering `ascribe/agentPrompt`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::AgentPromptResult>(),
    },
    Shape {
        file: "lsp-addresses",
        title: "AddressesParams",
        written_by: "the language server, sending `ascribe/addresses`",
        published: false,
        schema: |g| g.root_schema_for::<ascribe_lsp::AddressesParams>(),
    },
];

/// The packages that read Ascribe's JSON, and the shapes each reads.
const PACKAGES: &[(&str, &[&str])] = &[
    ("packages/astro", &["diff"]),
    ("packages/review", &["diff", "diff-html-data"]),
    (
        "packages/vscode",
        &[
            "check",
            "lsp-preview",
            "lsp-set-base",
            "lsp-changes",
            "lsp-base-file",
            "lsp-context",
            "lsp-targets",
            "lsp-inventory",
            "lsp-page",
            "lsp-edit",
            "lsp-project-edit",
            "lsp-settings",
            "lsp-build-view",
            "lsp-search",
            "lsp-agent-prompt",
            "lsp-addresses",
            "model",
            "agents-sync",
        ],
    ),
];

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The schema of a shape, as JSON.
fn schema(shape: &Shape) -> Value {
    let mut generator = SchemaSettings::draft2020_12()
        .for_serialize()
        .into_generator();
    let mut schema = (shape.schema)(&mut generator).to_value();
    schema["$id"] = schema_id(shape.file).into();
    schema["title"] = shape.title.into();
    plain_descriptions(&mut schema);
    no_integer_formats(&mut schema);
    schema
}

/// Drops the `format` that `schemars` gives an integer (`uint`, `uint32`,
/// …): JSON Schema doesn't define those formats, so validators warn about
/// each. `"type": "integer"` and `"minimum": 0` say what a reader needs.
fn no_integer_formats(value: &mut Value) {
    match value {
        Value::Object(map) => {
            let integer = match map.get("type") {
                Some(Value::String(kind)) => kind == "integer",
                Some(Value::Array(kinds)) => kinds.iter().any(|kind| kind == "integer"),
                _ => false,
            };
            if integer && map.get("format").is_some_and(Value::is_string) {
                map.remove("format");
            }
            map.values_mut().for_each(no_integer_formats);
        }
        Value::Array(items) => items.iter_mut().for_each(no_integer_formats),
        _ => {}
    }
}

/// Rewrites rustdoc's links in descriptions as code: "[`Report`]" is
/// "`Report`" outside Rust.
fn plain_descriptions(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for (key, value) in map.iter_mut() {
                match value {
                    Value::String(text) if key == "description" => *text = unlinked(text),
                    _ => plain_descriptions(value),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(plain_descriptions),
        _ => {}
    }
}

/// `text` with each "[`name`]" not followed by "(" made "`name`".
fn unlinked(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("[`") {
        let after = &rest[start + 1..];
        let Some(end) = after.find("`]") else {
            break;
        };
        let code = &after[..end + 1];
        let tail = &after[end + 2..];
        out.push_str(&rest[..start]);
        if tail.starts_with('(') || code[1..code.len() - 1].contains('`') {
            out.push('[');
            rest = after;
            continue;
        }
        out.push_str(code);
        rest = tail;
    }
    out.push_str(rest);
    out
}

fn pretty(value: &Value) -> String {
    let mut text = serde_json::to_string_pretty(value).unwrap();
    text.push('\n');
    text
}

/// Checks a generated file, or rewrites it.
fn check(path: &str, expected: &str, stale: &mut Vec<String>) {
    let full = repo().join(path);
    if std::env::var_os("ASCRIBE_BLESS").is_some() {
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(&full, expected).unwrap();
        return;
    }
    if std::fs::read_to_string(&full).unwrap_or_default() != expected {
        stale.push(path.to_owned());
    }
}

fn assert_current(stale: &[String]) {
    assert!(
        stale.is_empty(),
        "out of date: {}. Run `{BLESS}`",
        stale.join(", ")
    );
}

#[test]
fn the_schemas_are_current() {
    let mut stale = Vec::new();
    for shape in SHAPES {
        let path = format!("schemas/{}.schema.json", shape.file);
        check(&path, &pretty(&schema(shape)), &mut stale);
    }
    assert_current(&stale);
}

/// The generated `src/shapes.ts` of a package that reads `files`.
fn package_types(files: &[&str]) -> String {
    let mut defs: BTreeMap<String, Value> = BTreeMap::new();
    let mut add = |name: &str, schema: Value| {
        if let Some(other) = defs.get(name) {
            assert_eq!(
                other, &schema,
                "two shapes of one package define {name} differently"
            );
        }
        defs.insert(name.to_owned(), schema);
    };
    let mut titles = Vec::new();
    for file in files {
        let shape = SHAPES.iter().find(|s| s.file == *file).unwrap();
        titles.push(format!("{} ({})", shape.title, shape.written_by));
        let mut root = schema(shape);
        let root_defs = root
            .as_object_mut()
            .and_then(|map| map.remove("$defs"))
            .unwrap_or_default();
        if let Value::Object(root_defs) = root_defs {
            for (name, def) in root_defs {
                add(&name, def);
            }
        }
        for key in ["$schema", "$id", "title"] {
            root.as_object_mut().unwrap().remove(key);
        }
        add(shape.title, root);
    }
    let mut out = String::from(
        "// The JSON Ascribe writes that this package reads, as TypeScript types.\n\
         // Generated from the Rust types that write it, through the JSON Schemas in\n\
         // schemas/, by crates/ascribe-cli/src/shapes.rs. Change the Rust types, then\n\
         // run `ASCRIBE_BLESS=1 cargo test -p ascribe-cli shapes`. Don't edit it.\n\
         //\n",
    );
    for title in titles {
        out.push_str(&format!("// - {title}\n"));
    }
    out.push_str(&typescript::module(&defs));
    out
}

#[test]
fn each_package_has_the_generated_types() {
    let mut stale = Vec::new();
    for (package, files) in PACKAGES {
        check(
            &format!("{package}/src/shapes.ts"),
            &package_types(files),
            &mut stale,
        );
    }
    assert_current(&stale);
}

#[test]
fn the_docs_show_the_published_schemas() {
    let mut stale = Vec::new();
    for shape in SHAPES.iter().filter(|s| s.published) {
        let schema = schema(shape);
        let fragment = format!(
            "@memo: Generated from the Rust types by crates/ascribe-cli/src/shapes.rs, \
             with schemas/{file}.schema.json; change the types, then run `{BLESS}` to rewrite it.\n\
             The fields of [`schemas/{file}.schema.json`]({{repo}}/blob/v{{version}}/schemas/{file}.schema.json):\n\n\
             {tables}",
            file = shape.file,
            tables = fields::tables(shape.title, &schema),
        );
        check(
            &format!("docs/content/_generated/json-{}.md", shape.file),
            &fragment,
            &mut stale,
        );
    }
    assert_current(&stale);
}

/// Each property, and each type, that has no description, as `<type>.<name>`.
fn undescribed(name: &str, schema: &Value, out: &mut Vec<String>) {
    if schema.get("description").is_none() {
        out.push(name.to_owned());
    }
    let properties = schema.get("properties").and_then(Value::as_object);
    for (property, value) in properties.into_iter().flatten() {
        if value.get("description").is_none() {
            out.push(format!("{name}.{property}"));
        }
    }
}

#[test]
fn every_type_and_field_is_described() {
    for shape in SHAPES {
        let schema = schema(shape);
        let mut missing = Vec::new();
        undescribed(shape.title, &schema, &mut missing);
        let defs = schema.get("$defs").and_then(Value::as_object);
        for (name, def) in defs.into_iter().flatten() {
            undescribed(name, def, &mut missing);
        }
        assert!(
            missing.is_empty(),
            "{}: give these a doc comment: {}",
            shape.file,
            missing.join(", ")
        );
    }
}

#[test]
fn every_shape_is_read_or_published() {
    for shape in SHAPES {
        let read = PACKAGES
            .iter()
            .any(|(_, files)| files.contains(&shape.file));
        assert!(
            read || shape.published,
            "{} is neither read by a package nor published",
            shape.file
        );
    }
}
