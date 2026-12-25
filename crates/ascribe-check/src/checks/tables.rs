//! `@table` (SPEC §4.14): its address names an array of objects in a JSON
//! file of a source, its columns are keys the rows have, and every cell can
//! be shown.
//!
//! The rules are `ascribe_resolve::table`'s, which the source index reads
//! tables with, so `ascribe check` and the build agree on what a table shows.

use ascribe_resolve::{TableUse, read_table};
use ascribe_syntax::DirectiveLine;

use super::Ctx;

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
        }
    }
}
