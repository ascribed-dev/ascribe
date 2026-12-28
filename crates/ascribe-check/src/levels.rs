//! The levels a project sets in `[checks]`: how loudly each configurable
//! check speaks.

use std::collections::HashMap;

use ascribe_core::{DiagnosticSlug, FileId, diagnostics};
use ascribe_model::{CheckLevel, Checks};

use crate::{Diagnostic, Project, Severity};

/// The `limit` a check takes when `[checks]` sets none, for each check that
/// has one (`ascribe_model::checks::SETTINGS`): characters for `page-size`,
/// `memo-long`, and `summary-long`, words for `paragraph-long`, bytes for
/// `image-large`, and release lines a picture may be behind for
/// `image-stale`.
pub fn default_limit(slug: DiagnosticSlug) -> Option<u64> {
    match slug {
        diagnostics::PAGE_SIZE => Some(crate::page::DEFAULT_SIZE_LIMIT),
        diagnostics::IMAGE_LARGE => Some(crate::IMAGE_LIMIT),
        diagnostics::MEMO_LONG => Some(crate::memos::MEMO_LIMIT),
        diagnostics::SUMMARY_LONG => Some(crate::page::SUMMARY_LIMIT),
        diagnostics::PARAGRAPH_LONG => Some(crate::checks::paragraphs::PARAGRAPH_LIMIT),
        diagnostics::IMAGE_STALE => Some(0),
        _ => None,
    }
}

/// The diagnostics with the levels of `[checks]` applied: one whose check is
/// off ([`Checks::is_off`]: set to `off`, or off by default and not named) is
/// left out, and one set to another level is reported at it. Every other
/// diagnostic keeps its registry severity. Only configurable checks can be
/// set, so a diagnostic about validity is never changed.
pub fn apply_levels(checks: &Checks, diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    diagnostics
        .into_iter()
        .filter_map(|mut d| {
            if checks.is_off(d.slug) {
                return None;
            }
            d.severity = match checks.level(d.slug) {
                None | Some(CheckLevel::Off) => d.severity,
                Some(CheckLevel::Advice) => Severity::Advice,
                Some(CheckLevel::Warning) => Severity::Warning,
                Some(CheckLevel::Error) => Severity::Error,
            };
            Some(d)
        })
        .collect()
}

/// The diagnostics of `project` as [`apply_levels`] gives them, without the
/// ones in a file a check's `skip` matches ([`skip_files`]): what every tool
/// that reports a project's problems calls.
pub fn apply_checks(project: &Project, diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let checks = &project.model().checks;
    let leveled = apply_levels(checks, diagnostics);
    skip_files(checks, leveled, |file| {
        project
            .file(file)
            .and_then(|f| f.content_path.map(|p| p.as_str().to_owned()))
    })
}

/// `diagnostics` without the ones in a file a check's `skip` matches
/// ([`Checks::skips`]). `path` gives a file's path relative to the content
/// root, or `None` for a file outside it, such as `ascribe.toml`, which no
/// `skip` covers.
pub fn skip_files(
    checks: &Checks,
    diagnostics: Vec<Diagnostic>,
    path: impl Fn(FileId) -> Option<String>,
) -> Vec<Diagnostic> {
    if !checks.any_skip() {
        return diagnostics;
    }
    let mut paths: HashMap<FileId, Option<String>> = HashMap::new();
    diagnostics
        .into_iter()
        .filter(|d| {
            if !checks.has_skip(d.slug) {
                return true;
            }
            let file = d.location.file;
            let at = paths.entry(file).or_insert_with(|| path(file));
            !at.as_deref().is_some_and(|at| checks.skips(d.slug, at))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ascribe_core::{FileId, Issue, Location, diagnostics};
    use ascribe_model::CheckSetting;

    fn diagnostic(slug: ascribe_core::DiagnosticSlug) -> Diagnostic {
        let at = Location::new(FileId::new(1), 0..1);
        let issue = Issue::new(slug, at)
            .with_arg("name", "note")
            .with_arg("depth", "3");
        Diagnostic::from_issue(&issue)
    }

    // These set the level of checks that aren't configurable: the loader
    // would refuse them, and `apply_levels` doesn't care.
    fn checks(settings: &[(ascribe_core::DiagnosticSlug, Option<CheckLevel>)]) -> Checks {
        Checks {
            settings: settings
                .iter()
                .map(|&(slug, level)| CheckSetting {
                    slug,
                    level,
                    limit: None,
                    skip: Vec::new(),
                })
                .collect(),
            ..Checks::default()
        }
    }

    #[test]
    fn a_level_changes_the_severity_and_off_leaves_it_out() {
        let found = vec![
            diagnostic(diagnostics::BINDING_BLANK_LINE),
            diagnostic(diagnostics::CONTAINER_NESTING_DEEP),
            diagnostic(diagnostics::TITLE_NOT_ACCEPTED),
        ];
        let set = checks(&[
            (diagnostics::BINDING_BLANK_LINE, Some(CheckLevel::Advice)),
            (diagnostics::CONTAINER_NESTING_DEEP, Some(CheckLevel::Off)),
        ]);
        let applied = apply_levels(&set, found);
        let got: Vec<_> = applied.iter().map(|d| (d.slug, d.severity)).collect();
        assert_eq!(
            got,
            [
                (diagnostics::BINDING_BLANK_LINE, Severity::Advice),
                (diagnostics::TITLE_NOT_ACCEPTED, Severity::Warning),
            ]
        );
    }

    #[test]
    fn a_check_off_by_default_is_reported_only_when_named() {
        let found = || vec![diagnostic(diagnostics::SUMMARY_MISSING)];
        assert!(apply_levels(&Checks::default(), found()).is_empty());
        let named = apply_levels(&checks(&[(diagnostics::SUMMARY_MISSING, None)]), found());
        assert_eq!(named[0].severity, Severity::Advice);
        let raised = checks(&[(diagnostics::SUMMARY_MISSING, Some(CheckLevel::Warning))]);
        assert_eq!(
            apply_levels(&raised, found())[0].severity,
            Severity::Warning
        );
    }

    #[test]
    fn a_table_without_a_level_keeps_the_registry_severity() {
        let set = checks(&[(diagnostics::BINDING_BLANK_LINE, None)]);
        let applied = apply_levels(&set, vec![diagnostic(diagnostics::BINDING_BLANK_LINE)]);
        assert_eq!(applied[0].severity, Severity::Warning);
    }
}
