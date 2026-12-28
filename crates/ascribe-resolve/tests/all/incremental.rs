//! Incremental updates: what each kind of change invalidates, what is
//! cached, and how snapshots and file ids behave.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::incremental_support;

use std::collections::BTreeSet;
use std::sync::Arc;

use ascribe_core::{FileId, RelPath};
use ascribe_resolve::{
    ApplyError, Change, DefaultRouter, FileKind, IncrementalProject, Layout, MemoryFs, ModelImpact,
    Project, ResolvedCache,
};
use ascribe_syntax::BlockKind;

use incremental_support::{ModelSpec, created, deleted, edited, load, path, router};

fn set(paths: &[&str]) -> BTreeSet<RelPath> {
    paths.iter().map(|p| path(p)).collect()
}

fn resolved(project: &Project, page: &str, build: &str) -> String {
    let build = project.model().build(build).expect("a build");
    format!(
        "{:?}",
        project
            .resolve_page(&path(page), build, &router(project))
            .expect("a published page")
    )
}

// -- Acceptance: what a change reaches -------------------------------------------

#[test]
fn editing_a_fragment_re_resolves_the_pages_that_include_it_and_no_others() {
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            ("a.md", "---\ntitle: A\n---\n\n@include: _f.md\n"),
            ("b.md", "---\ntitle: B\n---\n\n@include: _mid.md\n"),
            ("_mid.md", "@include: _f.md\n"),
            ("c.md", "---\ntitle: C\n---\n\nNothing shared.\n"),
            (
                "d.md",
                "---\ntitle: D\n---\n\n@include: _other.md\n\n[to a](a.md)\n",
            ),
            ("_other.md", "Other.\n"),
            ("_f.md", "Some prose.\n"),
        ],
    );
    let before = inc.snapshot();
    let affected = inc.apply([edited("_f.md", "Different prose.\n")]).unwrap();
    assert_eq!(affected.re_resolve, set(&["a.md", "b.md"]));
    // Only the fragment was reparsed.
    assert_eq!(affected.parsed, set(&["_f.md"]));
    assert_eq!(affected.indexed, set(&["_f.md"]));
    // The prose isn't something a link can see, so the page that links to `a`
    // isn't touched, and doesn't need another look.
    assert!(!affected.re_resolve.contains(&path("d.md")));
    assert!(!affected.recheck.contains(&path("d.md")));
    assert!(inc.is_file_current(&before, &path("d.md")));
    assert!(!inc.is_file_current(&before, &path("_f.md")));
}

#[test]
fn a_change_to_a_glossary_terms_definition_reaches_every_page_and_other_text_doesnt() {
    let glossary =
        "---\ntitle: Glossary\n---\n\n## API key\n@term\n\nA secret.\n\n## More\n\nOther text.\n";
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            ("glossary.md", glossary),
            ("a.md", "---\ntitle: A\n---\n\nThe API key is here.\n"),
            ("c.md", "---\ntitle: C\n---\n\nNothing shared.\n"),
        ],
    );
    // Text on the glossary page that's no term's definition reaches no other
    // page.
    let reworded = glossary.replace("Other text.", "Different text.");
    let affected = inc.apply([edited("glossary.md", &reworded)]).unwrap();
    assert_eq!(affected.re_resolve, set(&["glossary.md"]));
    // A definition is the title of every link to its term, on any page.
    let redefined = reworded.replace("A secret.", "A secret token.");
    let affected = inc.apply([edited("glossary.md", &redefined)]).unwrap();
    assert_eq!(affected.re_resolve, set(&["a.md", "c.md", "glossary.md"]));
    // So is a term added, or its heading renamed.
    let renamed = redefined.replace("## More\n", "## More\n@term\n");
    let affected = inc.apply([edited("glossary.md", &renamed)]).unwrap();
    assert_eq!(affected.re_resolve, set(&["a.md", "c.md", "glossary.md"]));
}

#[test]
fn a_fragment_a_glossary_page_includes_reaches_every_page_only_when_a_definition_changes() {
    let glossary = "---\ntitle: Glossary\n---\n\n## API key\n@term\n\n@include: _def.md\n\n## More\n\n@include: _more.md\n";
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            ("glossary.md", glossary),
            ("_def.md", "A secret.\n"),
            ("_more.md", "Other text.\n"),
            ("a.md", "---\ntitle: A\n---\n\nThe API key is here.\n"),
            ("c.md", "---\ntitle: C\n---\n\nNothing shared.\n"),
        ],
    );
    // A fragment under a heading that's no term holds no definition.
    let affected = inc
        .apply([edited("_more.md", "Different text.\n")])
        .unwrap();
    assert_eq!(affected.re_resolve, set(&["glossary.md"]));
    // One under a term's heading holds its definition, a link's title on
    // every page.
    let affected = inc.apply([edited("_def.md", "A secret token.\n")]).unwrap();
    assert_eq!(affected.re_resolve, set(&["a.md", "c.md", "glossary.md"]));
    // A term the fragment adds reaches every page too.
    let affected = inc
        .apply([edited("_more.md", "## Token\n@term\n\nA string.\n")])
        .unwrap();
    assert_eq!(affected.re_resolve, set(&["a.md", "c.md", "glossary.md"]));
}

#[test]
fn a_change_to_what_a_link_can_see_reaches_the_pages_that_link_to_it() {
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            ("a.md", "---\ntitle: A\n---\n\n@include: _f.md\n"),
            ("d.md", "---\ntitle: D\n---\n\n[to a](a.md#one)\n"),
            ("e.md", "---\ntitle: E\n---\n\nNo links.\n"),
            ("_f.md", "## One\n\nBody.\n"),
        ],
    );
    let affected = inc.apply([edited("_f.md", "## Uno\n\nBody.\n")]).unwrap();
    // `a` shows a different heading, so `d`'s link to `#one` now has no target.
    assert_eq!(affected.re_resolve, set(&["a.md", "d.md"]));
    assert!(affected.recheck.contains(&path("d.md")));
    assert!(!affected.re_resolve.contains(&path("e.md")));
    let problems = inc.snapshot().problems(&path("d.md"));
    assert!(
        problems
            .iter()
            .any(|p| p.slug.as_str() == "link-id-missing"),
        "{problems:?}"
    );
}

#[test]
fn declaring_a_new_widget_changes_the_parse_of_a_fragment_no_one_has_open() {
    let without = ModelSpec::base();
    let with = ModelSpec {
        widgets: 1,
        ..ModelSpec::base()
    };
    let (mut inc, _) = load(
        &without,
        &[
            ("index.md", "---\ntitle: Home\n---\n\n@include: _note.md\n"),
            ("_note.md", "@quill-callout: Heads up\n"),
            ("other.md", "---\ntitle: Other\n---\n\nPlain.\n"),
        ],
    );
    let kind_of = |snapshot: &Project| {
        let file = snapshot.file(&path("_note.md")).expect("the fragment");
        matches!(file.document.blocks[0].kind, BlockKind::Directive(_))
    };
    assert!(
        !kind_of(&inc.snapshot()),
        "an unknown keyword isn't a directive"
    );

    let stats = inc.stats();
    let affected = inc.apply([Change::Model(with.model())]).unwrap();
    assert_eq!(affected.model, Some(ModelImpact::Keywords));
    // Every file was reparsed, though none was edited.
    assert_eq!(affected.parsed, set(&["index.md", "_note.md", "other.md"]));
    assert_eq!(inc.stats().parses - stats.parses, 3);
    assert!(kind_of(&inc.snapshot()), "now it is a directive");
    // And every file is re-checked, every page re-resolved.
    assert_eq!(affected.recheck, set(&["index.md", "_note.md", "other.md"]));
    assert_eq!(affected.re_resolve, set(&["index.md", "other.md"]));
    // The expansion of the including page shows the new directive.
    let page = inc.snapshot().expand(&path("index.md")).expect("a page");
    assert!(page.blocks.iter().any(|b| matches!(
        &b.kind,
        ascribe_resolve::ExpandedKind::Leaf(l) if matches!(l.kind, BlockKind::Directive(_))
    )));
}

#[test]
fn deleting_a_file_makes_broken_references_in_the_files_that_used_it() {
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            (
                "index.md",
                "---\ntitle: Home\n---\n\n@include: _f.md\n\n[guide](guide.md) ![logo](logo.png)\n",
            ),
            ("guide.md", "---\ntitle: Guide\n---\n\nGuide.\n"),
            ("_f.md", "Fragment.\n"),
            ("unrelated.md", "---\ntitle: U\n---\n\n[me](unrelated.md)\n"),
        ],
    );
    let affected = inc
        .apply([Change::AssetCreated {
            path: path("docs/logo.png"),
        }])
        .unwrap();
    assert_eq!(affected.recheck, set(&["index.md"]));
    let snapshot = inc.snapshot();
    assert!(snapshot.problems(&path("index.md")).is_empty());
    assert_eq!(snapshot.asset_users(&path("logo.png")).len(), 1);

    let affected = inc
        .apply([
            deleted("guide.md"),
            deleted("_f.md"),
            Change::AssetDeleted {
                path: path("docs/logo.png"),
            },
        ])
        .unwrap();
    assert_eq!(affected.removed, set(&["guide.md", "_f.md"]));
    assert_eq!(affected.recheck, set(&["index.md"]));
    assert_eq!(affected.re_resolve, set(&["index.md"]));
    let slugs: Vec<&str> = inc
        .snapshot()
        .problems(&path("index.md"))
        .iter()
        .map(|p| p.slug.as_str())
        .collect::<Vec<_>>()
        .into_iter()
        .map(|s| match s {
            "include-target-missing" => "include-target-missing",
            "link-target-missing" => "link-target-missing",
            "image-source-missing" => "image-source-missing",
            other => panic!("unexpected {other}"),
        })
        .collect();
    assert_eq!(
        slugs,
        [
            "include-target-missing",
            "link-target-missing",
            "image-source-missing"
        ]
    );
    assert!(!affected.recheck.contains(&path("unrelated.md")));
    // The reverse edges forgot the deleted files.
    let snapshot = inc.snapshot();
    assert!(snapshot.includers(&path("_f.md")).is_empty());
    assert!(snapshot.links_to(&path("guide.md")).is_empty());
    assert!(snapshot.asset_users(&path("logo.png")).is_empty());

    // And they come back with the file.
    let affected = inc
        .apply([created("guide.md", "---\ntitle: Guide\n---\n")])
        .unwrap();
    assert_eq!(affected.recheck, set(&["guide.md", "index.md"]));
    assert_eq!(inc.snapshot().links_to(&path("guide.md")).len(), 1);
}

#[test]
fn a_file_that_becomes_unreadable_is_listed_until_a_change_to_its_path() {
    // It leaves the index like a deleted file, but it still
    // exists, so it's listed as unreadable (its `source-unreadable`), not
    // removed.
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            ("index.md", "---\ntitle: Home\n---\n\n[guide](guide.md)\n"),
            ("guide.md", "---\ntitle: Guide\n---\n\nGuide.\n"),
        ],
    );
    let unreadable = || Change::Unreadable {
        path: path("guide.md"),
        reason: "stream did not contain valid UTF-8".to_owned(),
    };
    let listed = |inc: &IncrementalProject| -> Vec<RelPath> {
        inc.snapshot()
            .unreadable()
            .iter()
            .map(|u| u.path.clone())
            .collect()
    };

    let affected = inc.apply([unreadable()]).unwrap();
    assert_eq!(affected.unreadable, set(&["guide.md"]));
    assert!(affected.removed.is_empty());
    assert!(affected.recheck.contains(&path("index.md")));
    assert!(inc.snapshot().file(&path("guide.md")).is_none());
    assert_eq!(listed(&inc), [path("guide.md")]);

    // The same news again changes nothing.
    assert!(inc.apply([unreadable()]).unwrap().is_empty());

    // Readable again: back in the index, and off the list.
    let affected = inc
        .apply([edited("guide.md", "---\ntitle: Guide\n---\n")])
        .unwrap();
    assert!(affected.recheck.contains(&path("guide.md")));
    assert!(affected.unreadable.is_empty());
    assert!(inc.snapshot().file(&path("guide.md")).is_some());
    assert!(listed(&inc).is_empty());

    // Unreadable, then deleted: removed, and off the list.
    inc.apply([unreadable()]).unwrap();
    let affected = inc.apply([deleted("guide.md")]).unwrap();
    assert_eq!(affected.removed, set(&["guide.md"]));
    assert!(listed(&inc).is_empty());
}

#[test]
fn a_file_the_index_holds_is_not_removed_when_it_leaves_the_unreadable_list() {
    // A file system that lists a source as both read and unreadable at
    // load leaves the project holding it and listing it. An edit that
    // doesn't change its text takes it off the list, and it stays: it isn't
    // reported removed (#1625).
    let spec = ModelSpec::base();
    let model = spec.model();
    let layout = Layout::from_model(&model);
    let mut world = incremental_support::World::default();
    world
        .sources
        .insert(path("guide.md"), "---\ntitle: Guide\n---\n".to_owned());
    world
        .unreadable
        .insert(path("guide.md"), "permission denied".to_owned());
    let mut inc = IncrementalProject::load(model, layout.clone(), world.disk(&layout));
    assert!(inc.snapshot().file(&path("guide.md")).is_some());
    assert_eq!(inc.snapshot().unreadable().len(), 1);

    let affected = inc
        .apply([edited("guide.md", "---\ntitle: Guide\n---\n")])
        .unwrap();
    assert!(affected.removed.is_empty(), "{affected:?}");
    assert!(inc.snapshot().file(&path("guide.md")).is_some());
    assert!(inc.snapshot().unreadable().is_empty());
}

#[test]
fn renaming_a_heading_updates_the_links_that_show_it() {
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            (
                "index.md",
                "---\ntitle: Home\n---\n\n[](guide.md#setup) and [](guide.md)\n",
            ),
            (
                "guide.md",
                "---\ntitle: The guide\n---\n\n## Setup\n@id: setup\n\nSteps.\n",
            ),
            ("elsewhere.md", "---\ntitle: E\n---\n\nText.\n"),
        ],
    );
    let shown = resolved(&inc.snapshot(), "index.md", "site");
    assert!(shown.contains("\"Setup\""), "{shown}");

    let affected = inc
        .apply([edited(
            "guide.md",
            "---\ntitle: The guide\n---\n\n## Installation\n@id: setup\n\nSteps.\n",
        )])
        .unwrap();
    assert_eq!(affected.re_resolve, set(&["guide.md", "index.md"]));
    let shown = resolved(&inc.snapshot(), "index.md", "site");
    assert!(shown.contains("\"Installation\""), "{shown}");
    assert!(!shown.contains("\"Setup\""), "{shown}");

    // A new title for the page changes the link that shows the page's title.
    let affected = inc
        .apply([edited(
            "guide.md",
            "---\ntitle: Renamed\n---\n\n## Installation\n@id: setup\n\nSteps.\n",
        )])
        .unwrap();
    assert_eq!(affected.re_resolve, set(&["guide.md", "index.md"]));
    assert!(resolved(&inc.snapshot(), "index.md", "site").contains("\"Renamed\""));
}

#[test]
fn a_rename_is_a_deletion_and_a_creation() {
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            (
                "index.md",
                "---\ntitle: Home\n---\n\n[old](old.md) [new](new.md)\n",
            ),
            ("old.md", "---\ntitle: Old\n---\n\n## Same\n"),
        ],
    );
    let affected = inc
        .apply([Change::Renamed {
            from: path("old.md"),
            to: path("new.md"),
        }])
        .unwrap();
    assert_eq!(affected.removed, set(&["old.md"]));
    assert_eq!(affected.recheck, set(&["index.md", "new.md"]));
    let snapshot = inc.snapshot();
    let slugs: Vec<&str> = snapshot
        .problems(&path("index.md"))
        .iter()
        .map(|p| p.slug.as_str())
        .collect();
    assert_eq!(slugs, ["link-target-missing"]);
    assert_eq!(snapshot.links_to(&path("new.md")).len(), 1);
    assert_eq!(
        snapshot.file(&path("new.md")).unwrap().title.as_deref(),
        Some("Old")
    );
}

#[test]
fn a_fragment_becoming_a_page_and_back() {
    // Renaming a file into a directory that starts with `_` makes it a
    // fragment: page and fragment classification is part of what changes.
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            ("index.md", "---\ntitle: Home\n---\n\n[t](topic.md)\n"),
            ("topic.md", "---\ntitle: Topic\n---\n\nText.\n"),
        ],
    );
    let affected = inc
        .apply([Change::Renamed {
            from: path("topic.md"),
            to: path("_topic.md"),
        }])
        .unwrap();
    assert!(affected.recheck.contains(&path("index.md")));
    assert_eq!(
        inc.snapshot().file(&path("_topic.md")).map(|f| f.kind),
        Some(FileKind::Fragment)
    );
    assert_eq!(affected.re_resolve, set(&["index.md"]));
}

// -- Caching ---------------------------------------------------------------------

#[test]
fn unchanged_files_are_never_reparsed() {
    let mut files: Vec<(String, String)> = Vec::new();
    for i in 0..40 {
        files.push((
            format!("p{i}.md"),
            format!(
                "---\ntitle: P{i}\n---\n\n## H{i}\n\n[n](p{}.md)\n",
                (i + 1) % 40
            ),
        ));
    }
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    let (mut inc, _) = load(&ModelSpec::base(), &refs);

    let before = inc.stats();
    let affected = inc
        .apply([edited(
            "p7.md",
            "---\ntitle: P7\n---\n\n## Changed\n\n[n](p8.md)\n",
        )])
        .unwrap();
    assert_eq!(affected.parsed, set(&["p7.md"]));
    assert_eq!(inc.stats().parses - before.parses, 1);
    assert_eq!(inc.stats().indexes - before.indexes, 1);

    // The same text again is nothing at all: no parse, no version.
    let version = inc.version();
    let before = inc.stats();
    let affected = inc
        .apply([edited(
            "p7.md",
            "---\ntitle: P7\n---\n\n## Changed\n\n[n](p8.md)\n",
        )])
        .unwrap();
    assert!(affected.is_empty());
    assert_eq!(inc.version(), version);
    assert_eq!(inc.stats(), before);
}

#[test]
fn a_model_change_the_index_reads_reindexes_but_reuses_every_parse() {
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            (
                "index.md",
                "---\ntitle: '{product}'\n---\n\n## {product} tips\n",
            ),
            ("guide.md", "---\ntitle: G\n---\n\nText.\n"),
        ],
    );
    let stats = inc.stats();
    let affected = inc
        .apply([Change::Model(
            ModelSpec {
                product: "Quill Pro",
                ..ModelSpec::base()
            }
            .model(),
        )])
        .unwrap();
    assert_eq!(affected.model, Some(ModelImpact::Index));
    assert!(affected.parsed.is_empty(), "the parse doesn't read phrases");
    assert_eq!(affected.indexed, set(&["index.md", "guide.md"]));
    assert_eq!(inc.stats().parses, stats.parses);
    // The heading's text (and so its slug) took the new phrase.
    let snapshot = inc.snapshot();
    let heading = &snapshot.file(&path("index.md")).unwrap().headings[0];
    assert_eq!(heading.text, "Quill Pro tips");
}

#[test]
fn a_model_change_only_later_passes_read_reparses_and_reindexes_nothing() {
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            ("index.md", "---\ntitle: Home\n---\n\n@include: _f.md\n"),
            ("_f.md", "Text.\n"),
        ],
    );
    inc.snapshot().expand(&path("index.md"));
    let stats = inc.stats();
    let affected = inc
        .apply([Change::Model(
            ModelSpec {
                hybrid: true,
                ..ModelSpec::base()
            }
            .model(),
        )])
        .unwrap();
    assert_eq!(affected.model, Some(ModelImpact::Resolution));
    assert!(affected.parsed.is_empty() && affected.indexed.is_empty());
    assert_eq!(inc.stats().parses, stats.parses);
    assert_eq!(inc.stats().indexes, stats.indexes);
    assert_eq!(affected.recheck, set(&["index.md", "_f.md"]));
    assert_eq!(affected.re_resolve, set(&["index.md"]));
    // Fragment patterns decide page or fragment, which the index records.
    let affected = inc
        .apply([Change::Model(
            ModelSpec {
                hybrid: true,
                shared_pattern: true,
                ..ModelSpec::base()
            }
            .model(),
        )])
        .unwrap();
    assert_eq!(affected.model, Some(ModelImpact::Index));
}

#[test]
fn a_model_that_only_moves_its_own_warnings_changes_no_file() {
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[("index.md", "---\ntitle: H\n---\n\nText.\n")],
    );
    let affected = inc
        .apply([Change::Model(
            ModelSpec {
                comment: true,
                ..ModelSpec::base()
            }
            .model(),
        )])
        .unwrap();
    // The comment moves where the phrases and the glossary term are
    // declared, which only the diagnostics of `ascribe.toml` read.
    assert_eq!(affected.model, Some(ModelImpact::Warnings));
    assert!(affected.recheck.is_empty() && affected.re_resolve.is_empty());
    // An identical model is nothing.
    let affected = inc
        .apply([Change::Model(
            ModelSpec {
                comment: true,
                ..ModelSpec::base()
            }
            .model(),
        )])
        .unwrap();
    assert!(affected.is_empty());
}

#[test]
fn a_new_content_root_cannot_be_applied_in_place() {
    let (mut inc, _) = load(&ModelSpec::base(), &[("index.md", "x\n")]);
    let other = ascribe_model::load_str(
        "spec = \"0.1\"\n[project]\ncontent-root = \"content\"\n",
        FileId::new(0),
    )
    .expect("a model");
    let version = inc.version();
    assert_eq!(
        inc.apply([edited("index.md", "y\n"), Change::Model(Arc::new(other))])
            .unwrap_err(),
        ApplyError::LayoutChanged
    );
    // Nothing was applied, not even the edit before it.
    assert_eq!(inc.version(), version);
    assert_eq!(
        &*inc.snapshot().file(&path("index.md")).unwrap().source,
        "x\n"
    );
}

#[test]
fn expansions_are_kept_for_pages_a_change_cannot_reach() {
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            ("a.md", "@include: _f.md\n"),
            ("b.md", "Plain.\n"),
            ("_f.md", "Text.\n"),
        ],
    );
    let first = inc.snapshot();
    let b = first.expansion(&path("b.md")).unwrap();
    let a = first.expansion(&path("a.md")).unwrap();
    inc.apply([edited("_f.md", "New text.\n")]).unwrap();
    let second = inc.snapshot();
    // The page nothing reached shares its cached expansion; the reached one
    // was expanded again.
    assert!(Arc::ptr_eq(&b, &second.expansion(&path("b.md")).unwrap()));
    assert!(!Arc::ptr_eq(&a, &second.expansion(&path("a.md")).unwrap()));
    // The old snapshot still answers from its own state.
    assert!(Arc::ptr_eq(&a, &first.expansion(&path("a.md")).unwrap()));
}

#[test]
fn the_resolved_page_cache_redoes_only_what_an_update_lists() {
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            ("a.md", "---\ntitle: A\n---\n\n@include: _f.md\n"),
            ("b.md", "---\ntitle: B\n---\n\nPlain.\n"),
            ("_f.md", "Text.\n"),
        ],
    );
    let mut cache = ResolvedCache::new();
    let router = DefaultRouter::new();
    let build = inc
        .snapshot()
        .model()
        .build("site")
        .expect("a build")
        .clone();
    for page in ["a.md", "b.md"] {
        cache
            .resolve_page(&inc.snapshot(), &path(page), &build, &router)
            .expect("a page");
    }
    assert_eq!(cache.computed(), 2);
    // Asking again is free.
    cache.resolve_page(&inc.snapshot(), &path("a.md"), &build, &router);
    assert_eq!(cache.computed(), 2);

    let affected = inc.apply([edited("_f.md", "Other text.\n")]).unwrap();
    cache.apply(&affected);
    let snapshot = inc.snapshot();
    let b = cache
        .resolve_page(&snapshot, &path("b.md"), &build, &router)
        .expect("a page");
    assert_eq!(cache.computed(), 2, "b was kept");
    let a = cache
        .resolve_page(&snapshot, &path("a.md"), &build, &router)
        .expect("a page");
    assert_eq!(cache.computed(), 3, "a was resolved again");
    assert_eq!(
        format!("{a:?}"),
        format!(
            "{:?}",
            snapshot
                .resolve_page(&path("a.md"), &build, &router)
                .unwrap()
        )
    );
    assert_eq!(
        format!("{b:?}"),
        format!(
            "{:?}",
            snapshot
                .resolve_page(&path("b.md"), &build, &router)
                .unwrap()
        )
    );
}

// -- Snapshots -------------------------------------------------------------------

#[test]
fn snapshots_are_tagged_and_never_change() {
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[
            ("a.md", "---\ntitle: A\n---\n\n[b](b.md)\n"),
            ("b.md", "---\ntitle: B\n---\n"),
        ],
    );
    let v0 = inc.snapshot();
    assert!(v0.is_current());
    assert_eq!(v0.file_version(&path("a.md")), Some(v0.version()));

    inc.apply([edited("b.md", "---\ntitle: B2\n---\n")])
        .unwrap();
    let v1 = inc.snapshot();
    assert!(v1.version() > v0.version());
    assert!(!v0.is_current() && v1.is_current());
    // The old snapshot still shows the old text.
    assert_eq!(v0.file(&path("b.md")).unwrap().title.as_deref(), Some("B"));
    assert_eq!(v1.file(&path("b.md")).unwrap().title.as_deref(), Some("B2"));
    // Each file knows when its text last changed.
    assert_eq!(v1.file_version(&path("a.md")), Some(v0.version()));
    assert_eq!(v1.file_version(&path("b.md")), Some(v1.version()));

    // A result for `a` computed from v0 isn't stale by the edit to `b`'s
    // paragraph-free front matter... unless `a` links to it: it does, and the
    // title changed, so `a` is listed.
    assert!(!inc.is_file_current(&v0, &path("a.md")));
    inc.apply([edited(
        "b.md",
        "---\ntitle: B2\n---\n\nAdded a paragraph.\n",
    )])
    .unwrap();
    // A paragraph changes nothing `a` can see.
    assert!(inc.is_file_current(&v1, &path("a.md")));
    assert!(!inc.is_file_current(&v1, &path("b.md")));
    assert!(
        !inc.is_file_current(&v0, &path("a.md")),
        "v0 still spans the title change"
    );

    // A model change beyond warnings makes every file stale.
    let v2 = inc.snapshot();
    inc.apply([Change::Model(
        ModelSpec {
            hybrid: true,
            ..ModelSpec::base()
        }
        .model(),
    )])
    .unwrap();
    assert!(!inc.is_file_current(&v2, &path("a.md")));
    assert_eq!(inc.snapshot().model_revision(), 1);
}

#[test]
fn a_snapshot_too_old_for_the_history_is_treated_as_stale() {
    let (mut inc, _) = load(&ModelSpec::base(), &[("a.md", "x\n"), ("b.md", "y\n")]);
    let first = inc.snapshot();
    for i in 0..300 {
        inc.apply([edited("b.md", &format!("y{i}\n"))]).unwrap();
    }
    assert!(
        !inc.is_file_current(&first, &path("a.md")),
        "can't be sure, so not current"
    );
    let recent = inc.snapshot();
    inc.apply([edited("b.md", "z\n")]).unwrap();
    assert!(inc.is_file_current(&recent, &path("a.md")));
}

// -- File ids --------------------------------------------------------------------

#[test]
fn ids_name_paths_and_are_never_reused() {
    let (mut inc, _) = load(&ModelSpec::base(), &[("b.md", "x\n"), ("a.md", "y\n")]);
    let id = |inc: &IncrementalProject, p: &str| inc.snapshot().file(&path(p)).map(|f| f.file);
    // A fresh load numbers files in path order, from 1.
    assert_eq!(id(&inc, "a.md"), Some(FileId::new(1)));
    assert_eq!(id(&inc, "b.md"), Some(FileId::new(2)));

    // Editing keeps the id; creating takes the next number.
    inc.apply([edited("a.md", "changed\n"), created("c.md", "z\n")])
        .unwrap();
    assert_eq!(id(&inc, "a.md"), Some(FileId::new(1)));
    assert_eq!(id(&inc, "c.md"), Some(FileId::new(3)));

    // Deleting retires the file: no one has its id, and no other path takes it.
    inc.apply([deleted("a.md")]).unwrap();
    assert_eq!(inc.snapshot().path_of(FileId::new(1)), None);
    inc.apply([created("d.md", "w\n")]).unwrap();
    assert_eq!(id(&inc, "d.md"), Some(FileId::new(4)));
    assert_eq!(inc.snapshot().path_of(FileId::new(1)), None);

    // A file that comes back at the same path gets its id back.
    inc.apply([created("a.md", "back\n")]).unwrap();
    assert_eq!(id(&inc, "a.md"), Some(FileId::new(1)));

    // A rename is a deletion and a creation: the new path has its own id.
    inc.apply([Change::Renamed {
        from: path("b.md"),
        to: path("e.md"),
    }])
    .unwrap();
    assert_eq!(inc.snapshot().path_of(FileId::new(2)), None);
    assert_eq!(id(&inc, "e.md"), Some(FileId::new(5)));

    // Ids in a batch are assigned in path order, whatever order it lists them.
    inc.apply([created("z.md", "1\n"), created("m.md", "2\n")])
        .unwrap();
    assert_eq!(id(&inc, "m.md"), Some(FileId::new(6)));
    assert_eq!(id(&inc, "z.md"), Some(FileId::new(7)));
    // Every location an index holds names its own file's id.
    for file in inc.snapshot().files() {
        assert_eq!(file.document.file, file.file);
    }
}

// -- Assets and the file system --------------------------------------------------

#[test]
fn assets_from_the_base_file_system_can_be_removed_and_added() {
    let model = ModelSpec::base().model();
    let layout = Layout::from_model(&model);
    let fs = MemoryFs::new(&layout)
        .with_source(
            "index.md",
            "---\ntitle: H\n---\n\n![a](logo.png) ![b](pic.png)\n",
        )
        .with_file("docs/logo.png", "");
    let mut inc = IncrementalProject::load(model, layout, fs);
    let slug_count = |inc: &IncrementalProject| inc.snapshot().problems(&path("index.md")).len();
    assert_eq!(slug_count(&inc), 1, "pic.png is missing");

    let affected = inc
        .apply([Change::AssetCreated {
            path: path("docs/pic.png"),
        }])
        .unwrap();
    assert_eq!(affected.recheck, set(&["index.md"]));
    assert_eq!(affected.re_resolve, set(&["index.md"]));
    assert_eq!(slug_count(&inc), 0);

    let affected = inc
        .apply([Change::AssetDeleted {
            path: path("docs/logo.png"),
        }])
        .unwrap();
    assert_eq!(affected.re_resolve, set(&["index.md"]));
    assert_eq!(slug_count(&inc), 1);

    // A file that isn't there can't be deleted, and one that is can't be created.
    assert!(
        inc.apply([Change::AssetDeleted {
            path: path("docs/logo.png")
        }])
        .unwrap()
        .is_empty()
    );
    assert!(
        inc.apply([Change::AssetCreated {
            path: path("docs/pic.png")
        }])
        .unwrap()
        .is_empty()
    );
    // A file no reference names changes nothing for anyone.
    let affected = inc
        .apply([Change::AssetCreated {
            path: path("docs/unused.png"),
        }])
        .unwrap();
    assert!(affected.recheck.is_empty() && affected.re_resolve.is_empty());
}

#[test]
fn a_batch_is_taken_by_its_net_effect() {
    let (mut inc, _) = load(&ModelSpec::base(), &[("a.md", "x\n")]);
    let version = inc.version();
    // Created and deleted in one batch: never there.
    let affected = inc
        .apply([created("b.md", "y\n"), deleted("b.md")])
        .unwrap();
    assert!(affected.is_empty());
    // Edited and edited back: unchanged.
    let affected = inc
        .apply([edited("a.md", "changed\n"), edited("a.md", "x\n")])
        .unwrap();
    assert!(affected.is_empty());
    assert_eq!(inc.version(), version);
    // Paths that aren't sources (dot directories) are files, not sources, and
    // a file nothing names changes nothing anyone can see.
    let affected = inc.apply([created(".hidden/x.md", "y\n")]).unwrap();
    assert!(affected.is_empty());
    assert!(inc.snapshot().file(&path(".hidden/x.md")).is_none());
    assert_eq!(inc.version(), version);
}

// -- Files `[project] exclude` leaves out ------------------------------------------

/// A model that leaves out `archive/**`, with or without the pattern.
fn excluding(exclude: &str) -> Arc<ascribe_model::ContentModel> {
    let text =
        format!("spec = \"0.1\"\n[project]\ncontent-root = \"docs\"\nexclude = [{exclude}]\n");
    Arc::new(ascribe_model::load_str(&text, FileId::new(0)).expect("a model"))
}

#[test]
fn an_excluded_file_is_not_a_source_and_a_new_exclude_is_refused() {
    let model = excluding("\"archive/**\"");
    let layout = Layout::from_model(&model);
    let fs = MemoryFs::new(&layout)
        .with_source("index.md", "---\ntitle: H\n---\n\n[o](archive/old.md)\n")
        .with_source("archive/old.md", "---\ntitle: O\n---\n");
    let mut inc = IncrementalProject::load(model, layout, fs);
    let files = |inc: &IncrementalProject| -> Vec<RelPath> {
        inc.snapshot().files().map(|f| f.path.clone()).collect()
    };
    let snapshot = inc.snapshot();
    assert!(!snapshot.is_source(&path("archive/old.md")));
    assert!(snapshot.is_source(&path("archive.md")));
    assert_eq!(files(&inc), [path("index.md")]);
    // The link names a file that isn't a source.
    let problems = |inc: &IncrementalProject| inc.snapshot().problems(&path("index.md")).len();
    assert_eq!(problems(&inc), 1);

    // Nothing names these, so they change nothing anyone can see.
    let version = inc.version();
    for change in [
        created("archive/new.md", "---\ntitle: N\n---\n"),
        edited("archive/old.md", "---\ntitle: Changed\n---\n"),
        Change::Unreadable {
            path: path("archive/bad.md"),
            reason: "refused".to_owned(),
        },
    ] {
        let affected = inc.apply([change]).unwrap();
        assert!(affected.is_empty(), "{affected:?}");
    }
    assert_eq!(inc.version(), version);
    assert!(inc.snapshot().unreadable().is_empty());
    assert_eq!(files(&inc), [path("index.md")]);

    // A new `exclude` changes which files are sources, so it isn't applied in
    // place, and nothing before it is either; the same patterns are.
    for other in ["", "\"archive/**\", \"old/**\""] {
        assert_eq!(
            inc.apply([edited("index.md", "y\n"), Change::Model(excluding(other))])
                .unwrap_err(),
            ApplyError::LayoutChanged
        );
    }
    assert_eq!(inc.version(), version);
    inc.apply([Change::Model(excluding("\"archive/**\""))])
        .unwrap();
    assert_eq!(files(&inc), [path("index.md")]);
}

// -- Nested projects ---------------------------------------------------------------

/// A project with another nested in its content root, at `docs/nested`, whose
/// page the outer project's home page links to.
fn with_a_nested_project() -> IncrementalProject {
    let model = ModelSpec::base().model();
    let layout = Layout::from_model(&model);
    let fs = MemoryFs::new(&layout)
        .with_source(
            "index.md",
            "---\ntitle: H\n---\n\n[n](nested/content/a.md)\n",
        )
        .with_source("nested/ascribe.toml", "")
        .with_source("nested/content/a.md", "---\ntitle: N\n---\n");
    IncrementalProject::load(model, layout, fs)
}

#[test]
fn a_change_inside_a_nested_project_is_not_a_source() {
    let mut inc = with_a_nested_project();
    let files = |inc: &IncrementalProject| -> Vec<RelPath> {
        inc.snapshot().files().map(|f| f.path.clone()).collect()
    };
    let snapshot = inc.snapshot();
    assert_eq!(snapshot.nested_projects(), [path("nested")]);
    assert!(!snapshot.is_source(&path("nested/content/a.md")));
    assert!(snapshot.is_source(&path("nested.md")));
    assert_eq!(files(&inc), [path("index.md")]);
    // The link names a file that isn't a source, as one into a hidden
    // directory does.
    let problems = |inc: &IncrementalProject| inc.snapshot().problems(&path("index.md")).len();
    assert_eq!(problems(&inc), 1);

    // Nothing names these, so they change nothing anyone can see.
    let version = inc.version();
    for change in [
        created("nested/content/b.md", "---\ntitle: B\n---\n"),
        edited("nested/content/a.md", "---\ntitle: Changed\n---\n"),
        Change::Unreadable {
            path: path("nested/content/c.md"),
            reason: "refused".to_owned(),
        },
    ] {
        let affected = inc.apply([change]).unwrap();
        assert!(affected.is_empty(), "{affected:?}");
    }
    assert_eq!(inc.version(), version);
    assert!(inc.snapshot().unreadable().is_empty());

    // Deleted and created again: the link is still to a file that isn't a
    // source.
    inc.apply([deleted("nested/content/a.md")]).unwrap();
    assert_eq!(problems(&inc), 1);
    inc.apply([created("nested/content/a.md", "---\ntitle: N\n---\n")])
        .unwrap();
    assert_eq!(problems(&inc), 1);
    assert_eq!(files(&inc), [path("index.md")]);

    // A source moved into the nested project leaves this one, and one moved
    // out of it has no text the project knows (as for any file that isn't a
    // source), so it isn't created.
    inc.apply([
        created("guide.md", "---\ntitle: G\n---\n"),
        Change::Renamed {
            from: path("guide.md"),
            to: path("nested/content/guide.md"),
        },
        Change::Renamed {
            from: path("nested/content/b.md"),
            to: path("b.md"),
        },
    ])
    .unwrap();
    assert_eq!(files(&inc), [path("index.md")]);
}

#[test]
fn a_nested_project_appearing_is_refused_so_the_project_is_loaded_again() {
    let (mut inc, _) = load(
        &ModelSpec::base(),
        &[("index.md", "x\n"), ("sub/a.md", "---\ntitle: A\n---\n")],
    );
    let version = inc.version();
    assert!(inc.snapshot().nested_projects().is_empty());
    for change in [
        created("sub/ascribe.toml", ""),
        edited("sub/ascribe.toml", ""),
        Change::AssetCreated {
            path: path("docs/sub/ascribe.toml"),
        },
        Change::Renamed {
            from: path("sub/notes.toml"),
            to: path("sub/ascribe.toml"),
        },
    ] {
        assert_eq!(
            inc.apply([edited("index.md", "y\n"), change]).unwrap_err(),
            ApplyError::NestedProjectChanged
        );
    }
    // Nothing was applied, not even the edit before it.
    assert_eq!(inc.version(), version);
    assert_eq!(
        &*inc.snapshot().file(&path("index.md")).unwrap().source,
        "x\n"
    );
    assert!(inc.snapshot().file(&path("sub/a.md")).is_some());

    // None of these is a nested project: a directory whose name starts with
    // `.`, the project root (outside the content root), and a directory
    // outside the content root.
    for change in [
        created(".hidden/ascribe.toml", ""),
        Change::AssetCreated {
            path: path("ascribe.toml"),
        },
        Change::AssetCreated {
            path: path("tools/ascribe.toml"),
        },
        created("sub/Ascribe.toml", ""),
    ] {
        inc.apply([change]).unwrap();
    }
    assert!(inc.snapshot().file(&path("sub/a.md")).is_some());
}

#[test]
fn a_nested_project_going_is_refused_so_the_project_is_loaded_again() {
    let mut inc = with_a_nested_project();
    let version = inc.version();
    for change in [
        deleted("nested/ascribe.toml"),
        Change::AssetDeleted {
            path: path("docs/nested/ascribe.toml"),
        },
        Change::Renamed {
            from: path("nested/ascribe.toml"),
            to: path("nested/old.toml"),
        },
    ] {
        assert_eq!(
            inc.apply([change]).unwrap_err(),
            ApplyError::NestedProjectChanged
        );
    }
    assert_eq!(inc.version(), version);
    // One in a nested project's folder, or the one already there, changes
    // nothing about which files are sources.
    inc.apply([created("nested/deeper/ascribe.toml", "")])
        .unwrap();
    inc.apply([Change::AssetCreated {
        path: path("docs/nested/ascribe.toml"),
    }])
    .unwrap();
    assert_eq!(inc.snapshot().nested_projects(), [path("nested")]);
}

#[test]
fn a_content_root_at_the_project_root_is_not_a_nested_project() {
    // The layout of `content-root = "."`.
    let model = ModelSpec::base().model();
    let layout = Layout {
        content_root: RelPath::root(),
        ..Layout::from_model(&model)
    };
    let fs = MemoryFs::new(&layout)
        .with_file("ascribe.toml", "")
        .with_file("index.md", "x\n");
    let mut inc = IncrementalProject::load(model, layout, fs);
    assert!(inc.snapshot().nested_projects().is_empty());
    assert!(inc.snapshot().file(&path("index.md")).is_some());
    // The project's own `ascribe.toml` coming and going isn't a nested
    // project's.
    inc.apply([deleted("ascribe.toml")]).unwrap();
    inc.apply([created("ascribe.toml", "")]).unwrap();
    inc.apply([created("guide.md", "y\n")]).unwrap();
    assert!(inc.snapshot().file(&path("guide.md")).is_some());
}

#[test]
fn the_projects_own_ascribe_toml_below_the_content_root_is_not_a_nested_project() {
    // `content-root = ".."`: the project's folder, `proj/`, is below its
    // content root.
    let model = ModelSpec::base().model();
    let layout = Layout {
        content_root: path(".."),
        output_dir: path("../../out"),
    };
    let fs = MemoryFs::new(&layout)
        .with_own_folder("proj")
        .with_source("index.md", "x\n")
        .with_source("proj/ascribe.toml", "")
        .with_source("proj/own.md", "y\n");
    let mut inc = IncrementalProject::load(model, layout, fs);
    let snapshot = inc.snapshot();
    assert!(snapshot.nested_projects().is_empty());
    assert_eq!(snapshot.own_folder(), Some(&path("proj")));
    assert!(snapshot.file(&path("proj/own.md")).is_some());
    // The project's own `ascribe.toml`, by content path or by project path,
    // coming and going.
    for change in [
        edited("proj/ascribe.toml", "changed"),
        deleted("proj/ascribe.toml"),
        created("proj/ascribe.toml", ""),
        Change::AssetDeleted {
            path: path("ascribe.toml"),
        },
        Change::AssetCreated {
            path: path("ascribe.toml"),
        },
    ] {
        inc.apply([change]).unwrap();
    }
    inc.apply([created("proj/new.md", "z\n")]).unwrap();
    assert!(inc.snapshot().file(&path("proj/new.md")).is_some());
    // Another folder in the content root is still another project's.
    assert_eq!(
        inc.apply([created("other/ascribe.toml", "")]).unwrap_err(),
        ApplyError::NestedProjectChanged
    );
}

// -- Files a `@snippet` reads ------------------------------------------------------

/// A file system whose files outside the content root a test changes after
/// the project loads, as the disk changes under the language server: each
/// path's text, or `None` when it's gone, over the files it loaded with.
#[derive(Clone)]
struct SharedFs {
    base: Arc<MemoryFs>,
    changed: Arc<std::sync::Mutex<std::collections::BTreeMap<RelPath, Option<String>>>>,
}

impl SharedFs {
    fn put(&self, project_path: &str, text: &str) {
        self.changed
            .lock()
            .unwrap()
            .insert(path(project_path), Some(text.to_owned()));
    }

    fn remove(&self, project_path: &str) {
        self.changed
            .lock()
            .unwrap()
            .insert(path(project_path), None);
    }

    fn changed(&self, project_path: &RelPath) -> Option<Option<String>> {
        self.changed.lock().unwrap().get(project_path).cloned()
    }
}

impl ascribe_resolve::FileSystem for SharedFs {
    fn sources(&self) -> ascribe_resolve::Sources {
        self.base.sources()
    }
    fn read(&self, path: &RelPath) -> std::io::Result<String> {
        self.base.read(path)
    }
    fn probe(&self, project_path: &RelPath) -> ascribe_resolve::Probe {
        match self.changed(project_path) {
            Some(Some(_)) => ascribe_resolve::Probe::File,
            Some(None) => ascribe_resolve::Probe::Missing,
            None => self.base.probe(project_path),
        }
    }
    fn read_file(&self, project_path: &RelPath) -> std::io::Result<Vec<u8>> {
        match self.changed(project_path) {
            Some(Some(text)) => Ok(text.into_bytes()),
            Some(None) => Err(std::io::ErrorKind::NotFound.into()),
            None => self.base.read_file(project_path),
        }
    }
    fn real_path(&self, project_path: &RelPath) -> Option<RelPath> {
        match self.changed(project_path) {
            Some(Some(_)) => Some(project_path.clone()),
            Some(None) => None,
            None => self.base.real_path(project_path),
        }
    }
}

const SNIPPET_MODEL: &str =
    "spec = \"0.1\"\n\n[project]\ncontent-root = \"docs\"\n\n[sources.code]\npath = \"code\"\n";

fn code_project() -> (IncrementalProject, SharedFs) {
    let model = Arc::new(ascribe_model::load_str(SNIPPET_MODEL, FileId::new(0)).expect("a model"));
    let layout = Layout::from_model(&model);
    let fs = MemoryFs::new(&layout)
        .with_source(
            "index.md",
            "---\ntitle: Home\n---\n\n@snippet: code:app.py#main\n",
        )
        .with_source(
            "guide.md",
            "---\ntitle: Guide\n---\n\n@include: _shown.md\n",
        )
        .with_source("_shown.md", "@snippet: code:app.py#main\n")
        .with_source(
            "other.md",
            "---\ntitle: Other\n---\n\n@snippet: code:other.py\n",
        )
        .with_file(
            "code/app.py",
            "# :snippet-start: main\nprint(1)\n# :snippet-end:\n",
        )
        .with_file("code/other.py", "pass\n")
        .with_file("code/unshown.py", "pass\n");
    let fs = SharedFs {
        base: Arc::new(fs),
        changed: Arc::default(),
    };
    (IncrementalProject::load(model, layout, fs.clone()), fs)
}

/// The first column's cells of the page's `@table`, as its expansion shows
/// it.
fn shown_rows(inc: &IncrementalProject, page: &str) -> Option<Vec<String>> {
    let snapshot = inc.snapshot();
    let expanded = snapshot.expansion(&path(page))?;
    expanded.blocks.iter().find_map(|block| {
        block
            .table
            .as_ref()
            .map(|t| t.rows.iter().map(|r| r[0].text()).collect())
    })
}

#[test]
fn a_change_to_a_file_a_table_shows_reads_it_again() {
    let model = Arc::new(ascribe_model::load_str(SNIPPET_MODEL, FileId::new(0)).expect("a model"));
    let layout = Layout::from_model(&model);
    let base = MemoryFs::new(&layout)
        .with_source(
            "index.md",
            "---\ntitle: Home\n---\n\n@table {columns=\"name\"}: code:rows.json\n",
        )
        .with_file("code/rows.json", r#"[{"name": "a"}]"#);
    let fs = SharedFs {
        base: Arc::new(base),
        changed: Arc::default(),
    };
    let mut inc = IncrementalProject::load(model, layout, fs.clone());
    assert_eq!(shown_rows(&inc, "index.md"), Some(vec!["a".to_owned()]));

    fs.put("code/rows.json", r#"[{"name": "a"}, {"name": "b"}]"#);
    let affected = inc
        .apply([Change::AssetCreated {
            path: path("code/rows.json"),
        }])
        .unwrap();
    assert_eq!(affected.re_resolve, set(&["index.md"]));
    assert_eq!(
        shown_rows(&inc, "index.md"),
        Some(vec!["a".to_owned(), "b".to_owned()])
    );

    // Not JSON any more: the table shows nothing.
    fs.put("code/rows.json", "[");
    inc.apply([Change::AssetCreated {
        path: path("code/rows.json"),
    }])
    .unwrap();
    assert_eq!(shown_rows(&inc, "index.md"), None);
}

/// What each link in the page's tables' Markdown cells names.
fn table_targets(inc: &IncrementalProject, page: &str) -> Vec<String> {
    inc.snapshot()
        .table_links(&path(page))
        .iter()
        .map(|link| match &link.resolution {
            ascribe_resolve::Resolution::Source { target, id, .. } => {
                format!("{target}#{}", id.as_deref().unwrap_or_default())
            }
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn a_link_in_a_table_follows_its_target_and_its_data() {
    let model = Arc::new(ascribe_model::load_str(SNIPPET_MODEL, FileId::new(0)).expect("a model"));
    let layout = Layout::from_model(&model);
    let base = MemoryFs::new(&layout)
        .with_source(
            "index.md",
            "---\ntitle: Home\n---\n\n@table {columns=\"help\", markdown=help}: code:rows.json\n",
        )
        .with_file(
            "code/rows.json",
            r#"[{"help": "See [keys](keys.md#rotate)."}]"#,
        );
    let fs = SharedFs {
        base: Arc::new(base),
        changed: Arc::default(),
    };
    let mut inc = IncrementalProject::load(model, layout, fs.clone());
    let missing = |inc: &IncrementalProject| {
        inc.snapshot()
            .problems(&path("index.md"))
            .iter()
            .map(|i| i.slug.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(missing(&inc), vec!["link-target-missing"]);

    // The page it names appears: the link resolves, and its file is checked
    // again.
    let affected = inc
        .apply([created("keys.md", "---\ntitle: Keys\n---\n\n## Rotate\n")])
        .unwrap();
    assert!(affected.recheck.contains(&path("index.md")));
    assert_eq!(table_targets(&inc, "index.md"), vec!["keys.md#rotate"]);
    assert!(missing(&inc).is_empty());
    assert_eq!(inc.snapshot().links_to(&path("keys.md")).len(), 1);

    // The heading it names goes: the page with the table is checked again.
    let affected = inc
        .apply([edited("keys.md", "---\ntitle: Keys\n---\n\n## Revoke\n")])
        .unwrap();
    assert!(affected.recheck.contains(&path("index.md")));
    assert_eq!(missing(&inc), vec!["link-id-missing"]);

    // The data names another page: the link follows it.
    fs.put("code/rows.json", r#"[{"help": "See [home](index.md)."}]"#);
    let affected = inc
        .apply([Change::AssetCreated {
            path: path("code/rows.json"),
        }])
        .unwrap();
    assert!(affected.recheck.contains(&path("index.md")));
    assert_eq!(table_targets(&inc, "index.md"), vec!["index.md#"]);
    assert!(inc.snapshot().links_to(&path("keys.md")).is_empty());
    assert_eq!(inc.snapshot().links_to(&path("index.md")).len(), 1);

    // And a page that appears at a path the data now names resolves it.
    fs.put("code/rows.json", r#"[{"help": "See [later](later.md)."}]"#);
    inc.apply([Change::AssetCreated {
        path: path("code/rows.json"),
    }])
    .unwrap();
    assert_eq!(missing(&inc), vec!["link-target-missing"]);
    let affected = inc
        .apply([created("later.md", "---\ntitle: Later\n---\n")])
        .unwrap();
    assert!(affected.recheck.contains(&path("index.md")));
    assert_eq!(table_targets(&inc, "index.md"), vec!["later.md#"]);
}

/// The code of the page's snippet, as its expansion shows it.
fn shown_code(inc: &IncrementalProject, page: &str) -> Option<String> {
    let snapshot = inc.snapshot();
    let expanded = snapshot.expansion(&path(page))?;
    expanded
        .blocks
        .iter()
        .find_map(|block| block.snippet.as_ref().map(|snippet| snippet.code.clone()))
}

#[test]
fn a_change_to_a_file_a_snippet_shows_reads_it_again_for_every_page_that_shows_it() {
    let (mut inc, fs) = code_project();
    assert_eq!(shown_code(&inc, "index.md").as_deref(), Some("print(1)\n"));
    assert_eq!(shown_code(&inc, "guide.md").as_deref(), Some("print(1)\n"));

    fs.put(
        "code/app.py",
        "# :snippet-start: main\nprint(2)\n# :snippet-end:\n",
    );
    let affected = inc
        .apply([Change::AssetCreated {
            path: path("code/app.py"),
        }])
        .unwrap();
    assert!(!affected.is_empty());
    // The files with the snippet, and the page that includes the fragment.
    assert_eq!(
        affected.recheck,
        set(&["index.md", "_shown.md", "guide.md"])
    );
    assert_eq!(affected.re_resolve, set(&["index.md", "guide.md"]));
    assert_eq!(shown_code(&inc, "index.md").as_deref(), Some("print(2)\n"));
    assert_eq!(shown_code(&inc, "guide.md").as_deref(), Some("print(2)\n"));
    assert_eq!(affected.parsed, BTreeSet::new());

    // Its region's tags gone: the snippet has nothing to show.
    fs.put("code/app.py", "print(3)\n");
    inc.apply([Change::AssetCreated {
        path: path("code/app.py"),
    }])
    .unwrap();
    assert_eq!(shown_code(&inc, "index.md"), None);

    // Deleted, then back.
    fs.remove("code/app.py");
    let affected = inc
        .apply([Change::AssetDeleted {
            path: path("code/app.py"),
        }])
        .unwrap();
    assert_eq!(affected.re_resolve, set(&["index.md", "guide.md"]));
    fs.put(
        "code/app.py",
        "# :snippet-start: main\nprint(4)\n# :snippet-end:\n",
    );
    inc.apply([Change::AssetCreated {
        path: path("code/app.py"),
    }])
    .unwrap();
    assert_eq!(shown_code(&inc, "guide.md").as_deref(), Some("print(4)\n"));
}

/// The code file id of each of a file's snippets that shows one.
fn code_ids(project: &Project, file: &str) -> Vec<FileId> {
    let index = project.file(&path(file)).expect("a file");
    index
        .snippets
        .iter()
        .filter_map(|s| project.snippet_at(&index.path, s.span))
        .map(|snippet| snippet.file)
        .collect()
}

#[test]
fn a_code_file_first_read_by_an_update_gets_its_own_id() {
    let (mut inc, _) = code_project();
    let app = code_ids(&inc.snapshot(), "index.md");
    let other = code_ids(&inc.snapshot(), "other.md");
    assert_eq!(app.len(), 1);
    assert_ne!(app, other);

    inc.apply([edited(
        "index.md",
        "---\ntitle: Home\n---\n\n@snippet: code:unshown.py\n",
    )])
    .unwrap();
    let snapshot = inc.snapshot();
    let unshown = code_ids(&snapshot, "index.md");
    assert_eq!(unshown.len(), 1);
    assert_ne!(unshown, app);
    assert_ne!(unshown, other);
    // The others keep theirs.
    assert_eq!(code_ids(&snapshot, "_shown.md"), app);
    assert_eq!(code_ids(&snapshot, "other.md"), other);
    assert_eq!(
        inc.ids().code(&path("code/unshown.py")),
        unshown.first().copied()
    );
}

#[test]
fn deleting_the_folder_a_snippets_file_is_in_reads_it_again() {
    let (mut inc, fs) = code_project();
    fs.remove("code/app.py");
    fs.remove("code/other.py");
    // The watcher reports the folder, not each file in it.
    let affected = inc
        .apply([Change::AssetDeleted { path: path("code") }])
        .unwrap();
    assert_eq!(
        affected.re_resolve,
        set(&["index.md", "guide.md", "other.md"])
    );
    assert_eq!(shown_code(&inc, "index.md"), None);
    // A folder whose name only starts as the file's reaches nothing.
    let affected = inc
        .apply([Change::AssetDeleted { path: path("cod") }])
        .unwrap();
    assert!(affected.is_empty());
}

#[test]
fn a_change_to_a_file_no_snippet_shows_changes_nothing() {
    let (mut inc, fs) = code_project();
    fs.put("code/unshown.py", "changed\n");
    let affected = inc
        .apply([Change::AssetCreated {
            path: path("code/unshown.py"),
        }])
        .unwrap();
    assert!(affected.is_empty());
    // Nor does a file whose name only starts as the observations' folder's.
    let affected = inc
        .apply([Change::AssetCreated {
            path: path("code/examples.observationsx"),
        }])
        .unwrap();
    assert!(affected.is_empty());
}

#[test]
fn a_change_to_a_sources_observations_reads_its_snippets_again() {
    let (mut inc, _) = code_project();
    let affected = inc
        .apply([Change::AssetCreated {
            path: path("code/examples.observations/default.toml"),
        }])
        .unwrap();
    assert_eq!(
        affected.recheck,
        set(&["index.md", "_shown.md", "guide.md", "other.md"])
    );
}

// -- A load that defers what only an update needs -----------------------------------

#[test]
fn a_deferred_load_updated_equals_a_full_load_updated_the_same_way() {
    let sources = [
        (
            "index.md",
            "---\ntitle: H\n---\n\n[a](a.md) [g](guide.md#start)\n",
        ),
        ("a.md", "---\ntitle: A\n---\n\n@include: _f.md\n"),
        (
            "guide.md",
            "---\ntitle: G\n---\n\n# Start\n\n@include: _f.md\n",
        ),
        ("_f.md", "Some prose.\n"),
    ];
    let spec = ModelSpec::base();
    let (mut full, world) = load(&spec, &sources);
    let model = spec.model();
    let layout = Layout::from_model(&model);
    let mut deferred = IncrementalProject::load_deferred(model, layout.clone(), world.fs(&layout));
    let dump = |inc: &IncrementalProject| incremental_support::dump(inc.snapshot().project());
    assert_eq!(dump(&deferred), dump(&full));
    assert_eq!(deferred.ids(), full.ids());
    let batches = [
        vec![edited("_f.md", "Different prose.\n")],
        vec![edited("guide.md", "---\ntitle: G\n---\n\n# Begin\n")],
        vec![created(
            "b.md",
            "---\ntitle: B\n---\n\n[g](guide.md#begin)\n",
        )],
        vec![deleted("a.md")],
    ];
    for batch in batches {
        let from_full = full.apply(batch.clone()).unwrap();
        let from_deferred = deferred.apply(batch).unwrap();
        assert_eq!(from_deferred, from_full);
        assert_eq!(dump(&deferred), dump(&full));
        assert_eq!(deferred.stats(), full.stats());
    }
}
