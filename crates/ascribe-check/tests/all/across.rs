//! The content checks across the project, on small projects built in
//! memory: what nothing uses (`fragment-unused`, `phrase-unused`,
//! `feature-unused`, `glossary-term-unused`, `image-unused`), what's too big
//! (`image-large`), and, per build, what nothing links to (`page-orphan`) and
//! what shares a title (`title-duplicate`). The conformance cases in
//! `tests/conformance/cases/checks/` hold each check's rule; these hold the
//! edges: builds that disagree, levels, and limits.

#![allow(clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;

use ascribe_check::{Diagnostic, Project, Severity, check_all_builds, diagnose};
use ascribe_core::{FileId, RelPath};
use ascribe_resolve::{Layout, MemoryFs};

/// Two builds: `site` keeps everything, `cloud` publishes only what's
/// available on `cloud`.
const MODEL: &str = r#"
spec = "0.1"

[project]
content-root = "docs"

[types.page.frontmatter]
title = "string"
description = "string?"

[dimensions.deployment]
values = ["cloud", "self-managed"]
versionless = ["cloud", "self-managed"]

[features.sso]
name = "Single sign-on"
available = "cloud"

[features.audit]
name = "Audit log"
available = "self-managed"

[phrases]
product = "Quill"
unused = "Nothing"

[glossary]
pages = ["glossary.md"]

[builds.site]
variants = "switch"
availability = "badge"

[builds.cloud]
variants = { deployment = "cloud" }
availability = { filter = "cloud" }
"#;

fn project_with(text: &str, files: &[(&str, &str)], images: &[(&str, usize)]) -> Project {
    let model = ascribe_model::load_str(text, FileId::new(0)).expect("the model loads");
    let mut fs = MemoryFs::new(&Layout::from_model(&model));
    for (path, text) in files {
        fs = fs.with_source(path, text);
    }
    for (path, size) in images {
        fs = fs.with_file(path, &"x".repeat(*size));
    }
    let sources =
        Vec::<(ascribe_core::RelPath, String)>::from_iter(files.iter().map(|(path, text)| {
            (
                RelPath::parse(path).expect("a relative path"),
                (*text).to_owned(),
            )
        }));
    Project::new(
        ascribe_check::in_memory_with(
            PathBuf::from("/nonexistent-ascribe-project"),
            RelPath::parse("docs").expect("a relative path"),
            model,
            text.to_owned(),
            sources,
            Arc::new(fs),
        )
        .snapshot(),
    )
}

fn project(files: &[(&str, &str)]) -> Project {
    project_with(MODEL, files, &[])
}

/// Each diagnostic of one check: where it is, and the builds it names.
fn found(project: &Project, diagnostics: &[Diagnostic], slug: &str) -> Vec<(String, Vec<String>)> {
    diagnostics
        .iter()
        .filter(|d| d.slug.as_str() == slug)
        .map(|d| {
            let at = project.display_path(d.location.file).unwrap_or_default();
            let text = project
                .file(d.location.file)
                .and_then(|f| f.text.get(d.location.span.range()).map(str::to_owned))
                .unwrap_or_default();
            (format!("{at}: {text}"), d.builds.clone())
        })
        .collect()
}

const HOME: &str = "---\ntitle: Home\n---\n\n[Install](install.md)\n\n@available: self-managed\n[Upgrade](upgrade.md)\n";
const INSTALL: &str = "---\ntitle: Install\n---\n\nUse {product}.\n\n@include: _steps.md\n";
const UPGRADE: &str = "---\ntitle: Upgrade\n---\n\nText.\n";
const LONELY: &str = "---\ntitle: Lonely\n---\n\nText.\n";
/// The glossary page: `relay` is used nowhere, and `build` is marked, so only
/// a link to it is a use.
const GLOSSARY: &str = "---\ntitle: Glossary\n---\n\n## agent\n@term\n\nThe process that ships logs.\n\n## relay\n@term\n\nNothing writes this.\n\n## build\n@term {match=marked}\n\nLinked only where an author links it.\n";

#[test]
fn an_orphan_is_reported_once_naming_the_builds_it_is_an_orphan_in() {
    let p = project(&[
        ("index.md", HOME),
        ("install.md", INSTALL),
        ("upgrade.md", UPGRADE),
        ("lonely.md", LONELY),
    ]);
    let all = check_all_builds(&p);
    let orphans = found(&p, &all, "page-orphan");
    // `upgrade.md` is linked only from content `cloud` leaves out; nothing
    // links to `lonely.md`; `index.md` is an index page.
    assert_eq!(
        orphans,
        [
            (
                "docs/lonely.md: Lonely".to_owned(),
                vec!["site".to_owned(), "cloud".to_owned()]
            ),
            (
                "docs/upgrade.md: Upgrade".to_owned(),
                vec!["cloud".to_owned()]
            ),
        ]
    );
    // `ascribe check` says which builds when it isn't all of them.
    let report = diagnose(&p, &[]).expect("every build");
    let upgrade = report
        .diagnostics
        .iter()
        .find(|d| d.slug.as_str() == "page-orphan" && d.message.contains("only in build"))
        .expect("the orphan in one build");
    assert!(
        upgrade.message.ends_with("(only in build `cloud`)"),
        "{}",
        upgrade.message
    );
    assert_eq!(upgrade.severity, Severity::Advice);
}

#[test]
fn an_orphan_says_what_reaches_it() {
    let p = project(&[
        ("index.md", "---\ntitle: Home\n---\n\nText.\n"),
        ("lonely.md", LONELY),
        (
            "hidden.md",
            "---\ntitle: Hidden\nlisting: unlisted\n---\n\nText.\n",
        ),
    ]);
    let all = check_all_builds(&p);
    let message = |path: &str| {
        all.iter()
            .find(|d| {
                d.slug.as_str() == "page-orphan"
                    && p.display_path(d.location.file).as_deref() == Some(path)
            })
            .map(|d| d.message.clone())
            .unwrap_or_else(|| panic!("an orphan at {path}"))
    };
    // A page in the navigation is in the sidebar; an unlisted one is in no
    // navigation, so only its address reaches it.
    assert_eq!(
        message("docs/lonely.md"),
        "no other page links to this page or includes it, so readers reach it only through the sidebar"
    );
    assert_eq!(
        message("docs/hidden.md"),
        "no other page links to this page or includes it, and it's `unlisted`, so it's left out of the sidebar too and nothing reaches it but its address"
    );
}

#[test]
fn a_page_another_page_includes_is_not_an_orphan() {
    let p = project(&[
        ("index.md", "---\ntitle: Home\n---\n\n@include: shared.md\n"),
        ("shared.md", "---\ntitle: Shared\n---\n\nText.\n"),
    ]);
    assert!(found(&p, &check_all_builds(&p), "page-orphan").is_empty());
}

#[test]
fn a_builds_only_page_is_not_an_orphan() {
    let p = project(&[("install.md", "---\ntitle: Install\n---\n\nText.\n")]);
    assert!(found(&p, &check_all_builds(&p), "page-orphan").is_empty());
}

#[test]
fn titles_are_compared_per_build_ignoring_case() {
    let p = project(&[
        (
            "index.md",
            "---\ntitle: Home\n---\n\n[a](a.md) [b](b.md) [c](c.md)\n",
        ),
        ("a.md", "---\ntitle: Install\n---\n\nText.\n"),
        (
            "b.md",
            "---\ntitle: install\navailable: self-managed\n---\n\nText.\n",
        ),
        ("c.md", "---\ntitle: Configure\n---\n\nText.\n"),
    ]);
    let all = check_all_builds(&p);
    // `cloud` drops `b.md`, so only `site` has two pages titled Install.
    assert_eq!(
        found(&p, &all, "title-duplicate"),
        [
            ("docs/a.md: Install".to_owned(), vec!["site".to_owned()]),
            ("docs/b.md: install".to_owned(), vec!["site".to_owned()]),
        ]
    );
    let a = all
        .iter()
        .find(|d| d.slug.as_str() == "title-duplicate")
        .expect("a duplicate");
    assert!(a.message.contains("`b.md`"), "{}", a.message);
    assert_eq!(a.related.len(), 1);
}

#[test]
fn unused_fragments_phrases_features_and_terms_are_reported_where_they_are_declared() {
    let p = project(&[
        ("index.md", HOME),
        ("install.md", INSTALL),
        (
            "upgrade.md",
            "---\ntitle: Upgrade\navailable: sso\n---\n\nThe agent upgrades the [build](glossary.md#build).\n",
        ),
        ("glossary.md", GLOSSARY),
        ("_steps.md", "Steps.\n"),
        ("_unused.md", "Nobody includes this.\n"),
    ]);
    let all = check_all_builds(&p);
    assert_eq!(
        found(&p, &all, "fragment-unused"),
        [("docs/_unused.md: Nobody includes this.".to_owned(), vec![])]
    );
    assert_eq!(
        found(&p, &all, "phrase-unused"),
        [("ascribe.toml: unused".to_owned(), vec![])]
    );
    assert_eq!(
        found(&p, &all, "feature-unused"),
        [("ascribe.toml: audit".to_owned(), vec![])]
    );
    // `build` is marked, and a link to its heading is its use.
    assert_eq!(
        found(&p, &all, "glossary-term-unused"),
        [("docs/glossary.md: ## relay".to_owned(), vec![])]
    );
}

/// The counts the unused checks go by are the editor's inventory's: each
/// reported entry is one the search counts no use of, and each entry it
/// counts a use of isn't reported.
#[test]
fn what_is_unused_is_what_the_search_counts_no_use_of() {
    let p = project(&[
        ("index.md", HOME),
        ("install.md", INSTALL),
        ("upgrade.md", UPGRADE),
        ("glossary.md", GLOSSARY),
        ("_steps.md", "The agent.\n"),
        ("_unused.md", "Text.\n"),
    ]);
    let counts = p.index().use_counts();
    let all = check_all_builds(&p);
    let reported = |slug: &str| -> Vec<String> {
        all.iter()
            .filter(|d| d.slug.as_str() == slug)
            .map(|d| {
                let file = p.file(d.location.file).expect("a file");
                file.text
                    .get(d.location.span.range())
                    .unwrap_or_default()
                    .to_owned()
            })
            .collect()
    };
    let model = p.model();
    let unused = |used: ascribe_resolve::Usable| !counts.contains_key(&used);
    let phrases: Vec<String> = model
        .phrases
        .iter()
        .filter(|ph| unused(ascribe_resolve::Usable::Phrase(ph.key.clone())))
        .map(|ph| ph.key.clone())
        .collect();
    assert_eq!(reported("phrase-unused"), phrases);
    let features: Vec<String> = model
        .features
        .iter()
        .filter(|f| unused(ascribe_resolve::Usable::Feature(f.key.clone())))
        .map(|f| f.key.clone())
        .collect();
    assert_eq!(reported("feature-unused"), features);
    let terms: Vec<String> = p
        .index()
        .glossary()
        .terms
        .iter()
        .filter(|t| unused(ascribe_resolve::Usable::Term(t.id.clone())))
        .map(|t| format!("## {}", t.term))
        .collect();
    assert_eq!(reported("glossary-term-unused"), terms);
}

#[test]
fn images_no_file_shows_and_images_over_the_limit_are_reported() {
    let files = [(
        "index.md",
        "---\ntitle: Home\n---\n\n![Map](img/map.png)\n\n[Download the diagram](img/diagram.svg)\n",
    )];
    let images = [
        ("docs/img/map.png", 600_000),
        ("docs/img/diagram.svg", 10),
        ("docs/img/old.PNG", 10),
        ("docs/notes.txt", 10),
        ("docs/.cache/thumb.png", 10),
    ];
    let p = project_with(MODEL, &files, &images);
    let all = check_all_builds(&p);
    let messages = |slug: &str| -> Vec<String> {
        all.iter()
            .filter(|d| d.slug.as_str() == slug)
            .map(|d| d.message.clone())
            .collect()
    };
    assert_eq!(
        messages("image-unused"),
        ["no file shows or links to `docs/img/old.PNG`"]
    );
    assert_eq!(
        messages("image-large"),
        ["`docs/img/map.png` is 600 KB, over the 500 KB limit for an image"]
    );
    // The image is a file of its own in the report.
    let large = all
        .iter()
        .find(|d| d.slug.as_str() == "image-large")
        .expect("a large image");
    assert_eq!(
        p.display_path(large.location.file).as_deref(),
        Some("docs/img/map.png")
    );

    // A project sets its own limit, and can turn a check off.
    let model = format!(
        "{MODEL}\n[checks]\nimage-unused = \"off\"\nimage-large = {{ limit = \"1 MB\", level = \"warning\" }}\n"
    );
    let p = project_with(&model, &files, &images);
    let all = check_all_builds(&p);
    assert!(all.iter().all(|d| d.slug.as_str() != "image-unused"));
    assert!(all.iter().all(|d| d.slug.as_str() != "image-large"));
    let model =
        format!("{MODEL}\n[checks]\nimage-large = {{ limit = 1000, level = \"warning\" }}\n");
    let p = project_with(&model, &files, &images);
    let report = diagnose(&p, &[]).expect("every build");
    let large = report
        .diagnostics
        .iter()
        .find(|d| d.slug.as_str() == "image-large")
        .expect("a large image");
    assert_eq!(large.severity, Severity::Warning);
}

#[test]
fn a_check_is_not_reported_in_the_files_its_skip_matches() {
    let long = "---\ntitle: Long\n---\n\nOne two three four five six.\n";
    let files = [
        (
            "index.md",
            "---\ntitle: Home\n---\n\n![Map](img/map.png) ![Plan](img/plan.png) [Old](guides/old.md) and more words.\n",
        ),
        ("guides/old.md", long),
    ];
    let images = [("docs/img/map.png", 2_000), ("docs/img/plan.png", 2_000)];
    let model = format!(
        "{MODEL}\n[checks.paragraph-long]\nlevel = \"warning\"\nlimit = 3\nskip = [\"guides/old.md\", \"gone/\", \"guides\"]\n\n\
         [checks.image-large]\nlimit = 1000\nskip = [\"img/map.png\"]\n"
    );
    let p = project_with(&model, &files, &images);
    let report = diagnose(&p, &[]).expect("every build");
    let at = |slug: &str| -> Vec<String> {
        report
            .diagnostics
            .iter()
            .filter(|d| d.slug.as_str() == slug)
            .filter_map(|d| p.display_path(d.location.file))
            .collect()
    };
    // The skipped page and image aren't reported; the others still are.
    assert_eq!(at("paragraph-long"), ["docs/index.md"]);
    assert_eq!(at("image-large"), ["docs/img/plan.png"]);
    // Nothing skipped counts as acknowledged.
    assert!(report.acknowledged.is_empty(), "{:?}", report.acknowledged);
    // A pattern that matches no file is advice at itself, naming the check;
    // a bare folder name is told to end in `/`.
    let unmatched: Vec<&Diagnostic> = report
        .diagnostics
        .iter()
        .filter(|d| d.slug.as_str() == "check-skip-unmatched")
        .collect();
    assert_eq!(
        found(&p, &report.diagnostics, "check-skip-unmatched"),
        [
            ("ascribe.toml: \"gone/\"".to_owned(), vec![]),
            ("ascribe.toml: \"guides\"".to_owned(), vec![]),
        ]
    );
    assert!(unmatched.iter().all(|d| d.severity == Severity::Advice));
    assert!(
        unmatched[0]
            .message
            .contains("the `skip` of `paragraph-long`")
    );
    assert!(
        unmatched[1].message.ends_with("write `guides/`"),
        "{}",
        unmatched[1].message
    );
}

#[test]
fn excluded_files_are_not_checked_and_a_pattern_matching_none_is_advice() {
    let model = MODEL.replace(
        "content-root = \"docs\"",
        "content-root = \"docs\"\nexclude = [\"archive/\", \"archve/**\", \"old\"]",
    );
    let files = [
        ("index.md", "---\ntitle: Home\n---\n\nText.\n"),
        (
            "archive/old.md",
            "---\ntitle: Old\n---\n\n[Gone](gone.md)\n",
        ),
    ];
    let images = [("docs/archive/old.png", 600_000)];
    let p = project_with(&model, &files, &images);
    let all = check_all_builds(&p);
    // Nothing is reported of the excluded page, or of the image beside it,
    // which nothing that's checked shows.
    let paths: Vec<String> = all
        .iter()
        .filter_map(|d| p.display_path(d.location.file))
        .collect();
    assert!(
        paths.iter().all(|path| !path.contains("archive")),
        "{paths:?}"
    );
    // The misspelled pattern matches nothing, and is reported at itself.
    let unmatched: Vec<&Diagnostic> = all
        .iter()
        .filter(|d| d.slug.as_str() == "project-exclude-unmatched")
        .collect();
    assert_eq!(unmatched.len(), 2, "{all:?}");
    assert_eq!(unmatched[0].severity, Severity::Advice);
    assert_eq!(
        found(&p, &all, "project-exclude-unmatched"),
        [
            ("ascribe.toml: \"archve/**\"".to_owned(), vec![]),
            ("ascribe.toml: \"old\"".to_owned(), vec![]),
        ]
    );
    // A folder's name alone matches only a file of that name, and the
    // message says how to name what's in it.
    assert!(
        unmatched[1]
            .message
            .ends_with("to leave out everything in the folder `old`, write `old/`"),
        "{}",
        unmatched[1].message
    );

    // A project can turn it off.
    let model = format!("{model}\n[checks]\nproject-exclude-unmatched = \"off\"\n");
    let p = project_with(&model, &files, &images);
    let all = check_all_builds(&p);
    assert!(
        all.iter()
            .all(|d| d.slug.as_str() != "project-exclude-unmatched")
    );
}

/// A project whose content root is its own folder, `content-root = "."`,
/// with `exclude` as given, and the pages `files`, as content paths.
fn project_at_root(exclude: &str, files: &[(&str, &str)]) -> Project {
    let text = format!(
        "spec = \"0.1\"\n\n[project]\ncontent-root = \".\"\noutput-dir = \"../out\"\nexclude = [{exclude}]\n\n[checks]\npage-orphan = \"off\"\n"
    );
    let model = ascribe_model::load_str(&text, FileId::new(0)).expect("the model loads");
    let mut fs = MemoryFs::new(&Layout::from_model(&model));
    for (path, page) in files {
        fs = fs.with_source(path, page);
    }
    let sources = Vec::<(RelPath, String)>::from_iter(files.iter().map(|(path, page)| {
        (
            RelPath::parse(path).expect("a relative path"),
            (*page).to_owned(),
        )
    }));
    Project::new(
        ascribe_check::in_memory_with(
            PathBuf::from("/nonexistent-ascribe-project"),
            RelPath::root(),
            model,
            text,
            sources,
            Arc::new(fs),
        )
        .snapshot(),
    )
}

#[test]
fn with_the_content_root_at_the_project_a_folder_is_left_out_with_or_without_stars() {
    // Each page in `build/` has a problem of its own, a link to nothing, so a
    // page that's checked says so.
    const BROKEN: &str = "---\ntitle: Built\n---\n\n[Gone](gone.md)\n";
    let files = [
        ("README.md", "---\ntitle: Home\n---\n\nText.\n"),
        ("build/x.md", BROKEN),
        ("build/deep/y.md", BROKEN),
    ];
    let checked = |p: &Project, all: &[Diagnostic]| -> Vec<String> {
        let mut paths: Vec<String> = all
            .iter()
            .filter(|d| d.slug.as_str() == "link-target-missing")
            .filter_map(|d| p.display_path(d.location.file))
            .collect();
        paths.sort();
        paths
    };
    let unmatched = |all: &[Diagnostic]| -> Vec<String> {
        all.iter()
            .filter(|d| d.slug.as_str() == "project-exclude-unmatched")
            .map(|d| d.message.clone())
            .collect()
    };
    // `build/` and `build/**` leave out everything in the folder, at any
    // depth, and match something.
    for exclude in ["\"build/\"", "\"build/**\""] {
        let p = project_at_root(exclude, &files);
        let all = check_all_builds(&p);
        assert!(checked(&p, &all).is_empty(), "{exclude}: {all:?}");
        assert!(unmatched(&all).is_empty(), "{exclude}: {all:?}");
        assert_eq!(p.sources().len(), 1, "{exclude}");
    }
    // A bare `build` matches only a file named `build`: the pages are
    // checked, and the advice says how to name the folder's contents.
    let p = project_at_root("\"build\"", &files);
    let all = check_all_builds(&p);
    assert_eq!(checked(&p, &all), ["build/deep/y.md", "build/x.md"]);
    assert_eq!(
        unmatched(&all),
        [
            "`build` in `[project] exclude` matches no `.md` file under the content root, so it leaves nothing out; to leave out everything in the folder `build`, write `build/`"
        ]
    );

    // A pattern for a folder the content root leaves out by itself says
    // so, though `.md` files are there, and `node_modules` with no `/` isn't
    // taken for a folder that wants one.
    let files = [
        ("README.md", "---\ntitle: Home\n---\n\nText.\n"),
        ("node_modules/dep/README.md", BROKEN),
        (".cache/x.md", BROKEN),
        (".notes.md", BROKEN),
    ];
    for exclude in [
        "\"**/node_modules/\"",
        "\"node_modules\"",
        "\".cache/*.md\"",
        "\".notes.md\"",
    ] {
        let p = project_at_root(exclude, &files);
        let all = check_all_builds(&p);
        let written = exclude.trim_matches('"');
        assert_eq!(
            unmatched(&all),
            [format!(
                "`{written}` in `[project] exclude` names files the content root already leaves out, in a folder named `node_modules`, or whose name, or a folder's on the way, starts with `.`, so it leaves nothing more out"
            )],
            "{exclude}"
        );
    }
}

#[test]
fn a_folder_whose_images_are_all_unused_is_reported_once() {
    let files = [("index.md", "---\ntitle: Home\n---\n\n![Map](img/map.png)\n")];
    let images = [
        ("docs/img/map.png", 10),
        ("docs/img/old/a.png", 10),
        ("docs/img/old/b.png", 10),
        ("docs/img/old/shots/c.png", 10),
        ("docs/img/kept/d.png", 10),
        ("docs/img/kept/e.png", 10),
    ];
    let reported = |model: &str| -> Vec<(String, String, Vec<String>)> {
        let p = project_with(model, &files, &images);
        let report = diagnose(&p, &[]).expect("every build");
        report
            .diagnostics
            .iter()
            .filter(|d| d.slug.as_str() == "image-unused")
            .map(|d| {
                let path = |file| p.display_path(file).unwrap_or_default();
                (
                    path(d.location.file),
                    d.message.clone(),
                    d.related.iter().map(|r| path(r.location.file)).collect(),
                )
            })
            .collect()
    };
    let folder = |related: &[&str]| -> (String, String, Vec<String>) {
        (
            "docs/img/kept/d.png".to_owned(),
            format!(
                "no file shows or links to any of the {} images in `docs/img/kept`; delete them if nothing needs them",
                related.len() + 1
            ),
            related.iter().map(|r| (*r).to_owned()).collect(),
        )
    };
    let one = |path: &str| -> (String, String, Vec<String>) {
        (
            path.to_owned(),
            format!("no file shows or links to `{path}`"),
            Vec::new(),
        )
    };
    let all = reported(MODEL);
    // `img` shows `map.png`, so it isn't reported as a folder; `old` is,
    // with the folder inside it, and so is `kept`.
    assert_eq!(all.len(), 2, "{all:#?}");
    assert!(all.contains(&folder(&["docs/img/kept/e.png"])), "{all:#?}");
    assert!(
        all.contains(&(
            "docs/img/old/a.png".to_owned(),
            "no file shows or links to any of the 3 images in `docs/img/old`; delete them if nothing needs them".to_owned(),
            vec!["docs/img/old/b.png".to_owned(), "docs/img/old/shots/c.png".to_owned()],
        )),
        "{all:#?}"
    );

    // An image `[[intended]]` acknowledges reports itself, so the
    // acknowledgement covers it; the folder reports the rest, and one left
    // alone is reported as an image.
    let model = format!(
        "{MODEL}\n[[intended]]\ncheck = \"image-unused\"\nimage = \"img/kept/e.png\"\nreason = \"Shown by the site's own code.\"\n"
    );
    let all = reported(&model);
    assert!(all.contains(&one("docs/img/kept/d.png")), "{all:#?}");
    assert!(
        all.iter().all(|(path, _, _)| path != "docs/img/kept/e.png"),
        "{all:#?}"
    );
}

#[test]
fn a_check_turned_off_is_not_run() {
    let model = format!(
        "{MODEL}\n[checks]\npage-orphan = \"off\"\nphrase-unused = \"off\"\ntitle-duplicate = \"error\"\n"
    );
    let p = project_with(
        &model,
        &[
            ("index.md", "---\ntitle: Home\n---\n\n[a](a.md) [b](b.md)\n"),
            ("a.md", "---\ntitle: Same\n---\n\nText.\n"),
            ("b.md", "---\ntitle: Same\n---\n\nText.\n"),
            ("lonely.md", LONELY),
        ],
        &[],
    );
    let report = diagnose(&p, &[]).expect("every build");
    let slugs: Vec<&str> = report.diagnostics.iter().map(|d| d.slug.as_str()).collect();
    assert!(!slugs.contains(&"page-orphan"), "{slugs:?}");
    assert!(!slugs.contains(&"phrase-unused"), "{slugs:?}");
    let duplicate = report
        .diagnostics
        .iter()
        .find(|d| d.slug.as_str() == "title-duplicate")
        .expect("a duplicate title");
    assert_eq!(duplicate.severity, Severity::Error);
}

/// A type that repeats both of `[frontmatter]`'s fields: `description` as
/// a line under its header, with a comment about it, and `owner` in a table
/// of its own, which the fix can't delete with nothing else.
const REPEATED: &str = r#"
spec = "0.1"

[project]
content-root = "docs"

[frontmatter]
description = "string"
owner = "string?"

[types.guide.frontmatter]
# The same as everywhere.
description = { type = "string" } # repeated
steps = "number"

[types.guide.frontmatter.owner]
type = "string?"
"#;

#[test]
fn a_repeated_field_s_fix_deletes_its_line_and_changes_nothing_else() {
    let page = "---\ntype: guide\ntitle: Setup\ndescription: How.\nsteps: 2\n---\n\nText.\n";
    let p = project_with(REPEATED, &[("setup.md", page)], &[]);
    let all = check_all_builds(&p);
    let repeated: Vec<&Diagnostic> = all
        .iter()
        .filter(|d| d.slug.as_str() == "frontmatter-field-repeated")
        .collect();
    assert_eq!(
        found(&p, &all, "frontmatter-field-repeated"),
        [
            ("ascribe.toml: description".to_owned(), Vec::new()),
            ("ascribe.toml: owner".to_owned(), Vec::new()),
        ]
    );
    // The table of its own has no fix: deleting it is left to the author.
    assert!(repeated[1].fixes.is_empty());
    let fix = &repeated[0].fixes[0];
    assert_eq!(fix.title, "Delete the type's `description`");
    assert_eq!(fix.applicability, ascribe_core::Applicability::Safe);
    let after = ascribe_core::apply_edits(REPEATED, &fix.edits).expect("the edits apply");
    assert_eq!(
        after,
        REPEATED.replace(
            "# The same as everywhere.\ndescription = { type = \"string\" } # repeated\n",
            ""
        )
    );
    // The type is the same without it, and only `owner` is left to report.
    let before = ascribe_model::load_str(REPEATED, FileId::new(0)).expect("loads");
    let fixed = ascribe_model::load_str(&after, FileId::new(0)).expect("loads");
    assert_eq!(fixed.types[0].frontmatter, before.types[0].frontmatter);
    let p = project_with(&after, &[("setup.md", page)], &[]);
    assert_eq!(
        found(&p, &check_all_builds(&p), "frontmatter-field-repeated"),
        [("ascribe.toml: owner".to_owned(), Vec::new())]
    );
}
