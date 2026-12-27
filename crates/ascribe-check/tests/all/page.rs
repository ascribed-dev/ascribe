//! The page-level checks, on small projects built in memory.

#![allow(clippy::expect_used, clippy::panic)]

use std::path::PathBuf;

use ascribe_check::{
    Diagnostic, Project, check_all_builds, check_builds, check_files, check_project,
};
use ascribe_core::{Applicability, FileId, RelPath, apply_edits};

/// Three builds: `site` keeps everything, `cloud` and `self-managed` each
/// select one deployment. `edge` is a value that no build selects.
const MODEL: &str = r#"
spec = "0.1"

[project]
content-root = "docs"

[dimensions.deployment]
values = ["cloud", "self-managed", "edge"]
versionless = ["cloud", "self-managed", "edge"]

[builds.site]
variants = "switch"
availability = "badge"

[builds.cloud]
variants = { deployment = "cloud" }
availability = "badge"

[builds.self-managed]
variants = { deployment = "self-managed" }
availability = "badge"

# The content checks across the project are tested in across.rs.
[checks]
page-orphan = "off"
fragment-unused = "off"
phrase-unused = "off"
feature-unused = "off"
glossary-term-unused = "off"
image-unused = "off"
image-large = "off"
title-duplicate = "off"
page-opening-missing = "off"
"#;

/// The same, without a build that keeps everything, so `edge` is never
/// published.
const SELECTION_ONLY: &str = r#"
spec = "0.1"

[project]
content-root = "docs"

[dimensions.deployment]
values = ["cloud", "self-managed", "edge"]
versionless = ["cloud", "self-managed", "edge"]

[builds.cloud]
variants = { deployment = "cloud" }
availability = "badge"

[builds.self-managed]
variants = { deployment = "self-managed" }
availability = "badge"

[editor]
build = "cloud"
"#;

fn project_with(model: &str, files: &[(&str, &str)]) -> Project {
    let sources =
        Vec::<(ascribe_core::RelPath, String)>::from_iter(files.iter().map(|(path, text)| {
            (
                RelPath::parse(path).expect("a relative path"),
                (*text).to_owned(),
            )
        }));
    Project::new(
        ascribe_check::in_memory(
            PathBuf::from("/nonexistent-ascribe-project"),
            RelPath::parse("docs").expect("a relative path"),
            ascribe_model::load_str(model, FileId::new(0)).expect("the model loads"),
            model.to_owned(),
            sources,
        )
        .snapshot(),
    )
}

fn project(files: &[(&str, &str)]) -> Project {
    project_with(MODEL, files)
}

fn page(body: &str) -> String {
    format!("---\ntitle: T\n---\n\n{body}\n")
}

/// `(slug, file, line)` of the diagnostics, in the order reported.
fn at(project: &Project, diagnostics: &[Diagnostic]) -> Vec<(String, String, usize)> {
    diagnostics
        .iter()
        .map(|d| {
            let file = project.file(d.location.file).expect("a known file");
            let line = file.text[..d.location.span.start()].matches('\n').count() + 1;
            (
                d.slug.to_string(),
                file.content_path.expect("a source").to_string(),
                line,
            )
        })
        .collect()
}

fn page_level(project: &Project) -> Vec<Diagnostic> {
    let files = check_files(project).len();
    let mut all = check_all_builds(project);
    // The file-level diagnostics come first, and stay as `check_files` has them.
    assert_eq!(all[..files], check_files(project)[..]);
    all.split_off(files)
}

fn row(slug: &str, file: &str, line: usize) -> (String, String, usize) {
    (slug.to_owned(), file.to_owned(), line)
}

#[test]
fn a_clean_project_has_no_diagnostics_in_any_build() {
    let p = project(&[
        ("index.md", &page("## Setup\n\nSee [it](other.md#setup).")),
        ("other.md", &page("## Setup\n\nText.")),
    ]);
    assert!(
        check_all_builds(&p).is_empty(),
        "{:#?}",
        check_all_builds(&p)
    );
}

/// A link to a heading its page lacks is offered the page's headings,
/// closest first, as `ascribe link` lists them.
#[test]
fn a_link_to_a_missing_heading_is_offered_the_closest_headings() {
    let p = project(&[
        ("index.md", &page("See [it](other.md#instal).")),
        ("other.md", &page("## Install\n\n## Upgrade")),
    ]);
    let found = page_level(&p);
    assert_eq!(at(&p, &found), [row("link-id-missing", "index.md", 5)]);
    let hrefs: Vec<&str> = found[0]
        .fixes
        .iter()
        .map(|f| f.edits[0].new_text.as_str())
        .collect();
    assert_eq!(hrefs, ["other.md#install", "other.md#upgrade"]);
    assert_eq!(found[0].fixes[0].file, found[0].location.file);
}

/// An id guessed from a heading's first words ranks the heading it was cut
/// down from first, above one fewer edits away, and the message names it.
#[test]
fn a_link_to_a_shortened_id_is_offered_the_heading_it_starts_first() {
    let p = project(&[
        ("index.md", &page("See [it](loop.md#ask-instead).")),
        (
            "loop.md",
            &page(
                "## Run the loop

## Ask instead of guessing

## Fix it or say it's intended",
            ),
        ),
    ]);
    let found = page_level(&p);
    assert_eq!(at(&p, &found), [row("link-id-missing", "index.md", 5)]);
    let hrefs: Vec<&str> = found[0]
        .fixes
        .iter()
        .map(|f| f.edits[0].new_text.as_str())
        .collect();
    assert_eq!(hrefs[0], "loop.md#ask-instead-of-guessing");
    assert_eq!(
        found[0].message,
        "`loop.md` has no heading with the id `ask-instead`; did you mean `loop.md#ask-instead-of-guessing`?"
    );
}

/// The Quill cases: an id cut down, and one written longer than the
/// heading's, each rank the heading they share words with first.
#[test]
fn a_link_to_a_longer_or_shorter_id_is_offered_the_heading_it_shares_words_with() {
    let keys = "## Create a key\n@id: create-key\n\n## Rotate keys\n@id: rotate-keys\n\n## Sign webhook events\n@id: sign-webhooks";
    let p = project(&[
        ("a.md", &page("See [it](keys.md#rotate).")),
        ("b.md", &page("See [it](keys.md#sign-webhook-events).")),
        ("keys.md", &page(keys)),
    ]);
    let found = page_level(&p);
    let first: Vec<&str> = found
        .iter()
        .map(|d| d.fixes[0].edits[0].new_text.as_str())
        .collect();
    assert_eq!(first, ["keys.md#rotate-keys", "keys.md#sign-webhooks"]);
    assert!(
        found[0]
            .message
            .ends_with("did you mean `keys.md#rotate-keys`?"),
        "{}",
        found[0].message
    );
}

/// A short word in a heading, such as `a`, starts too many words to stand
/// for the id's, so it doesn't rank that heading first or name it.
#[test]
fn a_short_heading_word_does_not_stand_for_the_id() {
    let p = project(&[
        ("index.md", &page("See [it](other.md#authentication).")),
        (
            "other.md",
            &page("## A quick start\n\n## Authenticate users"),
        ),
    ]);
    let found = page_level(&p);
    assert_eq!(
        found[0].fixes[0].edits[0].new_text,
        "other.md#authenticate-users"
    );
    assert_eq!(
        found[0].message,
        "`other.md` has no heading with the id `authentication`"
    );
}

/// A link written to a heading's slug before an `@id` gave it another id
/// names that heading, and says why, above one whose id is fewer edits away.
#[test]
fn a_link_to_a_headings_old_slug_names_the_heading_with_its_new_id() {
    let p = project(&[
        ("index.md", &page("See [it](deploy.md#a-failed-rollout).")),
        (
            "deploy.md",
            &page(
                "## The status board\n@id: board\n\n## A failed rollout\n@id: rollout-failed\n\n## Rollout limits",
            ),
        ),
    ]);
    let found = page_level(&p);
    assert_eq!(at(&p, &found), [row("link-id-missing", "index.md", 5)]);
    assert_eq!(
        found[0].fixes[0].edits[0].new_text,
        "deploy.md#rollout-failed"
    );
    assert_eq!(
        found[0].message,
        "`deploy.md` has no heading with the id `a-failed-rollout`; the heading \"A failed rollout\" has the id `rollout-failed` now, so link to `deploy.md#rollout-failed`"
    );
}

/// With two headings equally likely, the message names neither.
#[test]
fn a_link_with_no_clear_closest_heading_names_none() {
    let p = project(&[
        ("index.md", &page("See [it](other.md#install).")),
        (
            "other.md",
            &page("## Install on Linux\n\n## Install on macOS"),
        ),
    ]);
    let found = page_level(&p);
    assert_eq!(found[0].fixes.len(), 2);
    assert_eq!(
        found[0].message,
        "`other.md` has no heading with the id `install`"
    );
}

#[test]
fn a_problem_in_a_fragment_is_reported_at_the_include_site_and_noted_in_the_fragment() {
    // The link's target id doesn't exist. The link is in `_f.md`, which
    // `index.md` includes at line 6 (SPEC §8.1).
    let p = project(&[
        ("_f.md", "See [it](other.md#gone).\n"),
        ("index.md", &page("@include: _f.md")),
        ("other.md", &page("## Here")),
    ]);
    let found = page_level(&p);
    assert_eq!(at(&p, &found), [row("link-id-missing", "index.md", 5)]);
    let d = &found[0];
    // One diagnostic, with the fragment as related information.
    assert_eq!(d.related.len(), 1);
    let related = p.file(d.related[0].location.file).expect("a file");
    assert_eq!(
        related.content_path.map(ToString::to_string).as_deref(),
        Some("_f.md")
    );
    assert!(d.related[0].message.contains("_f.md"), "{:?}", d.related);
    // The fragment on its own has nothing to report at page level.
    assert!(!at(&p, &found).iter().any(|(_, file, _)| file == "_f.md"));
}

#[test]
fn a_fragment_included_twice_reports_its_duplicate_id_at_the_second_include() {
    let p = project(&[
        ("_f.md", "## Shared\n@id: shared\n\nText.\n"),
        ("index.md", &page("@include: _f.md\n\n@include: _f.md")),
    ]);
    let found = page_level(&p);
    assert_eq!(at(&p, &found), [row("id-duplicate", "index.md", 7)]);
    assert!(
        found[0].message.contains("including `_f.md`"),
        "{}",
        found[0].message
    );
    // The first occurrence is related information.
    assert_eq!(found[0].related.len(), 2, "{:#?}", found[0].related);
}

#[test]
fn a_duplicate_is_reported_once_at_the_later_occurrence() {
    let p = project(&[(
        "index.md",
        &page("## One\n@id: setup\n\n## Two\n@id: setup\n\n## Options\n\n## Options"),
    )]);
    assert_eq!(
        at(&p, &page_level(&p)),
        [
            row("id-duplicate", "index.md", 9),
            row("heading-duplicate-without-id", "index.md", 13),
        ]
    );
}

/// The fix each `heading-duplicate-without-id` carries, as `(title,
/// applicability, the page with it applied)`, in the order reported, or
/// `None` for one with none.
fn duplicate_fixes(p: &Project) -> Vec<Option<(String, Applicability, String)>> {
    page_level(p)
        .into_iter()
        .filter(|d| d.slug.as_str() == "heading-duplicate-without-id")
        .map(|d| {
            d.fixes.first().map(|f| {
                let file = p.file(f.file).expect("a known file");
                (
                    f.title.clone(),
                    f.applicability,
                    apply_edits(file.text, &f.edits).expect("edits apply"),
                )
            })
        })
        .collect()
}

/// A repeated heading is offered an `@id` of its parent heading's slug and
/// its own, safely, while the first heading with the slug keeps its id.
#[test]
fn a_repeated_heading_is_given_its_parents_slug_as_its_id() {
    let body = "## Alpha\n\n### Notes\n\nOne.\n\n## Beta\n\n### Notes\n\nTwo.";
    let p = project(&[("index.md", &page(body))]);
    let fixes = duplicate_fixes(&p);
    assert_eq!(
        fixes,
        [Some((
            "Give it the id `beta-notes`".to_owned(),
            Applicability::Safe,
            page("## Alpha\n\n### Notes\n\nOne.\n\n## Beta\n\n### Notes\n@id: beta-notes\n\nTwo."),
        ))]
    );
    // Applied, the warning is gone.
    let fixed = fixes[0].as_ref().expect("a fix").2.clone();
    let p = project(&[("index.md", &fixed)]);
    assert_eq!(at(&p, &page_level(&p)), []);
}

/// When the parent's slug and its own make an id that's taken, the next
/// ancestor's is added; a heading with an `@id` gives that id; and with no
/// ancestor left, there's no fix.
#[test]
fn a_taken_id_adds_the_next_ancestors_slug() {
    let body = "## Setup\n@id: setup\n\n### Notes\n\n## Beta\n\n### Beta notes\n\n\
                ### Notes\n\n## Gamma\n\n### Notes\n\n## Delta\n\n### Gamma\n\n#### Notes";
    let p = project(&[("index.md", &page(body))]);
    let titles: Vec<Option<String>> = duplicate_fixes(&p)
        .into_iter()
        .map(|f| f.map(|(title, _, _)| title))
        .collect();
    assert_eq!(
        titles,
        [
            // "Beta notes" has `beta-notes`, and there's no ancestor above
            // `## Beta`.
            None,
            Some("Give it the id `gamma-notes`".to_owned()),
            // `### Gamma` repeats `## Gamma`.
            Some("Give it the id `delta-gamma`".to_owned()),
            // `gamma-notes` is taken by an earlier fix.
            Some("Give it the id `delta-gamma-notes`".to_owned()),
        ]
    );
    // A heading under a parent with an `@id`, and a heading inside a block
    // quote, which keeps its `>`.
    let body = "## Notes\n\n## Install\n@id: setup\n\n> ### Notes\n>\n> Text.";
    let p = project(&[("index.md", &page(body))]);
    let fixes = duplicate_fixes(&p);
    let (title, applicability, text) = fixes[0].clone().expect("a fix");
    assert_eq!(title, "Give it the id `setup-notes`");
    assert_eq!(applicability, Applicability::Safe);
    assert!(
        text.contains("> ### Notes\n> @id: setup-notes\n>"),
        "{text}"
    );
}

/// The fix is unsafe while a link names the numbered id it replaces, or one
/// after it whose number would move, and its title names it.
#[test]
fn a_linked_numbered_id_makes_the_fix_unsafe() {
    let body = "## Alpha\n\n### Notes\n\n## Beta\n\n### Notes\n\n## Gamma\n\n### Notes";
    let p = project(&[
        ("index.md", &page(body)),
        ("other.md", &page("See [the notes](index.md#notes-2).")),
    ]);
    let fixes: Vec<(String, Applicability)> = duplicate_fixes(&p)
        .into_iter()
        .map(|f| {
            let (title, applicability, _) = f.expect("a fix");
            (title, applicability)
        })
        .collect();
    let unsafe_ = |id: &str| {
        (
            format!("Give it the id `{id}`; links to `#notes-2` would lose their target"),
            Applicability::Unsafe,
        )
    };
    // `#notes-2` would become `#notes-1` once `## Beta`'s has an id.
    assert_eq!(fixes, [unsafe_("beta-notes"), unsafe_("gamma-notes")]);
    // A link to the first, which keeps its id, leaves both safe.
    let p = project(&[
        ("index.md", &page(body)),
        ("other.md", &page("See [the notes](index.md#notes).")),
    ]);
    assert!(
        duplicate_fixes(&p)
            .iter()
            .all(|f| f.as_ref().is_some_and(|f| f.1 == Applicability::Safe)),
        "{:?}",
        duplicate_fixes(&p)
    );
}

/// A heading given an `@id` leaves the slugger's numbering, so an id with
/// other text can move too: `## Notes 1` is `notes-1-1` only while the
/// second `Notes` is `notes-1`.
#[test]
fn a_moved_id_with_other_text_makes_the_fix_unsafe() {
    let body = "## Alpha\n\n### Notes\n\n## Beta\n\n### Notes\n\n## Notes 1";
    let p = project(&[
        ("index.md", &page(body)),
        ("other.md", &page("See [x](index.md#notes-1-1).")),
    ]);
    let fixes = duplicate_fixes(&p);
    let (title, applicability, _) = fixes[0].clone().expect("a fix");
    assert_eq!(
        title,
        "Give it the id `beta-notes`; links to `#notes-1-1` would lose their target"
    );
    assert_eq!(applicability, Applicability::Unsafe);

    // Each of these two is safe alone, but together they move `notes-1-1`
    // to `notes-1`, and `ascribe check --fix` applies every safe fix at
    // once: the first stays safe, and the second is unsafe.
    let body =
        "## Alpha\n\n### Notes\n\n## Beta\n\n### Notes\n\n## Gamma\n\n### Notes\n\n## Notes 1";
    let p = project(&[
        ("index.md", &page(body)),
        ("other.md", &page("See [x](index.md#notes-1-1).")),
    ]);
    let fixes: Vec<(String, Applicability)> = duplicate_fixes(&p)
        .into_iter()
        .map(|f| {
            let (title, applicability, _) = f.expect("a fix");
            (title, applicability)
        })
        .collect();
    assert_eq!(
        fixes,
        [
            ("Give it the id `beta-notes`".to_owned(), Applicability::Safe),
            (
                "Give it the id `gamma-notes`; with the page's earlier fixes, links to `#notes-1-1` would lose their target".to_owned(),
                Applicability::Unsafe
            ),
        ]
    );
}

/// Every safe fix of a page, applied in one go as `ascribe check --fix`
/// applies them, leaves every link with its target.
#[test]
fn the_safe_fixes_applied_together_break_no_link() {
    let body = "## Alpha\n\n### Notes\n\n#### Steps\n\n## Beta\n\n### Notes\n\n#### Steps\n\n\
                ## Gamma\n\n### Notes\n\n## Notes 1\n\n## Steps 1";
    let links = "See [a](index.md#notes), [b](index.md#steps), [c](index.md#alpha), \
                 and [d](index.md#notes-1-1).";
    let p = project(&[("index.md", &page(body)), ("other.md", &page(links))]);
    let found = page_level(&p);
    let mut edits = Vec::new();
    for d in &found {
        for fix in d
            .fixes
            .iter()
            .filter(|f| f.applicability == Applicability::Safe)
        {
            edits.extend(fix.edits.iter().cloned());
        }
    }
    assert!(!edits.is_empty(), "{found:#?}");
    let text = p
        .source_at(&RelPath::parse("index.md").expect("path"))
        .expect("a source")
        .text
        .clone();
    let fixed = apply_edits(&text, &edits).expect("edits apply");
    let p = project(&[("index.md", &fixed), ("other.md", &page(links))]);
    let broken: Vec<_> = check_all_builds(&p)
        .into_iter()
        .filter(|d| d.slug.as_str() == "link-id-missing")
        .collect();
    assert!(broken.is_empty(), "{fixed}\n{broken:#?}");
}

/// A heading that comes from a fragment has no fix: its numbers are the
/// page's, not the fragment's.
#[test]
fn an_included_repeated_heading_has_no_fix() {
    let p = project(&[
        ("_f.md", "## Notes\n\nShared.\n"),
        (
            "index.md",
            &page("## Alpha\n\n### Notes\n\n@include: _f.md"),
        ),
    ]);
    assert_eq!(duplicate_fixes(&p), [None]);
}

#[test]
fn a_build_specific_problem_is_reported_once_naming_its_build() {
    // Only `cloud` removes every arm of this group: `site` keeps all arms,
    // and `self-managed` keeps the arm.
    let p = project(&[(
        "index.md",
        &page("@variant {deployment=self-managed}:\nSelf-managed only.\n@end"),
    )]);
    let found = page_level(&p);
    assert_eq!(
        at(&p, &found),
        [row("variant-no-arm-survives", "index.md", 5)]
    );
    assert_eq!(found[0].builds, ["cloud"]);
    assert!(
        found[0].message.contains("build `cloud`"),
        "{}",
        found[0].message
    );
    assert!(!found[0].unpublished);

    // One build's own check says the same, naming it.
    let cloud = p.model().build("cloud").expect("a build");
    let one: Vec<_> = check_project(&p, cloud);
    assert_eq!(one.len(), 1, "{one:#?}");
    assert_eq!(one[0], found[0]);
    let sm = p.model().build("self-managed").expect("a build");
    assert!(check_project(&p, sm).is_empty());
}

#[test]
fn a_problem_in_every_build_is_reported_once_naming_them_all() {
    let p = project(&[("index.md", &page("## A\n@id: same\n\n## B\n@id: same"))]);
    let found = page_level(&p);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].builds, ["site", "cloud", "self-managed"]);
    assert_eq!(found[0].builds_note(3), None);
    assert_eq!(
        found[0].builds_note(4).as_deref(),
        Some("only in builds `site`, `cloud`, `self-managed`")
    );
}

#[test]
fn a_problem_two_builds_share_is_one_diagnostic_naming_both() {
    // Both selecting builds remove the heading the link names... `edge` is
    // selected by neither, and the link is to a heading only that arm has.
    let p = project(&[
        ("index.md", &page("See [it](keys.md#edge-setup).")),
        (
            "keys.md",
            &page("@variant {deployment=edge}:\n## Edge setup\n@id: edge-setup\n@end"),
        ),
    ]);
    let found: Vec<_> = page_level(&p)
        .into_iter()
        .filter(|d| d.slug.as_str() == "link-id-removed")
        .collect();
    assert_eq!(at(&p, &found), [row("link-id-removed", "index.md", 5)]);
    assert_eq!(found[0].builds, ["cloud", "self-managed"]);
    // The message names both builds, with the plural wording.
    assert!(
        found[0]
            .message
            .starts_with("builds `cloud`, `self-managed` remove the heading"),
        "{}",
        found[0].message
    );
}

#[test]
fn a_link_in_a_removed_arm_is_not_that_builds_problem() {
    // The arm holds a link to a missing id. `cloud` removes the arm, so only
    // the builds that keep it report the problem.
    let p = project(&[
        (
            "index.md",
            &page("@variant {deployment=self-managed}:\nSee [it](keys.md#gone).\n@end"),
        ),
        ("keys.md", &page("## Here")),
    ]);
    let found = page_level(&p);
    let missing: Vec<_> = found
        .iter()
        .filter(|d| d.slug.as_str() == "link-id-missing")
        .collect();
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].builds, ["site", "self-managed"]);
}

#[test]
fn content_that_no_build_publishes_is_checked_and_marked() {
    // `edge` is selected by neither build, so no build publishes its arm; its
    // duplicate id would otherwise never be reported.
    let p = project_with(
        SELECTION_ONLY,
        &[(
            "index.md",
            &page(
                "## Setup\n@id: setup\n\n@variant {deployment=edge}:\n## Again\n@id: setup\n@end",
            ),
        )],
    );
    // The group itself is in both builds, which remove its only arm; that's
    // theirs to report. The duplicate is in the arm neither publishes.
    let found = page_level(&p);
    assert_eq!(
        at(&p, &found),
        [
            row("variant-no-arm-survives", "index.md", 8),
            row("id-duplicate", "index.md", 10)
        ]
    );
    assert!(!found[0].unpublished);
    assert_eq!(found[0].builds, ["cloud", "self-managed"]);
    assert!(found[1].unpublished);
    assert!(found[1].builds.is_empty());
    assert_eq!(
        found[1].builds_note(2).as_deref(),
        Some("in content that no build publishes")
    );
}

#[test]
fn arms_that_only_clash_when_they_are_all_kept_are_not_a_problem() {
    // Each arm is published by some build; no build has both. The same `@id`
    // in both arms is what a switch would duplicate, but no build here does.
    let p = project_with(
        SELECTION_ONLY,
        &[(
            "index.md",
            &page(
                "@variant {deployment=cloud}:\n## Setup\n@id: setup\n@variant {deployment=self-managed}:\n## Setup\n@id: setup\n@end",
            ),
        )],
    );
    assert!(page_level(&p).is_empty(), "{:#?}", page_level(&p));
}

#[test]
fn a_page_every_build_drops_is_checked_as_unpublished() {
    let p = project_with(
        SELECTION_ONLY,
        &[(
            "index.md",
            "---\ntitle: T\nvariant:\n  deployment: edge\n---\n\n## A\n@id: same\n\n## B\n@id: same\n",
        )],
    );
    let found = page_level(&p);
    assert_eq!(at(&p, &found), [row("id-duplicate", "index.md", 11)]);
    assert!(found[0].unpublished);
}

#[test]
fn a_draft_is_checked_as_unpublished_even_beside_a_build_that_keeps_everything() {
    // `site` keeps every arm, but no build publishes a draft.
    let p = project(&[
        ("index.md", &page("Text.")),
        (
            "upcoming.md",
            "---\ntitle: T\ndraft: true\n---\n\n## A\n@id: same\n\n## B\n@id: same\n",
        ),
    ]);
    let found = page_level(&p);
    assert_eq!(at(&p, &found), [row("id-duplicate", "upcoming.md", 10)]);
    assert!(found[0].unpublished);
    assert!(found[0].builds.is_empty());
}

#[test]
fn a_link_to_a_draft_says_it_is_one_once_for_every_build() {
    let p = project(&[
        ("index.md", &page("See [what's next](upcoming.md).")),
        (
            "upcoming.md",
            "---\ntitle: T\ndraft: true\n---\n\nNot yet.\n",
        ),
    ]);
    let found = page_level(&p);
    assert_eq!(at(&p, &found), [row("link-page-dropped", "index.md", 5)]);
    assert_eq!(found[0].builds, ["site", "cloud", "self-managed"]);
    assert_eq!(
        found[0].message,
        "`upcoming.md` is a draft, which no build publishes, so this link would be broken; \
         take the link out until the page is published, or publish it by removing its `draft: true`"
    );
}

#[test]
fn a_build_that_keeps_everything_needs_no_extra_pass() {
    // `site` is a switch with badges: nothing is unpublished, so nothing is
    // marked so, even in an arm no selecting build keeps.
    let p = project(&[(
        "index.md",
        &page("## Setup\n@id: setup\n\n@variant {deployment=edge}:\n## Again\n@id: setup\n@end"),
    )]);
    let found: Vec<_> = page_level(&p)
        .into_iter()
        .filter(|d| d.slug.as_str() == "id-duplicate")
        .collect();
    assert_eq!(found.len(), 1);
    assert!(!found[0].unpublished);
    assert_eq!(found[0].builds, ["site"]);
}

#[test]
fn locations_use_the_projects_file_ids_whatever_order_the_sources_came_in() {
    // Sources given in reverse path order.
    let sources = vec![
        (
            RelPath::parse("index.md").expect("a path"),
            page("@include: _f.md"),
        ),
        (
            RelPath::parse("_f.md").expect("a path"),
            "See [it](index.md#gone).\n".to_owned(),
        ),
    ];
    let p = Project::new(
        ascribe_check::in_memory(
            PathBuf::from("/nonexistent-ascribe-project"),
            RelPath::parse("docs").expect("a relative path"),
            ascribe_model::load_str(MODEL, FileId::new(0)).expect("the model loads"),
            MODEL.to_owned(),
            sources,
        )
        .snapshot(),
    );
    let found = page_level(&p);
    assert_eq!(at(&p, &found), [row("link-id-missing", "index.md", 5)]);
    let related = p.file(found[0].related[0].location.file).expect("a file");
    assert_eq!(
        related.content_path.map(ToString::to_string).as_deref(),
        Some("_f.md")
    );
}

#[test]
fn check_project_is_the_file_level_diagnostics_then_the_builds_page_level_ones() {
    let p = project(&[(
        "index.md",
        &page("[gone](gone.md)\n\n## A\n@id: same\n\n## B\n@id: same"),
    )]);
    let build = p.model().build("cloud").expect("a build");
    let all = check_project(&p, build);
    let files = check_files(&p);
    assert_eq!(all[..files.len()], files[..]);
    let rest: Vec<_> = all[files.len()..].iter().map(|d| d.slug.as_str()).collect();
    assert_eq!(rest, ["id-duplicate"]);
    assert_eq!(all[files.len()].builds, ["cloud"]);
}

#[test]
fn a_message_names_its_builds_when_the_registry_template_has_a_build_placeholder() {
    let registry = ascribe_check::Registry::global();
    for (slug, names) in [
        ("variant-no-arm-survives", true),
        ("link-id-removed", true),
        ("link-page-dropped", true),
        ("id-duplicate", false),
        ("include-id-missing", false),
    ] {
        let slug = ascribe_core::DiagnosticSlug::from_name(slug).expect("a slug");
        let entry = registry.get(slug).expect("an entry");
        assert_eq!(entry.names_build(), names, "{slug}");
    }
}

#[test]
fn a_subset_of_builds_merges_what_they_share() {
    let p = project(&[
        ("index.md", &page("See [it](keys.md#edge-setup).")),
        (
            "keys.md",
            &page("@variant {deployment=edge}:\n## Edge setup\n@id: edge-setup\n@end"),
        ),
    ]);
    let builds: Vec<_> = p.model().builds.iter().collect();
    let cloud_and_sm: Vec<_> = builds
        .iter()
        .copied()
        .filter(|b| b.name != "site")
        .collect();
    let found: Vec<_> = check_builds(&p, &cloud_and_sm)
        .into_iter()
        .filter(|d| d.slug.as_str() == "link-id-removed")
        .collect();
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].builds, ["cloud", "self-managed"]);
    // Every build is `check_all_builds` less the pass over unpublished content.
    let all = check_builds(&p, &builds);
    let expected: Vec<_> = check_all_builds(&p)
        .into_iter()
        .filter(|d| !d.unpublished)
        .collect();
    assert_eq!(all, expected);
    // One build is `check_project`.
    assert_eq!(check_builds(&p, &builds[..1]), check_project(&p, builds[0]));
}

#[test]
fn a_permalink_that_differs_only_in_case_names_both_spellings() {
    // The conformance case `directives/id/permalink-differs-in-case` holds
    // the rule; this holds the messages, directly and through an include.
    let p = project(&[
        ("_f.md", "## Keys\n@id {permalink=true}: KEYS\n"),
        (
            "a.md",
            &page("## Setup\n@id {permalink=true}: Setup\n\n## Keys\n@id {permalink=true}: keys"),
        ),
        (
            "b.md",
            "---\ntitle: B\npermalink: setup\n---\n\n@include: _f.md\n",
        ),
    ]);
    let found: Vec<_> = page_level(&p)
        .into_iter()
        .filter(|d| d.slug.as_str() == "permalink-duplicate")
        .collect();
    assert_eq!(
        at(&p, &found),
        [
            row("permalink-duplicate", "b.md", 3),
            row("permalink-duplicate", "b.md", 6),
        ]
    );
    let messages: Vec<_> = found.iter().map(|d| d.message.as_str()).collect();
    assert!(
        messages[0].contains("`setup` differs only in case from `Setup` on `a.md`"),
        "{messages:#?}"
    );
    assert!(
        messages[1].contains("including `_f.md`") && messages[1].contains("`keys`, which differs"),
        "{messages:#?}"
    );
    assert!(
        found[0].related[0].message.contains("`Setup` on `a.md`"),
        "{:#?}",
        found[0].related
    );
}
