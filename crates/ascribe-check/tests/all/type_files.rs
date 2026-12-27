//! The files a content type names, `template` and `guide`
//! (`ascribe_check::type_files`): where each path may lead, and that a
//! template reads as a page. The conformance cases under
//! `tests/conformance/cases/model/type-*` hold the rule's examples; these are
//! its edges, and the links, which a case can't hold on every platform.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use ascribe_check::type_files::{check, load_model};
use ascribe_core::{FileId, Issue};
use ascribe_model::SourceBound;
use ascribe_resolve::{DiskFs, Layout, MemoryFs};

const MODEL: &str = r#"spec = "0.1"

[types.how-to]
template = "templates/how-to.md"
guide = ["templates/how-to.guide.md", "templates/notes.md"]

[types.how-to.frontmatter]
title = "string"
"#;

const TEMPLATE: &str = "---\ntitle: \"Title\"\n---\n\nTo \\{do something}, follow these steps.\n";

fn issues(model: &str, files: &[(&str, &str)]) -> Vec<Issue> {
    let model = ascribe_model::load_str(model, FileId::new(0)).expect("the model loads");
    let mut fs = MemoryFs::new(&Layout::from_model(&model));
    for (path, text) in files {
        fs = fs.with_file(path, text);
    }
    check(&model, &fs)
}

fn variants(issues: &[Issue]) -> Vec<(&str, Option<&str>)> {
    issues
        .iter()
        .map(|i| (i.slug.as_str(), i.variant))
        .collect()
}

fn complete() -> Vec<(&'static str, &'static str)> {
    vec![
        ("templates/how-to.md", TEMPLATE),
        ("templates/how-to.guide.md", "# How-to guide\n"),
        ("templates/notes.md", "Our notes.\n"),
    ]
}

#[test]
fn a_type_whose_files_are_there_has_no_problem() {
    assert_eq!(issues(MODEL, &complete()), []);
}

#[test]
fn a_type_that_names_no_files_reads_nothing() {
    let model = "spec = \"0.1\"\n";
    assert_eq!(issues(model, &[]), []);
}

#[test]
fn a_problem_is_at_the_path_in_ascribe_toml() {
    let mut files = complete();
    files.retain(|(p, _)| *p != "templates/notes.md");
    let found = issues(MODEL, &files);
    assert_eq!(variants(&found), [("model-type-file", None)]);
    let span = found[0].location.span;
    assert_eq!(&MODEL[span.range()], "\"templates/notes.md\"");
}

#[test]
fn a_name_that_differs_only_in_case_is_missing_and_says_so() {
    let model = MODEL.replace("templates/notes.md", "templates/Notes.md");
    let found = issues(&model, &complete());
    assert_eq!(variants(&found), [("model-type-file", Some("case"))]);
    assert_eq!(found[0].arg("actual"), Some("templates/notes.md"));
}

#[test]
fn a_path_above_the_project_or_into_the_output_is_refused() {
    let model = MODEL.replace(
        "guide = [\"templates/how-to.guide.md\", \"templates/notes.md\"]",
        "guide = [\"../notes.md\", \".ascribe/build/notes.md\"]",
    );
    let mut files = complete();
    files.push((".ascribe/build/notes.md", "x\n"));
    assert_eq!(
        variants(&issues(&model, &files)),
        [
            ("model-type-file", Some("outside")),
            ("model-type-file", Some("output")),
        ]
    );
}

#[test]
fn a_template_in_the_content_root_is_refused_since_it_would_be_a_page() {
    for path in ["docs/how-to.md", "templates/../docs/how-to.md"] {
        let model = MODEL.replace(
            "template = \"templates/how-to.md\"",
            &format!("template = \"{path}\""),
        );
        let mut files = complete();
        files.push(("docs/how-to.md", TEMPLATE));
        let found = issues(&model, &files);
        assert_eq!(
            variants(&found),
            [("model-type-file", Some("inside-content"))]
        );
        assert_eq!(found[0].arg("key"), Some("template"));
        assert_eq!(found[0].arg("content"), Some("docs"));
    }
}

#[test]
fn a_guide_may_be_a_page_in_the_content_root() {
    // #1580: a page of the docs, such as the project's writing rules, is
    // the guide as well.
    let model = MODEL.replace(
        "guide = [\"templates/how-to.guide.md\", \"templates/notes.md\"]",
        "guide = [\"docs/writing/how-to.md\", \"templates/../docs/notes.md\"]",
    );
    let mut files = complete();
    files.extend([
        ("docs/writing/how-to.md", "---\ntitle: How-tos\n---\n"),
        ("docs/notes.md", "x\n"),
    ]);
    assert_eq!(issues(&model, &files), []);
}

#[test]
fn a_guide_cant_be_a_fragment_since_its_read_whole() {
    let model = MODEL
        .replace(
            "spec = \"0.1\"\n",
            "spec = \"0.1\"\n\n[fragments]\npatterns = [\"shared/**\"]\n",
        )
        .replace(
            "guide = [\"templates/how-to.guide.md\", \"templates/notes.md\"]",
            "guide = [\"docs/_notes.md\", \"docs/_shared/notes.md\", \"docs/shared/notes.md\"]",
        );
    let mut files = complete();
    files.extend([
        ("docs/_notes.md", "x\n"),
        ("docs/_shared/notes.md", "x\n"),
        ("docs/shared/notes.md", "x\n"),
    ]);
    let found = issues(&model, &files);
    assert_eq!(
        variants(&found),
        [
            ("model-type-file", Some("fragment")),
            ("model-type-file", Some("fragment")),
            ("model-type-file", Some("fragment")),
        ]
    );
    assert_eq!(found[0].arg("content"), Some("docs"));
}

#[test]
fn with_the_content_root_at_the_project_its_named_as_dot() {
    // #1579: the project's folder as the content root is `.` in a problem,
    // not nothing.
    let model = MODEL
        .replace(
            "spec = \"0.1\"\n",
            "spec = \"0.1\"\n\n[project]\ncontent-root = \".\"\n",
        )
        .replace(
            "guide = [\"templates/how-to.guide.md\", \"templates/notes.md\"]",
            "guide = [\"_notes.md\"]",
        )
        .replace(
            "template = \"templates/how-to.md\"",
            "template = \"how-to.md\"",
        );
    let found = issues(&model, &[("how-to.md", TEMPLATE), ("_notes.md", "x\n")]);
    assert_eq!(
        variants(&found),
        [
            ("model-type-file", Some("inside-content")),
            ("model-type-file", Some("fragment")),
        ]
    );
    assert!(
        found.iter().all(|i| i.arg("content") == Some(".")),
        "{found:?}"
    );
}

#[test]
fn a_file_the_content_roots_listing_skips_can_be_named() {
    let model = MODEL.replace(
        "guide = [\"templates/how-to.guide.md\", \"templates/notes.md\"]",
        "guide = [\"docs/.guides/notes.md\", \"docs/.notes.md\", \"docs/notes.txt\", \"docs/other/notes.md\"]",
    );
    let mut files = complete();
    files.extend([
        ("docs/.guides/notes.md", "x\n"),
        ("docs/.notes.md", "x\n"),
        ("docs/notes.txt", "x\n"),
        ("docs/other/ascribe.toml", "spec = \"0.1\"\n"),
        ("docs/other/notes.md", "x\n"),
    ]);
    assert_eq!(issues(&model, &files), []);
}

#[test]
fn a_file_project_exclude_leaves_out_can_be_named() {
    // #1588: `[project] exclude` leaves a file out as a `.` folder does, so
    // a template there isn't read as a page, and a guide there isn't a
    // fragment, though its folder's name starts with `_`.
    let model = MODEL
        .replace(
            "spec = \"0.1\"\n",
            "spec = \"0.1\"\n\n[project]\nexclude = [\"templates/\", \"_guides/\", \"notes.md\"]\n",
        )
        .replace(
            "template = \"templates/how-to.md\"",
            "template = \"docs/templates/how-to.md\"",
        )
        .replace(
            "guide = [\"templates/how-to.guide.md\", \"templates/notes.md\"]",
            "guide = [\"docs/_guides/how-to.md\", \"docs/notes.md\"]",
        );
    let files = [
        ("docs/templates/how-to.md", TEMPLATE),
        ("docs/_guides/how-to.md", "# How-to guide\n"),
        ("docs/notes.md", "Our notes.\n"),
    ];
    assert_eq!(issues(&model, &files), []);

    // A pattern is from the content root, so one that leaves out another
    // folder leaves these in, and they're refused as before.
    let elsewhere = model.replace(
        "exclude = [\"templates/\", \"_guides/\", \"notes.md\"]",
        "exclude = [\"archive/\"]",
    );
    assert_eq!(
        variants(&issues(&elsewhere, &files)),
        [
            ("model-type-file", Some("inside-content")),
            ("model-type-file", Some("fragment")),
        ]
    );
}

#[test]
fn the_projects_guide_can_be_in_a_left_out_underscore_folder() {
    let model = PROJECT_GUIDE.replace(
        "guide = [\"writing/rules.md\"]",
        "guide = [\"docs/_writing/rules.md\"]\nexclude = [\"_writing/\"]",
    );
    let mut files = complete();
    files.push(("docs/_writing/rules.md", "Our rules.\n"));
    assert_eq!(issues(&model, &files), []);
}

#[test]
fn a_file_in_a_hidden_folder_above_the_content_root_is_still_in_it() {
    let model = MODEL
        .replace(
            "spec = \"0.1\"\n",
            "spec = \"0.1\"\n\n[project]\ncontent-root = \".site/docs\"\n",
        )
        .replace(
            "guide = [\"templates/how-to.guide.md\", \"templates/notes.md\"]",
            "template = \".site/docs/how-to.md\"\nguide = [\".site/docs/.guides/notes.md\"]",
        )
        .replace("template = \"templates/how-to.md\"\n", "");
    let mut files = complete();
    files.extend([
        (".site/docs/how-to.md", TEMPLATE),
        (".site/docs/.guides/notes.md", "x\n"),
    ]);
    assert_eq!(
        variants(&issues(&model, &files)),
        [("model-type-file", Some("inside-content"))]
    );
}

#[test]
fn the_projects_guide_may_be_a_page_in_the_content_root() {
    let model = PROJECT_GUIDE.replace("writing/rules.md", "docs/writing.md");
    let mut files = complete();
    files.push(("docs/writing.md", "---\ntitle: Writing\n---\n"));
    assert_eq!(issues(&model, &files), []);
}

#[test]
fn the_projects_guide_can_be_in_a_hidden_folder_in_the_content_root() {
    let model = PROJECT_GUIDE.replace("writing/rules.md", "docs/.writing/rules.md");
    let mut files = complete();
    files.push(("docs/.writing/rules.md", "Our rules.\n"));
    assert_eq!(issues(&model, &files), []);
}

#[test]
fn a_content_root_above_the_project_holds_every_file_in_it() {
    let model = MODEL.replace(
        "spec = \"0.1\"\n",
        "spec = \"0.1\"\n\n[project]\ncontent-root = \"..\"\n",
    );
    // The template is in the content root; the guides are pages in it.
    let found = issues(&model, &complete());
    assert_eq!(
        variants(&found),
        [("model-type-file", Some("inside-content"))]
    );

    // The listing never skips the project's own folder, but skips a hidden
    // one inside it.
    let model = model.replace("templates/", ".templates/");
    let files: Vec<_> = complete()
        .into_iter()
        .map(|(p, t)| (p.replace("templates/", ".templates/"), t))
        .collect();
    let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), *t)).collect();
    assert_eq!(issues(&model, &files), []);
}

#[test]
fn a_template_that_isnt_a_page_is_reported_with_its_line() {
    let mut files = complete();
    files[0].1 = "---\ntitle: \"Title\"\n---\n\n@steps:\n1. Do it.\n";
    let found = issues(MODEL, &files);
    assert_eq!(variants(&found), [("model-type-template", Some("parse"))]);
    assert_eq!(found[0].arg("line"), Some("5"));
}

#[test]
fn a_template_whose_frontmatter_isnt_yaml_is_reported() {
    let mut files = complete();
    files[0].1 = "---\ntitle: Install: the agent\n---\n\nText.\n";
    let found = issues(MODEL, &files);
    assert_eq!(variants(&found), [("model-type-template", Some("parse"))]);
    assert!(found[0].arg("detail").unwrap().contains("YAML"));
}

#[test]
fn a_warning_in_a_template_isnt_a_problem() {
    // `@warning:` is a directive-shaped line with an unknown name: a warning
    // on a page, so the template still reads.
    let mut files = complete();
    files[0].1 = "---\ntitle: \"Title\"\n---\n\n@warning: Back up first.\n";
    assert_eq!(issues(MODEL, &files), []);
}

#[test]
fn a_problem_fails_the_load_with_the_models_warnings() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("docs")).unwrap();
    let model = format!("{MODEL}\n[dimensions.a]\nvalues = [\"Cloud\", \"cloud\"]\n");
    let issues = load_model(&model, dir.path(), SourceBound::Anywhere).unwrap_err();
    let slugs: Vec<&str> = issues.iter().map(|i| i.slug.as_str()).collect();
    assert_eq!(
        slugs,
        [
            "model-name-case",
            "model-type-file",
            "model-type-file",
            "model-type-file"
        ]
    );
}

#[test]
fn a_link_out_of_the_project_or_into_the_content_root_is_followed() {
    let outside = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("docs")).unwrap();
    std::fs::create_dir_all(root.join("templates")).unwrap();
    std::fs::write(outside.path().join("how-to.md"), TEMPLATE).unwrap();
    std::fs::write(root.join("docs/_guide.md"), "x\n").unwrap();
    std::fs::write(root.join("templates/notes.md"), "x\n").unwrap();
    // A guide may be a page, but not a fragment, wherever a link leads.
    if !crate::links::file(
        outside.path().join("how-to.md"),
        root.join("templates/how-to.md"),
    ) || !crate::links::file("../docs/_guide.md", root.join("templates/how-to.guide.md"))
    {
        return;
    }
    let model = ascribe_model::load_str(MODEL, FileId::new(0)).unwrap();
    let disk = DiskFs::new(root, &Layout::from_model(&model));
    assert_eq!(
        variants(&check(&model, &disk)),
        [
            ("model-type-file", Some("link")),
            ("model-type-file", Some("fragment")),
        ]
    );
}

/// `[project] guide`, which every type with no guide of its own reads
/// (#1440).
const PROJECT_GUIDE: &str = r#"spec = "0.1"

[project]
guide = ["writing/rules.md"]

[types.how-to]
template = "templates/how-to.md"
guide = ["templates/how-to.guide.md", "templates/notes.md"]

[types.concept]
template = "templates/how-to.md"

[types.index]

[types.faq]
guide = []
"#;

#[test]
fn a_type_with_no_guide_of_its_own_reads_the_projects_and_one_with_its_own_reads_only_that() {
    let model = ascribe_model::load_str(PROJECT_GUIDE, FileId::new(0)).expect("the model loads");
    let guide = |name: &str| -> Vec<String> {
        let t = model.types.iter().find(|t| t.name == name).unwrap();
        model.guide(t).iter().map(|g| g.path.clone()).collect()
    };
    assert_eq!(
        guide("how-to"),
        ["templates/how-to.guide.md", "templates/notes.md"]
    );
    assert_eq!(guide("concept"), ["writing/rules.md"]);
    assert_eq!(guide("index"), ["writing/rules.md"]);
    // `guide = []` opts out: the type reads none.
    assert!(guide("faq").is_empty());

    // A project with no types: its implicit `page` reads it too.
    let model = ascribe_model::load_str(
        "spec = \"0.1\"\n\n[project]\nguide = [\"writing/rules.md\"]\n",
        FileId::new(0),
    )
    .expect("the model loads");
    let page = &model.types[0];
    assert!(page.implicit);
    assert_eq!(model.guide(page)[0].path, "writing/rules.md");
}

#[test]
fn the_projects_guide_takes_the_place_of_the_locks_but_not_its_template() {
    let lock = "version = 1\n\n[[template]]\nname = \"index\"\n\n[template.files]\n\"templates/index.md\" = \"sha256:00\"\n\"templates/index.guide.md\" = \"sha256:00\"\n";
    let mut model =
        ascribe_model::load_str(PROJECT_GUIDE, FileId::new(0)).expect("the model loads");
    let fs = MemoryFs::new(&Layout::from_model(&model)).with_file("templates/templates.lock", lock);
    ascribe_check::type_files::from_lock(&mut model, &fs);
    let index = model.types.iter().find(|t| t.name == "index").unwrap();
    assert_eq!(index.template.as_ref().unwrap().path, "templates/index.md");
    // The lock's guide is still the type's, for `ascribe templates status`,
    // but a page of the type reads the project's.
    assert_eq!(index.guide[0].path, "templates/index.guide.md");
    assert_eq!(model.guide(index)[0].path, "writing/rules.md");

    // A type that writes `guide = []` still takes its template from the
    // lock, and reads no guide, neither the lock's nor the project's.
    let lock = lock.replace("\"index\"", "\"faq\"");
    let mut model =
        ascribe_model::load_str(PROJECT_GUIDE, FileId::new(0)).expect("the model loads");
    let fs =
        MemoryFs::new(&Layout::from_model(&model)).with_file("templates/templates.lock", &lock);
    ascribe_check::type_files::from_lock(&mut model, &fs);
    let faq = model.types.iter().find(|t| t.name == "faq").unwrap();
    assert_eq!(faq.template.as_ref().unwrap().path, "templates/index.md");
    assert!(faq.guide.is_empty());
    assert!(model.guide(faq).is_empty());
}

#[test]
fn a_problem_with_the_projects_guide_is_reported_once_at_its_path() {
    let found = issues(PROJECT_GUIDE, &complete());
    assert_eq!(variants(&found), [("model-type-file", Some("project"))]);
    let span = found[0].location.span;
    assert_eq!(&PROJECT_GUIDE[span.range()], "\"writing/rules.md\"");

    let mut files = complete();
    files.push(("writing/rules.md", "Our rules.\n"));
    assert_eq!(issues(PROJECT_GUIDE, &files), []);

    let model = PROJECT_GUIDE.replace(
        "guide = [\"writing/rules.md\"]",
        "guide = [\"../rules.md\", \"docs/_rules.md\", \".ascribe/build/rules.md\", \"writing/Rules.md\"]",
    );
    files.extend([
        ("docs/_rules.md", "x\n"),
        (".ascribe/build/rules.md", "x\n"),
    ]);
    assert_eq!(
        variants(&issues(&model, &files)),
        [
            ("model-type-file", Some("project-outside")),
            ("model-type-file", Some("project-fragment")),
            ("model-type-file", Some("project-output")),
            ("model-type-file", Some("project-case")),
        ]
    );
}
