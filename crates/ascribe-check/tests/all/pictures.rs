//! An image's record, `<image>.taken.toml` (decision #1423): `image-stale`
//! when the picture, a file it was taken from, or its release line has moved
//! on, with the message for each and the record's `command` in it, and
//! `image-record-invalid` when the record can't be read; each at every place
//! a page or fragment shows the image.

#![allow(clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;

use ascribe_check::{Diagnostic, check_files};
use ascribe_core::{FileId, RelPath};
use ascribe_model::examples::example_hash;
use ascribe_resolve::{Layout, MemoryFs};

const MODEL: &str = r#"
spec = "0.1"

[project]
content-root = "docs"

[sources.code]
path = "code"

[releases.app]
live = ["2.5", "2.4"]
planned = ["2.6"]

[releases.app.archived]
"2.2" = {}
"2.3" = {}

[releases.cli]
planned = ["1.0"]
"#;

const PICTURE: &str = "a picture\n";
const PANEL: &str = "export function panel() {}\n";

fn hash(text: &str) -> String {
    example_hash(text.as_bytes())
}

/// A record of `docs/img/a.png` with these lines after its `image`.
fn record(image: &str, rest: &str) -> String {
    format!("version = 1\nimage = \"{}\"\n{rest}", hash(image))
}

fn check_with(extra_model: &str, pages: &[(&str, &str)], record: Option<&str>) -> Vec<Diagnostic> {
    let text = format!("{MODEL}{extra_model}");
    let model = ascribe_model::load_str(&text, FileId::new(0)).expect("a model");
    let layout = Layout::from_model(&model);
    let mut fs = MemoryFs::new(&layout)
        .with_file("docs/img/a.png", PICTURE)
        .with_file("code/src/panel.ts", PANEL);
    if let Some(record) = record {
        fs = fs.with_file("docs/img/a.png.taken.toml", record);
    }
    let sources: Vec<(RelPath, String)> = pages
        .iter()
        .map(|(path, text)| (RelPath::parse(path).expect("a path"), (*text).to_owned()))
        .collect();
    let project = ascribe_check::Project::new(
        ascribe_check::in_memory_with(
            PathBuf::from("/no/such/project"),
            RelPath::parse("docs").expect("a path"),
            model,
            text,
            sources,
            Arc::new(fs),
        )
        .snapshot(),
    );
    check_files(&project)
        .into_iter()
        .filter(|d| d.slug.as_str().starts_with("image-"))
        .collect()
}

const PAGE: &str = "---\ntitle: T\n---\n\nThe panel.\n\n![Panel](img/a.png)\n";

fn messages(record: &str) -> Vec<String> {
    messages_with("", record)
}

fn messages_with(extra_model: &str, record: &str) -> Vec<String> {
    check_with(extra_model, &[("index.md", PAGE)], Some(record))
        .into_iter()
        .map(|d| format!("{}: {}", d.slug.as_str(), d.message))
        .collect()
}

#[test]
fn a_current_record_and_no_record_say_nothing() {
    let files = format!("[files]\n\"code:src/panel.ts\" = \"{}\"\n", hash(PANEL));
    assert!(messages(&record(PICTURE, &files)).is_empty());
    assert!(messages(&record(PICTURE, "[release]\napp = \"2.5\"\n")).is_empty());
    // A planned line is ahead of the current one, not behind it.
    assert!(messages(&record(PICTURE, "[release]\napp = \"2.6\"\n")).is_empty());
    // A target with no live line has nothing to be behind.
    assert!(messages(&record(PICTURE, "[release]\ncli = \"0.9\"\n")).is_empty());
    assert!(check_with("", &[("index.md", PAGE)], None).is_empty());
}

#[test]
fn a_replaced_picture_is_stale_and_says_how_to_retake_it() {
    assert_eq!(
        messages(&record("the old picture\n", "[release]\napp = \"2.5\"\n")),
        [
            "image-stale: `img/a.png` isn't the picture its record was written for; take it again, or write its record again if it was replaced on purpose"
        ]
    );
    assert_eq!(
        messages(&record(
            "the old picture\n",
            "command = \"node shoot.ts panel\"\n[release]\napp = \"2.5\"\n"
        )),
        [
            "image-stale: `img/a.png` isn't the picture its record was written for; take it again with `node shoot.ts panel`"
        ]
    );
}

#[test]
fn a_changed_or_missing_file_makes_it_stale() {
    let changed = format!(
        "[files]\n\"code:src/panel.ts\" = \"{}\"\n",
        hash("before\n")
    );
    assert_eq!(
        messages(&record(PICTURE, &changed)),
        [
            "image-stale: `img/a.png` was taken from `code:src/panel.ts`, which changed since, so it may not show what the page says; take it again"
        ]
    );
    let gone = format!("[files]\n\"code:src/gone.ts\" = \"{}\"\n", hash(PANEL));
    assert_eq!(
        messages(&record(PICTURE, &format!("command = \"shoot\"\n{gone}"))),
        [
            "image-stale: `img/a.png` was taken from `code:src/gone.ts`, which changed since, so it may not show what the page says; take it again with `shoot`"
        ]
    );
}

#[test]
fn a_line_behind_the_current_one_is_stale_past_the_limit() {
    // 2.4 is one line behind 2.5; 2.2 is three, counting the declared lines
    // between.
    assert_eq!(
        messages(&record(PICTURE, "[release]\napp = \"2.4\"\n")),
        [
            "image-stale: `img/a.png` was taken at app 2.4, 1 line behind the current line, 2.5; take it again"
        ]
    );
    assert_eq!(
        messages(&record(
            PICTURE,
            "command = \"shoot\"\n[release]\napp = \"2.2\"\n"
        )),
        [
            "image-stale: `img/a.png` was taken at app 2.2, 3 lines behind the current line, 2.5; take it again with `shoot`"
        ]
    );
    let limit = "\n[checks.image-stale]\nlimit = 3\n";
    assert!(messages_with(limit, &record(PICTURE, "[release]\napp = \"2.2\"\n")).is_empty());
    // A line older than any declared one is behind by every declared line
    // up to the current one.
    assert_eq!(
        messages_with(limit, &record(PICTURE, "[release]\napp = \"1.0\"\n")),
        [
            "image-stale: `img/a.png` was taken at app 1.0, 4 lines behind the current line, 2.5; take it again"
        ]
    );
}

#[test]
fn a_record_that_cant_be_read_is_a_warning() {
    let found = check_with("", &[("index.md", PAGE)], Some("version = 1\n"));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].slug.as_str(), "image-record-invalid");
    assert_eq!(
        found[0].message,
        "`img/a.png.taken.toml`, the record of `img/a.png`, can't be read: it has no `image`, the picture's own hash"
    );
    for (rest, detail) in [
        (
            "[release]\nweb = \"1.0\"\n",
            "`[release]` names `web`, which `[releases]` doesn't declare",
        ),
        (
            "[files]\n\"docs:a.ts\" = \"sha256-lf:0000000000000000000000000000000000000000000000000000000000000000\"\n",
            "`[files]` names source `docs`, which `[sources]` doesn't declare",
        ),
        (
            "[files]\n\"code:../a.ts\" = \"sha256-lf:0000000000000000000000000000000000000000000000000000000000000000\"\n",
            "`code:../a.ts` isn't a file's address, as a `@snippet` names it",
        ),
    ] {
        let found = messages(&record(PICTURE, rest));
        assert_eq!(found.len(), 1, "{rest}");
        assert!(found[0].ends_with(detail), "{found:?}");
    }
}

#[test]
fn each_place_that_shows_the_image_is_told() {
    let fragment = "Shown here too: ![Panel](img/a.png)\n";
    let page = "---\ntitle: T\n---\n\nThe panel.\n\n![Panel](img/a.png)\n\n@include: _panel.md\n";
    let found = check_with(
        "",
        &[("index.md", page), ("_panel.md", fragment)],
        Some(&record("old\n", "[release]\napp = \"2.5\"\n")),
    );
    let mut at: Vec<(FileId, &str)> = found
        .iter()
        .map(|d| (d.location.file, d.slug.as_str()))
        .collect();
    at.sort_unstable();
    assert_eq!(at.len(), 2, "{found:?}");
    assert!(at.iter().all(|(_, slug)| *slug == "image-stale"));
    assert_ne!(at[0].0, at[1].0);
}

#[test]
fn off_is_off() {
    let off = "\n[checks]\nimage-stale = \"off\"\nimage-record-invalid = \"off\"\n";
    assert!(messages_with(off, &record("old\n", "[release]\napp = \"2.5\"\n")).is_empty());
    assert!(messages_with(off, "version = 1\n").is_empty());
}
