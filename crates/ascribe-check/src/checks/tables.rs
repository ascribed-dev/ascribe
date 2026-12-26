//! `@table` (SPEC §4.14): its address names an array of objects in a JSON
//! file of a source, its columns are keys the rows have, and every cell can
//! be shown, and a Markdown cell of another repository's data that shows
//! raw HTML, or a link that could run a script, as text.
//!
//! The rules are `ascribe_resolve::table`'s, which the source index reads
//! tables with, so `ascribe check` and the build agree on what a table shows.

use ascribe_core::{Issue, diagnostics};
use ascribe_resolve::{TableUse, read_table};
use ascribe_syntax::DirectiveLine;

use super::Ctx;
use super::text::and;

impl Ctx<'_> {
    /// A `@table`'s problems, from reading it as the build does.
    pub(super) fn check_table(&mut self, line: &DirectiveLine) {
        let table = TableUse::of(line);
        let project = self.project;
        let reading = read_table(
            &table,
            self.model,
            project.file_system(),
            project.code_files(),
            self.id,
        );
        for issue in reading.issues {
            self.report(issue);
        }
        if let Some(shown) = &reading.table {
            self.check_table_links(table.span, &shown.links(table.span));
            // A file from another repository, as its source names it.
            let file = table.written.split('#').next().unwrap_or_default();
            for cell in shown.shown_as_text() {
                let issue = Issue::new(
                    diagnostics::TABLE_CELL_SHOWN_AS_TEXT,
                    self.location(table.span),
                )
                .with_arg("column", cell.column)
                .with_arg("row", cell.row.to_string())
                .with_arg("file", file)
                .with_arg("shown", and(&cell.shown));
                self.report(issue);
            }
        }
    }
}
