//! `ascribe.nav` against the pages, beyond the conformance cases in
//! `tests/conformance/cases/navigation/`: how `nav-page-unplaced` names a
//! section, by its label, its folder, or as the root section, that it comes
//! once a section with every page it leaves out, and that its fix appends
//! them all. What `ascribe check --fix` does with it is in `ascribe-cli`'s
//! tests.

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
    let model = ascribe_model::load_str(MODEL, FileId::new(0)).expect("a model");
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
            MODEL.to_owned(),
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
    let nav = "version = 1\n\n[[sections]]\nfolder = \"\"\nlabel = \"Course editor\"\npages = [\"core.md\", \"one.md\", \"three.md\"]\n";
    let found = unplaced(&project(&ROOT_PAGES, nav));
    let [(d, _, line)] = found.as_slice() else {
        panic!("one for the section: {found:?}");
    };
    assert_eq!(*line, 6);
    assert_eq!(
        d.message,
        "`Course editor`'s `pages` doesn't name `two.md`: \
         the sidebar puts the pages it leaves out after those it names, by title"
    );
    assert_eq!(
        d.fixes.iter().map(|f| f.title.as_str()).collect::<Vec<_>>(),
        ["Add `two.md` to `Course editor`'s pages in ascribe.nav"]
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
