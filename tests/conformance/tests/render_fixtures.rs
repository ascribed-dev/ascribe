//! Checks the site-render fixtures in `tests/render/`: every fixture is listed
//! in `fixtures.toml` with a description, and has its input and expected HTML,
//! and a fixture written from a source has its page without anchors.
//!
//! The fixtures themselves run against the two implementations:
//! `ascribe-emit`'s `render_site_html` and `@ascribed/astro`'s markdown
//! plugin.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    fixture: Vec<Fixture>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixture {
    name: String,
    covers: Vec<String>,
    description: String,
}

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_fixture_is_listed_and_complete() {
    let dir = repo().join("tests/render");
    let index: Index =
        toml::from_str(&std::fs::read_to_string(dir.join("fixtures.toml")).unwrap()).unwrap();

    let mut names = BTreeSet::new();
    for f in &index.fixture {
        assert!(names.insert(f.name.clone()), "{} is listed twice", f.name);
        assert!(!f.description.is_empty(), "{} needs a description", f.name);
        for file in ["input.md", "expected.html"] {
            assert!(
                dir.join(&f.name).join(file).is_file(),
                "{}/{file} is missing",
                f.name
            );
        }
        // A fixture written from a source has the page without anchors too.
        if dir.join(&f.name).join("source").is_dir() {
            assert!(
                dir.join(&f.name).join("unanchored.md").is_file(),
                "{}/unanchored.md is missing",
                f.name
            );
        }
        assert!(!f.covers.is_empty(), "{} covers no construct", f.name);
    }

    let dirs: BTreeSet<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap())
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        // Pages the source-anchor tests compare, not fixtures.
        .filter(|name| name != "corpus")
        .collect();
    assert_eq!(
        dirs, names,
        "every fixture directory is listed in fixtures.toml"
    );
}

/// `table-from-data`'s input is copied from the site output of conformance
/// case `directives/table/becomes-a-table`: each of its tables is in that
/// case's `site` snapshot, word for word, so the two renderers are held to
/// what the emitter writes for a `@table`.
#[test]
fn the_data_table_fixture_is_the_cases_site_output() {
    let input =
        std::fs::read_to_string(repo().join("tests/render/table-from-data/input.md")).unwrap();
    let snapshot = std::fs::read_to_string(repo().join(
        "tests/conformance/snapshots/directives_table_becomes-a-table__site__index_md__site.snap",
    ))
    .unwrap();
    for table in input.split("\n\n").map(str::trim).filter(|t| !t.is_empty()) {
        assert!(
            snapshot.contains(table),
            "this table in table-from-data/input.md isn't in the case's site snapshot:\n{table}"
        );
    }
}
