//! The diagnostics reference, `docs/content/checks/diagnostics.md` and its
//! pages in `docs/content/checks/diagnostics/`, includes fragments
//! generated from the diagnostics registry, in
//! `docs/content/_generated/diagnostics-*.md`. This test renders them and
//! fails when one is out of date; run it with `ASCRIBE_BLESS=1` to rewrite
//! them.
//!
//! The `ascribe.toml` reference's tables of keys are fragments there too,
//! `docs/content/_generated/content-model-*.md`, generated from the registry
//! of its keys, `crates/ascribe-model/settings.toml`.
//!
//! It also checks the docs' phrases whose values come from another file, such
//! as the version, against that file, and that the `ascribe.toml` reference
//! and its contract share their text only through fragments, and that no
//! mark in the docs names a release of Ascribe before 1.0 (decision #973).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;

use ascribe_check::registry::AREAS;
use ascribe_conformance::registry::{Next, placeholders};
use ascribe_conformance::{DiagnosticsRegistry, Entry, Level, Severity, Suite};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

const BLESS: &str = "ASCRIBE_BLESS=1 cargo test -p ascribe-conformance --test docs";

/// The evidence an agent prompt can carry: what an entry's `evidence` may
/// name, from the checks' own lists: what an issue carries, and what a
/// prompt gathers.
fn evidence_names() -> Vec<&'static str> {
    ascribe_check::EVIDENCE
        .iter()
        .map(|(name, _, _)| *name)
        .chain(ascribe_check::GATHERED_EVIDENCE.iter().copied())
        .collect()
}

/// The tables of `[checks]` that aren't a check's: the tools' settings. No
/// diagnostic can have their names.
const CHECK_TOOLS: &[&str] = &["vale", "links"];

/// No check ships without its next step: every diagnostic has a
/// kind of next step, a `fix` paragraph, an entry in the reference, a
/// section of the directive or `ascribe.toml` reference to send its reader on
/// to, and the list of what its prompt carries. A `review` diagnostic can be
/// acknowledged and set in `[checks]`, so it's configurable. That every `fix`
/// diagnostic has a fix in the code is tested with the quick fixes, in
/// `crates/ascribe-lsp/tests/all/quick_fixes.rs`.
#[test]
fn every_diagnostic_has_its_next_step() {
    let registry = DiagnosticsRegistry::load(&Suite::bundled().diagnostics_path()).unwrap();
    let pages = Pages::load();
    let reference = render(&registry, &pages)
        .into_iter()
        .map(|(_, text)| text)
        .collect::<String>();
    let mut wrong = Vec::new();
    for e in &registry.entries {
        if CHECK_TOOLS.contains(&e.slug.as_str()) {
            wrong.push(format!("{}: `[checks.{}]` is for a tool", e.code, e.slug));
        }
        match &e.reference {
            None => wrong.push(format!("{}: no `reference`", e.code)),
            Some(section) if !pages.sections.contains_key(section) => wrong.push(format!(
                "{}: `reference` is `{section}`, which isn't a heading of {}",
                e.code,
                REFERENCES
                    .map(|(name, _)| format!("{name}.md"))
                    .join(" or ")
            )),
            Some(_) => {}
        }
        if e.fix.as_deref().is_none_or(str::is_empty) {
            wrong.push(format!("{}: no `fix`", e.code));
        }
        if !reference.contains(&format!("### {} `{}`", e.code, e.slug)) {
            wrong.push(format!("{}: no entry in the reference", e.code));
        }
        let review = e.next == Some(Next::Review);
        match (&e.place, review) {
            (None, true) => wrong.push(format!(
                "{}: a `review` diagnostic says where it's acknowledged, with `place`",
                e.code
            )),
            (Some(_), false) => wrong.push(format!(
                "{}: only a `review` diagnostic has a `place`",
                e.code
            )),
            (Some(place), true) if place_words(place).is_none() => wrong.push(format!(
                "{}: `place` is `page`, `block`, or `entry`, not `{place}`",
                e.code
            )),
            _ => {}
        }
        match e.next {
            None => wrong.push(format!("{}: no `next`", e.code)),
            Some(Next::Review) if !e.configurable => {
                wrong.push(format!(
                    "{}: a `review` diagnostic must be configurable",
                    e.code
                ));
            }
            Some(_) => {}
        }
        match &e.evidence {
            None => wrong.push(format!("{}: no `evidence` (it may be empty)", e.code)),
            Some(list) => {
                for name in list {
                    if !evidence_names().contains(&name.as_str()) {
                        wrong.push(format!("{}: unknown evidence `{name}`", e.code));
                    }
                }
                let values = std::iter::once(&e.message)
                    .chain(e.messages.values())
                    .any(|m| placeholders(m).is_ok_and(|p| p.contains(&"values")));
                if list.iter().any(|n| n == "allowed-values") && !values {
                    wrong.push(format!(
                        "{}: `allowed-values` needs a `{{values}}` placeholder",
                        e.code
                    ));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn the_diagnostics_reference_is_current() {
    let registry = DiagnosticsRegistry::load(&Suite::bundled().diagnostics_path()).unwrap();
    let fragments = render(&registry, &Pages::load());
    check_fragments("diagnostics-", &fragments);
    for (name, _) in &fragments {
        let page = match DIAGNOSTICS_PAGES
            .iter()
            .find(|(_, fragment)| fragment == name)
        {
            Some((page, _)) => format!("checks/diagnostics/{page}.md"),
            None => "checks/diagnostics.md".to_owned(),
        };
        let depth = "../".repeat(page.matches('/').count());
        assert!(
            read(&format!("docs/content/{page}"))
                .contains(&format!("@include: {depth}_generated/{name}\n")),
            "docs/content/{page} doesn't include _generated/{name}"
        );
    }
    // Each diagnostic's section has a summary, for a product's help.
    let missing: Vec<&str> = fragments
        .iter()
        .flat_map(|(_, text)| text.split("\n### ").skip(1))
        .filter(|entry| entry_summary(entry).is_none())
        .map(|entry| entry.lines().next().unwrap_or_default())
        .collect();
    assert!(missing.is_empty(), "no @summary: {missing:?}");
    // And one a product can show: under `summary-long`'s limit, counted
    // without the code spans' backticks, which the plain text drops.
    let long: Vec<&str> = fragments
        .iter()
        .flat_map(|(_, text)| text.split("\n### ").skip(1))
        .filter(|entry| {
            entry_summary(entry)
                .is_some_and(|s| s.replace(['`', '\\', '*'], "").chars().count() >= 300)
        })
        .map(|entry| entry.lines().next().unwrap_or_default())
        .collect();
    assert!(
        long.is_empty(),
        "a summary of 300 characters or more; give the entry a shorter `summary`: {long:?}"
    );
}

/// An entry's summary, as the generator writes it: the text of its
/// `@summary:` line, or the paragraph a bare `@summary` marks, the next line.
fn entry_summary(entry: &str) -> Option<&str> {
    let mut lines = entry.lines();
    while let Some(line) = lines.next() {
        if let Some(text) = line.strip_prefix("@summary: ") {
            return Some(text);
        }
        if line == "@summary" {
            return lines.next();
        }
    }
    None
}

/// The `ascribe.toml` format contract's validation rules, §25, by section:
/// each section's table, a fragment in `docs/content/_generated/`, and the
/// groups of loader rules (the registry's `group`) it lists, in code order.
const VALIDATION_TABLES: &[(&str, &[&str])] = &[
    ("validation-file.md", &["file"]),
    ("validation-project.md", &["project"]),
    ("validation-content-types.md", &["content-types"]),
    ("validation-names.md", &["names"]),
    ("validation-releases-phrases.md", &["releases", "phrases"]),
    ("validation-widgets.md", &["widgets"]),
    ("validation-consumer.md", &["consumer"]),
    ("validation-sources.md", &["sources"]),
    ("validation-checks.md", &["checks"]),
    ("validation-crawlers.md", &["crawlers"]),
    ("validation-listing.md", &["listing"]),
    ("validation-apis.md", &["apis"]),
    ("validation-search.md", &["search"]),
];

/// The page of the contract with the validation rules.
const VALIDATION_PAGE: &str = "docs/content/contracts/content-model/validation.md";

/// The contract's tables of validation rules are generated from the
/// registry: every loader rule is in one, with its `rule` and every message
/// it can report, each table is current, and the page includes each, and
/// lists no rule by hand.
#[test]
fn the_validation_rules_are_current() {
    let registry = DiagnosticsRegistry::load(&Suite::bundled().diagnostics_path()).unwrap();
    let rules: Vec<&Entry> = registry.entries.iter().filter(|e| is_model(e)).collect();
    let unlisted: Vec<&str> = rules
        .iter()
        .filter(|e| {
            !VALIDATION_TABLES
                .iter()
                .any(|(_, groups)| groups.contains(&model_group(e)))
        })
        .map(|e| e.slug.as_str())
        .collect();
    assert!(
        unlisted.is_empty(),
        "loader rules whose group no table of VALIDATION_TABLES lists: {unlisted:?}"
    );
    for (group, _) in RULE_GROUPS {
        assert!(
            VALIDATION_TABLES
                .iter()
                .any(|(_, groups)| groups.contains(group)),
            "the group {group} is in no table of VALIDATION_TABLES"
        );
    }
    let fragments: Vec<(String, String)> = VALIDATION_TABLES
        .iter()
        .map(|(name, groups)| {
            let listed: Vec<&Entry> = rules
                .iter()
                .copied()
                .filter(|e| groups.contains(&model_group(e)))
                .collect();
            assert!(!listed.is_empty(), "{name} lists no rule: remove it");
            ((*name).to_owned(), validation_table(&listed))
        })
        .collect();
    check_fragments("validation-", &fragments);
    let page = read(VALIDATION_PAGE);
    for (name, _) in VALIDATION_TABLES {
        assert!(
            page.contains(&format!("@include: ../../_generated/{name}\n")),
            "{VALIDATION_PAGE} doesn't include _generated/{name}"
        );
    }
    let by_hand: Vec<&str> = page
        .lines()
        .filter(|line| line.starts_with("| `model-"))
        .collect();
    assert!(
        by_hand.is_empty(),
        "{VALIDATION_PAGE} lists rules by hand; they're generated from the registry's `rule`: {by_hand:?}"
    );
}

/// A table of validation rules: each rule's slug, marked when it's a
/// warning, the rule, and its messages, the main one first.
fn validation_table(rules: &[&Entry]) -> String {
    let mut out = format!("{HEADER}| Slug | Rule | Message |\n|---|---|---|\n");
    for entry in rules {
        let warning = match entry.severity {
            Severity::Error => "",
            Severity::Warning => " (**warning**)",
            Severity::Advice => " (**advice**)",
        };
        let rule = entry
            .rule
            .as_deref()
            .unwrap_or_else(|| panic!("{} has no `rule`", entry.slug));
        let messages: Vec<String> = std::iter::once(&entry.message)
            .chain(entry.messages.values())
            .map(|m| format!("`` {} ``", message(m)))
            .collect();
        let _ = writeln!(
            out,
            "| `{}`{warning} | {} | {} |",
            entry.slug,
            cell(&escape_braces(rule)),
            cell(&messages.join("<br>")),
        );
    }
    out
}

/// Text for a table's cell, its `|` escaped.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

/// The pages of the diagnostics reference, in `docs/content/checks/diagnostics/`,
/// each with the fragment it lists the diagnostics of. The reference's own page has
/// the index.
const DIAGNOSTICS_PAGES: [(&str, &str); 9] = [
    ("directives", "diagnostics-directives.md"),
    ("pages", "diagnostics-pages.md"),
    ("sources", "diagnostics-sources.md"),
    ("project-files", "diagnostics-project-files.md"),
    ("content-model", "diagnostics-content-model.md"),
    (
        "content-model-builds",
        "diagnostics-content-model-builds.md",
    ),
    ("content-checks", "diagnostics-content-checks.md"),
    ("project-checks", "diagnostics-project-checks.md"),
    ("output-checks", "diagnostics-output-checks.md"),
];

/// The first construct of the source-file diagnostics listed on the `pages`
/// page; those before it are on the `directives` page.
const FIRST_ON_PAGES: &str = "Links";

/// The first construct of the source-file diagnostics listed on the
/// `sources` page; those from `FIRST_ON_PAGES` to it are on the `pages` page.
const FIRST_ON_SOURCES: &str = "Files";

/// The first construct of the source-file diagnostics listed on the
/// `project-files` page; those from `FIRST_ON_SOURCES` to it are on the
/// `sources` page.
const FIRST_ON_PROJECT_FILES: &str = "Addresses file";

/// The first rule group of the content model listed on the
/// `content-model-builds` page; those before it are on the `content-model` page.
const FIRST_ON_CONTENT_MODEL_BUILDS: &str = "releases";

/// The first area of the content checks listed on the `project-checks` page;
/// those before it are on the `content-checks` page.
const FIRST_ON_PROJECT_CHECKS: &str = "project";

/// The first area of the content checks listed on the `output-checks` page;
/// those from `FIRST_ON_PROJECT_CHECKS` to it are on the `project-checks`
/// page.
const FIRST_ON_OUTPUT_CHECKS: &str = "outputs";

/// Each phrase in `docs/ascribe.toml` whose value is also in another file
/// has the value that file has. The `version` phrase is `[releases.ascribe]`'s
/// current line, so the line is what's compared.
#[test]
fn the_docs_phrases_match_their_sources() {
    let text = read("docs/ascribe.toml");
    let docs: toml::Table = text.parse().unwrap();
    assert!(
        docs["phrases"]["version"].get("line").is_some(),
        "the phrase `version` in docs/ascribe.toml is a line, `{{ line = \"ascribe\" }}`"
    );
    let model = ascribe_model::load_str(&text, ascribe_core::FileId::new(0)).unwrap();
    let phrase = |key: &str| {
        model
            .phrases
            .iter()
            .find(|p| p.key == key)
            .map(|p| p.value.clone())
            .unwrap()
    };
    let mut wrong = Vec::new();
    let mut compare = |key: &str, file: &str, value: &str| {
        if phrase(key) != value {
            wrong.push(format!(
                "the phrase `{key}` is \"{}\" in docs/ascribe.toml, but \"{value}\" in {file}",
                phrase(key)
            ));
        }
    };

    // The version: the workspace's, and every package's.
    let cargo: toml::Table = read("Cargo.toml").parse().unwrap();
    let version = cargo["workspace"]["package"]["version"].as_str().unwrap();
    compare("version", "Cargo.toml", version);
    let mut packages: Vec<String> = std::fs::read_dir(repo().join("packages"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| {
            repo()
                .join("packages")
                .join(name)
                .join("package.json")
                .is_file()
        })
        .collect();
    packages.sort();
    for name in packages {
        let file = format!("packages/{name}/package.json");
        let manifest = package(&file);
        // A private package that has no version, as `@ascribed/archive`,
        // which only the binary carries, isn't released.
        if manifest["private"].as_bool() == Some(true) && manifest.get("version").is_none() {
            continue;
        }
        compare("version", &file, manifest["version"].as_str().unwrap());
    }

    // The least Node.js and VS Code versions, as their ranges' lower bounds.
    let cli = package("packages/cli/package.json");
    let node = cli["engines"]["node"].as_str().unwrap();
    compare("node", "packages/cli/package.json", &lower_bound(node));
    let vscode = package("packages/vscode/package.json");
    let editor = vscode["engines"]["vscode"].as_str().unwrap();
    compare(
        "vscode",
        "packages/vscode/package.json",
        &lower_bound(editor),
    );

    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Before 1.0, the docs don't say which release a feature arrived in
/// (decision #973): a mark for `ascribe` in `docs/content/` is `planned`, for
/// what `main` has and no release does, or a lifecycle state, as `ascribe
/// deprecated`, never a released version or a bare `ascribe`. Every reader is
/// on the live line, so "since 0.4.4" tells them nothing.
#[test]
fn the_docs_name_no_released_version_before_1_0() {
    let docs: toml::Table = read("docs/ascribe.toml").parse().unwrap();
    let live = docs["releases"]["ascribe"]["live"][0].as_str().unwrap();
    assert!(
        live.starts_with("0."),
        "Ascribe's live line is {live}: revisit decision #973 \
         (project-docs/decisions/973-no-release-marks-before-1-0.md), which holds only before 1.0, \
         and this test with it"
    );
    let mut files = Vec::new();
    markdown_files(&repo().join("docs/content"), &mut files);
    let mut wrong = Vec::new();
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        let shown = path.strip_prefix(repo()).unwrap().display().to_string();
        for (line, spec) in availability_specs(&text) {
            let Ok(parsed) = ascribe_core::availability::parse_availability(&spec, 0) else {
                continue;
            };
            let says_something = |entry: &ascribe_core::availability::Entry| {
                use ascribe_core::availability::{Detail, PLANNED};
                match &entry.detail {
                    Detail::None => false,
                    Detail::State {
                        state,
                        version: None,
                    } => state.text != "ga",
                    Detail::Version(v)
                    | Detail::State {
                        version: Some(v), ..
                    } => v.text == PLANNED,
                    Detail::History(steps) => {
                        steps.last().is_some_and(|s| s.version.text == PLANNED)
                    }
                }
            };
            if parsed
                .entries
                .iter()
                .any(|e| e.target.text == "ascribe" && !says_something(e))
            {
                wrong.push(format!("{shown}:{line}: {spec}"));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "before 1.0, a docs mark for `ascribe` is `ascribe planned` or names a lifecycle state, \
         never a released version or a bare `ascribe` (decision #973): remove the mark, or, for \
         one with a state, its version, as `ascribe preview 0.2.0` becomes `ascribe preview`. A \
         generated table's mark comes from crates/ascribe-cli/src/docs.rs, \
         crates/ascribe-cli/src/docs/builtins.rs, or packages/vscode/test/unit/docs.test.ts:\n{}",
        wrong.join("\n")
    );
}

/// The same decision in prose: a page doesn't say "until this release", "for a
/// release", or "since ascribe 0.4.0" either, since every reader is on the live
/// line and the sentence goes false at the next release. Code spans, fenced
/// blocks, and the generated pages are left out: a page about versions shows
/// `ascribe 0.1.1` as an example of a mark.
#[test]
fn the_docs_name_no_release_in_prose_before_1_0() {
    const PHRASES: &[&str] = &[
        "until this release",
        "until the next release",
        "kept for a release",
        "for one more release",
        "since ascribe 0.",
        "in ascribe 0.",
        "started in 0.",
    ];
    let mut files = Vec::new();
    markdown_files(&repo().join("docs/content"), &mut files);
    let mut wrong = Vec::new();
    for path in files {
        let shown = path.strip_prefix(repo()).unwrap().display().to_string();
        if shown.starts_with("docs/content/_generated/") {
            // Generated from help text and the settings registry, which quote
            // a mark ("ascribe 0.4.0") as an example of one.
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let mut fenced = false;
        for (i, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
                continue;
            }
            if fenced {
                continue;
            }
            let prose = without_code_spans(line).to_ascii_lowercase();
            for phrase in PHRASES {
                if prose.contains(phrase) {
                    wrong.push(format!(
                        "{shown}:{}: \"{phrase}\" in: {}",
                        i + 1,
                        line.trim()
                    ));
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "before 1.0, a docs page names no release in prose (decision #973): say what holds now \
         (\"the old name still works\"), not since when or for how long:\n{}",
        wrong.join("\n")
    );
}

/// `line` with each `code span` removed, so a mark shown as an example isn't
/// read as prose.
fn without_code_spans(line: &str) -> String {
    let mut out = String::new();
    let mut in_code = false;
    for c in line.chars() {
        if c == '`' {
            in_code = !in_code;
        } else if !in_code {
            out.push(c);
        }
    }
    out
}

/// Every Markdown file under `dir`, at any depth.
fn markdown_files(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            markdown_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            out.push(path);
        }
    }
}

/// The availability specs a page writes, each with its line: an `@available`
/// line, the frontmatter's `available`, and an `{available=…}` attribute,
/// outside code blocks and code spans.
fn availability_specs(text: &str) -> Vec<(usize, String)> {
    let mut specs = Vec::new();
    let mut fence: Option<String> = None;
    let mut frontmatter = text.starts_with("---\n");
    for (i, line) in text.lines().enumerate() {
        let number = i + 1;
        if frontmatter {
            if i > 0 && line == "---" {
                frontmatter = false;
            } else if let Some(value) = line.strip_prefix("available:") {
                specs.push((number, value.trim().trim_matches('"').to_owned()));
            }
            continue;
        }
        let trimmed = line.trim_start();
        if let Some(open) = &fence {
            if trimmed.starts_with(open.as_str()) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = ["```", "~~~"].into_iter().find(|f| trimmed.starts_with(f)) {
            fence = Some(open.to_owned());
            continue;
        }
        if let Some(spec) = trimmed.strip_prefix("@available:") {
            specs.push((number, spec.trim().to_owned()));
        }
        // An attribute, outside code spans: every other run between
        // backticks is code.
        for (j, part) in line.split('`').enumerate() {
            if j % 2 == 1 {
                continue;
            }
            let mut rest = part;
            while let Some(at) = rest.find("available=") {
                rest = &rest[at + "available=".len()..];
                let value = match rest.strip_prefix('"') {
                    Some(quoted) => quoted.split('"').next().unwrap_or(""),
                    None => rest
                        .split(|c: char| c == '}' || c == ',' || c.is_whitespace())
                        .next()
                        .unwrap_or(""),
                };
                specs.push((number, value.to_owned()));
            }
        }
    }
    specs
}

/// A page, from the repository's root, and its parts: the pages in the folder
/// of its name, as `contracts/content-model.md` has `contracts/content-model/`,
/// or, for a folder's `index.md`, the folder's other pages.
fn with_parts(page: &str) -> Vec<String> {
    let folder = page
        .strip_suffix("/index.md")
        .unwrap_or_else(|| page.trim_end_matches(".md"));
    let mut more: Vec<String> = std::fs::read_dir(repo().join(folder))
        .map(|dir| {
            dir.map(|e| format!("{folder}/{}", e.unwrap().file_name().to_string_lossy()))
                .filter(|f| f.ends_with(".md") && f != page)
                .collect()
        })
        .unwrap_or_default();
    more.sort();
    std::iter::once(page.to_owned()).chain(more).collect()
}

/// The `ascribe.toml` reference and its contract, each a page and its parts,
/// from the repository's root.
fn content_model_pages() -> (Vec<String>, Vec<String>) {
    (
        with_parts("docs/content/content-model/index.md"),
        with_parts("docs/content/contracts/content-model.md"),
    )
}

/// The sentences of a page's own prose, lowercased, with each link's
/// destination left out: not its headings, includes, directives, code
/// blocks, tables, or contents list. A sentence ends at `.`, `:`, or `;`
/// and a space, and one under five words is too short to be a second home.
fn sentences(path: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut fenced = false;
    for line in read(path).lines() {
        let line = line.trim();
        if line.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        let contents = line
            .split_once(". [")
            .is_some_and(|(n, _)| n.chars().all(|c| c.is_ascii_digit()));
        if fenced
            || contents
            || line.is_empty()
            || line == "---"
            || line.starts_with(['#', '@', '|'])
        {
            continue;
        }
        let mut text = String::new();
        let mut rest = line;
        while let Some(at) = rest.find("](") {
            text.push_str(&rest[..at]);
            rest = rest[at + 2..]
                .split_once(')')
                .map_or("", |(_, after)| after);
        }
        text.push_str(rest);
        let text = text.replace('[', "").to_lowercase();
        let mut sentence = String::new();
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            sentence.push(c);
            if matches!(c, '.' | ':' | ';') && chars.peek() == Some(&' ') {
                out.push(std::mem::take(&mut sentence));
            }
        }
        out.push(sentence);
    }
    out.into_iter()
        .map(|s| s.trim_matches([' ', '-', '*']).to_owned())
        .filter(|s| s.split_whitespace().count() >= 5)
        .collect()
}

/// The `ascribe.toml` reference explains, and its contract states the rules
/// (decision #689a), so what both say alike is a fragment in
/// `docs/content/_fragments/content-model/` that each includes, and no
/// sentence of one page's own prose is in the other's.
#[test]
fn the_content_model_pages_share_text_only_through_fragments() {
    let (reference, contract) = content_model_pages();
    let contract: Vec<String> = contract.iter().flat_map(|page| sentences(page)).collect();
    let mut twice: Vec<String> = reference
        .iter()
        .flat_map(|page| sentences(page))
        .filter(|sentence| contract.contains(sentence))
        .collect();
    twice.dedup();
    assert!(
        twice.is_empty(),
        "say it in the page it belongs to, the rule with MUST in the contract and the reason in \
         the reference, or move what both say alike into a fragment in \
         docs/content/_fragments/content-model/:\n\n{}",
        twice.join("\n")
    );
}

/// The `ascribe.toml` reference and the fragments it shares with its
/// contract say no `MUST`, `SHOULD`, or `MAY`: the contract states the rules
/// with them (decision #689a).
#[test]
fn the_content_model_reference_says_no_must() {
    let (reference, _) = content_model_pages();
    let fragments = std::fs::read_dir(repo().join(CONTENT_MODEL_DIRS[1]))
        .unwrap()
        .map(|e| {
            format!(
                "{}/{}",
                CONTENT_MODEL_DIRS[1],
                e.unwrap().file_name().to_string_lossy()
            )
        });
    let mut found = Vec::new();
    for path in reference.into_iter().chain(fragments) {
        for (n, line) in read(&path).lines().enumerate() {
            let words = line.split(|c: char| !c.is_ascii_alphabetic());
            if words
                .into_iter()
                .any(|w| ["MUST", "SHOULD", "MAY"].contains(&w))
            {
                found.push(format!("{path}:{}: {line}", n + 1));
            }
        }
    }
    assert!(
        found.is_empty(),
        "say these in the contract, docs/content/contracts/content-model/, and in plain words \
         here:\n{}",
        found.join("\n")
    );
}

fn read(path: &str) -> String {
    std::fs::read_to_string(repo().join(path)).unwrap()
}

fn package(path: &str) -> serde_json::Value {
    serde_json::from_str(&read(path)).unwrap()
}

/// A version range's lower bound as the docs write it: `>=24` is `24`, and
/// `^1.138.0` is `1.138`.
fn lower_bound(range: &str) -> String {
    let version = range.trim_start_matches(['^', '~', '>', '=']).trim();
    version.strip_suffix(".0").unwrap_or(version).to_owned()
}

/// Compares each fragment with its file in `docs/content/_generated/`, or,
/// with `ASCRIBE_BLESS`, writes it. A file there whose name starts with
/// `prefix` and that isn't one of `fragments` is left over from something
/// that no longer exists: it fails the test, and blessing removes it.
fn check_fragments(prefix: &str, fragments: &[(String, String)]) {
    let dir = repo().join("docs/content/_generated");
    let bless = std::env::var_os("ASCRIBE_BLESS").is_some();
    if bless {
        std::fs::create_dir_all(&dir).unwrap();
    }
    let mut stale = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name().to_string_lossy().into_owned();
        if name.starts_with(prefix) && !fragments.iter().any(|(n, _)| *n == name) {
            if bless {
                std::fs::remove_file(dir.join(&name)).unwrap();
            } else {
                stale.push(name);
            }
        }
    }
    for (name, text) in fragments {
        let path = dir.join(name);
        if bless {
            std::fs::write(&path, text).unwrap();
            continue;
        }
        let current = std::fs::read_to_string(&path).unwrap_or_default();
        if current != *text {
            stale.push(name.clone());
        }
    }
    assert!(
        stale.is_empty(),
        "out of date in docs/content/_generated/: {}. Run `{BLESS}`",
        stale.join(", ")
    );
}

/// The `ascribe.toml` reference's table of the crawlers Ascribe knows, by
/// purpose, `docs/content/_generated/crawlers.md`, from the data file the
/// binary carries.
#[test]
fn the_crawlers_table_is_current() {
    let mut text = String::from(
        "@memo: Generated from crates/ascribe-model/data/crawlers.toml by \
         tests/conformance/tests/docs.rs; edit the data, then run \
         `ASCRIBE_BLESS=1 cargo test -p ascribe-conformance --test docs` to rewrite it.\n\
         | Purpose | Token | Operator | What the operator says of `robots.txt` | Read |\n\
         |---|---|---|---|---|\n",
    );
    for purpose in ascribe_model::Purpose::ALL {
        for c in ascribe_model::known_crawlers()
            .iter()
            .filter(|c| c.purpose == Some(purpose))
        {
            let robots = match c.robots.as_str() {
                "follows" => "Follows it",
                _ => "May not follow it",
            };
            let note = c.note.as_deref().map_or(String::new(), |n| format!(" {n}"));
            writeln!(
                text,
                "| `{}` | `{}` | {} | {robots}.{note} | [{}]({}) |",
                purpose.name(),
                c.token,
                c.operator,
                c.read,
                c.source
            )
            .unwrap();
        }
    }
    check_fragments("crawlers", &[("crawlers.md".to_owned(), text)]);
}

/// A table of the `ascribe.toml` reference, `docs/content/_generated/<name>`,
/// generated from the registry of its keys, `crates/ascribe-model/settings.toml`.
struct SettingsTable {
    /// The fragment's file name.
    name: &'static str,
    /// The page that includes it, from `docs/content/`.
    page: &'static str,
    /// The registry's table whose keys are the rows.
    table: &'static str,
    /// The keys, when the table shows only some, in the registry's order.
    keys: &'static [&'static str],
    /// Whether each row says the release that added its key. A row doesn't
    /// where its section's heading says it.
    releases: bool,
}

impl SettingsTable {
    /// Whether `setting` is one of the table's rows.
    fn has(&self, setting: &ascribe_model::settings::Setting) -> bool {
        setting.table == self.table
            && (self.keys.is_empty() || self.keys.contains(&setting.key.as_str()))
    }
}

/// The folders of the `ascribe.toml` reference's text, from the repository's
/// root: its pages, and the fragments it shares with its contract.
const CONTENT_MODEL_DIRS: [&str; 2] = [
    "docs/content/content-model",
    "docs/content/_fragments/content-model",
];

/// The `ascribe.toml` reference's `Key | Type | Default | Description`
/// tables, each written from the registry.
const SETTINGS_TABLES: &[SettingsTable] = &[
    SettingsTable {
        name: "content-model-spec.md",
        page: "_fragments/content-model/spec.md",
        table: "",
        keys: &["spec"],
        releases: false,
    },
    SettingsTable {
        name: "content-model-from.md",
        page: "_fragments/content-model/from.md",
        table: "from.<path>",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-project.md",
        page: "content-model/index.md",
        table: "project",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-frontmatter.md",
        page: "_fragments/content-model/types.md",
        table: "",
        keys: &["frontmatter"],
        releases: false,
    },
    SettingsTable {
        name: "content-model-types.md",
        page: "_fragments/content-model/types.md",
        table: "types.<name>",
        keys: &[],
        releases: true,
    },
    SettingsTable {
        name: "content-model-fragments.md",
        page: "_fragments/content-model/types-frontmatter-and-fragments.md",
        table: "fragments",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-fields.md",
        page: "content-model/types.md",
        table: ascribe_model::settings::FIELD_TABLE,
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-dimensions.md",
        page: "_fragments/content-model/dimensions.md",
        table: "dimensions.<name>",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-versions.md",
        page: "content-model/variation.md",
        table: "versions",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-releases-target.md",
        page: "content-model/variation.md",
        table: "releases.<target>",
        keys: &[],
        releases: true,
    },
    SettingsTable {
        name: "content-model-releases.md",
        page: "content-model/variation.md",
        table: "releases",
        keys: &[],
        releases: true,
    },
    SettingsTable {
        name: "content-model-lifecycle.md",
        page: "_fragments/content-model/lifecycle.md",
        table: "lifecycle.<state>",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-features.md",
        page: "_fragments/content-model/features.md",
        table: "features.<key>",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-notes.md",
        page: "_fragments/content-model/notes.md",
        table: "notes.<type>",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-glossary.md",
        page: "_fragments/content-model/glossary.md",
        table: "glossary",
        keys: &[],
        releases: true,
    },
    SettingsTable {
        name: "content-model-images.md",
        page: "_fragments/content-model/images.md",
        table: "images",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-widgets.md",
        page: "_fragments/content-model/widgets.md",
        table: "widgets.<name>",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-consumer.md",
        page: "content-model/output.md",
        table: "consumer",
        keys: &[],
        releases: true,
    },
    SettingsTable {
        name: "content-model-builds.md",
        page: "_fragments/content-model/builds.md",
        table: "builds.<name>",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-editor.md",
        page: "_fragments/content-model/editor.md",
        table: "editor",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-sources.md",
        page: "content-model/sources.md",
        table: "sources.<name>",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-checks.md",
        page: "content-model/checks.md",
        table: "checks.<check>",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-intended.md",
        page: "content-model/checks.md",
        table: "intended",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-checks-vale.md",
        page: "content-model/checks.md",
        table: "checks.vale",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-checks-links.md",
        page: "content-model/checks.md",
        table: "checks.links",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-apis.md",
        page: "_fragments/content-model/apis.md",
        table: "apis.<name>",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-apis-reference.md",
        page: "_fragments/content-model/apis.md",
        table: "apis.<name>.reference",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-crawlers.md",
        page: "_fragments/content-model/crawlers.md",
        table: "crawlers",
        keys: &[],
        releases: false,
    },
    SettingsTable {
        name: "content-model-search.md",
        page: "_fragments/content-model/search.md",
        table: "search",
        keys: &[],
        releases: false,
    },
    // `older-lines` is described where versioned builds are, below the table.
    SettingsTable {
        name: "content-model-listing.md",
        page: "_fragments/content-model/listing.md",
        table: "listing",
        keys: &["default", "folders", "types"],
        releases: false,
    },
];

/// The `ascribe.toml` reference's tables of keys, from the registry: each
/// fragment is current, and its page includes it.
#[test]
fn the_content_model_tables_are_current() {
    let fragments: Vec<(String, String)> = SETTINGS_TABLES
        .iter()
        .map(|t| (t.name.to_owned(), settings_table(t)))
        .collect();
    check_fragments("content-model-", &fragments);
    for t in SETTINGS_TABLES {
        let depth = "../".repeat(t.page.matches('/').count());
        assert!(
            read(&format!("docs/content/{}", t.page))
                .contains(&format!("@include: {depth}_generated/{}\n", t.name)),
            "docs/content/{} doesn't include _generated/{}",
            t.page,
            t.name
        );
    }
}

/// No `Key | Type | Default | Description` table of the `ascribe.toml`
/// reference or its contract is written by hand: each is generated from the
/// registry, and both include it.
#[test]
fn no_content_model_table_is_written_by_hand() {
    let (reference, contract) = content_model_pages();
    let fragments = std::fs::read_dir(repo().join(CONTENT_MODEL_DIRS[1]))
        .unwrap()
        .map(|e| {
            format!(
                "{}/{}",
                CONTENT_MODEL_DIRS[1],
                e.unwrap().file_name().to_string_lossy()
            )
        });
    let mut written = Vec::new();
    for path in reference.into_iter().chain(contract).chain(fragments) {
        if read(&path)
            .lines()
            .any(|l| l == "| Key | Type | Default | Description |")
        {
            written.push(path);
        }
    }
    written.sort();
    assert!(
        written.is_empty(),
        "generate these tables from crates/ascribe-model/settings.toml, in SETTINGS_TABLES: {}",
        written.join(", ")
    );
}

/// The registry's keys the reference describes in its own words, in prose,
/// rather than in a table: mostly the tables themselves, each introduced by
/// the paragraph under its heading. Their descriptions in the registry are
/// what the editor shows, and aren't compared with the reference's.
const DESCRIBED_IN_PROSE: &[(&str, &str)] = &[
    ("", "from"),
    ("", "types"),
    ("", "fragments"),
    ("", "dimensions"),
    ("", "versions"),
    ("releases.<target>.archived.<line>", "url"),
    ("releases.<target>.archived.<line>", "ended"),
    ("", "lifecycle"),
    ("", "features"),
    ("", "notes"),
    ("", "phrases"),
    ("phrases.<key>", "line"),
    ("", "glossary"),
    ("", "images"),
    ("", "widgets"),
    ("", "consumer"),
    ("", "builds"),
    ("", "sources"),
    ("", "checks"),
    ("", "intended"),
    ("checks", "vale"),
    ("listing", "older-lines"),
];

/// Every key's description in the registry is the reference's: in a table
/// generated from it, or written in the reference's prose as the registry
/// has it, unless it's one of [`DESCRIBED_IN_PROSE`].
#[test]
fn every_description_in_the_registry_is_the_references() {
    use ascribe_model::settings::settings;

    let mut text = String::new();
    for dir in CONTENT_MODEL_DIRS {
        let mut files: Vec<_> = std::fs::read_dir(repo().join(dir))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        files.sort();
        for file in files {
            text.push_str(&std::fs::read_to_string(file).unwrap());
        }
    }
    let mut wrong = Vec::new();
    for s in settings() {
        let tabled = SETTINGS_TABLES.iter().any(|t| t.has(s));
        let apart = DESCRIBED_IN_PROSE.contains(&(s.table.as_str(), s.key.as_str()));
        let found = text.contains(&s.description);
        match (tabled, apart, found) {
            (true, true, _) => wrong.push(format!(
                "{} {}: in a table, so not in DESCRIBED_IN_PROSE",
                s.table, s.key
            )),
            (false, false, false) => wrong.push(format!(
                "{} {}: its description isn't the reference's; make it so, or add the key to \
                 DESCRIBED_IN_PROSE",
                s.table, s.key
            )),
            (false, true, true) => wrong.push(format!(
                "{} {}: the reference has its description, so it needn't be in DESCRIBED_IN_PROSE",
                s.table, s.key
            )),
            _ => {}
        }
    }
    for (table, key) in DESCRIBED_IN_PROSE {
        if ascribe_model::settings::find(table, key).is_none() {
            wrong.push(format!(
                "{table} {key}: in DESCRIBED_IN_PROSE, not in the registry"
            ));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The table of `t`'s keys, as the reference writes it.
fn settings_table(t: &SettingsTable) -> String {
    use ascribe_model::settings::{SettingValue, settings};

    let mut text = String::from(
        "@memo: Generated from crates/ascribe-model/settings.toml by \
         tests/conformance/tests/docs.rs; edit the registry, then run \
         `ASCRIBE_BLESS=1 cargo test -p ascribe-conformance --test docs` to rewrite it.\n\
         | Key | Type | Default | Description |\n\
         |---|---|---|---|\n",
    );
    let rows: Vec<_> = settings().iter().filter(|s| t.has(s)).collect();
    assert!(
        !rows.is_empty(),
        "{}: the registry has no `{}`",
        t.name,
        t.table
    );
    for s in rows {
        let mut key = format!("`{}`", s.key);
        if let (true, Some(release)) = (t.releases, &s.available) {
            write!(key, " {{available=\"{release}\"}}").unwrap();
        }
        let default = match (&s.default_text, &s.default) {
            (Some(words), _) => words.clone(),
            (None, _) if s.required => "**required**".to_owned(),
            (None, Some(SettingValue::Switch(b))) => format!("`{b}`"),
            (None, Some(SettingValue::Number(n))) => format!("`{n}`"),
            (None, Some(SettingValue::Text(value))) => format!("`\"{value}\"`"),
            (None, Some(SettingValue::List(items))) => format!("`{items:?}`"),
            (None, Some(SettingValue::EmptyTable)) => "`{}`".to_owned(),
            (None, None) => "none".to_owned(),
        };
        let cells = [
            key,
            s.type_text.clone(),
            default,
            from_generated(&s.description),
        ];
        text.push('|');
        for cell in cells {
            if cell.is_empty() {
                text.push_str(" |");
            } else {
                write!(text, " {cell} |").unwrap();
            }
        }
        text.push('\n');
    }
    text
}

/// A registry description, whose relative links are written from
/// `docs/content/content-model/`, as the reference writes it, with its links
/// resolving from `docs/content/_generated/` instead.
fn from_generated(description: &str) -> String {
    relink(description, |dest| {
        if dest.starts_with("../") {
            ""
        } else {
            "../content-model/"
        }
    })
}

/// The groups loader rules are listed in, as they're titled in the
/// diagnostics reference.
const RULE_GROUPS: &[(&str, &str)] = &[
    ("file", "The file"),
    ("project", "`[project]`"),
    ("sources", "`[sources]`"),
    ("content-types", "Content types, fields, and attributes"),
    (
        "names",
        "Dimensions, names, lifecycle states, notes, and features",
    ),
    ("releases", "`[releases]`"),
    ("phrases", "Phrases and the glossary"),
    ("widgets", "Widgets"),
    ("consumer", "`[consumer]`, builds, and the editor"),
    ("crawlers", "`[crawlers]`"),
    ("search", "`[search]`"),
    ("listing", "`[listing]`"),
    ("apis", "`[apis]`"),
    ("checks", "`[checks]`"),
];

/// What each fragment starts with: a memo saying what generates it, and
/// how. It touches the fragment's first block, or, where that's a heading,
/// which a memo can't be about, it's at the top of the first section.
const HEADER: &str = "@memo: Generated from crates/ascribe-core/data/diagnostics.toml by \
     tests/conformance/tests/docs.rs; edit the registry, then run \
     `ASCRIBE_BLESS=1 cargo test -p ascribe-conformance --test docs` to rewrite it.\n";

/// The fragments, by file name: an index of every diagnostic, the
/// source-file diagnostics in four (directives; links and pages; sources,
/// memo files, and navigation; and the addresses file and API specs), the
/// content model's in two (the file through its names, and releases through
/// the site's settings), and the content checks in three (pages; the project
/// as a whole; and outputs, prose, links, the site, and examples). The index links to each entry on the page
/// that includes its fragment (SPEC §4.2).
fn render(registry: &DiagnosticsRegistry, pages: &Pages) -> Vec<(String, String)> {
    let active: Vec<&Entry> = registry.entries.iter().collect();

    // Source-file diagnostics, grouped by the construct their SPEC row names,
    // in the order each construct first appears.
    let mut constructs: Vec<(&str, Vec<(&Entry, &str)>)> = Vec::new();
    for entry in active.iter().filter(|e| !is_model(e) && e.area.is_none()) {
        let row = entry.row.as_deref().unwrap_or_default();
        let (construct, condition) = row.split_once(" | ").unwrap_or((row, ""));
        match constructs.iter_mut().find(|(c, _)| *c == construct) {
            Some((_, entries)) => entries.push((entry, condition)),
            None => constructs.push((construct, vec![(entry, condition)])),
        }
    }
    let split = constructs
        .iter()
        .position(|(construct, _)| *construct == FIRST_ON_PAGES)
        .unwrap_or_else(|| panic!("no construct {FIRST_ON_PAGES}: change FIRST_ON_PAGES"));
    let sources_split = constructs
        .iter()
        .position(|(construct, _)| *construct == FIRST_ON_SOURCES)
        .unwrap_or_else(|| panic!("no construct {FIRST_ON_SOURCES}: change FIRST_ON_SOURCES"));
    let files_split = constructs
        .iter()
        .position(|(construct, _)| *construct == FIRST_ON_PROJECT_FILES)
        .unwrap_or_else(|| {
            panic!("no construct {FIRST_ON_PROJECT_FILES}: change FIRST_ON_PROJECT_FILES")
        });
    let mut directives = String::new();
    let mut source_pages = String::new();
    let mut sources = String::new();
    let mut project_files = String::new();
    let mut page_of: BTreeMap<&str, &str> = BTreeMap::new();
    for (i, (construct, entries)) in constructs.into_iter().enumerate() {
        let (out, page) = if i < split {
            (&mut directives, "directives")
        } else if i < sources_split {
            (&mut source_pages, "pages")
        } else if i < files_split {
            (&mut sources, "sources")
        } else {
            (&mut project_files, "project-files")
        };
        let _ = write!(out, "\n## {construct}\n");
        for (entry, condition) in entries {
            page_of.insert(&entry.code, page);
            write_entry(out, entry, Some(condition), pages);
        }
    }

    let split = RULE_GROUPS
        .iter()
        .position(|(group, _)| *group == FIRST_ON_CONTENT_MODEL_BUILDS)
        .unwrap_or_else(|| {
            panic!(
                "no rule group {FIRST_ON_CONTENT_MODEL_BUILDS}: change FIRST_ON_CONTENT_MODEL_BUILDS"
            )
        });
    let mut content_model = String::new();
    let mut content_model_builds = String::new();
    for (i, (group, title)) in RULE_GROUPS.iter().enumerate() {
        let (out, page) = if i < split {
            (&mut content_model, "content-model")
        } else {
            (&mut content_model_builds, "content-model-builds")
        };
        let _ = write!(out, "\n## {title}\n");
        for entry in active
            .iter()
            .filter(|e| is_model(e) && model_group(e) == *group)
        {
            page_of.insert(&entry.code, page);
            // A model diagnostic with a row in the spec's table says when by
            // the row's condition, as the source-file diagnostics do.
            let condition = entry.when.as_deref().or_else(|| {
                let row = entry.row.as_deref()?;
                Some(row.split_once(" | ").map_or(row, |(_, c)| c))
            });
            write_entry(out, entry, condition, pages);
        }
    }

    let project_split = AREAS
        .iter()
        .position(|(area, _)| *area == FIRST_ON_PROJECT_CHECKS)
        .unwrap_or_else(|| {
            panic!("no area {FIRST_ON_PROJECT_CHECKS}: change FIRST_ON_PROJECT_CHECKS")
        });
    let split = AREAS
        .iter()
        .position(|(area, _)| *area == FIRST_ON_OUTPUT_CHECKS)
        .unwrap_or_else(|| {
            panic!("no area {FIRST_ON_OUTPUT_CHECKS}: change FIRST_ON_OUTPUT_CHECKS")
        });
    let mut content_checks = String::new();
    let mut project_checks = String::new();
    let mut output_checks = String::new();
    for (i, (area, title)) in AREAS.iter().enumerate() {
        let (out, page) = if i < project_split {
            (&mut content_checks, "content-checks")
        } else if i < split {
            (&mut project_checks, "project-checks")
        } else {
            (&mut output_checks, "output-checks")
        };
        let _ = write!(out, "\n## {title}\n");
        for entry in active.iter().filter(|e| e.area.as_deref() == Some(*area)) {
            page_of.insert(&entry.code, page);
            write_entry(out, entry, entry.when.as_deref(), pages);
        }
    }
    let unlisted: Vec<&str> = active
        .iter()
        .filter_map(|e| e.area.as_deref())
        .filter(|a| !AREAS.iter().any(|(area, _)| area == a))
        .collect();
    assert!(unlisted.is_empty(), "areas not in AREAS: {unlisted:?}");

    let all = index(active.iter().copied(), &page_of);
    vec![
        ("diagnostics-index.md".to_owned(), all),
        (
            "diagnostics-directives.md".to_owned(),
            with_memo(&directives),
        ),
        ("diagnostics-pages.md".to_owned(), with_memo(&source_pages)),
        ("diagnostics-sources.md".to_owned(), with_memo(&sources)),
        (
            "diagnostics-project-files.md".to_owned(),
            with_memo(&project_files),
        ),
        (
            "diagnostics-content-model.md".to_owned(),
            with_memo(&content_model),
        ),
        (
            "diagnostics-content-model-builds.md".to_owned(),
            with_memo(&content_model_builds),
        ),
        (
            "diagnostics-content-checks.md".to_owned(),
            with_memo(&content_checks),
        ),
        (
            "diagnostics-project-checks.md".to_owned(),
            with_memo(&project_checks),
        ),
        (
            "diagnostics-output-checks.md".to_owned(),
            with_memo(&output_checks),
        ),
    ]
}

/// A fragment that starts with a heading, with [`HEADER`] at the top of its
/// first section: a memo can't be about a heading.
fn with_memo(body: &str) -> String {
    let body = body.trim_start_matches('\n');
    match body.split_once('\n') {
        Some((heading, rest)) => format!("{heading}\n{HEADER}{rest}"),
        None => format!("{HEADER}{body}"),
    }
}

/// The index: a table of the diagnostics, in code order, each linked to its
/// entry on its page of the reference, whose anchor is its code.
fn index<'a>(entries: impl Iterator<Item = &'a Entry>, page_of: &BTreeMap<&str, &str>) -> String {
    let mut out =
        format!("{HEADER}| Code | Name | Severity | Level | Next step |\n|---|---|---|---|---|\n");
    for entry in entries {
        let _ = writeln!(
            out,
            "| [{code}](../checks/diagnostics/{page}.md#{anchor}) | `{slug}` | {severity} | {level} | {next} |",
            code = entry.code,
            page = page_of[entry.code.as_str()],
            anchor = entry.code,
            slug = entry.slug,
            severity = shown_severity(entry),
            level = level(entry.level),
            next = next(entry),
        );
    }
    out
}

fn is_model(entry: &Entry) -> bool {
    entry.slug.starts_with("model-")
}

/// The group a content-model diagnostic is listed in. The one-role rule for
/// names is a SPEC §8.2 row rather than a loader rule, so it has no `group`;
/// it goes with the other rules about names.
fn model_group(entry: &Entry) -> &str {
    entry.group.as_deref().unwrap_or("names")
}

/// The diagnostics reference's own page, from a fragment in `_generated/`:
/// where an entry's header line links its words to.
const REFERENCE: &str = "../checks/diagnostics.md";

fn write_entry(out: &mut String, entry: &Entry, condition: Option<&str>, pages: &Pages) {
    let section = match pages.spec.get(&entry.spec) {
        None if entry.spec == "none" => "Ascribe's own, not in SPEC".to_owned(),
        Some(anchor) => format!(
            "[SPEC §{}]({{repo}}/blob/main/SPEC.md#{anchor})",
            entry.spec
        ),
        None => format!("SPEC §{}", entry.spec),
    };
    // Each word of the header line links to where the reference, or the
    // glossary, says what it means.
    let configurable = if entry.configurable {
        format!(" · [configurable]({REFERENCE}#setting-a-checks-level) in `[checks]`")
    } else {
        String::new()
    };
    let acknowledged = entry
        .place
        .as_deref()
        .and_then(place_words)
        .map(|words| format!(" · [acknowledged](../glossary.md#acknowledgement) {words}"))
        .unwrap_or_default();
    // An entry whose summary is its `when` writes the sentence once, as a
    // paragraph a bare `@summary` marks, with no label, which would be part
    // of the summary a product shows; one with a `summary` of its own gives
    // it at the top of the section, and its `when` as **When**.
    let own = entry.summary.as_deref();
    let _ = write!(
        out,
        "\n### {} `{}`\n@id {{permalink=true}}: {}\n{}\n[{}]({REFERENCE}#severity) · [{} level]({REFERENCE}#file-level-and-page-level) · next step: [{}]({REFERENCE}#what-to-do-next){configurable}{acknowledged} · {section}\n\n",
        entry.code,
        entry.slug,
        entry.code,
        summary(own),
        shown_severity(entry),
        level(entry.level).to_lowercase(),
        next(entry),
    );
    if let Some(condition) = condition {
        let _ = write!(
            out,
            "{}{}.\n\n",
            if own.is_none() {
                "@summary\n"
            } else {
                "**When:** "
            },
            escape_braces(&sentence(condition))
        );
    }
    let _ = write!(
        out,
        "**Message:** {}\n\n",
        escape_braces(&message(&entry.message))
    );
    let _ = writeln!(
        out,
        "**Fix:** {}",
        escape_braces(&rebase_links(&local_links(
            entry.fix.as_deref().unwrap_or_default()
        )))
    );
    let section = entry
        .reference
        .as_ref()
        .and_then(|r| Some((r, pages.sections.get(r)?)));
    if let Some((target, (heading, page))) = section {
        let _ = write!(
            out,
            "\n**Read more:** [{}](../{target}) in the {page}.\n",
            escape_braces(heading)
        );
    }
}

/// The `@summary` line at the top of an entry: the entry's `summary`, for
/// one whose `when` is too long for a summary (SPEC §4.12). Nothing for any
/// other entry, whose `when` paragraph is marked as its summary instead.
fn summary(own: Option<&str>) -> String {
    match own {
        Some(own) => format!("@summary: {}.\n", escape_braces(&sentence(own))),
        None => String::new(),
    }
}

/// The reference pages a diagnostic's entry can send its reader on to, and
/// what the entry calls each: a page, from the content root, and its parts,
/// as `content-model/checks.md`.
const REFERENCES: [(&str, &str); 9] = [
    ("writing/directives.md", "directive reference"),
    ("writing/syntax.md", "directive syntax reference"),
    ("writing/frontmatter.md", "frontmatter reference"),
    ("writing/inline.md", "phrases and links reference"),
    ("writing/memo-files.md", "memo files reference"),
    ("content-model/index.md", "`ascribe.toml` reference"),
    ("navigation/index.md", "navigation reference"),
    (
        "publishing/addresses-file.md",
        "`ascribe.addresses` reference",
    ),
    ("openapi/examples.md", "guide to checked examples"),
];

/// The files of the reference pages, relative to `docs/content/`, each with
/// what an entry calls it.
fn reference_files() -> Vec<(String, &'static str)> {
    let mut files = Vec::new();
    for (first, page) in REFERENCES {
        for file in with_parts(&format!("docs/content/{first}")) {
            let file = file.trim_start_matches("docs/content/").to_owned();
            files.push((file, page));
        }
    }
    files
}

/// What an entry links to: SPEC.md's numbered sections, and the reference
/// pages' headings.
struct Pages {
    /// SPEC.md's section anchors, by number.
    spec: BTreeMap<String, String>,
    /// Each heading of the reference pages, by `<file>#<id>`: its text,
    /// without a section number, and the page's name. A part, such as a
    /// directive's own page, is there by `<file>` too, with its title.
    sections: BTreeMap<String, (String, &'static str)>,
}

impl Pages {
    fn load() -> Pages {
        let mut sections = BTreeMap::new();
        for (file, page) in reference_files() {
            let text = expanded(&format!("docs/content/{file}"));
            if !REFERENCES.iter().any(|(first, _)| *first == file)
                && let Some(title) = title(&text)
            {
                sections.insert(file.clone(), (title, page));
            }
            for (id, heading) in headings(&text) {
                sections.insert(format!("{file}#{id}"), (heading, page));
            }
        }
        Pages {
            spec: spec_anchors(&read("SPEC.md")),
            sections,
        }
    }
}

/// A page's `title` from its frontmatter, unquoted.
fn title(page: &str) -> Option<String> {
    let frontmatter = page.strip_prefix("---\n")?.split("\n---\n").next()?;
    let title = frontmatter
        .lines()
        .find_map(|l| l.strip_prefix("title: "))?
        .trim();
    let unquoted = title
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .unwrap_or(title);
    Some(unquoted.to_owned())
}

/// A page's text with each `@include` of a whole file, outside fenced code,
/// replaced by that file, so the headings a fragment brings in are the
/// page's.
fn expanded(path: &str) -> String {
    let dir = std::path::Path::new(path).parent().unwrap();
    let mut out = String::new();
    let mut fenced = false;
    for line in read(path).lines() {
        let trimmed = line.trim_start();
        fenced ^= trimmed.starts_with("```") || trimmed.starts_with("~~~");
        match line.strip_prefix("@include: ") {
            Some(target) if !fenced && !target.contains('#') => {
                let target = dir.join(target.trim());
                out.push_str(&expanded(&target.to_string_lossy().replace('\\', "/")));
            }
            _ => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

/// A page's headings below its title, outside fenced code, as their ids and
/// their text without a section number. A heading's id is the `@id` on the
/// line below it, or else its slug.
fn headings(page: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = page.lines().collect();
    let mut out = Vec::new();
    let mut fence: Option<String> = None;
    for (i, line) in lines.iter().enumerate() {
        let marker: String = line
            .chars()
            .take_while(|c| matches!(c, '`' | '~'))
            .collect();
        if marker.len() >= 3 {
            match &fence {
                None => fence = Some(marker),
                Some(open) if line.trim_end() == marker && marker.starts_with(open.as_str()) => {
                    fence = None;
                }
                Some(_) => {}
            }
            continue;
        }
        if fence.is_some() {
            continue;
        }
        let hashes = line.chars().take_while(|c| *c == '#').count();
        let Some(text) = line.get(hashes..).and_then(|t| t.strip_prefix(' ')) else {
            continue;
        };
        if hashes < 2 {
            continue;
        }
        let id = lines
            .get(i + 1)
            .and_then(|next| next.strip_prefix("@id"))
            .and_then(|rest| rest.rsplit_once(": "))
            .map_or_else(|| slug(text), |(_, id)| id.trim().to_owned());
        let unnumbered = match text.split_once(' ') {
            Some((number, rest)) if number.chars().all(|c| c.is_ascii_digit() || c == '.') => rest,
            _ => text,
        };
        out.push((id, unnumbered.to_owned()));
    }
    out
}

/// Where a `review` diagnostic's problem is acknowledged, for its entry in
/// the reference.
fn place_words(place: &str) -> Option<&'static str> {
    match place {
        "page" => Some("in the page's `intended` frontmatter"),
        "block" => Some("with `@intended` above the block, or under the heading for a heading"),
        "entry" => Some("in `[[intended]]`"),
        _ => None,
    }
}

/// An entry's severity, as the reference shows it: with "off by default"
/// for a check that's off unless a project names it in `[checks]`.
fn shown_severity(entry: &Entry) -> String {
    let shown = severity(entry.severity);
    if entry.off_by_default {
        format!("{shown}, off by default")
    } else {
        shown.to_owned()
    }
}

fn severity(severity: Severity) -> &'static str {
    match severity {
        Severity::Error => "Error",
        Severity::Warning => "Warning",
        Severity::Advice => "Advice",
    }
}

/// An entry's kind of next step, as the reference names it.
fn next(entry: &Entry) -> String {
    entry.next.map(|n| n.to_string()).unwrap_or_default()
}

fn level(level: Level) -> &'static str {
    match level {
        Level::File => "File",
        Level::Page => "Page",
    }
}

/// A condition from the spec's table, as a sentence: its first letter
/// capitalized, and the table's "(page level)" notes left out, since the
/// entry's level says so.
fn sentence(condition: &str) -> String {
    let text = condition
        .replace(" (page level, per build)", "")
        .replace(" (page level)", "")
        .replace(
            ", including ids from included content (page level)",
            ", including ids from included content",
        );
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => text,
    }
}

/// A message template as it reads in the reference: a template's literal
/// braces (`{{`, `}}`) are single braces.
fn message(template: &str) -> String {
    template.replace("{{", "{").replace("}}", "}")
}

/// Text whose relative links, written from the content root as the
/// registry's are, resolve from `_generated/` instead, where the fragment is.
fn rebase_links(text: &str) -> String {
    relink(text, |_| "../")
}

/// Text whose links to the docs' permalinks, as the registry's help writes
/// them so an agent reading the JSON can follow them, lead to the place each
/// permalink names in `docs/ascribe.permalinks` instead, written from the
/// content root, so the docs link to their own pages.
fn local_links(text: &str) -> String {
    let list = std::fs::read_to_string(repo().join("docs/ascribe.permalinks")).unwrap();
    let list = ascribe_model::PermalinkList::parse(&list, ascribe_core::FileId::new(0)).unwrap();
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let at = concat!("](", ascribe_core::docs_permalinks!());
    while let Some(i) = rest.find(at) {
        out.push_str(&rest[..i + 2]);
        let after = &rest[i + at.len()..];
        let name = after.split('/').next().unwrap_or_default();
        let place = &list
            .permalinks
            .get(name)
            .unwrap_or_else(|| panic!("the help links to go/{name}, which the docs don't publish"))
            .place;
        out.push_str(place);
        rest = &after[name.len() + 1..];
    }
    out.push_str(rest);
    out
}

/// A diagnostic's help, which `ascribe check --format json` gives an agent
/// as `help`, has no relative link: each leads to a permalink of the docs,
/// an address an agent can follow, which the reference writes as a link to
/// its own page.
#[test]
fn help_links_are_permalinks() {
    let registry = DiagnosticsRegistry::load(&Suite::bundled().diagnostics_path()).unwrap();
    for entry in &registry.entries {
        let help = entry.fix.as_deref().unwrap_or_default();
        let relative = std::cell::RefCell::new(Vec::new());
        relink(help, |dest| {
            relative.borrow_mut().push(dest.to_owned());
            ""
        });
        let relative = relative.into_inner();
        assert!(
            relative.is_empty(),
            "{}'s fix links to {relative:?}: link to a permalink of the docs, `{}<name>/`",
            entry.code,
            ascribe_core::docs_permalinks!()
        );
        let _ = local_links(help);
    }
}

/// Text with `prefix(destination)` written before each relative link's
/// destination. A destination inside a code span is an example, not a link,
/// and stays as written.
fn relink(text: &str, prefix: impl Fn(&str) -> &'static str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fence = 0;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == '`' {
            let run = rest.len() - rest.trim_start_matches('`').len();
            fence = code_span(fence, run);
            out.push_str(&rest[..run]);
            rest = &rest[run..];
            continue;
        }
        if fence == 0
            && let Some(target) = rest.strip_prefix("](")
        {
            out.push_str("](");
            let dest = target.split(')').next().unwrap_or_default();
            if !(dest.starts_with('#') || dest.starts_with('{') || dest.contains("://")) {
                out.push_str(prefix(dest));
            }
            rest = target;
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

#[test]
fn rebase_links_leaves_a_link_in_a_code_span_as_written() {
    assert_eq!(
        rebase_links(
            "Write `![Alt](image.png){width=600}`, as [the guide](writing/images.md) says."
        ),
        "Write `![Alt](image.png){width=600}`, as [the guide](../writing/images.md) says."
    );
    assert_eq!(
        rebase_links("``a `](x.md)` b`` then [c](y.md)"),
        "``a `](x.md)` b`` then [c](../y.md)"
    );
}

/// Whether text is inside a code span after a run of `run` backticks: the
/// length of the run that opened the span, or 0 outside one. A span closes
/// only on a run as long as the one that opened it.
fn code_span(fence: usize, run: usize) -> usize {
    match fence {
        0 => run,
        open if open == run => 0,
        open => open,
    }
}

/// Text with a backslash before each `{` and `<` outside code spans, so a
/// placeholder such as `{value}` or `<version>` reads as itself, and is never
/// taken for one of the docs' phrases or for HTML.
fn escape_braces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fence = 0;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '`' {
            let mut run = 1;
            while chars.peek() == Some(&'`') {
                chars.next();
                run += 1;
            }
            fence = code_span(fence, run);
            out.extend(std::iter::repeat_n('`', run));
            continue;
        }
        if matches!(c, '{' | '<') && fence == 0 {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// SPEC.md's numbered section headings, by number: `3.3` to its anchor.
fn spec_anchors(spec: &str) -> BTreeMap<String, String> {
    let mut anchors = BTreeMap::new();
    for line in spec.lines() {
        let Some(text) = line
            .strip_prefix("## ")
            .or_else(|| line.strip_prefix("### "))
        else {
            continue;
        };
        let Some((number, _)) = text.split_once(' ') else {
            continue;
        };
        let number = number.trim_end_matches('.');
        if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit() || c == '.') {
            anchors.insert(number.to_owned(), slug(text));
        }
    }
    anchors
}

/// A heading's anchor, as GitHub computes it: lowercase, with every character
/// that isn't a letter, digit, space, hyphen, or underscore removed, and
/// spaces turned into hyphens.
fn slug(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}
