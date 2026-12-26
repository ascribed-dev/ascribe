//! The links in `@table`s' Markdown cells that a rename leaves as they are
//! (SPEC §4.14). A cell's link is written in a data file, JSON read through
//! a source, and a rename edits no data file: keeping the author's
//! formatting would take an editor for each format, and a source in another
//! repository is a copy that can't be changed here. So a rename that moves
//! what such a link names, or the page the `@table` is on, says which links
//! it left, and the caller tells the person: `ascribe rename` warns, and the
//! editor shows a message.

use std::collections::HashMap;

use ascribe_core::{LineIndex, RelPath};
use ascribe_resolve::{FileIndex, Local, Target};

use super::{destination_path, remap};
use crate::nav::Ctx;

/// A data file whose links, in the Markdown cells of the `@table`s that
/// read it, name what a rename renames, and which it leaves as they are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableLinksLeft {
    /// The data file, from the project root: under `sources/<name>/` for a
    /// source in another repository.
    pub data: RelPath,
    /// The repository the data file is a copy from, when its source is in
    /// another repository: where it's changed.
    pub repository: Option<String>,
    /// Each `@table` that reads it with such a link: the page or fragment
    /// it's written in, as a content path, and its line, from 1. In path
    /// order, then line order.
    pub tables: Vec<(RelPath, usize)>,
    /// Each link's destination as the data file writes it, once each, in
    /// the order the tables show them.
    pub links: Vec<String>,
}

/// The tables' links a move of the files in `mappings`, each a content path
/// and where it goes, leaves naming the old place: a link to what moves,
/// and a relative link on a page that moves whose path from there changes.
pub fn moved(ctx: &Ctx, mappings: &[(RelPath, RelPath)]) -> Vec<TableLinksLeft> {
    left_by(ctx, |file, local| {
        let Some(target) = &local.path else {
            return false;
        };
        // `#id` alone names the page it's on, wherever that goes.
        if local.written.split('?').next().is_none_or(str::is_empty) {
            return false;
        }
        // The path from where the page is to where the target is, against
        // the path from where each goes: a folder that moves with both
        // breaks no relative link.
        let new_target = remap(target, mappings);
        let new_owner = remap(&file.path, mappings);
        let root_relative = local.written.starts_with('/');
        destination_path(root_relative, &file.path, target)
            != destination_path(root_relative, &new_owner, &new_target)
    })
}

/// The tables' links to a heading of `target` whose id is one of `ids`,
/// which a rename of those ids leaves naming the old one: on `target`, or
/// on a page that includes it (SPEC §4.2).
pub fn to_ids(ctx: &Ctx, target: &RelPath, ids: &[&str]) -> Vec<TableLinksLeft> {
    let mut names_heading = HashMap::new();
    left_by(ctx, |_, local| {
        let (Some(path), Some(fragment)) = (&local.path, &local.fragment) else {
            return false;
        };
        if !ids.contains(&fragment.as_str()) {
            return false;
        }
        *names_heading
            .entry((path.clone(), fragment.clone()))
            .or_insert_with(|| {
                path == target
                    || ctx
                        .snapshot
                        .page_heading(path, fragment)
                        .is_some_and(|(written_in, _)| &written_in == target)
            })
    })
}

/// The tables' links for which `names` says the rename leaves them, by the
/// data file they're written in, in path order.
fn left_by(ctx: &Ctx, mut names: impl FnMut(&FileIndex, &Local) -> bool) -> Vec<TableLinksLeft> {
    let mut out: Vec<TableLinksLeft> = Vec::new();
    for file in ctx.snapshot.files() {
        let links = ctx.snapshot.table_links(&file.path);
        if links.is_empty() {
            continue;
        }
        let mut lines = None;
        for link in links {
            let Target::Local(local) = &link.reference.target else {
                continue;
            };
            if !names(file, local) {
                continue;
            }
            // A table's links are each at its directive line.
            let span = link.reference.span;
            let Some(table) = ctx.snapshot.table_at(&file.path, span) else {
                continue;
            };
            let line = lines
                .get_or_insert_with(|| LineIndex::new(&file.source))
                .line_col(span.start())
                .map_or(1, |at| at.line as usize + 1);
            let at = (file.path.clone(), line);
            let destination = &link.reference.destination;
            let left = match out.iter().position(|left| left.data == table.path) {
                Some(found) => &mut out[found],
                None => {
                    let repository = table
                        .address
                        .split_once(':')
                        .and_then(|(source, _)| ctx.model.source(source))
                        .and_then(|source| source.git.as_ref())
                        .map(|git| git.url.clone());
                    out.push(TableLinksLeft {
                        data: table.path.clone(),
                        repository,
                        tables: Vec::new(),
                        links: Vec::new(),
                    });
                    let last = out.len() - 1;
                    &mut out[last]
                }
            };
            if !left.tables.contains(&at) {
                left.tables.push(at);
            }
            if !left.links.contains(destination) {
                left.links.push(destination.clone());
            }
        }
    }
    for left in &mut out {
        left.tables.sort();
    }
    out.sort_by(|a, b| a.data.cmp(&b.data));
    out
}

/// What the editor says after a rename that leaves `left`: one message
/// naming each data file and the links to change in it. `None` when it
/// leaves none.
pub fn message(left: &[TableLinksLeft]) -> Option<String> {
    if left.is_empty() {
        return None;
    }
    let each: Vec<String> = left
        .iter()
        .map(|left| {
            let place = match &left.repository {
                Some(repository) => format!("{} (from {repository})", left.data),
                None => left.data.to_string(),
            };
            let tables: Vec<String> = left
                .tables
                .iter()
                .map(|(page, line)| format!("{page}:{line}"))
                .collect();
            format!(
                "{} in {place}, which {}",
                listed(&left.links),
                read_by(&tables)
            )
        })
        .collect();
    Some(format!(
        "The rename doesn't change links in data files. Change them by hand: {}.",
        each.join("; ")
    ))
}

/// `items`, each in backticks, as a sentence lists them: `a`, `a` and `b`,
/// or `a`, `b`, and `c`.
pub fn listed(items: &[String]) -> String {
    let quoted: Vec<String> = items.iter().map(|i| format!("`{i}`")).collect();
    match quoted.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// The tables at `places`, each `page:line`, as the subject that reads a
/// data file: `the @table at a.md:7 reads`, or `the @tables at a.md:7 and
/// b.md:3 read`.
pub fn read_by(places: &[String]) -> String {
    let list = match places {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    };
    if places.len() == 1 {
        format!("the @table at {list} reads")
    } else {
        format!("the @tables at {list} read")
    }
}
