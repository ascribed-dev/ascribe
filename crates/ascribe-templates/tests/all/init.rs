//! `init` in temporary folders: the `ascribe.toml` and `ascribe.addresses`
//! it writes and the content root it makes, with the templates and
//! without, in a folder named by a path, in a folder of pages already
//! there, a local project, which gets no `ascribe.addresses`, and what it
//! refuses, writing
//! nothing.

#![allow(clippy::expect_used, clippy::panic)]

use std::path::Path;

use ascribe_core::Coded;
use ascribe_core::RelPath;
use ascribe_templates::init::model_text;
use ascribe_templates::{Init, InitAnswer, InitError, MODEL_TEXT, init};

fn run(root: &Path, templates: bool) -> Result<InitAnswer, InitError> {
    run_in(root, templates, None)
}

fn run_in(
    root: &Path,
    templates: bool,
    content_root: Option<&str>,
) -> Result<InitAnswer, InitError> {
    init(&Init {
        root,
        templates,
        content_root,
        ascribe_version: "9.9.9",
        local: false,
        dry_run: false,
    })
}

/// `init` of a local project, for docs that are never published.
fn run_local(root: &Path, templates: bool, dry_run: bool) -> Result<InitAnswer, InitError> {
    init(&Init {
        root,
        templates,
        content_root: None,
        ascribe_version: "9.9.9",
        local: true,
        dry_run,
    })
}

fn read(dir: &Path, path: &str) -> String {
    std::fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Every entry under `dir`, from it, in order: a folder ends in `/`.
fn entries(dir: &Path) -> Vec<String> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).expect("a folder") {
            let path = entry.expect("an entry").path();
            let rel = path
                .strip_prefix(base)
                .expect("under base")
                .to_string_lossy()
                .replace('\\', "/");
            if path.is_dir() {
                out.push(format!("{rel}/"));
                walk(&path, base, out);
            } else {
                out.push(rel);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

#[test]
fn the_first_ascribe_toml_loads_with_nothing_to_say_and_a_page_type() {
    let model = ascribe_model::load_str(MODEL_TEXT, ascribe_core::FileId::new(0))
        .unwrap_or_else(|issues| panic!("{issues:#?}"));
    assert!(model.warnings.is_empty(), "{:#?}", model.warnings);
    assert_eq!(model.types.len(), 1);
    let page = &model.types[0];
    assert_eq!(page.name, "page");
    assert!(!page.implicit);
    let fields: Vec<&str> = page
        .frontmatter
        .fields
        .iter()
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(fields, ["title", "description"]);
    // A picture's width, the attribute nearly every project gives one, is
    // declared, and optional (#1433).
    let images: Vec<(&str, bool)> = model
        .image_attributes
        .iter()
        .map(|a| (a.key.as_str(), a.required))
        .collect();
    assert_eq!(images, [("width", false)]);
    // It doesn't guess: no site address, builds, or dimensions.
    for absent in ["[consumer]", "[builds", "[dimensions", "[phrases]"] {
        assert!(
            !MODEL_TEXT.lines().any(|l| l.starts_with(absent)),
            "{absent}"
        );
    }
}

#[test]
fn an_empty_folder_gets_ascribe_toml_and_its_content_root() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let answer = run(dir.path(), false).expect("started");
    assert_eq!(answer.written, ["ascribe.toml", "ascribe.addresses"]);
    assert_eq!(answer.content_root, "docs");
    assert!(answer.content_root_made);
    assert_eq!(answer.templates, None);
    assert_eq!(answer.next, "https://ascribed-dev.com/go/astro-guide/");
    assert_eq!(
        entries(dir.path()),
        ["ascribe.addresses", "ascribe.toml", "docs/"]
    );
    assert_eq!(read(dir.path(), "ascribe.toml"), MODEL_TEXT);
    assert_eq!(
        read(dir.path(), "ascribe.addresses"),
        ascribe_model::AddressFile::default().to_toml()
    );
    let project = ascribe_check::load(&dir.path().join("ascribe.toml"))
        .map(|w| ascribe_check::Project::new(w.snapshot()))
        .expect("the project loads");
    assert!(
        project.addresses().is_some_and(Result::is_ok),
        "the addresses are kept"
    );
}

#[test]
fn a_local_project_gets_no_ascribe_addresses() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let planned = run_local(dir.path(), false, true).expect("planned");
    assert_eq!(planned.written, ["ascribe.toml"]);
    assert!(planned.local);
    assert!(entries(dir.path()).is_empty(), "a dry run writes nothing");
    let answer = run_local(dir.path(), false, false).expect("started");
    assert_eq!(answer.written, ["ascribe.toml"]);
    assert!(answer.local);
    assert_eq!(entries(dir.path()), ["ascribe.toml", "docs/"]);
    assert_eq!(read(dir.path(), "ascribe.toml"), MODEL_TEXT);
    let project = ascribe_check::load(&dir.path().join("ascribe.toml"))
        .map(|w| ascribe_check::Project::new(w.snapshot()))
        .expect("the project loads");
    assert!(project.addresses().is_none(), "no addresses are kept");
}

#[test]
fn a_local_project_takes_the_templates_and_adopts_a_folder_of_pages() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let answer = run_local(dir.path(), true, false).expect("started");
    assert_eq!(
        answer.written.last().map(String::as_str),
        Some("ascribe.toml")
    );
    assert!(!dir.path().join("ascribe.addresses").exists());
    assert!(dir.path().join("templates/templates.lock").is_file());

    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::create_dir_all(dir.path().join("docs")).expect("made");
    std::fs::write(dir.path().join("docs/index.md"), "# Home\n").expect("written");
    let answer = run_local(dir.path(), false, false).expect("started");
    assert_eq!(answer.pages, 1);
    assert_eq!(answer.written, ["ascribe.toml"]);
    assert_eq!(read(dir.path(), "ascribe.toml"), model_text(None, true));
    assert!(!dir.path().join("ascribe.addresses").exists());
}

#[test]
fn with_the_templates_it_writes_what_eject_writes() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let answer = run(dir.path(), true).expect("started");
    let ejected = answer.templates.expect("the templates");
    assert!(ejected.refused.is_empty());
    assert!(!ejected.page_declared, "the file declares page itself");
    assert_eq!(
        ejected.added.len(),
        ascribe_templates::set().templates.len()
    );
    assert_eq!(
        answer.written[..answer.written.len() - 1],
        ejected.written[..]
    );
    assert_eq!(
        ejected.written.last().map(String::as_str),
        Some("ascribe.toml")
    );
    assert_eq!(
        answer.written.last().map(String::as_str),
        Some("ascribe.addresses")
    );
    assert!(answer.content_root_made);
    let model = read(dir.path(), "ascribe.toml");
    assert!(model.starts_with(MODEL_TEXT), "{model}");
    assert!(model.contains("\n[types.how-to]\n"), "{model}");
    assert!(dir.path().join("templates/templates.lock").is_file());
    assert!(dir.path().join("docs").is_dir());
}

#[test]
fn a_path_given_is_made_and_the_project_is_started_there() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    let root = dir.path().join("handbook/docs-site");
    let answer = run(&root, false).expect("started");
    assert_eq!(answer.written, ["ascribe.toml", "ascribe.addresses"]);
    assert_eq!(
        entries(dir.path()),
        [
            "handbook/",
            "handbook/docs-site/",
            "handbook/docs-site/ascribe.addresses",
            "handbook/docs-site/ascribe.toml",
            "handbook/docs-site/docs/"
        ]
    );
}

/// A folder that has pages already gets `ascribe.addresses` too, so the
/// pages there are kept from the first commit.
#[test]
fn a_content_root_already_there_is_kept() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::create_dir(dir.path().join("docs")).expect("made");
    std::fs::write(dir.path().join("docs/index.md"), "Hello.\n").expect("written");
    let answer = run(dir.path(), false).expect("started");
    assert!(!answer.content_root_made);
    assert_eq!(answer.written, ["ascribe.toml", "ascribe.addresses"]);
    assert_eq!(read(dir.path(), "docs/index.md"), "Hello.\n");
}

/// The adopted form, and one with a content root given, load as the first
/// does: with nothing to say, the first with no page types, so its pages
/// are of the implicit `page`, and both with `description` beside `title`.
#[test]
fn the_ascribe_toml_of_a_folder_of_pages_declares_no_page_types() {
    let guides = RelPath::parse("handbook/guides").expect("a path");
    for (content_root, adopted) in [(None, true), (Some(&guides), true), (Some(&guides), false)] {
        let text = model_text(content_root, adopted);
        let model = ascribe_model::load_str(&text, ascribe_core::FileId::new(0))
            .unwrap_or_else(|issues| panic!("{issues:#?}\n{text}"));
        assert!(model.warnings.is_empty(), "{:#?}", model.warnings);
        assert_eq!(
            model.project.content_root,
            content_root.map_or("docs", RelPath::as_str)
        );
        let page = model.types.first().expect("a page type");
        assert_eq!(page.name, "page");
        assert_eq!(page.implicit, adopted);
        assert_eq!(model.types.len(), 1);
        let fields: Vec<&str> = page
            .frontmatter
            .fields
            .iter()
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(fields, ["title", "description"]);
        assert_eq!(text.contains("[types"), !adopted, "{text}");
        let images: Vec<&str> = model
            .image_attributes
            .iter()
            .map(|a| a.key.as_str())
            .collect();
        assert_eq!(images, ["width"], "{text}");
    }
    // Nothing else changes: the same comments, in the same places.
    let docs = model_text(None, true);
    let guides = model_text(Some(&guides), true);
    assert_eq!(
        docs.replace(
            "content-root = \"docs\"",
            "content-root = \"handbook/guides\""
        ),
        guides
    );
    let page_type = MODEL_TEXT
        .find("# The one kind of page")
        .expect("the page type's comment");
    assert!(docs.starts_with(&MODEL_TEXT[..page_type]), "{docs}");
}

#[test]
fn a_folder_of_pages_is_adopted_and_its_pages_counted() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::create_dir_all(dir.path().join("docs/guides")).expect("made");
    std::fs::create_dir_all(dir.path().join("docs/_fragments")).expect("made");
    std::fs::create_dir_all(dir.path().join("docs/.github")).expect("made");
    for (path, text) in [
        ("docs/index.md", "# Home\n"),
        (
            "docs/guides/install.md",
            "---\ntitle: Install\n---\n\nRun it.\n",
        ),
        ("docs/_fragments/note.md", "Shared.\n"),
        ("docs/.github/notes.md", "Not a page.\n"),
        ("docs/logo.svg", "<svg/>"),
    ] {
        std::fs::write(dir.path().join(path), text).expect("written");
    }
    let answer = run(dir.path(), false).expect("started");
    assert_eq!(
        answer.pages, 2,
        "the fragment and the hidden file aren't pages"
    );
    assert!(!answer.content_root_made);
    assert_eq!(answer.written, ["ascribe.toml", "ascribe.addresses"]);
    assert_eq!(read(dir.path(), "ascribe.toml"), model_text(None, true));
    ascribe_check::load(&dir.path().join("ascribe.toml"))
        .map(|w| ascribe_check::Project::new(w.snapshot()))
        .expect("the project loads");
}

#[test]
fn a_content_root_given_is_written_and_its_pages_counted() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::create_dir_all(dir.path().join("handbook")).expect("made");
    std::fs::write(dir.path().join("handbook/a.md"), "A.\n").expect("written");
    let answer = run_in(dir.path(), false, Some("handbook")).expect("started");
    assert_eq!(answer.content_root, "handbook");
    assert_eq!(answer.pages, 1);
    let guides = RelPath::parse("handbook").expect("a path");
    assert_eq!(
        read(dir.path(), "ascribe.toml"),
        model_text(Some(&guides), true)
    );

    // An empty one is made, and gets the page type as `docs` would.
    let dir = tempfile::tempdir().expect("a temporary folder");
    let answer = run_in(dir.path(), false, Some("site/pages")).expect("started");
    assert_eq!(answer.pages, 0);
    assert!(answer.content_root_made);
    assert!(dir.path().join("site/pages").is_dir());
    let pages = RelPath::parse("site/pages").expect("a path");
    assert_eq!(
        read(dir.path(), "ascribe.toml"),
        model_text(Some(&pages), false)
    );
}

#[test]
fn a_content_root_outside_the_projects_folder_is_refused_with_nothing_written() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    for given in ["", "..", "../docs", "docs/../..", "/docs"] {
        let error = run_in(dir.path(), false, Some(given)).expect_err(given);
        assert_eq!(error.code(), "init_content_root_refused", "{given}");
        assert!(error.to_string().contains(&format!("`{given}`")), "{error}");
    }
    assert!(entries(dir.path()).is_empty());
}

#[test]
fn the_projects_folder_is_a_content_root_for_pages_beside_the_code() {
    for given in [".", "./", "docs/.."] {
        let dir = tempfile::tempdir().expect("a temporary folder");
        std::fs::write(dir.path().join("README.md"), "Hello.\n").expect("written");
        let answer = run_in(dir.path(), false, Some(given)).expect(given);
        assert_eq!(answer.content_root, ".", "{given}");
        assert_eq!(answer.pages, 1, "{given}");
        assert!(!answer.content_root_made, "{given}");
        assert!(
            read(dir.path(), "ascribe.toml").contains("content-root = \".\"\n"),
            "{given}"
        );
    }
    // Its templates would be read as pages.
    let dir = tempfile::tempdir().expect("a temporary folder");
    let error = run_in(dir.path(), true, Some(".")).expect_err("refused");
    assert_eq!(error.code(), "init_content_root_refused");
    assert!(error.to_string().contains("--to .templates"), "{error}");
    assert!(
        error.to_string().contains("`exclude = [\"templates/\"]`"),
        "{error}"
    );
    assert!(entries(dir.path()).is_empty());
}

/// The other way the refusal names: `init` without the templates, then
/// `exclude = ["templates/"]`, then eject into `templates/`.
#[test]
fn the_templates_go_in_a_folder_exclude_leaves_out_beside_the_code() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    run_in(dir.path(), false, Some(".")).expect("started");
    let text = read(dir.path(), "ascribe.toml").replace(
        "content-root = \".\"\n",
        "content-root = \".\"\nexclude = [\"templates/\"]\n",
    );
    std::fs::write(dir.path().join("ascribe.toml"), &text).expect("written");
    let file = ascribe_check::LOADER
        .load_model(&dir.path().join("ascribe.toml"))
        .expect("the model loads");
    assert!(file.model.is_excluded("templates/how-to.md"));
    let fs = ascribe_resolve::DiskFs::new(
        dir.path(),
        &ascribe_resolve::Layout::from_model(&file.model),
    );
    let to = RelPath::parse("templates").expect("a relative path");
    let answer = ascribe_templates::eject(
        &ascribe_templates::Eject {
            root: dir.path(),
            model: &file.model,
            model_text: &file.text,
            names: &[],
            to: &to,
            ascribe_version: "9.9.9",
            keep_type: false,
            dry_run: false,
        },
        &fs,
    )
    .expect("ejected");
    assert!(answer.refused.is_empty());
    assert!(dir.path().join("templates/how-to.md").exists());
}

#[test]
fn the_templates_are_refused_in_a_folder_of_pages_with_nothing_written() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::create_dir(dir.path().join("docs")).expect("made");
    std::fs::write(dir.path().join("docs/index.md"), "Hello.\n").expect("written");
    let error = run(dir.path(), true).expect_err("refused");
    assert_eq!(error.code(), "init_templates_refused");
    let message = error.to_string();
    assert!(message.contains("`docs/` (1 found)"), "{message}");
    assert_eq!(entries(dir.path()), ["docs/", "docs/index.md"]);
}

#[test]
fn an_ascribe_addresses_already_there_is_left_as_it_is() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::write(dir.path().join("ascribe.addresses"), "Mine.\n").expect("written");
    let answer = run(dir.path(), false).expect("started");
    assert_eq!(answer.written, ["ascribe.toml"]);
    assert_eq!(read(dir.path(), "ascribe.addresses"), "Mine.\n");
}

#[test]
fn a_folder_inside_a_project_is_refused_with_nothing_written() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::write(dir.path().join("ascribe.toml"), "spec = \"0.1\"\n").expect("written");
    let inner = dir.path().join("guides");
    std::fs::create_dir(&inner).expect("made");
    for templates in [false, true] {
        let error = run(&inner, templates).expect_err("refused");
        assert_eq!(error.code(), "project_exists");
        let message = error.to_string();
        assert!(message.contains("ascribe templates eject"), "{message}");
        match error {
            InitError::Project { found } => assert_eq!(found, dir.path().join("ascribe.toml")),
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(entries(dir.path()), ["ascribe.toml", "guides/"]);
}

#[test]
fn an_ascribe_toml_that_doesn_t_parse_is_a_project_too() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::write(dir.path().join("ascribe.toml"), "this isn't [toml\n").expect("written");
    let error = run(dir.path(), false).expect_err("refused");
    assert_eq!(error.code(), "project_exists");
    assert_eq!(read(dir.path(), "ascribe.toml"), "this isn't [toml\n");
    assert_eq!(entries(dir.path()), ["ascribe.toml"]);
}

#[test]
fn a_file_named_as_the_folder_is_refused() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::write(dir.path().join("notes"), "Hello.\n").expect("written");
    let error = run(&dir.path().join("notes"), false).expect_err("refused");
    assert_eq!(error.code(), "init_folder_refused");
    assert_eq!(entries(dir.path()), ["notes"]);
}

#[test]
fn a_template_in_the_way_is_refused_with_nothing_written() {
    let dir = tempfile::tempdir().expect("a temporary folder");
    std::fs::create_dir(dir.path().join("templates")).expect("made");
    std::fs::write(dir.path().join("templates/how-to.md"), "Mine.\n").expect("written");
    let answer = run(dir.path(), true).expect("answered");
    let ejected = answer.templates.expect("the templates");
    assert_eq!(ejected.refused.len(), 1, "{:#?}", ejected.refused);
    assert!(answer.written.is_empty());
    assert!(!answer.content_root_made);
    assert_eq!(entries(dir.path()), ["templates/", "templates/how-to.md"]);
}
