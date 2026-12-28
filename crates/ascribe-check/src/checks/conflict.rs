//! `merge-conflict-markers`: a merge conflict's markers left in a page or a
//! fragment, outside a code block, which `ascribe_core::conflict` finds.
//!
//! A file with one gets that error alone: until the conflict is resolved,
//! its text is two versions at once, and a line of `=======` makes the line
//! above it a setext heading, so the file's other checks, and the page-level
//! checks of what's located in it, would only report noise.

use std::collections::HashSet;

use ascribe_core::conflict::{self, Conflict};
use ascribe_core::{FileId, Span, diagnostics};
use ascribe_syntax::{Block, BlockKind, ParseOptions, parse};
use ascribe_workspace::SourceFile;

use crate::Project;

/// The conflicts in `text`, whose parsed blocks are `blocks`, leaving out
/// the lines of code blocks. A conflict missing its `=======` or `>>>>>>>`
/// outside them takes it from a code block after it: when its sides
/// disagree about a code fence, the parse puts them in one.
pub(super) fn in_document(text: &str, blocks: &[Block]) -> Vec<Conflict> {
    if !conflict::may_have(text) {
        return Vec::new();
    }
    let mut code = Vec::new();
    code_spans(blocks, &mut code);
    conflict::find(text, |at| code.iter().any(|span| span.contains(at)))
}

/// Whether `merge-conflict-markers` is reported for `file`: it's on, and the
/// file has a conflict outside its code blocks.
fn is_conflicted(project: &Project, file: &SourceFile) -> bool {
    if file.unreadable.is_some() || !conflict::may_have(&file.text) {
        return false;
    }
    let model = project.model();
    let options = ParseOptions::new(model.directive_schemas())
        .with_file(file.id)
        .with_note_types(model.notes.iter().map(|n| n.name.clone()).collect());
    let doc = parse(&file.text, &options);
    !in_document(&file.text, &doc.blocks).is_empty()
}

/// The source files `merge-conflict-markers` is reported for, whose other
/// diagnostics are left out.
pub(crate) fn conflicted_files(project: &Project) -> HashSet<FileId> {
    if project
        .model()
        .checks
        .is_off(diagnostics::MERGE_CONFLICT_MARKERS)
    {
        return HashSet::new();
    }
    project
        .sources()
        .iter()
        .filter(|file| is_conflicted(project, file))
        .map(|file| file.id)
        .collect()
}

/// The spans of the code blocks in `blocks`, at any depth.
fn code_spans(blocks: &[Block], out: &mut Vec<Span>) {
    for block in blocks {
        match &block.kind {
            BlockKind::CodeBlock(_) => out.push(block.span),
            BlockKind::BlockQuote(q) => code_spans(&q.children, out),
            BlockKind::List(l) => {
                for item in &l.items {
                    code_spans(&item.children, out);
                }
            }
            BlockKind::Container(c) => code_spans(&c.children, out),
            BlockKind::Group(g) => {
                for arm in &g.arms {
                    code_spans(&arm.children, out);
                }
            }
            _ => {}
        }
    }
}
