//! A link to a file through a source (SPEC §5.2) in the editor: completion
//! offers the source's files after the colon and a Markdown file's headings
//! after `#`, hover says what it names, go to definition opens the file at
//! the heading, and a file that isn't there is a problem.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::path::Path;

use crate::support::{Client, Fixture, MODEL, slug, uri};
use serde_json::{Value, json};

const SOURCES: &str = "\n[sources.notes]\npath = \"notes\"\nignore = [\"private/**\"]\n";

const GUIDE: &str = "# The guide\n\nIntro.\n\n## Set up\n\nInstall it.\n";

const PAGE: &str = "---\ntitle: Home\n---\n\nSee [setting up](notes:guide.md#set-up).\n";

fn project() -> Fixture {
    Fixture::new(
        &format!("{MODEL}{SOURCES}"),
        &[
            ("notes/guide.md", GUIDE),
            ("notes/run.py", "print(1)\n"),
            ("notes/private/key.txt", "k\n"),
            ("docs/index.md", PAGE),
        ],
    )
}

fn text_doc(path: &Path) -> Value {
    json!({ "uri": uri(path).as_str() })
}

/// The LSP position of the end of the first `needle` in `text`.
fn after(text: &str, needle: &str) -> Value {
    let end = text.find(needle).expect("the needle") + needle.len();
    let before = &text[..end];
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    json!({ "line": line, "character": text[start..end].encode_utf16().count() })
}

fn complete(client: &mut Client, path: &Path, version: i32, text: &str) -> Vec<Value> {
    client.replace(path, version, text);
    let end = text.len();
    let line = text.matches('\n').count();
    let start = text.rfind('\n').map_or(0, |i| i + 1);
    let position = json!({ "line": line, "character": text[start..end].encode_utf16().count() });
    let result = client
        .request(
            "textDocument/completion",
            json!({ "textDocument": text_doc(path), "position": position }),
        )
        .response_result
        .expect("a result");
    result["items"].as_array().cloned().unwrap_or_default()
}

fn labels(items: &[Value]) -> Vec<&str> {
    items.iter().filter_map(|i| i["label"].as_str()).collect()
}

#[test]
fn sourced_links_complete_the_source_s_files_then_the_headings() {
    let f = project();
    let path = f.path("docs/index.md");
    let mut client = Client::start(&f.root());
    client.open(&path, 1, PAGE);
    client.settle();

    let typed = "---\ntitle: Home\n---\n\nSee [it](notes:";
    let files = complete(&mut client, &path, 2, typed);
    assert_eq!(labels(&files), ["guide.md", "run.py"]);
    assert_eq!(files[0]["textEdit"]["newText"], "guide.md");

    let headings = complete(&mut client, &path, 3, &format!("{typed}guide.md#set"));
    assert_eq!(labels(&headings), ["Set up"]);
    assert_eq!(headings[0]["textEdit"]["newText"], "set-up");
}

#[test]
fn sourced_links_show_the_file_on_hover_and_open_it_at_the_heading() {
    let f = project();
    let path = f.path("docs/index.md");
    let mut client = Client::start(&f.root());
    client.open(&path, 1, PAGE);
    client.settle();
    let on_link = after(PAGE, "notes:guide");

    let hover = client
        .request(
            "textDocument/hover",
            json!({ "textDocument": text_doc(&path), "position": on_link }),
        )
        .response_result
        .expect("a hover");
    let text = hover["contents"]["value"].as_str().expect("markup");
    assert!(
        text.contains("`guide.md#set-up` in source `notes`"),
        "{text}"
    );

    let location = client
        .request(
            "textDocument/definition",
            json!({ "textDocument": text_doc(&path), "position": on_link }),
        )
        .response_result
        .expect("a location");
    assert_eq!(location["uri"], uri(&f.path("notes/guide.md")).as_str());
    assert_eq!(
        location["range"]["start"],
        json!({ "line": 4, "character": 0 })
    );
    assert!(client.diagnostics(&path).is_empty());
}

#[test]
fn sourced_links_to_a_file_that_isn_t_there_are_a_problem() {
    let f = project();
    let path = f.path("docs/index.md");
    let mut client = Client::start(&f.root());
    let text =
        "---\ntitle: Home\n---\n\nSee [it](notes:gone.md) and [key](notes:private/key.txt).\n";
    client.open(&path, 1, text);
    client.settle();
    let slugs: Vec<String> = client.diagnostics(&path).iter().map(slug).collect();
    assert_eq!(
        slugs,
        ["link-source-file-missing", "link-source-file-not-included"]
    );
}
