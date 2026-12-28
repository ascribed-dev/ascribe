//! A merge conflict's markers left in a file: the lines `git` writes around
//! the two sides of a conflict it couldn't resolve, which a page, a fragment,
//! `ascribe.toml`, or `ascribe.nav` still has when the conflict was committed
//! unresolved (`merge-conflict-markers`).
//!
//! A conflict starts at a line of seven `<`, then a space or the line's end,
//! has a line of seven `=` between its sides, and ends at a line of seven
//! `>`, then a space or the line's end. Each marker starts its line, as `git`
//! writes it. A line of seven `=` outside a conflict is a setext heading's
//! underline, so only the opening and closing markers start a conflict; a
//! closing marker left without its opener is reported on its own.

use crate::{Issue, Location, Span, diagnostics};

/// One conflict's markers, as byte offsets into the text read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// The line that starts it: the `<<<<<<<` line, or the `>>>>>>>` line of
    /// a closing marker left alone. Without its line ending.
    pub start: Span,
    /// The start of the `=======` line between its sides, when there is one.
    pub middle: Option<usize>,
    /// The start of the `>>>>>>>` line that ends it, when there is one; `None`
    /// for a closing marker left alone, which is `start`.
    pub end: Option<usize>,
    /// Whether it's a closing marker with no opener before it.
    pub lone_end: bool,
}

/// The conflicts in `text`, in order, leaving out the lines for which
/// `skip` is true: `skip` is given each marker line's start, so a caller
/// can pass over the lines of code blocks.
///
/// `skip` decides only whether a line starts a conflict: a `<<<<<<<`, or a
/// `>>>>>>>` with no conflict open. Once one is open, its `=======` and
/// `>>>>>>>` are taken wherever they are, since the two sides can disagree
/// about a code fence and leave the later markers inside a code block.
pub fn find(text: &str, skip: impl Fn(usize) -> bool) -> Vec<Conflict> {
    let mut out = Vec::new();
    let mut open: Option<Conflict> = None;
    let mut start = 0;
    for full in text.split_inclusive('\n') {
        let line = full.trim_end_matches(['\n', '\r']);
        let at = start;
        start += full.len();
        let Some(marker) = Marker::of(line) else {
            continue;
        };
        let starts = marker == Marker::Open || open.is_none();
        if starts && skip(at) {
            continue;
        }
        let span = Span::new(at, at + line.len());
        match (marker, open.as_mut()) {
            (Marker::Open, _) => {
                out.extend(open.take());
                open = Some(Conflict {
                    start: span,
                    middle: None,
                    end: None,
                    lone_end: false,
                });
            }
            (Marker::Middle, Some(conflict)) => {
                if conflict.middle.is_none() {
                    conflict.middle = Some(at);
                }
            }
            (Marker::Close, Some(conflict)) => {
                conflict.end = Some(at);
                out.extend(open.take());
            }
            (Marker::Close, None) => out.push(Conflict {
                start: span,
                middle: None,
                end: None,
                lone_end: true,
            }),
            // A line of seven `=` outside a conflict is a heading's underline.
            (Marker::Middle, None) => {}
        }
    }
    out.extend(open);
    out
}

/// Whether `text` may have a conflict's marker: a line that starts with
/// seven `<` or seven `>`. Cheap, to pass over the files that can't before
/// reading their structure.
pub fn may_have(text: &str) -> bool {
    text.starts_with("<<<<<<<")
        || text.starts_with(">>>>>>>")
        || text.contains("\n<<<<<<<")
        || text.contains("\n>>>>>>>")
}

/// The `merge-conflict-markers` issue for `conflict`, found in the text
/// `text` of the file `file`, naming the lines of its other markers.
pub fn issue(conflict: &Conflict, text: &str, file: crate::FileId) -> Issue {
    let issue = Issue::new(
        diagnostics::MERGE_CONFLICT_MARKERS,
        Location::new(file, conflict.start),
    );
    let line = |offset: usize| (text[..offset].matches('\n').count() + 1).to_string();
    if conflict.lone_end {
        return issue.with_variant("lone-end");
    }
    match (conflict.middle, conflict.end) {
        (Some(middle), Some(end)) => issue
            .with_arg("middle", line(middle))
            .with_arg("end", line(end)),
        (Some(middle), None) => issue
            .with_variant("no-end")
            .with_arg("middle", line(middle)),
        (None, Some(end)) => issue.with_variant("no-middle").with_arg("end", line(end)),
        (None, None) => issue.with_variant("open"),
    }
}

/// The issues for the conflicts in `text`, a file that isn't Markdown
/// (`ascribe.toml`, `ascribe.nav`), whose every line is read.
pub fn issues(text: &str, file: crate::FileId) -> Vec<Issue> {
    if !may_have(text) {
        return Vec::new();
    }
    find(text, |_| false)
        .iter()
        .map(|c| issue(c, text, file))
        .collect()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Marker {
    Open,
    Middle,
    Close,
}

impl Marker {
    fn of(line: &str) -> Option<Marker> {
        let (marker, rest) = match line.get(..7)? {
            "<<<<<<<" => (Marker::Open, &line[7..]),
            "=======" => (Marker::Middle, &line[7..]),
            ">>>>>>>" => (Marker::Close, &line[7..]),
            _ => return None,
        };
        let ends = match marker {
            // `git` writes the middle marker alone on its line.
            Marker::Middle => rest.trim_end_matches([' ', '\t']).is_empty(),
            _ => rest.is_empty() || rest.starts_with([' ', '\t']),
        };
        ends.then_some(marker)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<(usize, Option<usize>, Option<usize>, bool)> {
        find(text, |_| false)
            .into_iter()
            .map(|c| (c.start.start(), c.middle, c.end, c.lone_end))
            .collect()
    }

    #[test]
    fn a_whole_conflict() {
        let text = "a\n<<<<<<< HEAD\nb\n=======\nc\n>>>>>>> dev\nd\n";
        assert_eq!(lines(text), vec![(2, Some(17), Some(27), false)]);
    }

    #[test]
    fn markers_need_their_own_line_and_a_space() {
        assert!(lines("<<<<<<<< eight\n>>>>>>>x\n x <<<<<<< y\n").is_empty());
        assert_eq!(lines("<<<<<<<\r\n=======\r\n>>>>>>>").len(), 1);
    }

    #[test]
    fn a_setext_underline_alone_is_not_a_conflict() {
        assert!(lines("Heading\n=======\n").is_empty());
    }

    #[test]
    fn a_lone_closer_and_an_unclosed_opener() {
        let found = lines(">>>>>>> dev\n<<<<<<< HEAD\nb\n");
        assert_eq!(found, vec![(0, None, None, true), (12, None, None, false)]);
    }

    #[test]
    fn skipped_lines_are_passed_over() {
        let text = "<<<<<<< HEAD\n=======\n>>>>>>> dev\n";
        assert!(find(text, |_| true).is_empty());
    }

    #[test]
    fn an_open_conflict_takes_its_skipped_markers() {
        // The two sides disagree about a fence, so the parse puts the
        // `=======` and the `>>>>>>>` in a code block.
        let text = "<<<<<<< HEAD\n```sh\na\n=======\n```text\nb\n>>>>>>> dev\n```\n";
        let found: Vec<_> = find(text, |at| at > 0)
            .into_iter()
            .map(|c| (c.start.start(), c.middle, c.end))
            .collect();
        assert_eq!(found, vec![(0, Some(21), Some(39))]);
    }

    #[test]
    fn may_have_finds_line_starts_only() {
        assert!(may_have("x\n<<<<<<< a"));
        assert!(!may_have("x <<<<<<< a"));
    }
}
