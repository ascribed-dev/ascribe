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
/// A conflict that comes out without its `=======` or its `>>>>>>>` then
/// takes the one it's missing from the skipped lines after it, up to the
/// next conflict: its two sides can disagree about a code fence, which puts
/// its later markers in a code block. A complete conflict takes nothing
/// from them, so markers quoted in a code block inside one side stay out.
pub fn find(text: &str, skip: impl Fn(usize) -> bool) -> Vec<Conflict> {
    let mut found = scan(text, &skip);
    let starts: Vec<usize> = found.iter().map(|c| c.start.start()).collect();
    for (i, conflict) in found.iter_mut().enumerate() {
        if conflict.lone_end || (conflict.middle.is_some() && conflict.end.is_some()) {
            continue;
        }
        let bound = conflict
            .end
            .or_else(|| starts.get(i + 1).copied())
            .unwrap_or(text.len());
        for (span, marker) in markers(text) {
            let at = span.start();
            if at <= conflict.start.start() || conflict.middle.is_some_and(|m| at <= m) {
                continue;
            }
            if at >= bound || !skip(at) {
                break;
            }
            match marker {
                Marker::Middle if conflict.middle.is_none() => conflict.middle = Some(at),
                Marker::Close if conflict.end.is_none() => {
                    conflict.end = Some(at);
                    break;
                }
                _ => {}
            }
        }
    }
    found
}

/// The marker lines of `text`: each one's span, without its line ending,
/// and its marker.
fn markers(text: &str) -> impl Iterator<Item = (Span, Marker)> + '_ {
    let mut start = 0;
    text.split_inclusive('\n').filter_map(move |full| {
        let at = start;
        start += full.len();
        let line = full.trim_end_matches(['\n', '\r']);
        Marker::of(line).map(|marker| (Span::new(at, at + line.len()), marker))
    })
}

/// The conflicts in `text`, leaving out every line for which `skip` is true.
fn scan(text: &str, skip: &impl Fn(usize) -> bool) -> Vec<Conflict> {
    let mut out = Vec::new();
    let mut open: Option<Conflict> = None;
    for (span, marker) in markers(text) {
        let at = span.start();
        if skip(at) {
            continue;
        }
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
    fn a_complete_conflict_leaves_quoted_markers_alone() {
        // One side quotes a conflict in a code block, the skipped lines.
        let text = "<<<<<<< HEAD\n```text\n=======\n>>>>>>> x\n```\n=======\nB\n>>>>>>> dev\n";
        let code = 13..43;
        let found: Vec<_> = find(text, |at| code.contains(&at))
            .into_iter()
            .map(|c| (c.start.start(), c.middle, c.end, c.lone_end))
            .collect();
        assert_eq!(found, vec![(0, Some(43), Some(53), false)]);
    }

    #[test]
    fn may_have_finds_line_starts_only() {
        assert!(may_have("x\n<<<<<<< a"));
        assert!(!may_have("x <<<<<<< a"));
    }
}
