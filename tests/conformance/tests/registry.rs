//! Checks the diagnostics registry, `crates/ascribe-core/data/diagnostics.toml`,
//! against SPEC.md: every §8.2 row and the sections it cites, and the checks
//! that the acknowledgement examples in SPEC.md and the docs name.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use ascribe_conformance::registry::placeholders;
use ascribe_conformance::{DiagnosticsRegistry, Entry, Level, Severity, Suite};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn registry() -> DiagnosticsRegistry {
    DiagnosticsRegistry::load(&Suite::bundled().diagnostics_path()).unwrap()
}

/// Splits a markdown table row into cells, honoring `\|` escapes.
fn cells(line: &str) -> Vec<String> {
    let inner = line.trim().trim_start_matches('|').trim_end_matches('|');
    let mut out = vec![String::new()];
    let mut chars = inner.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                chars.next();
                out.last_mut().unwrap().push('|');
            }
            '|' => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    out.into_iter().map(|c| c.trim().to_owned()).collect()
}

/// SPEC §8.2's rows: `<construct> | <condition>` and severity.
fn spec_rows() -> Vec<(String, Severity)> {
    let spec = read("SPEC.md");
    let section = spec
        .split("### 8.2 Diagnostics")
        .nth(1)
        .and_then(|s| s.split("### 8.3").next())
        .unwrap();
    section
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| Construct"))
        .map(|l| {
            let c = cells(l);
            let severity = match c[2].as_str() {
                "Error" => Severity::Error,
                "Warning" => Severity::Warning,
                "Advice" => Severity::Advice,
                other => panic!("severity {other:?}"),
            };
            (format!("{} | {}", c[0], c[1]), severity)
        })
        .collect()
}

fn templates(e: &Entry) -> Vec<&String> {
    std::iter::once(&e.message)
        .chain(e.messages.values())
        .collect()
}

#[test]
fn every_spec_row_has_exactly_one_entry() {
    let reg = registry();
    let rows = spec_rows();
    assert_eq!(rows.len(), 150, "SPEC §8.2 changed; update the registry");
    let mut by_row: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
    for e in &reg.entries {
        if let Some(row) = &e.row {
            by_row.entry(row).or_default().push(e);
        }
    }
    for (row, severity) in &rows {
        let entries = by_row
            .remove(row.as_str())
            .unwrap_or_else(|| panic!("no entry for SPEC §8.2 row {row:?}"));
        let slugs: Vec<&str> = entries.iter().map(|e| e.slug.as_str()).collect();
        assert_eq!(slugs.len(), 1, "row {row:?} has several entries: {slugs:?}");
        let e = entries[0];
        assert_eq!(&e.severity, severity, "{}: severity of {row:?}", e.slug);
        // SPEC marks some page-level rows; the rest take their level from §8.1.
        if row.contains("(page level") {
            assert_eq!(e.level, Level::Page, "{}: {row:?} is page level", e.slug);
        }
    }
    assert!(
        by_row.is_empty(),
        "entries name rows SPEC §8.2 doesn't have: {:?}",
        by_row.keys()
    );
}

#[test]
fn loader_rules_are_file_level_grouped_and_stated() {
    for e in registry().entries {
        let is_rule = e.slug.starts_with("model-");
        assert_eq!(
            e.group.is_some(),
            is_rule,
            "{}: `group` is for loader rules, which start with model-",
            e.slug
        );
        // The contract's validation rules are generated from each loader
        // rule's `rule`, so one without it would be missing from them.
        assert_eq!(
            e.rule.is_some(),
            is_rule,
            "{}: `rule` is for loader rules, which start with model-, and every one has it",
            e.slug
        );
        if is_rule {
            assert_eq!(e.level, Level::File, "{}", e.slug);
        }
    }
}

/// The reference says when each diagnostic is reported: a SPEC §8.2 row by
/// its condition, and a content check or a loader rule by its `when`, which
/// every one of them has and nothing else does.
#[test]
fn checks_and_rules_say_when() {
    for e in &registry().entries {
        assert_eq!(
            e.when.is_some(),
            e.row.is_none(),
            "{}: a content check or a loader rule has `when`, and a SPEC §8.2 row doesn't",
            e.slug
        );
    }
}

/// A configurable check's `when` is its description, which the reference
/// and the editor's Project Settings show beside its level, so every one
/// has it.
#[test]
fn configurable_checks_say_when() {
    let registry = registry();
    let missing: Vec<&str> = registry
        .entries
        .iter()
        .filter(|e| e.configurable && e.when.is_none())
        .map(|e| e.slug.as_str())
        .collect();
    assert!(
        missing.is_empty(),
        "configurable checks without `when`: {missing:?}"
    );
}

/// A check's stage is written only when it runs at one stage alone, and the
/// only such stage is `report`, for a content check that needs the network
/// or a built site.
#[test]
fn only_content_checks_have_a_stage() {
    for e in &registry().entries {
        assert!(
            e.stage.is_none() || (e.stage.as_deref() == Some("report") && e.area.is_some()),
            "{}: `stage` is \"report\", on a content check",
            e.slug
        );
    }
}

#[test]
fn codes_go_up_and_slugs_are_unique() {
    let reg = registry();
    let mut slugs = BTreeSet::new();
    let mut last = 0u32;
    for e in &reg.entries {
        // A removed diagnostic, or a reserved code no pull request used,
        // leaves a gap; nothing is renumbered (decision #982).
        let number = e
            .code
            .strip_prefix("ASC")
            .filter(|digits| digits.len() == 3)
            .and_then(|digits| digits.parse::<u32>().ok());
        assert!(
            number.is_some_and(|n| n > last),
            "{}: codes are `ASC` and three digits, going up in file order; \
             after merging `main`, sort both sides' entries by code",
            e.code
        );
        last = number.unwrap_or(last);
        assert!(slugs.insert(&e.slug), "{} appears twice", e.slug);
        let kebab = e.slug.split('-').all(|w| {
            !w.is_empty()
                && w.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        });
        assert!(kebab, "{} isn't kebab-case", e.slug);
        assert!(
            e.row.is_some() || e.group.is_some() || e.area.is_some(),
            "{}: every entry comes from a §8.2 row, a loader rule, or a content check's area",
            e.slug
        );
        assert!(
            e.area.is_none() || (e.configurable && e.row.is_none() && e.group.is_none()),
            "{}: `area` is for content checks, which are configurable and have no §8.2 row or group",
            e.slug
        );
    }
}

#[test]
fn messages_are_well_formed() {
    for e in registry().entries {
        for t in templates(&e) {
            placeholders(t).unwrap_or_else(|err| panic!("{}: {err}", e.slug));
            assert!(!t.trim().is_empty(), "{}: empty message", e.slug);
        }
        for name in e.messages.keys() {
            assert!(
                name.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
                "{}: message name {name:?}",
                e.slug
            );
        }
    }
}

#[test]
fn spec_sections_exist() {
    let spec = read("SPEC.md");
    let sections: BTreeSet<String> = spec
        .lines()
        .filter_map(|l| {
            let rest = l
                .strip_prefix("#### ")
                .or_else(|| l.strip_prefix("### "))
                .or_else(|| l.strip_prefix("## "))?;
            let number = rest.split(' ').next()?.trim_end_matches('.');
            number
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.')
                .then(|| number.to_owned())
        })
        .collect();
    assert!(sections.contains("8.2") && sections.contains("11"));
    for e in registry().entries {
        // A check SPEC doesn't define cites no section (SPEC §7.2's
        // processor settings). A §8.2 row is SPEC's, so it always cites one.
        if e.spec == "none" {
            assert!(
                e.row.is_none(),
                "{}: a SPEC §8.2 row cites the section that defines it",
                e.slug
            );
            continue;
        }
        assert!(
            sections.contains(&e.spec),
            "{}: SPEC has no §{}",
            e.slug,
            e.spec
        );
    }
}

/// The check slugs an acknowledgement names in `text`: `{check=…}` on an
/// `@intended` line, `check: …` in an `intended` frontmatter list, and
/// `check = "…"` in an `[[intended]]` table.
fn acknowledged_checks(text: &str) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut in_table = false;
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        let trimmed = line.trim();
        if trimmed.starts_with('[') || trimmed.starts_with("```") {
            in_table = trimmed == "[[intended]]";
        }
        if trimmed.starts_with("@intended") {
            for rest in trimmed.split("check=").skip(1) {
                let slug: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                    .collect();
                out.push((n, slug));
            }
        }
        let item = trimmed.strip_prefix("- ").unwrap_or(trimmed);
        if let Some(rest) = item.strip_prefix("check:") {
            out.push((n, rest.trim().to_owned()));
        }
        if in_table
            && let Some(rest) = trimmed.strip_prefix("check")
            && let Some(value) = rest.trim_start().strip_prefix('=')
        {
            out.push((n, value.trim().trim_matches('"').to_owned()));
        }
    }
    out
}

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

#[test]
fn acknowledgement_examples_name_checks_that_exist() {
    let slugs: BTreeSet<String> = registry().entries.into_iter().map(|e| e.slug).collect();
    let mut files = vec![repo().join("SPEC.md")];
    markdown_files(&repo().join("docs/content"), &mut files);
    let mut seen = 0;
    let mut missing = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        for (line, slug) in acknowledged_checks(&text) {
            seen += 1;
            if !slugs.contains(&slug) {
                let rel = file.strip_prefix(repo()).unwrap_or(file);
                missing.push(format!("{}:{line}: {slug:?}", rel.display()));
            }
        }
    }
    assert!(seen > 0, "found no acknowledgements to check");
    assert!(
        missing.is_empty(),
        "these acknowledgements name a check the registry doesn't have:\n{}",
        missing.join("\n")
    );
}
