//! `paragraph-long`, a file-level check of each paragraph's words. The
//! conformance cases in `tests/conformance/cases/content/paragraph-long/`
//! hold what counts and what doesn't; these hold the edges: nesting, a
//! group's arms, a fragment, and the limit itself.

#![allow(clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use ascribe_check::{Project, check_all_builds};
use ascribe_core::{FileId, RelPath};

const MODEL: &str = r#"
spec = "0.1"

[project]
content-root = "docs"

[fragments]
patterns = ["_*"]

[dimensions.deployment]
values = ["cloud", "self-managed"]

[builds.site]

[checks]
page-orphan = "off"

[checks.paragraph-long]
limit = 5
"#;

fn project(files: &[(&str, &str)]) -> Project {
    let sources: Vec<(RelPath, String)> = files
        .iter()
        .map(|(path, text)| {
            (
                RelPath::parse(path).expect("a relative path"),
                (*text).to_owned(),
            )
        })
        .collect();
    Project::new(
        ascribe_check::in_memory(
            PathBuf::from("/nonexistent-ascribe-project"),
            RelPath::parse("docs").expect("a relative path"),
            ascribe_model::load_str(MODEL, FileId::new(0)).expect("the model loads"),
            MODEL.to_owned(),
            sources,
        )
        .snapshot(),
    )
}

/// Each `paragraph-long` problem, as `path:line words`.
fn long(files: &[(&str, &str)]) -> Vec<String> {
    let project = project(files);
    check_all_builds(&project)
        .into_iter()
        .filter(|d| d.slug.to_string() == "paragraph-long")
        .map(|d| {
            let file = project.file(d.location.file).expect("the file is known");
            let path = file
                .content_path
                .map(ToString::to_string)
                .unwrap_or_default();
            let line = file.text[..d.location.span.start()].matches('\n').count() + 1;
            let words = d.message.split_whitespace().nth(3).unwrap_or("").to_owned();
            format!("{path}:{line} {words}")
        })
        .collect()
}

fn page(body: &str) -> String {
    format!("---\ntitle: T\n---\n\n{body}\n")
}

#[test]
fn a_paragraph_at_the_limit_is_not_reported_and_one_word_more_is() {
    assert!(long(&[("a.md", &page("One two three four five."))]).is_empty());
    assert_eq!(
        long(&[("a.md", &page("One two three four five six."))]),
        ["a.md:5 6"]
    );
}

#[test]
fn the_message_names_the_words_and_the_limit() {
    let project = project(&[("a.md", &page("One two three four five six."))]);
    let messages: Vec<String> = check_all_builds(&project)
        .into_iter()
        .filter(|d| d.slug.to_string() == "paragraph-long")
        .map(|d| d.message)
        .collect();
    assert_eq!(
        messages,
        [
            "this paragraph is 6 words, over the 5 limit; split it, or make part of it a list or a table"
        ]
    );
}

#[test]
fn a_nested_list_item_s_first_paragraph_is_passed_over_and_its_second_counted() {
    let body = "Intro.\n\n- Item.\n\n  - One two three four five six seven.\n\n    One two three four five six.\n";
    assert_eq!(long(&[("a.md", &page(body))]), ["a.md:11 6"]);
}

#[test]
fn a_paragraph_in_each_arm_of_a_group_is_counted() {
    let body = "Intro.\n\n@variant {deployment=cloud}:\nOne two three four five six.\n@variant {deployment=self-managed}:\nOne two three four five six seven.\n@end\n";
    assert_eq!(long(&[("a.md", &page(body))]), ["a.md:8 6", "a.md:10 7"]);
}

#[test]
fn a_paragraph_in_a_fragment_is_reported_once_in_the_fragment() {
    let files = [
        ("a.md", page("Intro.\n\n@include: _part.md")),
        ("b.md", page("Intro.\n\n@include: _part.md")),
        ("_part.md", "One two three four five six.\n".to_owned()),
    ];
    let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (*p, t.as_str())).collect();
    assert_eq!(long(&files), ["_part.md:1 6"]);
}
