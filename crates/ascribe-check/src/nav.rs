//! The navigation file, `ascribe.nav` (SPEC §7.8): the problems reading it
//! (`nav-invalid`), and, once it reads, what it says against what the
//! project has:
//!
//! - In the file, at the value each is about: a `folder` that isn't a
//!   section and is close to one's, or names a folder of fragments, by
//!   its name or by `[fragments]`' patterns (`nav-folder-unknown`), a `pages` entry that isn't a page in
//!   the folder or names its `index.md` (`nav-page-unknown`), each with an
//!   unsafe fix to the closest name; and a folder listed twice, or a page
//!   named twice in one `pages`, at the second (`nav-duplicate`), with a
//!   safe fix that removes it.
//! - At a section's `pages`, once for the section: the pages it leaves
//!   out (`nav-page-unplaced`), unless they're `unlisted` or drafts, which
//!   no sidebar shows, named in one list, each a related place. On a page: the first page of a
//!   section the file leaves out where it lists a sibling, unless its own
//!   page beside its folder places it (`nav-section-unplaced`). Each is
//!   advice with a safe fix to the file: a section's appends every page it
//!   names, and the file's appends every section, in the order the
//!   navigation has them now, so applying it changes no order a reader
//!   sees; each `nav-section-unplaced` offers the same fix, which `--fix`
//!   applies once.
//! - At a `folder` that isn't a section and isn't close to one's: a
//!   section left with no pages, which every navigation leaves out
//!   (`nav-section-empty`), advice without a fix, since the table is
//!   right again once a page is added there.
//!
//! - The parts (decision #1613): a second `[[parts]]` table with a label
//!   already used, at its label (`nav-part-duplicate`), with a safe fix
//!   that removes it; a `part` on a nested section's table
//!   (`nav-part-nested`), with a safe fix that removes the line; and a
//!   `part` naming no part (`nav-part-unknown`), with an unsafe fix to the
//!   closest label. Advice: a part that holds no group (`nav-part-empty`),
//!   at its label, and in a file with parts, a top section's table or the
//!   root's with no `part` (`nav-part-missing`), at its `folder`, with a
//!   safe fix that adds the part it's in now.
//!
//! And whether or not there's a file, a folder with an `index.md` and a
//! page beside it with its name (`section-page-both`), on the `index.md`.
//!
//! The fixes are edits to the file's text that keep its comments and
//! layout: a name in place of a name, an entry or a table taken out with
//! its own lines, and names or tables added after the last.

use std::collections::{BTreeMap, BTreeSet};

use ascribe_core::{
    Applicability, DiagnosticSlug, FileId, Fix, Issue, Location, RelPath, TextEdit, diagnostics,
};
use ascribe_model::nav_text::{
    add_to_table, append_names, item_span, key_line, part_table_span, table_span, toml_string,
};
use ascribe_model::{Checks, Listing, NavFile, NavSection};
use ascribe_resolve::{FileKind, Navigation, Section};

use crate::across::title_span;
use crate::checks::text::{quoted_and, quoted_list, suggest};
use crate::project::NAV_FILE_ID;
use crate::{Diagnostic, Project};

/// What the checks found, by file: the navigation file's own under its id,
/// and the pages' under theirs, each list in source order. `index` is the
/// project's source index. With `errors_only`, the advice runs only when
/// `[checks]` raises it to an error.
pub(crate) fn check(
    project: &Project,
    index: &ascribe_resolve::Project,
    errors_only: bool,
) -> BTreeMap<FileId, Vec<Diagnostic>> {
    let mut issues: Vec<Issue> = Vec::new();
    both(index, &mut issues);
    if let Some(Err(problems)) = project.nav() {
        issues.extend(problems.iter().cloned());
    }
    if let (Some(Ok(nav)), Some(entry)) = (project.nav(), project.file(NAV_FILE_ID)) {
        let checks = &project.model().checks;
        let runs = |slug| runs(checks, slug, errors_only);
        let navigation = Navigation::of(index, Some(nav));
        let checker = Checker {
            nav,
            text: entry.text,
            index,
            navigation: &navigation,
            sections: sections(&navigation.root),
            empty: runs(diagnostics::NAV_SECTION_EMPTY),
        };
        checker.file(&mut issues);
        if runs(diagnostics::NAV_PART_EMPTY) {
            checker.empty_parts(&mut issues);
        }
        if runs(diagnostics::NAV_PART_MISSING) {
            checker.missing_parts(&mut issues);
        }
        if runs(diagnostics::NAV_PAGE_UNPLACED) {
            checker.unplaced_pages(&mut issues);
        }
        if runs(diagnostics::NAV_SECTION_UNPLACED) {
            checker.unplaced_sections(&navigation.root, &mut issues);
        }
    }
    let mut out: BTreeMap<FileId, Vec<Diagnostic>> = BTreeMap::new();
    for issue in &issues {
        out.entry(issue.location.file)
            .or_default()
            .push(Diagnostic::from_issue(issue));
    }
    for list in out.values_mut() {
        list.sort_by_key(|d| d.location.span);
    }
    out
}

/// Whether a check runs: it's on and, when only errors count, `[checks]`
/// raises it to an error.
fn runs(checks: &Checks, slug: DiagnosticSlug, errors_only: bool) -> bool {
    !checks.is_off(slug)
        && (!errors_only || checks.level(slug) == Some(ascribe_model::CheckLevel::Error))
}

/// `section-page-both`: each folder with an `index.md` and the page beside
/// it with its name, on the `index.md`.
fn both(index: &ascribe_resolve::Project, out: &mut Vec<Issue>) {
    for page in index.files().filter(|f| f.kind == FileKind::Page) {
        let Some(folder) = page.path.as_str().strip_suffix("/index.md") else {
            continue;
        };
        let Some(beside) = RelPath::parse(&format!("{folder}.md")).ok() else {
            continue;
        };
        if index
            .file(&beside)
            .is_some_and(|f| f.kind == FileKind::Page)
        {
            out.push(
                Issue::new(
                    diagnostics::SECTION_PAGE_BOTH,
                    Location::new(page.file, title_span(page)),
                )
                .with_arg("folder", format!("{folder}/"))
                .with_arg("page", beside.as_str().to_owned()),
            );
        }
    }
}

/// Every section of the navigation, by folder.
fn sections(root: &Section) -> BTreeMap<String, &Section> {
    let mut out = BTreeMap::new();
    let mut stack = vec![root];
    while let Some(section) = stack.pop() {
        out.insert(section.folder.clone(), section);
        stack.extend(section.sections.iter());
    }
    out
}

struct Checker<'a> {
    nav: &'a NavFile,
    text: &'a str,
    index: &'a ascribe_resolve::Project,
    navigation: &'a Navigation,
    sections: BTreeMap<String, &'a Section>,
    /// Whether `nav-section-empty` runs.
    empty: bool,
}

impl Checker<'_> {
    /// The file's own problems.
    fn file(&self, out: &mut Vec<Issue>) {
        let mut labels: BTreeSet<&str> = BTreeSet::new();
        for part in &self.nav.parts {
            if labels.insert(&part.label) {
                continue;
            }
            let mut issue = Issue::new(
                diagnostics::NAV_PART_DUPLICATE,
                Location::new(NAV_FILE_ID, part.label_span),
            )
            .with_arg("part", part.label.clone());
            if let Some(span) = part_table_span(self.text, part.label_span) {
                issue = issue.with_fix(fix(
                    format!("Remove the second part `{}`", part.label),
                    vec![TextEdit::delete(span)],
                    Applicability::Safe,
                ));
            }
            out.push(issue);
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for entry in &self.nav.sections {
            let at = Location::new(NAV_FILE_ID, entry.folder_span);
            if !seen.insert(&entry.folder) {
                let mut issue = Issue::new(diagnostics::NAV_DUPLICATE, at)
                    .with_arg("folder", entry.folder.clone());
                if let Some(span) = table_span(self.text, entry.folder_span) {
                    issue = issue.with_fix(fix(
                        format!("Remove the second table of `{}`", entry.folder),
                        vec![TextEdit::delete(span)],
                        Applicability::Safe,
                    ));
                }
                out.push(issue);
                continue;
            }
            out.extend(self.part(entry));
            let Some(section) = self.sections.get(&entry.folder) else {
                out.extend(self.unknown_folder(entry, at));
                continue;
            };
            self.pages(entry, section, out);
        }
    }

    /// The problem with a table's `part`: `nav-part-nested` on a nested
    /// section's, with a safe fix that removes the line, else
    /// `nav-part-unknown` where it names no part, with an unsafe fix to the
    /// closest part's label.
    fn part(&self, entry: &NavSection) -> Option<Issue> {
        let (label, span) = entry.part.as_ref()?;
        let at = Location::new(NAV_FILE_ID, *span);
        let path = entry.folder.trim_end_matches('/');
        if let Some((top, _)) = path.split_once('/') {
            let mut issue = Issue::new(diagnostics::NAV_PART_NESTED, at)
                .with_arg("folder", entry.folder.clone())
                .with_arg("top", format!("{top}/"));
            if let Some(line) = key_line(self.text, entry.folder_span, "part") {
                issue = issue.with_fix(fix(
                    format!("Remove `part` from `{}`", entry.folder),
                    vec![TextEdit::delete(line)],
                    Applicability::Safe,
                ));
            }
            return Some(issue);
        }
        if self.nav.part(label).is_some() {
            return None;
        }
        let labels: Vec<&str> = self.navigation.parts.iter().map(String::as_str).collect();
        let issue = Issue::new(diagnostics::NAV_PART_UNKNOWN, at)
            .with_arg("part", label.clone())
            .with_arg("values", quoted_list(&labels));
        if labels.is_empty() {
            return Some(issue.with_variant("none"));
        }
        Some(match closest(label, labels.iter().copied()) {
            Some(suggestion) => issue
                .with_variant("suggestion")
                .with_arg("suggestion", suggestion.to_owned())
                .with_fix(fix(
                    format!("Change the part to `{suggestion}`"),
                    vec![TextEdit::replace(*span, toml_string(suggestion))],
                    Applicability::Unsafe,
                )),
            None => issue,
        })
    }

    /// `nav-part-empty`, at the label of each part that holds no group in
    /// the project's navigation: no top section, and not the root's group
    /// with a page.
    fn empty_parts(&self, out: &mut Vec<Issue>) {
        let root = &self.navigation.root;
        let root_group = root.page.is_some()
            || root
                .pages
                .iter()
                .any(|p| !root.sections.iter().any(|s| s.page.as_ref() == Some(p)));
        for (at, label) in self.navigation.parts.iter().enumerate() {
            let held =
                root.sections.iter().any(|s| s.part == at) || (root_group && root.part == at);
            if held {
                continue;
            }
            let Some(part) = self.nav.parts.iter().find(|p| &p.label == label) else {
                continue;
            };
            out.push(
                Issue::new(
                    diagnostics::NAV_PART_EMPTY,
                    Location::new(NAV_FILE_ID, part.label_span),
                )
                .with_arg("part", label.clone()),
            );
        }
    }

    /// `nav-part-missing`, in a file with parts, at the `folder` of each top
    /// section's table, and the root's, that has no `part`, naming the part
    /// it's in, with a safe fix that adds it, so nothing moves.
    fn missing_parts(&self, out: &mut Vec<Issue>) {
        if self.navigation.parts.is_empty() {
            return;
        }
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for entry in &self.nav.sections {
            if !seen.insert(&entry.folder)
                || entry.part.is_some()
                || entry.folder.trim_end_matches('/').contains('/')
            {
                continue;
            }
            let Some(section) = self.sections.get(&entry.folder) else {
                continue;
            };
            let Some(part) = self.navigation.parts.get(section.part) else {
                continue;
            };
            let mut issue = Issue::new(
                diagnostics::NAV_PART_MISSING,
                Location::new(NAV_FILE_ID, entry.folder_span),
            )
            .with_arg("folder", entry.folder.clone())
            .with_arg("part", part.clone());
            if entry.folder.is_empty() {
                issue = issue.with_variant("root");
            }
            let line = format!("part = {}", toml_string(part));
            if let Some(edit) = add_to_table(self.text, entry.folder_span, &line) {
                issue = issue.with_fix(fix(
                    format!("Add `{line}` to `{}`'s table", entry.folder),
                    vec![edit],
                    Applicability::Safe,
                ));
            }
            out.push(issue);
        }
    }

    /// What a `folder` that isn't a section is: `nav-folder-unknown`, with
    /// the closest section's folder, when one is close enough to be what
    /// was meant, or when it names a folder of fragments, which no page
    /// added would make a section; else `nav-section-empty`, a section left
    /// with no pages, when that check runs.
    fn unknown_folder(&self, entry: &NavSection, at: Location) -> Option<Issue> {
        let issue = Issue::new(diagnostics::NAV_FOLDER_UNKNOWN, at)
            .with_arg("folder", entry.folder.clone());
        if let Some(folder) = closest(&entry.folder, self.sections.keys().map(String::as_str)) {
            return Some(
                issue
                    .with_variant("suggestion")
                    .with_arg("suggestion", folder.to_owned())
                    .with_fix(fix(
                        format!("Change the folder to `{folder}`"),
                        vec![TextEdit::replace(entry.folder_span, toml_string(folder))],
                        Applicability::Unsafe,
                    )),
            );
        }
        // A folder of fragments: its name or a folder's above it begins
        // with `_`, or `[fragments]`' patterns make a page there one.
        if self
            .index
            .model()
            .is_fragment(&format!("{}index.md", entry.folder))
        {
            return Some(issue);
        }
        self.empty.then(|| {
            Issue::new(diagnostics::NAV_SECTION_EMPTY, at).with_arg("folder", entry.folder.clone())
        })
    }

    /// The problems of a listed section's `pages`.
    fn pages(&self, entry: &NavSection, section: &Section, out: &mut Vec<Issue>) {
        let Some(pages) = &entry.pages else {
            return;
        };
        let names: Vec<&str> = section.pages.iter().map(name).collect();
        let own_index = section
            .page
            .as_ref()
            .is_some_and(|p| p.as_str() == format!("{}index.md", section.folder));
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for (i, (written, span)) in pages.iter().enumerate() {
            let at = Location::new(NAV_FILE_ID, *span);
            if names.contains(&written.as_str()) {
                if !seen.insert(written) {
                    let mut issue = Issue::new(diagnostics::NAV_DUPLICATE, at)
                        .with_variant("page")
                        .with_arg("folder", entry.folder.clone())
                        .with_arg("name", written.clone());
                    if let Some(span) = item_span(self.text, pages, i) {
                        issue = issue.with_fix(fix(
                            format!("Remove the second `{written}`"),
                            vec![TextEdit::delete(span)],
                            Applicability::Safe,
                        ));
                    }
                    out.push(issue);
                }
                continue;
            }
            let issue = Issue::new(diagnostics::NAV_PAGE_UNKNOWN, at)
                .with_arg("folder", entry.folder.clone())
                .with_arg("name", written.clone())
                .with_arg("values", quoted_list(&names));
            let issue = if written == "index.md" && own_index {
                issue.with_variant("own")
            } else if written.contains('/') {
                issue.with_variant("slash")
            } else if names.is_empty() {
                issue.with_variant("none")
            } else {
                match closest(written, names.iter().copied()) {
                    Some(name) => issue
                        .with_variant("suggestion")
                        .with_arg("suggestion", name.to_owned())
                        .with_fix(fix(
                            format!("Change it to `{name}`"),
                            vec![TextEdit::replace(*span, toml_string(name))],
                            Applicability::Unsafe,
                        )),
                    None => issue,
                }
            };
            out.push(issue);
        }
    }

    /// `nav-page-unplaced`, once for each listed section whose `pages`
    /// leaves out a page that isn't `unlisted` or a draft (no sidebar shows
    /// one that is, SPEC §7.8, so it has no place to need yet), at the
    /// section's `pages`, naming the pages it leaves out, each a related
    /// place.
    fn unplaced_pages(&self, out: &mut Vec<Issue>) {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        for entry in &self.nav.sections {
            if !seen.insert(&entry.folder) {
                continue;
            }
            let (Some(section), Some(written), Some(list)) = (
                self.sections.get(&entry.folder),
                &entry.pages,
                entry.pages_span,
            ) else {
                continue;
            };
            let named: BTreeSet<&str> = written.iter().map(|(n, _)| n.as_str()).collect();
            // The navigation has the pages the list names first, then the
            // rest by title: the order to append them in.
            let left: Vec<&RelPath> = section
                .pages
                .iter()
                .filter(|p| !named.contains(name(p)) && !self.unlisted(p) && !self.draft(p))
                .collect();
            let names: Vec<&str> = left.iter().map(|p| name(p)).collect();
            if names.is_empty() {
                continue;
            }
            // The section by its label, else its folder; the root's folder
            // is empty, so it's "the root section".
            let (variant, called) = match (&entry.label, entry.folder.as_str()) {
                (Some(label), _) => (Some("label"), format!("`{label}`")),
                (None, "") => (Some("root"), "the root section".to_owned()),
                (None, folder) => (None, format!("`{folder}`")),
            };
            let mut issue = Issue::new(
                diagnostics::NAV_PAGE_UNPLACED,
                Location::new(NAV_FILE_ID, list),
            )
            .with_arg("folder", entry.folder.clone())
            .with_arg("label", entry.label.clone().unwrap_or_default())
            .with_arg("pages", quoted_and(&names));
            if let Some(variant) = variant {
                issue = issue.with_variant(variant);
            }
            // Each page it leaves out, at its title: `ascribe check <page>`,
            // and so an agent's hook after an edit, shows the advice there.
            for page in &left {
                if let Some(at) = self.on_page(page) {
                    issue = issue.with_related(at, "left out");
                }
            }
            if let Some(edit) = append_names(self.text, list, written, &names) {
                let title = match names.as_slice() {
                    [one] => format!("Add `{one}` to {called}'s pages in ascribe.nav"),
                    _ => format!(
                        "Add the {} pages {called}'s list leaves out to it in ascribe.nav",
                        names.len()
                    ),
                };
                issue = issue.with_fix(fix(title, vec![edit], Applicability::Safe));
            }
            out.push(issue);
        }
    }

    /// `nav-section-unplaced`, on the first page of each section the file
    /// leaves out where it lists one of its siblings. A section its page
    /// beside its folder places isn't one: a table wouldn't move it.
    fn unplaced_sections(&self, root: &Section, out: &mut Vec<Issue>) {
        let mut left: Vec<(&Section, &str)> = Vec::new();
        let mut stack = vec![root];
        while let Some(parent) = stack.pop() {
            if parent.sections.iter().any(|s| s.listed) {
                left.extend(
                    parent
                        .sections
                        .iter()
                        .filter(|s| !s.listed && !parent.places(s))
                        .map(|s| (s, parent.folder.as_str())),
                );
            }
            stack.extend(parent.sections.iter());
        }
        if left.is_empty() {
            return;
        }
        // Appended in path order, each comes after the listed ones among its
        // siblings, as it does now.
        left.sort_by(|a, b| a.0.folder.cmp(&b.0.folder));
        let mut tables = String::new();
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            tables.push('\n');
        }
        for (section, _) in &left {
            tables.push_str(&format!(
                "\n[[sections]]\nfolder = {}\n",
                toml_string(&section.folder)
            ));
        }
        // Tables appended after `sections = [...]` would be a second
        // `sections`, which doesn't read: a file that writes them inline
        // gets the advice without a fix.
        let inline = self
            .nav
            .sections
            .iter()
            .any(|entry| table_span(self.text, entry.folder_span).is_none());
        let edit = TextEdit::insert(self.text.len(), tables);
        let title = match left.as_slice() {
            [(one, _)] => format!("Add `{}` to ascribe.nav", one.folder),
            _ => format!(
                "Add the {} sections ascribe.nav leaves out to it",
                left.len()
            ),
        };
        for (section, parent) in &left {
            let Some(at) = first_page(section).and_then(|p| self.on_page(p)) else {
                continue;
            };
            let issue = Issue::new(diagnostics::NAV_SECTION_UNPLACED, at)
                .with_arg("folder", section.folder.clone())
                .with_arg("parent", (*parent).to_owned());
            let issue = if parent.is_empty() {
                issue.with_variant("root")
            } else {
                issue
            };
            out.push(if inline {
                issue
            } else {
                issue.with_fix(fix(title.clone(), vec![edit.clone()], Applicability::Safe))
            });
        }
    }

    /// Whether the page is `unlisted`.
    fn unlisted(&self, page: &RelPath) -> bool {
        let model = self.index.model();
        self.index
            .file(page)
            .is_some_and(|f| f.listing(model) == Listing::Unlisted)
    }

    /// Whether `page` is a draft, which no build publishes.
    fn draft(&self, page: &RelPath) -> bool {
        self.index.file(page).is_some_and(|f| f.is_draft())
    }

    /// Where a problem about a page is reported: at its title.
    fn on_page(&self, page: &RelPath) -> Option<Location> {
        let indexed = self.index.file(page)?;
        Some(Location::new(indexed.file, title_span(indexed)))
    }
}

/// A fix to the navigation file.
fn fix(title: String, edits: Vec<TextEdit>, applicability: Applicability) -> Fix {
    Fix {
        title,
        file: NAV_FILE_ID,
        edits,
        applicability,
    }
}

/// A section's first page in reading order: its own, else its first, else
/// its first nested section's.
fn first_page(section: &Section) -> Option<&RelPath> {
    section
        .page
        .as_ref()
        .or_else(|| section.pages.first())
        .or_else(|| section.sections.iter().find_map(first_page))
}

/// A page's file name.
fn name(page: &RelPath) -> &str {
    page.as_str().rsplit('/').next().unwrap_or_default()
}

/// The closest of `candidates` to `written`: one that differs only in case,
/// else one close enough to be a typo.
fn closest<'a>(
    written: &str,
    candidates: impl Iterator<Item = &'a str> + Clone,
) -> Option<&'a str> {
    let lower = written.to_lowercase();
    candidates
        .clone()
        .find(|c| c.to_lowercase() == lower)
        .or_else(|| suggest(written, candidates))
}
