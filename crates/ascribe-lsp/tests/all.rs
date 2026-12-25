//! Every integration test of `ascribe-lsp` in one program. One program is
//! one link and one process, where a file per program was fourteen of each;
//! the tests themselves are the files in `all/`, unchanged, over the scripted
//! client in `support/`. To run one file's tests:
//! `cargo test -p ascribe-lsp --test all navigation::`. The filter is a
//! substring of a test's full name, so the `::` keeps it to that file.
//!
//! This file is a crate root, so it looks for its modules beside itself;
//! each test file names its own.

// `links.rs` panics on a link it can't make, as a test helper may.
#[allow(clippy::panic)]
#[path = "../../../tests/support/links.rs"]
mod links;
mod support;

#[path = "all/across.rs"]
mod across;
#[path = "all/addresses.rs"]
mod addresses;
#[path = "all/agent_prompt.rs"]
mod agent_prompt;
#[path = "all/baseline.rs"]
mod baseline;
#[path = "all/build_view.rs"]
mod build_view;
#[path = "all/context.rs"]
mod context;
#[path = "all/differential.rs"]
mod differential;
#[path = "all/edit.rs"]
mod edit;
#[path = "all/edit_examples.rs"]
mod edit_examples;
#[path = "all/examples.rs"]
mod examples;
#[path = "all/from.rs"]
mod from;
#[path = "all/glossary.rs"]
mod glossary;
#[path = "all/lines.rs"]
mod lines;
#[path = "all/memos.rs"]
mod memos;
#[path = "all/model_edits.rs"]
mod model_edits;
#[path = "all/nav_file.rs"]
mod nav_file;
#[path = "all/navigation.rs"]
mod navigation;
#[path = "all/new_page.rs"]
mod new_page;
#[path = "all/openapi.rs"]
mod openapi;
#[path = "all/page.rs"]
mod page;
#[path = "all/page_rows.rs"]
mod page_rows;
#[path = "all/pages_view.rs"]
mod pages_view;
#[path = "all/preview.rs"]
mod preview;
#[path = "all/prose.rs"]
mod prose;
#[path = "all/quick_fixes.rs"]
mod quick_fixes;
#[path = "all/references.rs"]
mod references;
#[path = "all/rename.rs"]
mod rename;
#[path = "all/review.rs"]
mod review;
#[path = "all/scenarios.rs"]
mod scenarios;
#[path = "all/search.rs"]
mod search;
#[path = "all/settings.rs"]
mod settings;
#[path = "all/shown.rs"]
mod shown;
#[path = "all/snippet_files.rs"]
mod snippet_files;
#[path = "all/snippets.rs"]
mod snippets;
#[path = "all/sourced_links.rs"]
mod sourced_links;
#[path = "all/table_links.rs"]
mod table_links;
#[path = "all/tokens.rs"]
mod tokens;
#[path = "all/type_hover.rs"]
mod type_hover;
