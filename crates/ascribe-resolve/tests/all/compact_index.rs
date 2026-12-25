//! The compact index of a build's docs, for a product's `AGENTS.md`
//! (`ascribe_resolve::llms::compact_index`): what it lists, the addresses it
//! gives, and how it stays under its size. `ascribe agents index` writing it
//! is the CLI's test, in `crates/ascribe-cli/tests/all/agents.rs`.

#![allow(clippy::expect_used)]

use ascribe_resolve::llms::{Addresses, COMPACT_INDEX_LIMIT, CompactIndex, compact_index};
use ascribe_resolve::{AstroRouter, pages};

use crate::build_support::project_with;

const MODEL: &str = "spec = \"0.1\"\n\
    [types.page]\n\
    [types.page.frontmatter]\ntitle = \"string\"\n\
    description = { type = \"string?\", role = \"description\" }\n\
    [consumer]\nsite = \"https://docs.example.com\"\nbase-path = \"/docs/\"\n";

const FILES: &[(&str, &str)] = &[
    (
        "index.md",
        "---\ntype: page\ntitle: Quill\ndescription: Everything about Quill.\n---\n",
    ),
    (
        "guides/install.md",
        "---\ntype: page\ntitle: Install Quill\ndescription: Install it and connect it.\n---\n",
    ),
    (
        "guides/upgrade.md",
        "---\ntype: page\ntitle: Upgrade Quill\ndescription: Move to a new release.\n---\n",
    ),
    (
        "guides/drafts.md",
        "---\ntype: page\ntitle: Drafts\nlisting: unlisted\n---\n",
    ),
    (
        "faq.md",
        "---\ntype: page\ntitle: FAQ\ndescription: Questions people ask.\nlisting: unquoted\n---\n",
    ),
];

/// The index of [`FILES`] under `model`, with `addresses` and `limit`.
fn index(model: &str, addresses: Addresses<'_>, limit: usize) -> CompactIndex {
    let project = project_with(model, FILES);
    let build = project.model().build("site").expect("the default build");
    let router = AstroRouter::from_consumer(&project.model().consumer);
    let resolved = project.resolve_build(build, &router);
    let records = pages::records(project.model(), &resolved.pages);
    let navigation = project.navigation();
    let share = navigation.share(&project, &resolved);
    compact_index(project.model(), build, &records, &share, addresses, limit)
}

fn paths(pages: &[ascribe_core::RelPath]) -> Vec<&str> {
    pages.iter().map(|p| p.as_str()).collect()
}

#[test]
fn it_lists_every_offered_page_grouped_as_llms_txt_is() {
    let agents = format!("{MODEL}agents = true\n");
    let index = index(&agents, Addresses::Published, COMPACT_INDEX_LIMIT);
    assert_eq!(
        index.text,
        "## Quill\n\n> Everything about Quill.\n\n\
         ### Start\n\n\
         - [Quill](https://docs.example.com/docs/index.md): Everything about Quill.\n\
         - [FAQ](https://docs.example.com/docs/faq.md): Questions people ask.\n\n\
         ### Guides\n\n\
         - [Install Quill](https://docs.example.com/docs/guides/install.md): Install it and connect it.\n\
         - [Upgrade Quill](https://docs.example.com/docs/guides/upgrade.md): Move to a new release.\n"
    );
    assert_eq!(
        paths(&index.listed),
        [
            "index.md",
            "faq.md",
            "guides/install.md",
            "guides/upgrade.md"
        ]
    );
    assert!(index.left_out.is_empty() && index.without_description.is_empty());
}

#[test]
fn without_markdown_versions_a_page_s_address_is_its_own() {
    let off = format!("{MODEL}agents = false\n");
    let index = index(&off, Addresses::Published, COMPACT_INDEX_LIMIT);
    assert!(
        index
            .text
            .contains("- [Install Quill](https://docs.example.com/docs/guides/install/): "),
        "{}",
        index.text
    );
}

#[test]
fn with_a_folder_each_address_is_a_path_in_it() {
    for (folder, address) in [
        ("docs", "docs/guides/install.md"),
        ("../pages/", "../pages/guides/install.md"),
        (".", "guides/install.md"),
        ("my docs", "<my docs/guides/install.md>"),
    ] {
        let index = index(MODEL, Addresses::Copies(folder), COMPACT_INDEX_LIMIT);
        assert!(
            index
                .text
                .contains(&format!("- [Install Quill]({address}): ")),
            "{folder:?}:\n{}",
            index.text
        );
    }
}

/// Six pages in `guides/`, each with a description of 200 characters.
fn long_files() -> Vec<(String, String)> {
    (1..=6)
        .map(|n| {
            let description = format!("Step {n}. {}", "Read it. ".repeat(22));
            (
                format!("guides/step-{n}.md"),
                format!("---\ntype: page\ntitle: Step {n}\ndescription: {description}\n---\n"),
            )
        })
        .collect()
}

/// The index of [`long_files`] under `model`, with `addresses` and `limit`.
fn long_index(model: &str, addresses: Addresses<'_>, limit: usize) -> CompactIndex {
    let files = long_files();
    let files: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let project = project_with(model, &files);
    let build = project.model().build("site").expect("the default build");
    let router = AstroRouter::from_consumer(&project.model().consumer);
    let resolved = project.resolve_build(build, &router);
    let records = pages::records(project.model(), &resolved.pages);
    let navigation = project.navigation();
    let share = navigation.share(&project, &resolved);
    compact_index(project.model(), build, &records, &share, addresses, limit)
}

#[test]
fn with_sources_each_address_is_a_page_s_file() {
    for (folder, address) in [
        ("docs", "docs/guides/install.md"),
        ("../docs/", "../docs/guides/install.md"),
        (".", "guides/install.md"),
    ] {
        let index = index(MODEL, Addresses::Sources(folder), COMPACT_INDEX_LIMIT);
        assert!(
            index
                .text
                .contains(&format!("- [Install Quill]({address}): ")),
            "{folder:?}:\n{}",
            index.text
        );
        assert!(index.text.contains("- [Quill](") && index.text.starts_with("## Quill\n"));
    }
}

#[test]
fn without_a_page_at_the_base_path_or_a_site_the_heading_is_the_project_s_name_or_documentation() {
    let model = MODEL.replace(
        "[consumer]\nsite = \"https://docs.example.com\"\nbase-path = \"/docs/\"\n",
        "",
    );
    for addresses in [Addresses::Published, Addresses::Sources("docs")] {
        let index = long_index(&model, addresses, COMPACT_INDEX_LIMIT);
        assert!(
            index.text.starts_with("## Documentation\n\n> Every page"),
            "{addresses:?}:\n{}",
            index.text
        );
    }
    // With `[project] name`, the project's name.
    let named = model.replacen(
        "spec = \"0.1\"\n",
        "spec = \"0.1\"\n[project]\nname = \"Field handbook\"\n",
        1,
    );
    for addresses in [Addresses::Published, Addresses::Sources("docs")] {
        let index = long_index(&named, addresses, COMPACT_INDEX_LIMIT);
        assert!(
            index.text.starts_with("## Field handbook\n\n> Every page"),
            "{addresses:?}:\n{}",
            index.text
        );
    }
    // With a site, its host.
    let index = long_index(MODEL, Addresses::Published, COMPACT_INDEX_LIMIT);
    assert!(
        index.text.starts_with("## docs.example.com\n"),
        "{}",
        index.text
    );
}

#[test]
fn without_a_page_at_the_base_path_the_summary_says_what_the_links_lead_to() {
    let on = format!("{MODEL}agents = true\n");
    let off = format!("{MODEL}agents = false\n");
    let markdown = "> Every page of this documentation, each linked to its Markdown version.\n";
    let page = "> Every page of this documentation, each linked to its page.\n";
    let sources = "> Every page of this documentation, each linked to its source file.\n";
    for (model, addresses, summary) in [
        (&on, Addresses::Published, markdown),
        (&off, Addresses::Published, page),
        (&off, Addresses::Copies("docs"), markdown),
        (&off, Addresses::Sources("docs"), sources),
    ] {
        let index = long_index(model, addresses, COMPACT_INDEX_LIMIT);
        assert!(
            index.text.contains(summary),
            "{addresses:?}:\n{}",
            index.text
        );
    }
}

#[test]
fn descriptions_are_left_out_from_the_last_page_back_before_any_page() {
    let off = format!("{MODEL}agents = false\n");
    let whole = long_index(&off, Addresses::Published, COMPACT_INDEX_LIMIT)
        .text
        .len();
    // Room for all but about two descriptions, and the sentence saying so.
    let limit = whole - 300;
    let index = long_index(&off, Addresses::Published, limit);
    assert!(index.text.len() <= limit, "{}", index.text);
    assert!(index.left_out.is_empty(), "{}", index.text);
    assert_eq!(
        paths(&index.without_description),
        ["guides/step-5.md", "guides/step-6.md"],
        "{}",
        index.text
    );
    assert!(
        index.text.ends_with(&format!(
            "- [Step 6](https://docs.example.com/docs/guides/step-6/)\n\n\
             This index leaves out the descriptions of 2 pages, to stay under {limit} bytes.\n"
        )),
        "{}",
        index.text
    );
}

#[test]
fn pages_are_left_out_from_the_last_back_and_the_index_says_where_they_are() {
    let agents = format!("{MODEL}agents = true\n");
    let index = long_index(&agents, Addresses::Published, 500);
    assert!(index.text.len() <= 500, "{}", index.text);
    assert!(index.without_description.len() == index.listed.len());
    assert_eq!(
        index.listed.len() + index.left_out.len(),
        6,
        "every offered page is listed or left out"
    );
    assert_eq!(
        index.left_out.last().map(|p| p.as_str()),
        Some("guides/step-6.md")
    );
    assert!(
        index.text.contains(&format!(
            "This index leaves out {} pages, and the descriptions of the rest, to stay under 500 bytes. \
             [llms.txt](https://docs.example.com/docs/llms.txt) has every page.",
            index.left_out.len()
        )),
        "{}",
        index.text
    );
    let folder = long_index(&agents, Addresses::Copies("docs"), 350);
    assert!(
        folder.text.contains("`docs/` has every page."),
        "{}",
        folder.text
    );
}
