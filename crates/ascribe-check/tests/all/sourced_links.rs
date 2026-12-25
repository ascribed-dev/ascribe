//! A link to a file through a source (SPEC §5.2), at file level: each
//! problem is reported at the destination as written, and a link that
//! names a file that's there, with the heading, has none.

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

[sources.notes]
path = "notes"
ignore = ["private/**"]

[sources.data]
path = "data"

[sources.api]
git = "https://example.com/api.git"

[checks]
page-opening-missing = "off"
"#;

fn check(page: &str) -> (Project, Vec<Diagnostic>) {
    let model = ascribe_model::load_str(MODEL, FileId::new(0)).expect("a model");
    let layout = Layout::from_model(&model);
    let fs = MemoryFs::new(&layout)
        .with_file("notes/guide.md", "# The guide\n\n## Set up\n\nText.\n")
        .with_file("notes/run.py", "print(1)\n")
        .with_file("data/rows.json", "[]\n")
        .with_file("notes/private/key.txt", "k\n")
        .with_file("sources/api/README.md", "# API\n");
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

/// Each problem's slug, the text it's reported at, and its message.
fn at(page: &str) -> Vec<(&'static str, String, String)> {
    let (project, found) = check(page);
    let text = &project.sources()[0].text;
    // The git source has no `ascribe.lock`, which is a problem of its own.
    found
        .iter()
        .filter(|d| d.slug.as_str().starts_with("link-"))
        .map(|d| {
            (
                d.slug.as_str(),
                text[d.location.span.range()].to_owned(),
                d.message.clone(),
            )
        })
        .collect()
}

#[test]
fn a_file_that_is_there_has_no_problem() {
    let page = "[a](notes:guide.md), [](notes:guide.md#set-up), [b](notes:run.py).\n";
    assert_eq!(at(page), []);
}

#[test]
fn each_problem_is_reported_at_the_destination() {
    let page = "[a](notes:gide.md) [b](notes:Guide.md) [c](notes:private/key.txt) \
                [d](notes:guide.md#setup) [e](notes:run.py#x) [f](notes:../x.md) \
                [g](api:README.md)\n";
    let found = at(page);
    let expected = [
        (
            "link-source-file-missing",
            "notes:gide.md",
            "did you mean `guide.md`",
        ),
        (
            "link-source-file-missing",
            "notes:Guide.md",
            "but `guide.md` does",
        ),
        (
            "link-source-file-not-included",
            "notes:private/key.txt",
            "`include` and `ignore`",
        ),
        (
            "link-source-id-missing",
            "notes:guide.md#setup",
            "did you mean `set-up`",
        ),
        (
            "link-source-id-missing",
            "notes:run.py#x",
            "isn't a Markdown file",
        ),
        ("link-source-file-missing", "notes:../x.md", "`..` segments"),
        (
            "link-source-file-not-included",
            "api:README.md",
            "another repository",
        ),
    ];
    assert_eq!(found.len(), expected.len(), "{found:#?}");
    for ((slug, text, message), (want_slug, want_text, says)) in found.iter().zip(expected) {
        assert_eq!((*slug, text.as_str()), (want_slug, want_text));
        assert!(message.contains(says), "{message:?} should say {says:?}");
    }
}

#[test]
fn a_scheme_no_source_has_is_an_external_link() {
    assert_eq!(at("[a](note:guide.md) [b](https://example.com)\n"), []);
}

#[test]
fn a_data_url_is_a_file_through_a_source_named_data_but_not_in_an_image() {
    let found = at("[a](data:text/plain;base64,aGk=) ![b](data:image/png;base64,aGk=)\n");
    let slugs: Vec<_> = found
        .iter()
        .map(|(slug, text, _)| (*slug, text.as_str()))
        .collect();
    assert_eq!(
        slugs,
        [("link-source-file-missing", "data:text/plain;base64,aGk=")]
    );
}
