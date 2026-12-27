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
        let Some(written) = code_text(self.source().get(span.range()).unwrap_or_default()) else {
            return;
        };
        if !looks_like_page_path(&written) {
            return;
        }
        let Some(content) = self.page_path(&written) else {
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
        if there(&content) {
            return;
        }
        // A path from the page's own folder, as a link's would be, is there
        // too.
        let folder = self.file.path.parent().unwrap_or_default();
        if folder.join(&written).is_ok_and(|p| there(&p)) {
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

/// A code span's text, from its source with the backticks: its lines joined
/// with nothing between them, since a path has no spaces and one wrapped
/// over two lines was broken where the line was full. `None` when it isn't
/// a code span.
fn code_text(source: &str) -> Option<String> {
    let ticks = source.bytes().take_while(|b| *b == b'`').count();
    if ticks == 0 || source.len() < ticks * 2 {
        return None;
    }
    let inner = &source[ticks..source.len() - ticks];
    let mut joined = String::new();
    for (i, line) in inner.split('\n').enumerate() {
        let line = line.trim_end_matches(['\r', ' ', '\t']);
        // A continuation line's indent, and a block quote's markers.
        let line = if i == 0 {
            line
        } else {
            line.trim_start_matches([' ', '\t', '>'])
        };
        joined.push_str(line);
    }
    Some(joined.trim().to_owned())
}

/// Whether a code span's text could be a Markdown file's path: it ends in
/// `.md`, and has no space, scheme, placeholder (`<name>`, `{name}`,
/// `[slug]`, `%name%`, `$NAME`), or anchor.
fn looks_like_page_path(text: &str) -> bool {
    text.len() > ".md".len()
        && text.ends_with(".md")
        && !text.starts_with(['/', '~', '@', '-'])
        && !text.contains(|c: char| c.is_whitespace() || NOT_IN_PATH.contains(c))
        && !text.contains("//")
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
    fn a_wrapped_code_span_is_joined() {
        assert_eq!(
            code_text("`docs/old/quarterly-\n  report.md`").as_deref(),
            Some("docs/old/quarterly-report.md")
        );
        assert_eq!(code_text("`` a.md ``").as_deref(), Some("a.md"));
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
