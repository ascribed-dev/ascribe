//! The links in a `@table`'s Markdown cells, which a rename leaves as they
//! are (SPEC §4.14): they're written in a data file, which no rename edits.
//! Renaming by name (`ascribe_edit::rename`) lists them, and the editor's
//! rename and file moves say so in one message. That the rest of each
//! rename is made as before is held in `rename.rs` and the other files.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use ascribe_core::RelPath;
use ascribe_edit::{LinksLeft, Renaming, rename};
use serde_json::{Value, json};

use crate::support::{Client, Fixture, MODEL, uri};

const DATA: &str = "\n[sources.data]\npath = \"data\"\ninclude = [\"**/*.json\"]\n";

const INDEX: &str = "---\ntitle: Options\n---\n\nThe options.\n\n@table {columns=\"name, help\", markdown=help}: data:rows.json#/rows\n";

const KEYS: &str = "---\ntitle: Keys\n---\n\nThe keys.\n\n## Rotate keys\n@id: rotate-keys\n\nText.\n\n## Revoke keys\n\nText.\n";

const ROWS: &str = r#"{"rows": [
  {"name": "rotate", "help": "See [Rotate](guide/keys.md#rotate-keys)."},
  {"name": "keys", "help": "See [the keys](guide/keys.md) and [again](guide/keys.md)."},
  {"name": "revoke", "help": "See [Revoke](guide/keys.md#revoke-keys)."},
  {"name": "plain", "help": "Text, and [elsewhere](https://example.com)."}
]}
"#;

fn fixture() -> Fixture {
    Fixture::new(
        &format!("{MODEL}{DATA}"),
        &[
            ("docs/index.md", INDEX),
            ("docs/guide/keys.md", KEYS),
            ("data/rows.json", ROWS),
        ],
    )
}

fn path(text: &str) -> RelPath {
    RelPath::parse(text).unwrap()
}

fn left(f: &Fixture, renaming: &Renaming) -> Vec<LinksLeft> {
    rename(&f.path("ascribe.toml"), renaming)
        .expect("renamed")
        .left
}

fn table(f: &Fixture, links: &[&str]) -> LinksLeft {
    LinksLeft {
        data: f.path("data/rows.json"),
        repository: None,
        tables: vec![(f.path("docs/index.md"), 7)],
        links: links.iter().map(|l| (*l).to_owned()).collect(),
    }
}

#[test]
fn a_page_that_moves_lists_each_link_to_it_once() {
    let f = fixture();
    let renamed = rename(
        &f.path("ascribe.toml"),
        &Renaming::File {
            from: path("guide/keys.md"),
            to: path("guide/api-keys.md"),
        },
    )
    .expect("renamed");
    assert!(renamed.moved.is_some());
    // The data file isn't among the files changed.
    assert!(
        renamed
            .files
            .iter()
            .all(|file| !file.path.ends_with("rows.json")),
        "{:?}",
        renamed.files
    );
    assert_eq!(
        renamed.left,
        [table(
            &f,
            &[
                "guide/keys.md#rotate-keys",
                "guide/keys.md",
                "guide/keys.md#revoke-keys"
            ]
        )]
    );
}

#[test]
fn a_page_with_a_table_that_moves_lists_the_relative_links_it_breaks() {
    let f = fixture();
    // From `guide/`, `guide/keys.md` is another path.
    let moved = Renaming::File {
        from: path("index.md"),
        to: path("more/index.md"),
    };
    assert_eq!(left(&f, &moved).len(), 1);
    // A link to a heading on the page itself, `#options`, still works.
    let here = ROWS.replace("(https://example.com)", "(#options)");
    f.write("data/rows.json", &here);
    f.write(
        "docs/index.md",
        &INDEX.replace("The options.", "The options.\n\n## Options\n"),
    );
    assert_eq!(
        left(&f, &moved)[0].links,
        [
            "guide/keys.md#rotate-keys",
            "guide/keys.md",
            "guide/keys.md#revoke-keys"
        ]
    );
    // Moving it in its own folder changes no path.
    let renamed = Renaming::File {
        from: path("index.md"),
        to: path("options.md"),
    };
    assert_eq!(left(&f, &renamed), []);
}

#[test]
fn an_id_renamed_lists_only_the_links_to_it() {
    let f = fixture();
    let renaming = Renaming::Id {
        file: path("guide/keys.md"),
        id: "rotate-keys".to_owned(),
        new: "rotate".to_owned(),
    };
    assert_eq!(
        left(&f, &renaming),
        [table(&f, &["guide/keys.md#rotate-keys"])]
    );
    // One made from the heading's text, which gets an `@id`.
    let renaming = Renaming::Id {
        file: path("guide/keys.md"),
        id: "revoke-keys".to_owned(),
        new: "revoke".to_owned(),
    };
    assert_eq!(
        left(&f, &renaming),
        [table(&f, &["guide/keys.md#revoke-keys"])]
    );
}

#[test]
fn a_data_file_from_another_repository_names_it() {
    let model = format!(
        "{MODEL}\n[sources.data]\ngit = \"https://example.com/data.git\"\ninclude = [\"**/*.json\"]\n"
    );
    let f = Fixture::new(
        &model,
        &[
            ("docs/index.md", INDEX),
            ("docs/guide/keys.md", KEYS),
            ("sources/data/rows.json", ROWS),
        ],
    );
    let renaming = Renaming::Id {
        file: path("guide/keys.md"),
        id: "rotate-keys".to_owned(),
        new: "rotate".to_owned(),
    };
    assert_eq!(
        left(&f, &renaming),
        [LinksLeft {
            data: f.path("sources/data/rows.json"),
            repository: Some("https://example.com/data.git".to_owned()),
            ..table(&f, &["guide/keys.md#rotate-keys"])
        }]
    );
}

/// The position (UTF-16) of the first `needle` in `text`, plus `extra`
/// bytes, in ASCII text.
fn at(text: &str, needle: &str, extra: usize) -> Value {
    let i = text.find(needle).unwrap_or_else(|| panic!("no {needle:?}")) + extra;
    let before = &text[..i];
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    json!({ "line": line, "character": i - start })
}

#[test]
fn the_editors_rename_says_which_links_it_leaves() {
    let f = fixture();
    let keys = f.path("docs/guide/keys.md");
    let mut client = Client::start(&f.root());
    client.settle();
    let renamed = |client: &mut Client, needle: &str, extra: usize, new: &str| {
        client
            .request(
                "textDocument/rename",
                json!({
                    "textDocument": { "uri": uri(&keys).as_str() },
                    "position": at(KEYS, needle, extra),
                    "newName": new,
                }),
            )
            .response_result
            .expect("a rename");
        client.pump();
        std::mem::take(&mut client.messages)
    };
    // An `@id`.
    assert_eq!(
        renamed(&mut client, "@id: rotate-keys", 6, "rotate"),
        [
            "The rename doesn't change links in data files. Change them by hand: `guide/keys.md#rotate-keys` in data/rows.json, which the @table at index.md:7 reads."
        ]
    );
    // A heading's text, which changes its id.
    assert_eq!(
        renamed(&mut client, "Revoke keys", 1, "Revoke a key"),
        [
            "The rename doesn't change links in data files. Change them by hand: `guide/keys.md#revoke-keys` in data/rows.json, which the @table at index.md:7 reads."
        ]
    );
    // A heading whose `@id` keeps it says nothing.
    assert_eq!(
        renamed(&mut client, "Rotate keys", 1, "Rotate a key"),
        Vec::<String>::new()
    );
}

#[test]
fn a_file_that_moves_in_the_editor_says_which_links_it_leaves() {
    let f = fixture();
    let mut client = Client::start(&f.root());
    client.settle();
    client
        .request(
            "workspace/willRenameFiles",
            json!({ "files": [{
                "oldUri": uri(&f.path("docs/guide")).as_str(),
                "newUri": uri(&f.path("docs/how-to")).as_str(),
            }] }),
        )
        .response_result
        .expect("a rename");
    client.pump();
    assert_eq!(
        client.messages,
        [
            "The rename doesn't change links in data files. Change them by hand: `guide/keys.md#rotate-keys`, `guide/keys.md`, and `guide/keys.md#revoke-keys` in data/rows.json, which the @table at index.md:7 reads."
        ]
    );
}

#[test]
fn a_folder_that_moves_with_the_table_and_its_target_says_nothing() {
    let index = INDEX.replace("data:rows.json", "data:near.json");
    let near = "{\"rows\": [{\"name\": \"k\", \"help\": \"See [k](keys.md#rotate-keys).\"}]}\n";
    let f = Fixture::new(
        &format!("{MODEL}{DATA}"),
        &[
            ("docs/guide/index.md", index.as_str()),
            ("docs/guide/keys.md", KEYS),
            ("data/near.json", near),
        ],
    );
    let mut client = Client::start(&f.root());
    client.settle();
    client
        .request(
            "workspace/willRenameFiles",
            json!({ "files": [{
                "oldUri": uri(&f.path("docs/guide")).as_str(),
                "newUri": uri(&f.path("docs/how-to")).as_str(),
            }] }),
        )
        .response_result
        .expect("a rename");
    client.pump();
    assert_eq!(client.messages, Vec::<String>::new());
    // Renamed by name, the page alone breaks the link.
    let moved = Renaming::File {
        from: path("guide/index.md"),
        to: path("index.md"),
    };
    assert_eq!(left(&f, &moved).len(), 1);
}

#[test]
fn two_tables_that_read_one_data_file_are_named_once_for_it() {
    let index = format!(
        "{INDEX}\nAgain:\n\n@table {{columns=\"name, help\", markdown=help}}: data:rows.json#/rows\n"
    );
    let f = Fixture::new(
        &format!("{MODEL}{DATA}"),
        &[
            ("docs/index.md", index.as_str()),
            ("docs/guide/keys.md", KEYS),
            ("data/rows.json", ROWS),
        ],
    );
    let renaming = Renaming::Id {
        file: path("guide/keys.md"),
        id: "rotate-keys".to_owned(),
        new: "rotate".to_owned(),
    };
    assert_eq!(
        left(&f, &renaming),
        [LinksLeft {
            tables: vec![(f.path("docs/index.md"), 7), (f.path("docs/index.md"), 11)],
            ..table(&f, &["guide/keys.md#rotate-keys"])
        }]
    );
    let mut client = Client::start(&f.root());
    client.settle();
    client
        .request(
            "textDocument/rename",
            json!({
                "textDocument": { "uri": uri(&f.path("docs/guide/keys.md")).as_str() },
                "position": at(KEYS, "@id: rotate-keys", 6),
                "newName": "rotate",
            }),
        )
        .response_result
        .expect("a rename");
    client.pump();
    assert_eq!(
        client.messages,
        [
            "The rename doesn't change links in data files. Change them by hand: `guide/keys.md#rotate-keys` in data/rows.json, which the @tables at index.md:7 and index.md:11 read."
        ]
    );
}
