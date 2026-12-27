//! Inline content as CommonMark text: what the resolved inlines say, written
//! so that an unmodified parser reads back the same text.

use ascribe_core::AssetUse;
use ascribe_resolve::{LinkTarget, RefKind, ResolvedBlock};
use ascribe_syntax::{Image, Inline, InlineKind, Link, LinkForm};

use super::{PathLinks, Renderer};
use crate::assets::{encode_path, markdown_destination, starts_reference};
use crate::labels::{plain_text, sourced_inlines};

/// How inline content is written.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Style {
    /// Emphasis and strong markers are left out: the text goes inside bold.
    pub flat: bool,
    /// The content must stay on one line (headings, table cells): a soft break
    /// is a space.
    pub one_line: bool,
}

struct State {
    out: String,
    /// What's written on the line before `out` begins, when `out` is
    /// emphasis's content: the end of the text around it, and the marker,
    /// so a word GFM reads as an autolink is seen across them.
    before: String,
    /// Whether the next character starts a line, where `#`, `>`, `-`, and
    /// list markers mean something.
    line_start: bool,
    /// What a `<br>` left to write before whatever comes next, so a `<br>` at
    /// the end of the content leaves nothing.
    pending: Pending,
    /// Where the last code span ended in `out`: a code span right after it
    /// would touch it.
    code_end: Option<usize>,
}

/// What a `<br>` leaves to write before the content that follows it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Pending {
    #[default]
    Nothing,
    /// `; `, on content that stays on one line.
    Separator,
    /// A hard line break, which a break in the source that follows it joins.
    LineBreak,
}

/// Writes `inlines`, one of `block`'s lists, using its resolved links to
/// resolve each link and image.
pub(crate) fn render(
    r: &Renderer<'_>,
    block: &ResolvedBlock,
    inlines: &[Inline],
    style: Style,
) -> String {
    let mut st = State {
        out: String::new(),
        before: String::new(),
        line_start: true,
        pending: Pending::Nothing,
        code_end: None,
    };
    write(r, block, inlines, style, &mut st);
    st.out
}

fn write(
    r: &Renderer<'_>,
    block: &ResolvedBlock,
    inlines: &[Inline],
    style: Style,
    st: &mut State,
) {
    for inline in inlines {
        match &inline.kind {
            // A `<br>` is a line break; where the content stays on one line,
            // it separates what's either side of it with `; `, so code spans
            // on either side stay apart. Either is written only once content
            // follows it.
            InlineKind::Html(text) if is_br(text) => {
                if !st.out.trim().is_empty() {
                    st.pending = if style.one_line {
                        Pending::Separator
                    } else {
                        Pending::LineBreak
                    };
                }
            }
            InlineKind::Text(text) => escape_into(text, st),
            // A tag is dropped, and its text is in the text around it.
            InlineKind::Html(text) => escape_into(&super::html_text(text), st),
            InlineKind::Phrase(p) => escape_into(&format!("{{{}}}", p.key), st),
            InlineKind::Code(code) => {
                separate(st);
                // Two code spans that touch would read as one run of backticks.
                if st.code_end == Some(st.out.len()) {
                    st.out.push(' ');
                }
                st.out.push_str(&code_span(code));
                st.code_end = Some(st.out.len());
                st.line_start = false;
            }
            InlineKind::SoftBreak if style.one_line => space(st),
            InlineKind::HardBreak if style.one_line => space(st),
            // A break in the source right after a `<br>` is the line break the
            // `<br>` already makes.
            InlineKind::SoftBreak | InlineKind::HardBreak if st.pending == Pending::LineBreak => {
                separate(st);
            }
            InlineKind::SoftBreak => {
                st.out.push('\n');
                st.line_start = true;
            }
            InlineKind::HardBreak => {
                st.out.push_str("\\\n");
                st.line_start = true;
            }
            InlineKind::Emphasis(children) => marked(r, block, children, "*", style, st),
            InlineKind::Strong(children) => marked(r, block, children, "**", style, st),
            InlineKind::Link(link) => link_inline(r, block, inline, link, style, st),
            InlineKind::Image(image) => image_inline(r, block, inline, image, st),
        }
    }
}

/// Whether a piece of inline HTML is a `<br>` tag.
fn is_br(html: &str) -> bool {
    let lower = html.trim().to_ascii_lowercase();
    lower
        .strip_prefix("<br")
        .and_then(|rest| rest.strip_suffix('>'))
        .is_some_and(|rest| rest.trim_end_matches('/').trim().is_empty())
}

/// Writes what a `<br>` left pending, before content that follows it.
fn separate(st: &mut State) {
    match std::mem::take(&mut st.pending) {
        Pending::Nothing => {}
        Pending::Separator => {
            let kept = st.out.trim_end().len();
            st.out.truncate(kept);
            st.out.push_str("; ");
        }
        Pending::LineBreak => {
            let kept = st.out.trim_end_matches(' ').len();
            st.out.truncate(kept);
            st.out.push_str("\\\n");
            st.line_start = true;
        }
    }
}

fn space(st: &mut State) {
    if !st.out.ends_with(' ') && !st.out.is_empty() {
        st.out.push(' ');
    }
}

/// Emphasis or strong, unless the text is going inside bold already.
fn marked(
    r: &Renderer<'_>,
    block: &ResolvedBlock,
    children: &[Inline],
    marker: &str,
    style: Style,
    st: &mut State,
) {
    if style.flat {
        write(r, block, children, style, st);
        return;
    }
    let mut inner = State {
        out: String::new(),
        before: format!("{}{}{marker}", st.before, last_word(&st.out)),
        line_start: false,
        pending: Pending::Nothing,
        code_end: None,
    };
    write(r, block, children, style, &mut inner);
    st.line_start = st.line_start && inner.out.is_empty();
    if inner.out.trim().is_empty() {
        if st.pending == Pending::Nothing {
            st.out.push_str(&inner.out);
        }
    } else {
        separate(st);
        st.out.push_str(marker);
        st.out.push_str(&inner.out);
        st.out.push_str(marker);
        st.line_start = false;
    }
    // A `<br>` at the end of the emphasis comes after its closing marker.
    if inner.pending != Pending::Nothing && !st.out.trim().is_empty() {
        st.pending = inner.pending;
    }
}

fn link_inline(
    r: &Renderer<'_>,
    block: &ResolvedBlock,
    node: &Inline,
    link: &Link,
    style: Style,
    st: &mut State,
) {
    let resolved = block.link_of(node, RefKind::Link);
    // A file through a source: its path, as code, and no link (SPEC §5.2).
    if let Some(LinkTarget::Sourced { path, .. }) = resolved.map(|l| &l.target) {
        let shown = sourced_inlines(&link.children, node.span, path);
        write(r, block, &shown, style, st);
        return;
    }
    let destination = match resolved.map(|l| &l.target) {
        Some(LinkTarget::External) => Some(markdown_destination(&link.destination)),
        // Written as paths, a page is its path from the content root; in the
        // outputs for agents, it's its Markdown version. A link out of a
        // line keeps the other line's address.
        Some(LinkTarget::Page {
            page,
            id,
            url,
            line,
            ..
        }) => Some(markdown_destination(&match (r.paths, r.agents, line) {
            (Some(_), _, None) => PathLinks::page_link(page, id.as_deref()),
            (None, Some(agents), None) => agents.markdown_link(page, id.as_deref()),
            _ => r.page.emit.absolute_url(url),
        })),
        Some(LinkTarget::Asset { path, fragment }) => Some(asset_destination(
            r,
            path,
            fragment.as_deref(),
            AssetUse::Link,
        )),
        Some(LinkTarget::Operation { address, .. }) => {
            Some(markdown_destination(&r.page.emit.absolute_url(address)))
        }
        // A link the build couldn't resolve is an error the checks report; if
        // one gets here anyway, its text stays and the link goes.
        // A file through a source is written above, before this.
        Some(LinkTarget::Unresolved | LinkTarget::Sourced { .. }) => None,
        // A glossary link (SPEC §5.4): an ordinary link to a route or a URL.
        None => Some(markdown_destination(
            &r.paths
                .and_then(|paths| paths.route_link(&link.destination))
                .or_else(|| {
                    r.agents
                        .and_then(|agents| agents.route_link(&link.destination))
                })
                .unwrap_or_else(|| r.page.emit.absolute_url(&link.destination)),
        )),
    };
    let Some(destination) = destination else {
        write(r, block, &link.children, style, st);
        return;
    };
    separate(st);
    if link.form == LinkForm::Autolink
        && matches!(resolved.map(|l| &l.target), Some(LinkTarget::External))
        && !destination.starts_with('<')
        && !link.destination.is_empty()
    {
        st.out.push_str(&format!("<{}>", link.destination));
        st.line_start = false;
        return;
    }
    let text = render(
        r,
        block,
        &link.children,
        Style {
            flat: style.flat,
            one_line: style.one_line,
        },
    );
    st.out.push_str(&format!(
        "[{text}]({destination}{})",
        title(link.title.as_deref())
    ));
    // A link out of a line: the line it leads to, outside its text, as a
    // fact about where it leads (SPEC §9.4).
    if let Some(LinkTarget::Page {
        line: Some(line), ..
    }) = resolved.map(|l| &l.target)
    {
        st.out.push_str(&format!(" ({line})"));
    }
    st.line_start = false;
}

fn image_inline(
    r: &Renderer<'_>,
    block: &ResolvedBlock,
    node: &Inline,
    image: &Image,
    st: &mut State,
) {
    let resolved = block.link_of(node, RefKind::Image);
    let alt = escape(&plain_text(&image.children), false);
    let destination = match resolved.map(|l| &l.target) {
        _ if r.alt_text => None,
        Some(LinkTarget::Asset { path, fragment }) => Some(asset_destination(
            r,
            path,
            fragment.as_deref(),
            AssetUse::Image,
        )),
        Some(LinkTarget::External) | None => Some(markdown_destination(&image.destination)),
        Some(
            LinkTarget::Page { .. }
            | LinkTarget::Operation { .. }
            | LinkTarget::Sourced { .. }
            | LinkTarget::Unresolved,
        ) => None,
    };
    separate(st);
    st.line_start = false;
    match destination {
        // The attribute block (`{width=600}`) has no plain-markdown form.
        Some(d) => st
            .out
            .push_str(&format!("![{alt}]({d}{})", title(image.title.as_deref()))),
        None => st.out.push_str(&alt),
    }
}

/// The reference to an asset's copy, as a markdown destination.
fn asset_destination(
    r: &Renderer<'_>,
    path: &ascribe_core::RelPath,
    fragment: Option<&str>,
    usage: AssetUse,
) -> String {
    let placement = r.page.asset(path, usage);
    let mut raw = if placement.url.is_some() {
        placement.reference
    } else {
        encode_path(&placement.reference)
    };
    if let Some(fragment) = fragment {
        raw.push('#');
        raw.push_str(fragment);
    }
    markdown_destination(&raw)
}

/// ` "title"`, or nothing.
pub(crate) fn title(title: Option<&str>) -> String {
    let Some(title) = title.filter(|t| !t.is_empty()) else {
        return String::new();
    };
    let mut out = String::from(" \"");
    for ch in title.chars() {
        match ch {
            '"' | '\\' => {
                out.push('\\');
                out.push(ch);
            }
            '\n' | '\r' => out.push(' '),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

/// A code span holding `code`: the fence is a run of backticks the content
/// doesn't contain, padded with a space where the content would otherwise
/// touch it.
pub(crate) fn code_span(code: &str) -> String {
    let mut runs = std::collections::BTreeSet::new();
    let mut run = 0;
    for ch in code.chars().chain(std::iter::once(' ')) {
        if ch == '`' {
            run += 1;
        } else if run > 0 {
            runs.insert(run);
            run = 0;
        }
    }
    let n = (1..).find(|n| !runs.contains(n)).unwrap_or(1);
    let fence = "`".repeat(n);
    let pad = code.starts_with('`')
        || code.ends_with('`')
        || (code.starts_with(' ') && code.ends_with(' ') && !code.trim().is_empty());
    if pad {
        format!("{fence} {code} {fence}")
    } else {
        format!("{fence}{code}{fence}")
    }
}

fn escape_into(text: &str, st: &mut State) {
    let text = if st.pending != Pending::Nothing {
        text.trim_start()
    } else {
        text
    };
    if text.is_empty() {
        return;
    }
    separate(st);
    let before = format!("{}{}", st.before, last_word(&st.out));
    st.out.push_str(&escape_after(text, st.line_start, &before));
    st.line_start = st.line_start && text.chars().all(char::is_whitespace);
}

/// Text written so that CommonMark reads it back as `text`: the characters
/// that could start emphasis, a link, a code span, HTML, or a character
/// reference are backslash-escaped, and so is a character at the start of a
/// line that would start a heading, quote, list, or break there.
pub(crate) fn escape(text: &str, line_start: bool) -> String {
    escape_after(text, line_start, "")
}

/// [`escape`], for text written right after `before`: a `<` that would
/// follow a word GFM reads as an autolink is a character reference, since
/// the autolink would take the backslash of `\<` and leave the `<` to
/// start HTML.
pub(crate) fn escape_after(text: &str, mut line_start: bool, before: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len() + 4);
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        let prev = i.checked_sub(1).map(|p| chars[p]);
        let next = chars.get(i + 1).copied();
        if line_start && ch.is_ascii_digit() {
            let end = (i..chars.len())
                .find(|&j| !chars[j].is_ascii_digit())
                .unwrap_or(chars.len());
            out.extend(&chars[i..end]);
            if matches!(chars.get(end), Some('.' | ')')) {
                out.push('\\');
                out.push(chars[end]);
                i = end + 1;
            } else {
                i = end;
            }
            line_start = false;
            continue;
        }
        let at_start = line_start && !ch.is_whitespace();
        if ch == '<' && after_autolink(before, &chars[..i]) {
            // GFM's autolink extension reads a URL up to a `<`, backslash
            // included, so `\<` there would leave the `<` to start HTML.
            // A character reference is text whatever comes before it.
            out.push_str("&lt;");
            line_start = false;
            i += 1;
            continue;
        }
        let escape = match ch {
            '\\' | '`' | '*' | '[' | ']' | '<' => true,
            '_' => {
                !(prev.is_some_and(char::is_alphanumeric)
                    && next.is_some_and(char::is_alphanumeric))
            }
            '&' => starts_reference(&chars[i + 1..]),
            '~' => next == Some('~') || at_start,
            '#' | '>' | '+' | '-' | '=' => at_start,
            _ => false,
        };
        if escape {
            out.push('\\');
        }
        out.push(ch);
        if !ch.is_whitespace() {
            line_start = false;
        }
        i += 1;
    }
    out
}

/// Whether the word that ends `before` and then `chars`, back to the last
/// ASCII space or line break ([`ends_word`]), could be read as a GFM
/// extended autolink (`www.`, a scheme's `://`, or an email address's `@`),
/// which runs on up to a `<` or a space, taking a backslash with it. The
/// site output's renderers turn such a word into a link (comrak,
/// remark-gfm, Sätteri), though Ascribe reads it as text.
fn after_autolink(before: &str, chars: &[char]) -> bool {
    let mut word: String = match chars.iter().rposition(|&c| ends_word(c)) {
        Some(p) => chars[p + 1..].iter().collect(),
        None => {
            let mut word = last_word(before).to_owned();
            word.extend(chars);
            word
        }
    };
    word.make_ascii_lowercase();
    word.contains("www.") || word.contains("://") || word.contains('@')
}

/// Whether `c` ends a word GFM reads as an autolink in every renderer: an
/// ASCII space, tab, or line break. comrak runs on through a no-break space,
/// U+3000, and the rest of what Rust calls whitespace, and remark-gfm and
/// Sätteri through U+0085, so a word is read as running on through them.
fn ends_word(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

/// The word that ends `text`, back to the last ASCII space or line break
/// ([`ends_word`]): all of it when it has none, and nothing when it ends in
/// one.
pub(crate) fn last_word(text: &str) -> &str {
    let start = text
        .char_indices()
        .rev()
        .find(|&(_, c)| ends_word(c))
        .map_or(0, |(p, c)| p + c.len_utf8());
    &text[start..]
}

/// Ends a word GFM would read as an autolink before a code span, a link, or
/// an image is written after it, in the site output, whose renderers read
/// GFM (plain Markdown is CommonMark, which has no such autolinks, and no
/// HTML): the autolink would take the code span's
/// backticks or the link's brackets, and leave a `<` in them to start
/// HTML. An empty HTML comment ends it, and shows nothing.
pub(crate) fn end_autolink(before: &str, out: &mut String) {
    let written = format!("{before}{}", last_word(out));
    if !written.is_empty() && !written.ends_with(ends_word) && after_autolink(&written, &[]) {
        out.push_str("<!-- -->");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_what_markdown_would_read() {
        assert_eq!(
            escape("a *b* _c_ d_e `f` [g] <h>", false),
            "a \\*b\\* \\_c\\_ d_e \\`f\\` \\[g\\] \\<h>"
        );
        assert_eq!(escape("R&D &amp; more", false), "R&D \\&amp; more");
        assert_eq!(escape("~~x~~ ~/y", false), "\\~~x\\~~ ~/y");
    }

    #[test]
    fn a_tag_after_an_autolink_is_a_character_reference() {
        // An autolink would take `\`, so `<` would start HTML.
        assert_eq!(
            escape("www.a.com/<img src=x>", false),
            "www.a.com/&lt;img src=x>"
        );
        assert_eq!(escape("https://a.com/<b>", false), "https://a.com/&lt;b>");
        assert_eq!(escape("a@b.com<b>", false), "a@b.com&lt;b>");
        // Or a word that started before the text, as in emphasis after it.
        assert_eq!(escape_after("<b>", false, "see www.a.com/*"), "&lt;b>");
        assert_eq!(escape_after("<b>", false, "www.a.com/ "), "\\<b>");
        // A space ends the autolink, so a backslash escapes `<` after it.
        assert_eq!(escape("www.a.com/ <b>", false), "www.a.com/ \\<b>");
        assert_eq!(escape("a.com/<b>", false), "a.com/\\<b>");
        // Only an ASCII space or line break ends it in every renderer.
        assert_eq!(
            escape("www.a.com/\u{a0}<b>", false),
            "www.a.com/\u{a0}&lt;b>"
        );
        assert_eq!(
            escape("www.a.com/\u{85}<b>", false),
            "www.a.com/\u{85}&lt;b>"
        );
        assert_eq!(escape("www.a.com/\t<b>", false), "www.a.com/\t\\<b>");
    }

    #[test]
    fn an_autolink_ends_before_a_code_span() {
        let mut out = "see www.a.com/".to_owned();
        end_autolink("", &mut out);
        assert_eq!(out, "see www.a.com/<!-- -->");
        let mut out = "see a.com/ ".to_owned();
        end_autolink("", &mut out);
        assert_eq!(out, "see a.com/ ");
        let mut out = String::new();
        end_autolink("www.a.com/*", &mut out);
        assert_eq!(out, "<!-- -->");
    }

    #[test]
    fn escapes_line_starts() {
        assert_eq!(escape("# not a heading", true), "\\# not a heading");
        assert_eq!(escape("> not a quote", true), "\\> not a quote");
        assert_eq!(escape("- not a list", true), "\\- not a list");
        assert_eq!(escape("1. not a list", true), "1\\. not a list");
        assert_eq!(escape("12) not a list", true), "12\\) not a list");
        assert_eq!(escape("1.5 is fine", true), "1\\.5 is fine");
        assert_eq!(escape("a # b > c - d", true), "a # b > c - d");
        assert_eq!(escape("# fine mid-line", false), "# fine mid-line");
    }

    #[test]
    fn code_spans_avoid_their_own_backticks() {
        assert_eq!(code_span("x"), "`x`");
        assert_eq!(code_span("a`b"), "``a`b``");
        assert_eq!(code_span("`a"), "`` `a ``");
        assert_eq!(code_span("a``b`c"), "```a``b`c```");
    }

    #[test]
    fn titles_are_quoted() {
        assert_eq!(title(Some("a \"b\"")), " \"a \\\"b\\\"\"");
        assert_eq!(title(None), "");
    }
}
