//! Inline Markdown from outside a source file, read as a table cell reads
//! it: a `@table` column read as Markdown (SPEC §4.14).

use ascribe_core::Span;

use crate::{BlockKind, Inline, InlineKind, ParseOptions, parse};

/// The inline content of `text` read as one table cell (SPEC §4.14): inline
/// Markdown, with phrase candidates (SPEC §5.1), and no block constructs, so
/// `1. Run it` is text and not a list. A line break is a space, and `|` is
/// text. Every node's span is `at`, the place in the source file the text is
/// shown for, since the text isn't in it.
pub fn cell_inlines(text: &str, at: Span) -> Vec<Inline> {
    let one_line = text.replace("\r\n", " ").replace(['\n', '\r'], " ");
    if one_line.trim().is_empty() {
        return Vec::new();
    }
    // The text as the header cell of a table of its own: a header cell is
    // read as inline content, with no row attributes at its end.
    let source = format!("| {} |\n| --- |\n", one_line.replace('|', "\\|"));
    let mut document = parse(&source, &ParseOptions::default());
    let inlines = match document.blocks.first_mut().map(|b| &mut b.kind) {
        Some(BlockKind::Table(table)) => table
            .rows
            .first_mut()
            .and_then(|row| row.cells.first_mut())
            .map(|cell| std::mem::take(&mut cell.inlines)),
        _ => None,
    };
    let mut inlines = inlines.unwrap_or_else(|| {
        vec![Inline {
            span: at,
            kind: InlineKind::Text(one_line.trim().to_owned()),
        }]
    });
    place(&mut inlines, at);
    inlines
}

/// Gives every node, and every span inside one, the span `at`.
fn place(inlines: &mut [Inline], at: Span) {
    for inline in inlines {
        inline.span = at;
        match &mut inline.kind {
            InlineKind::Emphasis(children) | InlineKind::Strong(children) => place(children, at),
            InlineKind::Link(link) => {
                link.label = link.label.map(|_| at);
                for phrase in &mut link.destination_phrases {
                    phrase.span = at;
                    phrase.key_span = at;
                }
                place(&mut link.children, at);
            }
            InlineKind::Image(image) => {
                image.label = image.label.map(|_| at);
                image.alt = at;
                // An attribute block's spans would point into text that
                // isn't in the file; a cell's image has none.
                image.attributes = None;
                for phrase in &mut image.destination_phrases {
                    phrase.span = at;
                    phrase.key_span = at;
                }
                place(&mut image.children, at);
            }
            InlineKind::Phrase(phrase) => {
                phrase.span = at;
                phrase.key_span = at;
            }
            InlineKind::Text(_)
            | InlineKind::Code(_)
            | InlineKind::SoftBreak
            | InlineKind::HardBreak
            | InlineKind::Html(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(inlines: &[Inline]) -> Vec<&InlineKind> {
        inlines.iter().map(|i| &i.kind).collect()
    }

    #[test]
    fn a_cell_is_inline_markdown_with_phrases() {
        let at = Span::new(3, 9);
        let inlines = cell_inlines("Use `x` with *{product}*", at);
        assert!(inlines.iter().all(|i| i.span == at));
        assert!(matches!(
            kinds(&inlines)[..],
            [
                InlineKind::Text(_),
                InlineKind::Code(_),
                InlineKind::Text(_),
                InlineKind::Emphasis(_)
            ]
        ));
        let InlineKind::Emphasis(children) = &inlines[3].kind else {
            unreachable!("matched above");
        };
        assert!(
            matches!(&children[0].kind, InlineKind::Phrase(p) if p.key == "product" && p.span == at)
        );
    }

    #[test]
    fn block_markup_and_pipes_are_text() {
        let at = Span::new(0, 1);
        let text = |s: &str| match kinds(&cell_inlines(s, at))[..] {
            [InlineKind::Text(t)] => t.clone(),
            ref other => format!("{other:?}"),
        };
        assert_eq!(text("1. Run it"), "1. Run it");
        assert_eq!(text("# Not a heading"), "# Not a heading");
        assert_eq!(text("a | b"), "a | b");
        assert_eq!(text("two\nlines"), "two lines");
        assert!(cell_inlines("  ", at).is_empty());
    }
}
