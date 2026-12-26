//! External links in a `@table`'s Markdown cells (SPEC §4.14): `ascribe
//! report links` checks them as it does a page's own, reports each at the
//! `@table`, and asks about an address once when a page and a cell both
//! link to it.

#![allow(clippy::expect_used)]

use std::collections::BTreeMap;
use std::fs;
use std::sync::Mutex;
use std::time::Duration;

use ascribe_check::{MODEL_FILE, Project};
use ascribe_core::diagnostics;
use ascribe_report::links::{self, Answer, LinkChecker, Request};
use ascribe_report::tool::ToolError;

/// Answers by host, as the conformance stand-in does, and keeps what it was
/// asked about.
#[derive(Default)]
struct StandIn {
    asked: Mutex<Vec<String>>,
}

impl LinkChecker for StandIn {
    fn check(&self, request: &Request) -> Result<BTreeMap<String, Answer>, ToolError> {
        self.asked
            .lock()
            .expect("not poisoned")
            .extend(request.urls.iter().cloned());
        Ok(request
            .urls
            .iter()
            .filter_map(|url| {
                let answer = match links::host(url)? {
                    "gone.test" => Answer::Broken {
                        status: "404 Not Found".to_owned(),
                    },
                    "moved.test" => Answer::Moved {
                        to: url.replace("moved.test", "new.test"),
                        code: 301,
                    },
                    _ => return None,
                };
                Some((url.clone(), answer))
            })
            .collect())
    }
}

const PAGE: &str = "---\ntitle: Tools\n---\n\nSee [the fine page](https://fine.test/a).\n\n\
                    @table {columns=\"name, help\", markdown=help}: data:tools.json#/tools\n";

const DATA: &str = r#"{"tools": [
  {"name": "gone", "help": "See [the old page](https://gone.test/b)."},
  {"name": "fine", "help": "See [the same page](https://fine.test/a)."},
  {"name": "moved", "help": "See [the moved page](https://moved.test/c)."},
  {"name": "local", "help": "See [a page](other.md)."}
]}"#;

#[test]
fn a_cell_s_links_are_checked_and_reported_at_the_table() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = dir.path();
    fs::write(
        root.join(MODEL_FILE),
        "spec = \"0.1\"\n[project]\ncontent-root = \"docs\"\n\
         [sources.data]\npath = \"data\"\ninclude = [\"**/*.json\"]\n",
    )
    .expect("write the model");
    fs::create_dir_all(root.join("docs")).expect("create docs");
    fs::create_dir_all(root.join("data")).expect("create data");
    fs::write(root.join("docs/index.md"), PAGE).expect("write the page");
    fs::write(
        root.join("docs/other.md"),
        "---\ntitle: Other\n---\n\nText.\n",
    )
    .expect("write the other page");
    fs::write(root.join("data/tools.json"), DATA).expect("write the data");
    let project = ascribe_check::load(&root.join(MODEL_FILE))
        .map(|w| Project::new(w.snapshot()))
        .expect("the project loads");

    let checker = StandIn::default();
    let checked = links::check(
        &project,
        &checker,
        Duration::from_secs(5),
        Duration::ZERO,
        None,
        None,
    )
    .expect("it runs");

    // The address in the page and in a cell is asked about once.
    let asked = checker.asked.lock().expect("not poisoned").clone();
    assert_eq!(
        asked,
        [
            "https://fine.test/a",
            "https://gone.test/b",
            "https://moved.test/c"
        ]
    );
    assert_eq!(checked.checked, 3);

    // Both share the `@table`'s place, and each keeps its own address.
    let urls: Vec<_> = checked.diagnostics.iter().map(|d| checked.url(d)).collect();
    assert_eq!(
        urls,
        [Some("https://gone.test/b"), Some("https://moved.test/c")]
    );

    let found: Vec<_> = checked
        .diagnostics
        .iter()
        .map(|d| {
            let line = PAGE[..d.location.span.start()].matches('\n').count() + 1;
            (d.slug, line, d.message.as_str(), d.fixes.len())
        })
        .collect();
    assert_eq!(
        found,
        [
            (
                diagnostics::LINK_EXTERNAL_BROKEN,
                7,
                "`https://gone.test/b` answered 404 Not Found, so the link is broken for readers",
                0
            ),
            (
                diagnostics::LINK_EXTERNAL_MOVED,
                7,
                "`https://moved.test/c`, in a Markdown cell of `data:tools.json`, moved \
                 permanently to `https://new.test/c`; change it to the new address in that file",
                0
            ),
        ]
    );
}
