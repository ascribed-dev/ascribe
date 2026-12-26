//! Inline content as site markdown: what the resolved inlines say, written so
//! that a CommonMark parser with raw HTML enabled reads back the same text.
//!
//! It differs from the plain output's inline writer in what the site output
//! keeps: raw inline HTML passes through unchanged (the Astro profile
//! requires `html = true` is only for the plain output), an image
//! followed by its attribute marker, links as the
//! consumer's routes and URLs, and a glossary link with its term's
//! definition as the title and a marker naming the term (element contract
//! §7).

use ascribe_core::{AssetUse, AttributeValue, names};
use ascribe_resolve::{LinkTarget, RefKind, ResolvedBlock, ResolvedLink};
use ascribe_syntax::{Image, Inline, InlineKind, Link, LinkForm};

use super::blocks::Renderer;
use super::element::marker;
use crate::assets::{encode_path, markdown_destination};
use crate::labels::{plain_text, sourced_inlines};
use crate::plain::inline::{code_span, end_autolink, escape, escape_after, last_word, title};

/// How inline content is written.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Mode {
    /// The content must stay on one line (headings, table cells, summaries):
    /// a line break is a space.
    pub one_line: bool,
    /// An image is written as its alt text: the content is going into raw
    /// HTML (a `<summary>`), where a markdown image can't be processed.
    pub images_as_alt: bool,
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
}

/// Writes `inlines`, using `block`'s resolved links and glossary uses.
pub(crate) fn render(
    r: &Renderer<'_>,
    block: &ResolvedBlock,
    inlines: &[Inline],
    mode: Mode,
) -> String {
    let mut st = State {
        out: String::new(),
        before: String::new(),
        line_start: true,
    };
    write(r, block, inlines, mode, &mut st);
    st.out
}

fn write(r: &Renderer<'_>, block: &ResolvedBlock, inlines: &[Inline], mode: Mode, st: &mut State) {
    for inline in inlines {
        match &inline.kind {
            InlineKind::Text(text) => escape_into(text, st),
            // Raw HTML passes through unchanged (SPEC §9.5, "HTML
            // passthrough"): an author's own `ascribe-attributes` element
            // gets its effect too.
            InlineKind::Html(html) => {
                st.out.push_str(html);
                st.line_start = false;
            }
            InlineKind::Phrase(p) => escape_into(&format!("{{{}}}", p.key), st),
            InlineKind::Code(code) => {
                end_autolink(&st.before, &mut st.out);
                st.out.push_str(&code_span(code));
                st.line_start = false;
            }
            InlineKind::SoftBreak | InlineKind::HardBreak if mode.one_line => space(st),
            InlineKind::SoftBreak => {
                st.out.push('\n');
                st.line_start = true;
            }
            InlineKind::HardBreak => {
                st.out.push_str("\\\n");
                st.line_start = true;
            }
            InlineKind::Emphasis(children) => marked(r, block, children, "*", mode, st),
            InlineKind::Strong(children) => marked(r, block, children, "**", mode, st),
            InlineKind::Link(link) => {
                end_autolink(&st.before, &mut st.out);
                link_inline(r, block, inline, link, mode, st);
            }
            InlineKind::Image(image) => {
                end_autolink(&st.before, &mut st.out);
                image_inline(r, block, inline, image, mode, st);
            }
        }
    }
}

fn space(st: &mut State) {
    if !st.out.ends_with(' ') && !st.out.is_empty() {
        st.out.push(' ');
    }
}

fn marked(
    r: &Renderer<'_>,
    block: &ResolvedBlock,
    children: &[Inline],
    marker: &str,
    mode: Mode,
    st: &mut State,
) {
    let mut inner = State {
        out: String::new(),
        before: format!("{}{}{marker}", st.before, last_word(&st.out)),
        line_start: false,
    };
    write(r, block, children, mode, &mut inner);
    st.line_start = st.line_start && inner.out.is_empty();
    if inner.out.trim().is_empty() {
        st.out.push_str(&inner.out);
    } else {
        st.out.push_str(marker);
        st.out.push_str(&inner.out);
        st.out.push_str(marker);
        st.line_start = false;
    }
}

fn resolved<'a>(
    block: &'a ResolvedBlock,
    node: &Inline,
    kind: RefKind,
) -> Option<&'a ResolvedLink> {
    block.link_of(node, kind)
}

fn link_inline(
    r: &Renderer<'_>,
    block: &ResolvedBlock,
    node: &Inline,
    link: &Link,
    mode: Mode,
    st: &mut State,
) {
    let resolved = resolved(block, node, RefKind::Link);
    // A file through a source: its path, as code, and no link (SPEC §5.2).
    if let Some(LinkTarget::Sourced { path, .. }) = resolved.map(|l| &l.target) {
        let shown = sourced_inlines(&link.children, node.span, path);
        write(r, block, &shown, mode, st);
        return;
    }
    let mut term = None;
    // A link out of a line says which line it leads to (element contract
    // §10).
    let line = match resolved.map(|l| &l.target) {
        Some(LinkTarget::Page { line, .. }) => line.clone(),
        _ => None,
    };
    let destination = match resolved.map(|l| &l.target) {
        Some(LinkTarget::External) => markdown_destination(&link.destination),
        // A link an author wrote to a term's heading is a use of the term
        // (SPEC §5.4), and carries its definition and marker too.
        Some(LinkTarget::Page { url, .. }) => {
            term = r.glossary_term(block, link, url);
            markdown_destination(url)
        }
        Some(LinkTarget::Asset { path, fragment }) => {
            asset_destination(r, path, fragment.as_deref(), AssetUse::Link)
        }
        Some(LinkTarget::Operation { address, .. }) => markdown_destination(address),
        // A link the build couldn't resolve is an error the checks report; if
        // one gets here anyway, its text stays and the link goes.
        // A file through a source is written above, before this.
        Some(LinkTarget::Unresolved | LinkTarget::Sourced { .. }) => {
            write(r, block, &link.children, mode, st);
            return;
        }
        // A glossary link (SPEC §5.4): an ordinary link to the term's route,
        // with its definition as the title and a marker naming the term
        // (element contract §7).
        None => {
            term = r.glossary_term(block, link, &link.destination);
            markdown_destination(&link.destination)
        }
    };
    if link.form == LinkForm::Autolink
        && matches!(resolved.map(|l| &l.target), Some(LinkTarget::External))
        && !destination.starts_with('<')
        && !link.destination.is_empty()
    {
        st.out.push_str(&format!("<{}>", link.destination));
        st.line_start = false;
        return;
    }
    let text = render(r, block, &link.children, mode);
    let shown = term
        .as_ref()
        .map(|(_, definition)| definition.as_str())
        .or(link.title.as_deref());
    st.out
        .push_str(&format!("[{text}]({destination}{})", title(shown)));
    // Directly after the link, with nothing between: the marker that gives
    // the `<a>` its attributes.
    let mut attributes = Vec::new();
    if let Some((id, _)) = term {
        attributes.push((names::DATA_TERM.to_owned(), id));
    }
    if let Some(line) = line {
        attributes.push((names::DATA_RELEASE_LINE.to_owned(), line));
    }
    if !attributes.is_empty() {
        st.out.push_str(&marker(&attributes));
    }
    st.line_start = false;
}

fn image_inline(
    r: &Renderer<'_>,
    block: &ResolvedBlock,
    node: &Inline,
    image: &Image,
    mode: Mode,
    st: &mut State,
) {
    let resolved = resolved(block, node, RefKind::Image);
    let alt = escape(&plain_text(&image.children), false);
    st.line_start = false;
    if mode.images_as_alt {
        st.out.push_str(&alt);
        return;
    }
    let destination = match resolved.map(|l| &l.target) {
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
    let Some(destination) = destination else {
        st.out.push_str(&alt);
        return;
    };
    st.out.push_str(&format!(
        "![{alt}]({destination}{})",
        title(image.title.as_deref())
    ));
    // Directly after the image, with nothing between: the marker that gives
    // the `<img>` its attributes, and with `[images] enlarge` on, the one
    // that lets a reader open it larger (element contract §13).
    let mut attributes = image_attributes(r, image);
    if r.model.enlarge_images {
        attributes.push((names::DATA_ENLARGE.to_owned(), String::new()));
    }
    if !attributes.is_empty() {
        st.out.push_str(&marker(&attributes));
    }
}

/// The attributes an image carries: those written and the model's defaults,
/// in the order the content model declares them, then any it doesn't declare
/// in written order. A value set's members are joined with spaces; other
/// values are their text.
// A declared default reaches every image, as a widget's
// does.
fn image_attributes(r: &Renderer<'_>, image: &Image) -> Vec<(String, String)> {
    let written = image.attributes.as_ref().map(|a| &a.block);
    let mut out: Vec<(String, String)> = Vec::new();
    for declared in &r.model.image_attributes {
        let value = written
            .and_then(|b| b.get(&declared.key))
            .and_then(|a| a.value.as_ref())
            .map(value_text)
            .or_else(|| declared.default.as_ref().map(super::blocks::default_text));
        if let Some(value) = value {
            out.push((declared.key.clone(), value));
        }
    }
    if let Some(block) = written {
        for attribute in &block.attributes {
            let declared = r
                .model
                .image_attributes
                .iter()
                .any(|d| d.key == attribute.key);
            let repeated = out.iter().any(|(k, _)| *k == attribute.key);
            if let (false, false, Some(value)) = (declared, repeated, &attribute.value) {
                out.push((attribute.key.clone(), value_text(value)));
            }
        }
    }
    out
}

/// A value as the marker or an element attribute holds it.
pub(crate) fn value_text(value: &AttributeValue) -> String {
    value.members().join(" ")
}

/// The reference to an asset's copy, as a markdown destination.
fn asset_destination(
    r: &Renderer<'_>,
    path: &ascribe_core::RelPath,
    fragment: Option<&str>,
    usage: AssetUse,
) -> String {
    let placement = r.page.asset(path, usage);
    // A published copy's reference is a URL, already encoded; a mirrored
    // one is a relative path, where `%`, `#`, and `?` need encoding.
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

fn escape_into(text: &str, st: &mut State) {
    if text.is_empty() {
        return;
    }
    let before = format!("{}{}", st.before, last_word(&st.out));
    st.out.push_str(&escape_after(text, st.line_start, &before));
    st.line_start = st.line_start && text.chars().all(char::is_whitespace);
}
