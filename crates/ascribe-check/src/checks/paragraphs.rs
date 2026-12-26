//! `paragraph-long`: a paragraph longer than the limit, in words as a reader
//! sees them. It's off unless `[checks]` names it.
//!
//! The paragraphs counted are the prose a reader reads as one block: a
//! paragraph at the top level, in a container, or in an arm of a group, and
//! a list item's paragraphs after its first. A list item's first paragraph,
//! a table, a quote, a heading, a directive's text, and code are left out.
//! The words are the paragraph's plain text, as a heading's slug is computed
//! from it: phrases replaced by their values, a link counted by its text, and
//! a picture and raw HTML not at all.

use ascribe_core::{Issue, diagnostics};
use ascribe_syntax::{Block, BlockKind, Inline};

use super::Ctx;

/// The words a paragraph may have when `[checks.paragraph-long]` sets no
/// `limit`.
pub(crate) const PARAGRAPH_LIMIT: u64 = 150;

/// The words past which `paragraph-long` reports a paragraph:
/// `[checks.paragraph-long] limit`, or [`PARAGRAPH_LIMIT`].
fn paragraph_limit(checks: &ascribe_model::Checks) -> u64 {
    checks
        .limit(diagnostics::PARAGRAPH_LONG)
        .unwrap_or(PARAGRAPH_LIMIT)
}

impl Ctx<'_> {
    /// Reports each paragraph of the file longer than the limit.
    pub(super) fn check_paragraphs(&mut self, blocks: &[Block]) {
        let checks = &self.model.checks;
        if checks.is_off(diagnostics::PARAGRAPH_LONG) {
            return;
        }
        let limit = paragraph_limit(checks);
        self.long_paragraphs(blocks, limit);
    }

    fn long_paragraphs(&mut self, blocks: &[Block], limit: u64) {
        for block in blocks {
            match &block.kind {
                BlockKind::Paragraph(p) => {
                    let words = self.words(&p.inlines);
                    if words > limit {
                        let issue =
                            Issue::new(diagnostics::PARAGRAPH_LONG, self.location(block.span))
                                .with_arg("words", words.to_string())
                                .with_arg("limit", limit.to_string());
                        self.report(issue);
                    }
                }
                BlockKind::List(l) => {
                    for item in &l.items {
                        // An item's first paragraph is the item itself, read
                        // as one entry of the list.
                        let rest = match item.children.first() {
                            Some(first) if matches!(first.kind, BlockKind::Paragraph(_)) => {
                                &item.children[1..]
                            }
                            _ => &item.children[..],
                        };
                        self.long_paragraphs(rest, limit);
                    }
                }
                BlockKind::Container(c) => self.long_paragraphs(&c.children, limit),
                BlockKind::Group(g) => {
                    for arm in &g.arms {
                        self.long_paragraphs(&arm.children, limit);
                    }
                }
                _ => {}
            }
        }
    }

    /// The words of a paragraph, as a reader sees them.
    fn words(&self, inlines: &[Inline]) -> u64 {
        let text = ascribe_resolve::heading_text(inlines, self.model);
        text.split_whitespace().count() as u64
    }
}
