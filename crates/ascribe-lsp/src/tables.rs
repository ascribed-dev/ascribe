//! `@table` in the editor (SPEC §4.14): Go to Definition on its address
//! opens the data file at the value its pointer names, and a hover says
//! which file it reads and what the table shows.

use ascribe_core::{FileId, LineIndex};
use ascribe_resolve::{CodeFiles, FileSystem, TableUse, read_table, table_target};

use crate::examples::{code_span, escape};
use crate::nav::Ctx;
use crate::uri::path_to_uri;

/// Where a `@table`'s data is: the value its pointer names, or the data
/// file's first line when the pointer names nothing. `None` when the address
/// names no JSON file, as a broken link goes nowhere.
pub(crate) fn table_definition(ctx: &Ctx, table: &TableUse) -> Option<lsp_types::Location> {
    let Some(Ok(address)) = &table.address else {
        return None;
    };
    let fs: &dyn FileSystem = &*ctx.fs;
    let (file, place) = table_target(address, &ctx.model, fs, &CodeFiles::new())?;
    let range = place
        .map(|span| ctx.encoding.range(&LineIndex::new(&file.text), span))
        .unwrap_or_default();
    let path = ascribe_core::path::normalize(&ctx.config.parent()?.join(file.path.as_str()));
    Some(lsp_types::Location {
        uri: path_to_uri(&path)?,
        range,
    })
}

/// What a hover on a `@table`'s address says: the data file, as a link that
/// opens it, the pointer, and how many rows and columns the table has.
/// `None` when the table has an error: its problem says why.
pub(crate) fn table_hover(ctx: &Ctx, table: &TableUse) -> Option<String> {
    let Some(Ok(address)) = &table.address else {
        return None;
    };
    let fs: &dyn FileSystem = &*ctx.fs;
    // Read now, not as the page last resolved it. The problems' file doesn't
    // matter: they aren't shown here.
    let read = read_table(table, &ctx.model, fs, &CodeFiles::new(), FileId::new(0)).table?;
    let file = read.path.as_str().to_owned();
    let mut out = match path_to_uri(&ctx.config.parent()?.join(&file)) {
        Some(uri) => format!("[{}](<{}>)", escape(&file), uri.as_str()),
        None => code_span(&file),
    };
    if !address.pointer.is_empty() {
        out.push_str(&format!(", at {}", code_span(&address.pointer)));
    }
    let rows = read.rows.len();
    let columns = read.headers.len();
    out.push_str(&format!(
        "\n\n{rows} {}, {columns} {}: {}",
        if rows == 1 { "row" } else { "rows" },
        if columns == 1 { "column" } else { "columns" },
        read.headers
            .iter()
            .map(|h| code_span(h))
            .collect::<Vec<_>>()
            .join(", ")
    ));
    Some(out)
}
