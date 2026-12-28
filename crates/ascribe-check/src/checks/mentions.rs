//! What old docs name without a link, which a link check can't see: a
//! page's path in code marks (`code-path-missing`), and a section named in
//! quotes beside a link to its page (`link-section-quoted`).

use ascribe_core::{Applicability, Fix, Issue, RelPath, Span, TextEdit, diagnostics};
use ascribe_resolve::{
    Probe, RefKind, Resolution, clear_heading_id, destination_span, link_href, reference_target,
    resolve_reference,
};
use ascribe_syntax::{Link, LinkForm};

use super::Ctx;

/// The longest quoted phrase taken for a heading's name, in characters.
const MAX_QUOTED: usize = 120;

impl Ctx<'_> {
    /// A code span that's a page's path under the content root, with no file
    /// there.
    pub(super) fn check_code_path(&mut self, span: Span) {
        if self.in_link || self.model.checks.is_off(diagnostics::CODE_PATH_MISSING) {
            return;
        }
        let source = self.source().get(span.range()).unwrap_or_default();
        // A code span wrapped over two lines is read both ways, and each
        // reading that's a page's path is looked for.
        let paths: Vec<(String, RelPath)> = code_texts(source)
            .into_iter()
            .filter(|written| looks_like_page_path(written))
            .filter_map(|written| self.page_path(&written).map(|content| (written, content)))
            .collect();
        let Some((written, content)) = paths.first().cloned() else {
            return;
        };
        let fs = self.project.file_system();
        let layout = self.project.layout();
        let index = self.project.index();
        // A source file, saved or not, or any file on disk.
        let there = |path: &RelPath| {
            path.is_inside()
                && (index.file(path).is_some()
                    || !matches!(fs.probe(&layout.project_path(path)), Probe::Missing))
        };
        // A path from the page's own folder, as a link's would be, is there
        // too.
        let folder = self.file.path.parent().unwrap_or_default();
        if paths.iter().any(|(written, content)| {
            there(content) || folder.join(written).is_ok_and(|p| there(&p))
        }) {
            return;
        }
        let mut issue = Issue::new(diagnostics::CODE_PATH_MISSING, self.location(span))
            .with_arg("path", written);
        // A page that moved keeps its name: one page with it is where it went.
        let name = content.file_name().unwrap_or_default();
        let mut named = self
            .project
            .index()
            .files()
            .filter(|f| f.path.file_name() == Some(name))
            .map(|f| f.path.to_string());
        if let (Some(only), None) = (named.next(), named.next()) {
            issue = issue.with_variant("moved").with_arg("suggestion", only);
        }
        self.report(issue);
    }

    /// The content path a code span's path names, when it names one: from
    /// the content root, through the content root from the project root, or
    /// from the page with `./` or `../`. A path whose first folder isn't one
    /// of the content root's may be any other file of the repository, and a
    /// name alone may be any file anywhere, so neither is looked at.
    fn page_path(&self, written: &str) -> Option<RelPath> {
        if written.starts_with("./") || written.starts_with("../") {
            let folder = self.file.path.parent().unwrap_or_default();
            return folder.join(written).ok().filter(RelPath::is_inside);
        }
        let layout = self.project.layout();
        let root = layout.content_root.as_str();
        if !root.is_empty()
            && !root.starts_with("..")
            && let Some(rest) = written.strip_prefix(root).and_then(|r| r.strip_prefix('/'))
        {
            return RelPath::parse(rest).ok().filter(RelPath::is_inside);
        }
        let path = RelPath::parse(written).ok().filter(RelPath::is_inside)?;
        let first = path.segments().next()?;
        if path.segments().count() < 2 {
            return None;
        }
        let folder = RelPath::parse(first).ok()?;
        // A folder with a source file in it, or any folder the file system
        // has, as one of only images.
        let has_sources = self
            .project
            .index()
            .files()
            .any(|f| f.path.starts_with(&folder));
        (has_sources
            || self
                .project
                .file_system()
                .is_folder(&layout.project_path(&folder)))
        .then_some(path)
    }

    /// A link to a page with no `#id`, followed by a quoted phrase that's
    /// none of the page's headings.
    pub(super) fn check_section_quoted(&mut self, span: Span, link: &Link) {
        if self.model.checks.is_off(diagnostics::LINK_SECTION_QUOTED) {
            return;
        }
        let Some(quoted) = quoted_after(self.source(), span.end()) else {
            return;
        };
        let path = self.file.path.clone();
        let phrases = if link.form == LinkForm::Inline {
            link.destination_phrases.as_slice()
        } else {
            &[]
        };
        let target = reference_target(RefKind::Link, &link.destination, phrases, &path, self.model);
        let resolution = resolve_reference(
            RefKind::Link,
            &target,
            &path,
            self.model,
            self.project,
            self.project.file_system(),
            self.project.layout(),
        );
        let Resolution::Source {
            target,
            id: None,
            fragment: false,
        } = resolution
        else {
            return;
        };
        let index = self.project.index();
        let Some(file) = index.file(&target) else {
            return;
        };
        let phrase = quoted.text.to_lowercase();
        let slugger = ascribe_resolve::slug::slugger_by_name(&self.model.consumer.slugger)
            .unwrap_or_else(ascribe_resolve::slug::default_slugger);
        let slug = slugger.new_scope().slug(&quoted.text);
        let headings = index.link_headings(file);
        let title = index.title_for(&target, None);
        let named = title.is_some_and(|t| t.to_lowercase() == phrase)
            || headings.iter().any(|(_, h)| {
                h.text.to_lowercase() == phrase || (!slug.is_empty() && h.source_id == slug)
            });
        if named {
            return;
        }
        let at = self.location(quoted.span);
        let issue = Issue::new(diagnostics::LINK_SECTION_QUOTED, at)
            .with_arg("path", target.to_string())
            .with_arg("quoted", quoted.text.clone());
        let closest = (!slug.is_empty())
            .then(|| clear_heading_id(index, &target, &slug))
            .flatten()
            .and_then(|id| {
                let heading = headings.iter().find(|(_, h)| h.source_id == id)?;
                Some((id, heading.1.text.clone()))
            });
        let Some((id, heading)) = closest else {
            self.report(issue);
            return;
        };
        let href = link_href(&path, &target, Some(&id));
        let mut issue = issue
            .with_variant("closest")
            .with_arg("heading", heading.clone())
            .with_arg("href", href.clone());
        let destination = destination_span(
            self.source(),
            span,
            link.form,
            &link.children,
            None,
            &link.destination,
        );
        if let Some(destination) = destination {
            issue = issue.with_fix(Fix {
                title: format!("Link to \"{heading}\""),
                file: self.id,
                edits: vec![
                    TextEdit::replace(destination, href),
                    TextEdit::replace(quoted.inner, heading),
                ],
                // The quoted text may not have named a heading at all.
                applicability: Applicability::Unsafe,
            });
        }
        self.report(issue);
    }
}

/// A code span's text, from its source with the backticks, read each way
/// its line breaks may be meant; empty when it isn't a code span.
///
/// On one line, that's its text. Wrapped over two lines or more, it's read
/// with one space at each break, as CommonMark reads it and as prose is
/// wrapped where a space was, and with nothing, as a path with no spaces
/// is broken where the line was full. The reading named first is the one
/// a report names: with nothing when a line ends in `-`, `_`, `/`, or `.`,
/// which a path is broken after, and with spaces otherwise.
fn code_texts(source: &str) -> Vec<String> {
    let ticks = source.bytes().take_while(|b| *b == b'`').count();
    if ticks == 0 || source.len() < ticks * 2 {
        return Vec::new();
    }
    let inner = &source[ticks..source.len() - ticks];
    let lines: Vec<&str> = inner
        .split('\n')
        .enumerate()
        .map(|(i, line)| {
            let line = line.trim_end_matches(['\r', ' ', '\t']);
            // A continuation line's indent, and a block quote's markers.
            if i == 0 {
                line
            } else {
                line.trim_start_matches([' ', '\t', '>'])
            }
        })
        .collect();
    let spaced = lines.join(" ").trim().to_owned();
    let joined = lines.concat().trim().to_owned();
    if spaced == joined {
        return vec![joined];
    }
    let broken_in_a_path = lines[..lines.len() - 1]
        .iter()
        .any(|line| line.ends_with(['-', '_', '/', '.']));
    if broken_in_a_path {
        vec![joined, spaced]
    } else {
        vec![spaced, joined]
    }
}

/// Whether a code span's text could be a Markdown file's path: it ends in
/// `.md`, and has no scheme, placeholder (`<name>`, `{name}`, `[slug]`,
/// `%name%`, `$NAME`), or anchor. A name may have single spaces in it, as
/// old docs' pages do, but not at a name's start or end or after `.md`, as
/// prose in code marks has: where the path starts is what tells the two
/// apart (`page_path`).
fn looks_like_page_path(text: &str) -> bool {
    text.len() > ".md".len()
        && text.ends_with(".md")
        && !text.starts_with(['/', '~', '@', '-'])
        && !text.contains(|c: char| (c.is_whitespace() && c != ' ') || NOT_IN_PATH.contains(c))
        && !text.contains("//")
        && !text.contains(".md ")
        && text
            .split('/')
            .all(|name| name.trim() == name && !name.contains("  "))
}

/// The characters a page's path doesn't have: a scheme's or a line's `:`,
/// a placeholder's brackets, `%`, and `$`, a glob's, an anchor, and quotes.
const NOT_IN_PATH: &str = ":<>{}[]%*?$|#\\\"'";

/// A phrase in quotes right after a link.
struct Quoted {
    /// The phrase, its spaces and line breaks each one space.
    text: String,
    /// The phrase and its quotes.
    span: Span,
    /// The phrase alone.
    inner: Span,
}

/// The quoted phrase that follows a link ending at `end`, in the same
/// sentence: after a comma, `in`, or `under`, as in `, "Installing"`,
/// `in "Installing"`, or `, in the section "Installing"`.
fn quoted_after(source: &str, end: usize) -> Option<Quoted> {
    let rest = source.get(end..)?;
    let mut at = 0;
    let skip_space = |at: &mut usize| {
        let after = rest[*at..].trim_start_matches([' ', '\t']);
        *at = rest.len() - after.len();
        // One line break, with a continuation's indent or quote markers.
        if after.starts_with('\n') || after.starts_with("\r\n") {
            let next = after.trim_start_matches(['\r', '\n']);
            if after.len() - next.len() > 2 || next.trim_start().is_empty() {
                return;
            }
            let next = next.trim_start_matches([' ', '\t', '>']);
            *at = rest.len() - next.len();
        }
    };
    let word = |at: usize, w: &str| -> bool {
        rest.get(at..at + w.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(w))
            && rest[at + w.len()..].starts_with([' ', '\t', '\n'])
    };
    let mut led = false;
    skip_space(&mut at);
    if rest[at..].starts_with(',') {
        led = true;
        at += 1;
        skip_space(&mut at);
    }
    for lead in ["in", "under"] {
        if word(at, lead) {
            led = true;
            at += lead.len();
            skip_space(&mut at);
            break;
        }
    }
    if !led {
        return None;
    }
    for filler in ["the", "section", "heading"] {
        if word(at, filler) {
            at += filler.len();
            skip_space(&mut at);
        }
    }
    let (open, close) = if rest[at..].starts_with('"') {
        ('"', '"')
    } else if rest[at..].starts_with('\u{201c}') {
        ('\u{201c}', '\u{201d}')
    } else {
        return None;
    };
    let start = at + open.len_utf8();
    let length = rest[start..].find(close)?;
    let inner = &rest[start..start + length];
    // A paragraph ends at a blank line, and a table cell at a pipe.
    if inner.contains("\n\n") || inner.contains("\n\r\n") || inner.contains('|') {
        return None;
    }
    let text = inner
        .split_whitespace()
        .filter(|w| *w != ">")
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() || text.chars().count() > MAX_QUOTED {
        return None;
    }
    let inner_start = end + start;
    let inner_end = inner_start + length;
    Some(Quoted {
        text,
        span: Span::new(end + at, inner_end + close.len_utf8()),
        inner: Span::new(inner_start, inner_end),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrapped_code_span_is_read_both_ways() {
        assert_eq!(
            code_texts("`docs/old/quarterly-\n  report.md`"),
            [
                "docs/old/quarterly-report.md",
                "docs/old/quarterly- report.md"
            ]
        );
        assert_eq!(
            code_texts("`docs/notes/Team meeting\n> minutes.md`"),
            [
                "docs/notes/Team meeting minutes.md",
                "docs/notes/Team meetingminutes.md"
            ]
        );
        assert_eq!(code_texts("`` a.md ``"), ["a.md"]);
        assert!(code_texts("a.md").is_empty());
    }

    #[test]
    fn only_a_path_ending_in_md_is_a_page_path() {
        assert!(looks_like_page_path("guides/setup.md"));
        assert!(looks_like_page_path("../setup.md"));
        assert!(!looks_like_page_path("https://example.com/a.md"));
        assert!(!looks_like_page_path("<path>.md"));
        assert!(!looks_like_page_path("guides/[slug].md"));
        assert!(!looks_like_page_path("guides/%name%.md"));
        assert!(!looks_like_page_path("docs/a.mdx"));
        assert!(!looks_like_page_path("source:notes/guide.md"));
        assert!(!looks_like_page_path("/guides/a.md"));
        assert!(looks_like_page_path("notes/Team meeting minutes.md"));
        assert!(!looks_like_page_path("guides/a.md or guides/b.md"));
        assert!(!looks_like_page_path("guides /a.md"));
        assert!(!looks_like_page_path("guides/a  b.md"));
        assert!(!looks_like_page_path("guides/a\tb.md"));
    }

    #[test]
    fn a_quoted_phrase_after_a_comma_or_in() {
        let source = "[Setup](setup.md), \"Installing on Linux\".";
        let end = source.find(',').unwrap_or_default();
        let quoted = quoted_after(source, end).map(|q| q.text);
        assert_eq!(quoted.as_deref(), Some("Installing on Linux"));

        let source = "[Setup](setup.md) in the section\n  \u{201c}Installing\non Linux\u{201d}.";
        let end = source.find(" in").unwrap_or_default();
        let quoted = quoted_after(source, end).map(|q| q.text);
        assert_eq!(quoted.as_deref(), Some("Installing on Linux"));

        let source = "[Setup](setup.md) says \"hello\".";
        let end = source.find(" says").unwrap_or_default();
        assert!(quoted_after(source, end).is_none());
    }
}
