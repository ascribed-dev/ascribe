//! `ascribe.nav` against the pages, beyond the conformance cases in
//! `tests/conformance/cases/navigation/`: how `nav-page-unplaced` names a
//! section, by its label, its folder, or as the root section, that it comes
//! once a section with every page it leaves out, and that its fix appends
//! them all; and which `folder` that isn't a section is an error and which
//! is a section left empty, advice that `[checks]` can turn off; and the
//! parts' problems, their messages and fixes. What `ascribe check --fix`
//! does with it is in `ascribe-cli`'s tests.

#![allow(clippy::expect_used, clippy::panic)]

use std::path::PathBuf;
use std::sync::Arc;

use ascribe_check::{Diagnostic, Project, check_files};
use ascribe_core::{FileId, RelPath, apply_edits};
use ascribe_resolve::{Layout, MemoryFs};

const MODEL: &str = "spec = \"0.1\"\n[project]\ncontent-root = \"docs\"\n";

/// A page titled `title`.
fn page(title: &str) -> String {
    format!("---\ntitle: {title}\n---\n\nText.\n")
}

/// A project over pages titled as `pages` names them, with `nav` as its
/// `ascribe.nav`.
fn project(pages: &[&str], nav: &str) -> Project {
    project_with(MODEL, pages, nav)
}

/// [`project`], with `model` as its `ascribe.toml`.
fn project_with(model_text: &str, pages: &[&str], nav: &str) -> Project {
    let model = ascribe_model::load_str(model_text, FileId::new(0)).expect("a model");
    let mut fs = MemoryFs::new(&Layout::from_model(&model)).with_file("ascribe.nav", nav);
    let mut sources = Vec::new();
    for path in pages {
        let stem = path.rsplit('/').next().unwrap_or(path);
        let text = page(stem.trim_end_matches(".md"));
        fs = fs.with_source(path, &text);
        sources.push((RelPath::parse(path).expect("a relative path"), text));
    }
    Project::new(
        ascribe_check::in_memory_with(
            PathBuf::from("/nonexistent-ascribe-project"),
            RelPath::parse("docs").expect("a relative path"),
            model,
            model_text.to_owned(),
            sources,
            Arc::new(fs),
        )
        .snapshot(),
    )
}

/// Each `nav-page-unplaced`, with the file and line it's on.
fn unplaced(project: &Project) -> Vec<(Diagnostic, String, u32)> {
    check_files(project)
        .into_iter()
        .filter(|d| d.slug.as_str() == "nav-page-unplaced")
        .map(|d| {
            let line = project
                .line_index(d.location.file)
                .and_then(|index| index.line_col(d.location.span.start()))
                .map_or(0, |at| at.line + 1);
            let file = project.display_path(d.location.file).unwrap_or_default();
            (d, file, line)
        })
        .collect()
}

const ROOT_PAGES: [&str; 5] = ["index.md", "core.md", "one.md", "three.md", "two.md"];

#[test]
fn the_root_section_is_named_as_such_once_with_every_page_it_leaves_out() {
    let nav = "version = 1\n\n[[sections]]\nfolder = \"\"\npages = [\"core.md\"]\n";
    let found = unplaced(&project(&ROOT_PAGES, nav));
    let [(d, file, line)] = found.as_slice() else {
        panic!("one for the section: {found:?}");
    };
    assert_eq!((file.as_str(), *line), ("ascribe.nav", 5), "at its `pages`");
    assert_eq!(
        d.message,
        "the root section's `pages` doesn't name `one.md`, `three.md`, and `two.md`: \
         the sidebar puts the pages it leaves out after those it names, by title"
    );
    let [fix] = d.fixes.as_slice() else {
        panic!("one fix: {:?}", d.fixes);
    };
    assert_eq!(
        fix.title,
        "Add the 3 pages the root section's list leaves out to it in ascribe.nav"
    );
    assert_eq!(
        apply_edits(nav, &fix.edits).expect("the edits apply"),
        "version = 1\n\n[[sections]]\nfolder = \"\"\npages = [\"core.md\", \"one.md\", \"three.md\", \"two.md\"]\n",
        "every page is appended, by title, as the sidebar has them now"
    );
}

#[test]
fn a_labeled_section_is_named_by_its_label() {
    let nav = "version = 1\n\n[[sections]]\nfolder = \"\"\nlabel = \"Handbook\"\npages = [\"core.md\", \"one.md\", \"three.md\"]\n";
    let found = unplaced(&project(&ROOT_PAGES, nav));
    let [(d, _, line)] = found.as_slice() else {
        panic!("one for the section: {found:?}");
    };
    assert_eq!(*line, 6);
    assert_eq!(
        d.message,
        "`Handbook`'s `pages` doesn't name `two.md`: \
         the sidebar puts the pages it leaves out after those it names, by title"
    );
    assert_eq!(
        d.fixes.iter().map(|f| f.title.as_str()).collect::<Vec<_>>(),
        ["Add `two.md` to `Handbook`'s pages in ascribe.nav"]
    );
}

#[test]
fn a_section_with_no_label_is_named_by_its_folder_and_each_section_reported_apart() {
    let pages = [
        "index.md",
        "guides/a.md",
        "guides/b.md",
        "reference/x.md",
        "reference/y.md",
        "reference/z.md",
    ];
    let nav = "version = 1\n\n[[sections]]\nfolder = \"guides/\"\npages = [\"a.md\"]\n\n\
               [[sections]]\nfolder = \"reference/\"\npages = [\"x.md\"]\n";
    let found: Vec<(String, u32)> = unplaced(&project(&pages, nav))
        .into_iter()
        .map(|(d, _, line)| (d.message, line))
        .collect();
    assert_eq!(
        found,
        [
            (
                "`guides/`'s `pages` doesn't name `b.md`: the sidebar puts the pages it \
                 leaves out after those it names, by title"
                    .to_owned(),
                5
            ),
            (
                "`reference/`'s `pages` doesn't name `y.md` and `z.md`: the sidebar puts \
                 the pages it leaves out after those it names, by title"
                    .to_owned(),
                9
            ),
        ]
    );
}

#[test]
fn a_section_whose_pages_names_them_all_has_nothing() {
    let nav = "version = 1\n\n[[sections]]\nfolder = \"\"\npages = [\"two.md\", \"core.md\", \"one.md\", \"three.md\"]\n";
    assert!(unplaced(&project(&ROOT_PAGES, nav)).is_empty());
}

/// The slug, variant-free message, and line of each problem with a listed
/// `folder`.
fn folders(project: &Project) -> Vec<(String, String, u32)> {
    check_files(project)
        .into_iter()
        .filter(|d| matches!(d.slug.as_str(), "nav-folder-unknown" | "nav-section-empty"))
        .map(|d| {
            let line = project
                .line_index(d.location.file)
                .and_then(|index| index.line_col(d.location.span.start()))
                .map_or(0, |at| at.line + 1);
            (d.slug.as_str().to_owned(), d.message.clone(), line)
        })
        .collect()
}

const EMPTY_NAV: &str = "version = 1\n\n[[sections]]\nfolder = \"guides/\"\n\n\
    [[sections]]\nfolder = \"archive/\"\n\n[[sections]]\nfolder = \"guide/\"\n\n\
    [[sections]]\nfolder = \"_parts/\"\n";

#[test]
fn a_folder_close_to_a_section_s_is_an_error_and_one_with_no_pages_is_advice() {
    let p = project(&["index.md", "guides/start.md"], EMPTY_NAV);
    let found = folders(&p);
    assert_eq!(
        found
            .iter()
            .map(|(slug, _, line)| (slug.as_str(), *line))
            .collect::<Vec<_>>(),
        [
            ("nav-section-empty", 7),
            ("nav-folder-unknown", 10),
            ("nav-folder-unknown", 13),
        ]
    );
    assert!(
        found[0].1.contains("`archive/` has no pages"),
        "{}",
        found[0].1
    );
    assert!(
        found[1].1.contains("did you mean `guides/`?"),
        "{}",
        found[1].1
    );
    assert!(found[2].1.contains("holds fragments"), "{}", found[2].1);
    let advice = check_files(&p)
        .into_iter()
        .find(|d| d.slug.as_str() == "nav-section-empty")
        .expect("the advice");
    assert_eq!(advice.severity, ascribe_check::Severity::Advice);
    assert!(
        advice.fixes.is_empty(),
        "the table is right once a page is added"
    );
}

#[test]
fn a_section_left_empty_is_advice_checks_can_turn_off() {
    let model = format!("{MODEL}[checks]\nnav-section-empty = \"off\"\n");
    let p = project_with(&model, &["index.md", "guides/start.md"], EMPTY_NAV);
    let slugs: Vec<String> = folders(&p).into_iter().map(|(slug, _, _)| slug).collect();
    assert_eq!(slugs, ["nav-folder-unknown", "nav-folder-unknown"]);
}

/// Each diagnostic about the parts, with its line in `ascribe.nav`.
fn part_problems(project: &Project) -> Vec<(Diagnostic, u32)> {
    check_files(project)
        .into_iter()
        .filter(|d| d.slug.as_str().starts_with("nav-part-"))
        .map(|d| {
            let line = project
                .line_index(d.location.file)
                .and_then(|index| index.line_col(d.location.span.start()))
                .map_or(0, |at| at.line + 1);
            (d, line)
        })
        .collect()
}

const PART_PAGES: [&str; 4] = [
    "index.md",
    "guides/one.md",
    "guides/deep/two.md",
    "ref/api.md",
];

#[test]
fn a_part_naming_no_part_is_an_error_with_the_closest_label() {
    let nav = "version = 1\n\n[[parts]]\nlabel = \"Write\"\n\n[[parts]]\nlabel = \"Reference\"\n\n[[sections]]\nfolder = \"\"\npart = \"Write\"\n\n[[sections]]\nfolder = \"guides/\"\npart = \"write\"\n\n[[sections]]\nfolder = \"ref/\"\npart = \"Publish\"\n";
    // Reference has no section left in it, which is advice of its own.
    let found: Vec<(Diagnostic, u32)> = part_problems(&project(&PART_PAGES, nav))
        .into_iter()
        .filter(|(d, _)| d.slug.as_str() == "nav-part-unknown")
        .collect();
    let [(close, 15), (far, 19)] = found.as_slice() else {
        panic!("two, at each `part`: {found:?}");
    };
    assert_eq!(close.slug.as_str(), "nav-part-unknown");
    assert_eq!(
        close.message,
        "`write` isn't a part in ascribe.nav; did you mean `Write`?"
    );
    let [fix] = close.fixes.as_slice() else {
        panic!("one fix: {:?}", close.fixes);
    };
    assert!(
        apply_edits(nav, &fix.edits)
            .expect("the edits apply")
            .contains("folder = \"guides/\"\npart = \"Write\"\n")
    );
    assert_eq!(
        far.message,
        "`Publish` isn't a part in ascribe.nav; its parts are: `Write`, `Reference`"
    );
    assert!(far.fixes.is_empty());

    // With no `[[parts]]`, any `part` names none.
    let nav = "version = 1\n[[sections]]\nfolder = \"guides/\"\npart = \"Write\"\n";
    let found = part_problems(&project(&PART_PAGES, nav));
    let [(d, 4)] = found.as_slice() else {
        panic!("one: {found:?}");
    };
    assert_eq!(
        d.message,
        "`Write` isn't a part: ascribe.nav has no `[[parts]]`"
    );
}

#[test]
fn a_part_on_a_nested_section_is_an_error_whose_fix_removes_it() {
    let nav = "version = 1\n\n[[parts]]\nlabel = \"Write\"\n\n[[sections]]\nfolder = \"\"\npart = \"Write\"\n\n[[sections]]\nfolder = \"guides/\"\npart = \"Write\"\n\n[[sections]]\nfolder = \"guides/deep/\"\npart = \"Write\"\nlabel = \"Deep\"\n\n[[sections]]\nfolder = \"ref/\"\npart = \"Write\"\n";
    let found = part_problems(&project(&PART_PAGES, nav));
    let [(d, 16)] = found.as_slice() else {
        panic!("one, at the nested section's `part`: {found:?}");
    };
    assert_eq!(d.slug.as_str(), "nav-part-nested");
    assert_eq!(
        d.message,
        "`guides/deep/` is a nested section, in the part of its top section, `guides/`; only a top section's table, or the root's, takes `part`"
    );
    let [fix] = d.fixes.as_slice() else {
        panic!("one fix: {:?}", d.fixes);
    };
    assert!(
        apply_edits(nav, &fix.edits)
            .expect("the edits apply")
            .contains("folder = \"guides/deep/\"\nlabel = \"Deep\"\n")
    );
}

#[test]
fn a_part_twice_is_an_error_at_the_second_whose_fix_removes_its_table() {
    let nav = "version = 1\n\n[[parts]]\nlabel = \"Write\"\n\n[[parts]]\nlabel = \"Write\"\n\n[[sections]]\nfolder = \"\"\npart = \"Write\"\n\n[[sections]]\nfolder = \"guides/\"\npart = \"Write\"\n\n[[sections]]\nfolder = \"ref/\"\npart = \"Write\"\n";
    let found = part_problems(&project(&PART_PAGES, nav));
    let [(d, 7)] = found.as_slice() else {
        panic!("one, at the second label: {found:?}");
    };
    assert_eq!(d.slug.as_str(), "nav-part-duplicate");
    let [fix] = d.fixes.as_slice() else {
        panic!("one fix: {:?}", d.fixes);
    };
    assert_eq!(
        apply_edits(nav, &fix.edits).expect("the edits apply"),
        "version = 1\n\n[[parts]]\nlabel = \"Write\"\n\n[[sections]]\nfolder = \"\"\npart = \"Write\"\n\n[[sections]]\nfolder = \"guides/\"\npart = \"Write\"\n\n[[sections]]\nfolder = \"ref/\"\npart = \"Write\"\n"
    );
}

#[test]
fn a_part_with_no_section_and_a_table_with_no_part_are_advice() {
    let nav = "version = 1\n\n[[parts]]\nlabel = \"Write\"\n\n[[parts]]\nlabel = \"Publish\"\n\n[[parts]]\nlabel = \"Reference\"\n\n[[sections]]\nfolder = \"\"\n\n[[sections]]\nfolder = \"ref/\"\npart = \"Reference\"\n\n[[sections]]\nfolder = \"guides/\"\n";
    let found = part_problems(&project(&PART_PAGES, nav));
    let summary: Vec<(&str, u32, &str)> = found
        .iter()
        .map(|(d, line)| (d.slug.as_str(), *line, d.message.as_str()))
        .collect();
    assert_eq!(
        summary,
        [
            (
                "nav-part-empty",
                7,
                "no section is in the part `Publish`, so no sidebar shows it"
            ),
            (
                "nav-part-missing",
                13,
                "the root section has no `part`, so its group is in `Write`, the first part"
            ),
            (
                "nav-part-missing",
                20,
                "`guides/` has no `part`, so it's in `Reference`, the part of the section before it"
            ),
        ]
    );
    // Applying both fixes moves nothing, and leaves only the empty part.
    let mut text = nav.to_owned();
    for (d, _) in found
        .iter()
        .rev()
        .filter(|(d, _)| d.slug.as_str() == "nav-part-missing")
    {
        let [fix] = d.fixes.as_slice() else {
            panic!("one fix: {:?}", d.fixes);
        };
        text = apply_edits(&text, &fix.edits).expect("the edits apply");
    }
    assert!(text.contains("folder = \"\"\npart = \"Write\"\n"), "{text}");
    assert!(
        text.contains("folder = \"guides/\"\npart = \"Reference\"\n"),
        "{text}"
    );
    let left: Vec<String> = part_problems(&project(&PART_PAGES, &text))
        .into_iter()
        .map(|(d, _)| d.slug.as_str().to_owned())
        .collect();
    assert_eq!(left, ["nav-part-empty"]);

    // `[checks]` turns either off.
    let model = format!("{MODEL}[checks]\nnav-part-empty = \"off\"\nnav-part-missing = \"off\"\n");
    assert!(part_problems(&project_with(&model, &PART_PAGES, nav)).is_empty());
}
