//! The navigation: a project's sections and pages in order, which every
//! sidebar is drawn from (SPEC §7.8).
//!
//! [`Navigation::of`] makes the project's, once, from the source index and
//! `ascribe.nav` when the project has one that reads:
//!
//! 1. **The sections:** the content root and every folder under it with a
//!    page, at any depth. Fragments, and so folders whose names start with
//!    `_`, are left out. A section's own page is its `index.md`, or else the
//!    page beside the folder with its name (`checks/diagnostics.md` for
//!    `checks/diagnostics/`).
//! 2. **The default order:** sections in path order, the root first; in
//!    each, its own page, then its pages by type in `ascribe.toml`'s order,
//!    then by title as a reader sees it (as plain text, with the phrases'
//!    declared values), then as written. A section below the root whose own
//!    page is beside its folder sits where that page sits among its parent's
//!    pages; one with no page beside it comes after them, in path order. A
//!    top section is never placed by its page: it comes after the root's
//!    pages, as every other does (decision #610).
//! 3. **The file's order over it:** the sections the file lists, in its
//!    order, then the rest in path order. The root's own group, its own
//!    page and its pages, comes after the top sections the file lists
//!    before `folder = ""` (decision #1558), and the home page still opens
//!    reading order. A section below the root
//!    whose own page is beside its folder stays where that page is; in a
//!    section that lists `pages`, those pages in its order, then the rest by
//!    title. A name that's no page of the folder, or a folder with no pages,
//!    is passed over.
//! 4. **Parts** (decision #1613), when the file has `[[parts]]`: each top
//!    section, and the root's group, is in a part, the one its `part`
//!    names, else the one of the top section before it in the order above,
//!    and the root's group in the first part unless it names one. The top
//!    sections are ordered by their part's place, then as above, so a
//!    part's groups are together, and the root's group's place among them,
//!    [`Section::after`], moves with them. A `part` naming no part, or one
//!    on a nested section, is passed over.
//!
//! [`Navigation::share`] is a build's share of it: the pages the build
//! publishes and offers (not `unlisted`), and the sections left with one,
//! each labeled as the build has its pages: a section's `label` from the
//! file, else its own page's title, else its folder's name with `-` and `_`
//! as spaces and its first letter capitalized, and "Start" for the root.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use ascribe_core::RelPath;
use ascribe_model::{ContentModel, NavFile, Segment};

use crate::build::{NAV_LABEL, ResolvedBuild, ResolvedPage};
use crate::index::{FileIndex, FileKind};
use crate::project::Project;

/// The root section's label, unless the file gives it one.
pub const ROOT_LABEL: &str = "Start";

/// A project's navigation, the same for every build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Navigation {
    /// The content root's section.
    pub root: Section,
    /// The parts' labels, in order, each once: `ascribe.nav`'s `[[parts]]`,
    /// or none, when it has none, and the navigation is one part.
    pub parts: Vec<String>,
}

/// A section: a folder and its pages, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// The folder, from the content root, ending in `/`; `""` for the root.
    pub folder: String,
    /// Its label from `ascribe.nav`, when the file gives it one.
    pub label: Option<String>,
    /// Its own page: its `index.md`, or the page beside the folder with its
    /// name, which is then one of the parent's [`Section::pages`] too.
    pub page: Option<RelPath>,
    /// Its pages in order, its own page not among them. The page beside a
    /// nested folder is one of them, and below the root the nested section
    /// sits right after it.
    pub pages: Vec<RelPath>,
    /// Its nested sections in order: below the root, each one it
    /// [places](Section::places) in its page's order, then the rest; at the
    /// root, all of them as the rest.
    pub sections: Vec<Section>,
    /// Whether `ascribe.nav` lists it.
    pub listed: bool,
    /// At the content root, how many of its [`Section::sections`] come
    /// before its own group of pages, its own page and its pages that
    /// aren't beside a top folder: the top sections `ascribe.nav` lists
    /// before `folder = ""` (decision #1558). Zero below the root.
    pub after: usize,
    /// The part it's in, by its place in [`Navigation::parts`]: a top
    /// section's, a nested section's top section's, and at the content
    /// root, its own group's. Zero when the navigation has no parts.
    pub part: usize,
}

impl Section {
    /// Whether the section's own page is beside its folder, and so placed
    /// among its parent's pages.
    pub fn page_beside(&self) -> bool {
        self.page
            .as_ref()
            .is_some_and(|page| page.as_str() != format!("{}index.md", self.folder))
    }

    /// Whether `nested`, one of its sections, is placed by its own page
    /// beside its folder: below the content root, that page is one of
    /// [`Section::pages`], and the section sits right after it, whatever
    /// `ascribe.nav`'s tables say. A top section never is, so it's ordered
    /// among the top sections by `[[sections]]` (decision #610).
    pub fn places(&self, nested: &Section) -> bool {
        !self.folder.is_empty() && placed(nested, &self.pages)
    }

    /// Its pages in reading order, as [`SharedSection::reading_order`] reads
    /// a build's share: depth first, its own page, then its pages, each
    /// nested section whose own page is beside its folder right after that
    /// page, and the other nested sections after them, each from its own
    /// page. The content root reads its own page, the home page, then the
    /// top sections [before its group](Section::after), its pages that
    /// aren't beside a folder, and the other top sections, each from its
    /// own page.
    pub fn reading_order(&self) -> Vec<&RelPath> {
        let mut out = Vec::new();
        if self.folder.is_empty() {
            out.extend(&self.page);
            let after = self.after.min(self.sections.len());
            for section in &self.sections[..after] {
                section.read(true, &mut out);
            }
            out.extend(
                self.pages
                    .iter()
                    .filter(|p| !self.sections.iter().any(|s| s.page.as_ref() == Some(*p))),
            );
            for section in &self.sections[after..] {
                section.read(true, &mut out);
            }
        } else {
            self.read(true, &mut out);
        }
        out
    }

    fn read<'s>(&'s self, own: bool, out: &mut Vec<&'s RelPath>) {
        if own && let Some(page) = &self.page {
            out.push(page);
        }
        let mut read = vec![false; self.sections.len()];
        for page in &self.pages {
            out.push(page);
            for (at, nested) in self.sections.iter().enumerate() {
                if !read[at] && nested.page.as_ref() == Some(page) {
                    read[at] = true;
                    nested.read(false, out);
                }
            }
        }
        for (nested, read) in self.sections.iter().zip(read) {
            if !read {
                nested.read(true, out);
            }
        }
    }

    /// Its label as the source has it, whatever a build publishes: its
    /// `label` from the file, else its own page's title, as plain text when
    /// its type's `title` sets `inline`, else its folder's name with `-` and
    /// `_` as spaces and its first letter capitalized, and "Start" for the
    /// root.
    pub fn label(&self, project: &Project) -> String {
        if let Some(label) = &self.label {
            return label.clone();
        }
        if self.folder.is_empty() {
            return ROOT_LABEL.to_owned();
        }
        self.page
            .as_ref()
            .and_then(|own| {
                let file = project.file(own)?;
                Some(as_title(file, project.model(), file.title.as_deref()?))
            })
            .unwrap_or_else(|| folder_label(&self.folder))
    }
}

/// A folder's name as a label: its last segment as written, with `-` and
/// `_` as spaces and its first letter capitalized. A section's label when
/// nothing else gives one, and its heading in `llms.txt` (decision #585).
pub(crate) fn folder_label(folder: &str) -> String {
    let name = folder
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .replace(['-', '_'], " ");
    let mut chars = name.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// A build's share of the navigation.
#[derive(Clone, Debug)]
pub struct BuildNavigation<'a> {
    /// The content root's section, which a build with no pages has empty.
    pub root: SharedSection<'a>,
    /// The parts that keep a group in the build, in order, each with how
    /// many of the sidebar's groups it holds; none when the navigation has
    /// no parts.
    pub parts: Vec<SharedPart<'a>>,
}

/// A part as one build has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedPart<'a> {
    /// Its label.
    pub label: &'a str,
    /// How many of the sidebar's groups, in order, it holds: its top
    /// sections, and the root's group when it's in it and has a page.
    pub groups: usize,
}

impl<'a> BuildNavigation<'a> {
    /// The sidebar's groups in order, each with its part: the top sections,
    /// with the root's group, `None`, after the first
    /// [`after`](SharedSection::after) of them when it has a page, its own
    /// or one that isn't beside a top folder.
    pub fn groups(&self) -> Vec<(usize, Option<&SharedSection<'a>>)> {
        let root = &self.root;
        let mut out: Vec<(usize, Option<&SharedSection<'a>>)> = root
            .sections
            .iter()
            .map(|s| (s.section.part, Some(s)))
            .collect();
        if root.page.is_some() || root.pages.iter().any(|p| !root.is_beside(p)) {
            let at = root.after.min(out.len());
            out.insert(at, (root.section.part, None));
        }
        out
    }
}

/// A section as one build has it.
#[derive(Clone, Debug)]
pub struct SharedSection<'a> {
    /// The section of the project's navigation it's the share of.
    pub section: &'a Section,
    /// The folder, from the content root, ending in `/`; `""` for the root.
    pub folder: &'a str,
    /// Its label as plain text.
    pub label: String,
    /// Its label in pieces, when it's its own page's title and that's read
    /// with inline markup.
    pub formatted: Option<&'a [Segment]>,
    /// Its own page, when the build publishes and offers it.
    pub page: Option<NavPage<'a>>,
    /// Its pages in order.
    pub pages: Vec<NavPage<'a>>,
    /// Its nested sections that keep a page, in order.
    pub sections: Vec<SharedSection<'a>>,
    /// At the content root, how many of its `sections` come before its own
    /// group of pages, as [`Section::after`] says of the project's. Zero
    /// below the root.
    pub after: usize,
}

impl<'a> SharedSection<'a> {
    /// Its pages in reading order, depth first: its own page, then its
    /// pages, each nested section whose own page is beside its folder right
    /// after that page, with its pages and nested sections, and the other
    /// nested sections after them, each from its own page. The content root
    /// reads as a sidebar groups it, but for the home page, which always
    /// comes first: its own page, then the top sections
    /// [before its group](SharedSection::after), its pages that aren't
    /// beside a folder, and the other top sections, each from its own page.
    pub fn reading_order(&self) -> Vec<&NavPage<'a>> {
        let mut out = Vec::new();
        if self.folder.is_empty() {
            out.extend(&self.page);
            let after = self.after.min(self.sections.len());
            for section in &self.sections[..after] {
                section.read(true, &mut out);
            }
            out.extend(self.pages.iter().filter(|p| !self.is_beside(p)));
            for section in &self.sections[after..] {
                section.read(true, &mut out);
            }
        } else {
            self.read(true, &mut out);
        }
        out
    }

    /// Whether `page` is the own page of one of its nested sections, beside
    /// that section's folder.
    pub fn is_beside(&self, page: &NavPage<'_>) -> bool {
        self.sections.iter().any(|s| {
            s.page
                .as_ref()
                .is_some_and(|p| p.page.path == page.page.path)
        })
    }

    fn read<'s>(&'s self, own: bool, out: &mut Vec<&'s NavPage<'a>>) {
        if own && let Some(page) = &self.page {
            out.push(page);
        }
        let mut read = vec![false; self.sections.len()];
        for page in &self.pages {
            out.push(page);
            for (at, nested) in self.sections.iter().enumerate() {
                if !read[at]
                    && nested
                        .page
                        .as_ref()
                        .is_some_and(|p| p.page.path == page.page.path)
                {
                    read[at] = true;
                    nested.read(false, out);
                }
            }
        }
        for (nested, read) in self.sections.iter().zip(read) {
            if !read {
                nested.read(true, out);
            }
        }
    }
}

/// A page as a build's navigation has it.
#[derive(Clone, Debug)]
pub struct NavPage<'a> {
    /// The page.
    pub page: &'a ResolvedPage,
    /// Its label as plain text: its `nav-label`, else its title, else its
    /// file name without `.md`.
    pub label: String,
    /// Its label in pieces, when it's read with inline markup, as the title
    /// is.
    pub formatted: Option<&'a [Segment]>,
    /// Its page type's name, when it has one.
    pub type_name: Option<&'a str>,
}

impl Navigation {
    /// The navigation of `project`, in the order `file` gives it over the
    /// default, or the default without one.
    pub fn of(project: &Project, file: Option<&NavFile>) -> Navigation {
        let model = project.model();
        let pages: Vec<&FileIndex> = project
            .files()
            .filter(|f| f.kind == FileKind::Page)
            .collect();
        let by_path: BTreeMap<&str, &FileIndex> =
            pages.iter().map(|f| (f.path.as_str(), *f)).collect();
        // Every folder with a page at any depth, and the root.
        let mut folders: BTreeSet<String> = BTreeSet::new();
        folders.insert(String::new());
        for page in &pages {
            let mut folder = String::new();
            let path = page.path.as_str();
            for segment in path.split('/').take(path.split('/').count() - 1) {
                folder.push_str(segment);
                folder.push('/');
                folders.insert(folder.clone());
            }
        }
        let maker = Maker {
            model,
            file,
            by_path,
            folders,
        };
        let mut root = maker.section("");
        let mut parts: Vec<String> = Vec::new();
        if let Some(file) = file {
            for part in &file.parts {
                if !parts.contains(&part.label) {
                    parts.push(part.label.clone());
                }
            }
        }
        if !parts.is_empty()
            && let Some(file) = file
        {
            in_parts(&mut root, file, &parts);
        }
        Navigation { root, parts }
    }

    /// The share of `build`: the pages it publishes and offers, and the
    /// sections left with one. `project` is the one the navigation was made
    /// from, for a section's own page the build doesn't publish.
    pub fn share<'a>(
        &'a self,
        project: &'a Project,
        build: &'a ResolvedBuild,
    ) -> BuildNavigation<'a> {
        self.share_of(project, &build.pages)
    }

    /// [`Navigation::share`] of a build that publishes `pages`.
    pub fn share_of<'a>(
        &'a self,
        project: &'a Project,
        pages: &'a [ResolvedPage],
    ) -> BuildNavigation<'a> {
        let published: BTreeMap<&RelPath, &ResolvedPage> =
            pages.iter().map(|p| (&p.path, p)).collect();
        let sharer = Sharer { project, published };
        let mut share = BuildNavigation {
            parts: Vec::new(),
            root: sharer
                .section(&self.root, true)
                .unwrap_or_else(|| SharedSection {
                    section: &self.root,
                    folder: "",
                    label: self
                        .root
                        .label
                        .clone()
                        .unwrap_or_else(|| ROOT_LABEL.to_owned()),
                    formatted: None,
                    page: None,
                    pages: Vec::new(),
                    sections: Vec::new(),
                    after: 0,
                }),
        };
        let mut parts: Vec<SharedPart<'a>> = Vec::new();
        let mut last = None;
        for (part, _) in share.groups() {
            let Some(label) = self.parts.get(part) else {
                continue;
            };
            match parts.last_mut() {
                Some(shared) if last == Some(part) => shared.groups += 1,
                _ => parts.push(SharedPart { label, groups: 1 }),
            }
            last = Some(part);
        }
        share.parts = parts;
        share
    }
}

/// Puts the root's top sections and its group in their parts, and orders
/// them by part: each is in the part its table's `part` names, else the
/// top section before it's, and the root's group in the first part unless
/// it names one. A stable sort keeps the order within a part.
fn in_parts(root: &mut Section, file: &NavFile, parts: &[String]) {
    let named = |folder: &str| {
        file.section(folder)
            .and_then(|e| e.part.as_ref())
            .and_then(|(label, _)| parts.iter().position(|p| p == label))
    };
    root.part = named("").unwrap_or(0);
    let after = root.after.min(root.sections.len());
    // The groups in order, the root's as `None`, each with its part.
    let mut previous = 0;
    let mut placed: Vec<(usize, Option<Section>)> = Vec::new();
    let sections = std::mem::take(&mut root.sections);
    for (at, section) in sections.into_iter().enumerate() {
        if at == after {
            placed.push((root.part, None));
            previous = root.part;
        }
        let part = named(&section.folder).unwrap_or(previous);
        previous = part;
        placed.push((part, Some(section)));
    }
    if placed.iter().all(|(_, s)| s.is_some()) {
        placed.push((root.part, None));
    }
    placed.sort_by_key(|(part, _)| *part);
    root.after = 0;
    for (part, section) in placed {
        match section {
            Some(mut section) => {
                set_part(&mut section, part);
                root.sections.push(section);
            }
            None => root.after = root.sections.len(),
        }
    }
}

/// Puts `section` and every section nested in it in `part`.
fn set_part(section: &mut Section, part: usize) {
    section.part = part;
    for nested in &mut section.sections {
        set_part(nested, part);
    }
}

struct Maker<'a> {
    model: &'a ContentModel,
    file: Option<&'a NavFile>,
    by_path: BTreeMap<&'a str, &'a FileIndex>,
    folders: BTreeSet<String>,
}

impl Maker<'_> {
    /// The section of `folder`, with its nested sections.
    fn section(&self, folder: &str) -> Section {
        let entry = self.file.and_then(|f| f.section(folder));
        let own_index = format!("{folder}index.md");
        let page = if self.by_path.contains_key(own_index.as_str()) {
            Some(own_index.clone())
        } else {
            beside(folder).filter(|p| self.by_path.contains_key(p.as_str()))
        };
        // The pages directly in the folder, but its `index.md`.
        let mut pages: Vec<&FileIndex> = self
            .by_path
            .values()
            .filter(|f| parent(f.path.as_str()) == folder && f.path.as_str() != own_index)
            .copied()
            .collect();
        pages.sort_by(|a, b| self.default_order(a, b));
        if let Some(names) = entry.and_then(|e| e.pages.as_ref()) {
            let mut listed: Vec<&FileIndex> = Vec::new();
            for (name, _) in names {
                let path = format!("{folder}{name}");
                if let Some(at) = pages.iter().position(|f| f.path.as_str() == path) {
                    listed.push(pages.remove(at));
                }
            }
            pages.sort_by(|a, b| self.by_title(a, b));
            listed.extend(pages);
            pages = listed;
        }
        let pages: Vec<RelPath> = pages.into_iter().map(|f| f.path.clone()).collect();
        let mut nested: Vec<Section> = self
            .children(folder)
            .into_iter()
            .map(|child| self.section(&child))
            .collect();
        // Listed sections in the file's order, then the rest in path order
        // (already so); then, below the root, each one placed by its page
        // beside the folder moves to where that page is.
        let mut after = 0;
        if let Some(file) = self.file {
            nested.sort_by_key(|s| file.position(&s.folder).unwrap_or(usize::MAX));
            // The root's own group comes after the top sections listed
            // before it, and first when it isn't listed.
            if folder.is_empty()
                && let Some(root) = file.position("")
            {
                after = nested
                    .iter()
                    .filter(|s| file.position(&s.folder).is_some_and(|at| at < root))
                    .count();
            }
        }
        let (mut sections, rest): (Vec<Section>, Vec<Section>) = nested
            .into_iter()
            .partition(|s| !folder.is_empty() && placed(s, &pages));
        sections.sort_by_key(|s| {
            s.page
                .as_ref()
                .and_then(|p| pages.iter().position(|q| q == p))
        });
        sections.extend(rest);
        Section {
            folder: folder.to_owned(),
            label: entry.and_then(|e| e.label.clone()),
            page: page.and_then(|p| RelPath::parse(&p).ok()),
            pages,
            sections,
            listed: entry.is_some(),
            after,
            part: 0,
        }
    }

    /// The sections directly under `folder`, in path order.
    fn children(&self, folder: &str) -> Vec<String> {
        self.folders
            .iter()
            .filter(|f| !f.is_empty() && f.as_str() != folder)
            .filter(|f| parent(f.trim_end_matches('/')) == folder && f.starts_with(folder))
            .cloned()
            .collect()
    }

    /// By type in `ascribe.toml`'s order, a page with none last, then by
    /// title.
    fn default_order(&self, a: &FileIndex, b: &FileIndex) -> Ordering {
        let rank = |f: &FileIndex| {
            f.content_type(self.model)
                .and_then(|t| self.model.types.iter().position(|u| u.name == t.name))
                .unwrap_or(usize::MAX)
        };
        rank(a).cmp(&rank(b)).then_with(|| self.by_title(a, b))
    }

    /// By title as plain text without case, then as plain text, then as
    /// written, a page with no title by its file name, then by path.
    fn by_title(&self, a: &FileIndex, b: &FileIndex) -> Ordering {
        let title = |f: &FileIndex| f.title.clone().unwrap_or_else(|| stem(&f.path).to_owned());
        let (ta, tb) = (title(a), title(b));
        let (pa, pb) = (
            plain_title(a, self.model, &ta),
            plain_title(b, self.model, &tb),
        );
        pa.to_lowercase()
            .cmp(&pb.to_lowercase())
            .then_with(|| pa.cmp(&pb))
            .then_with(|| ta.cmp(&tb))
            .then_with(|| a.path.cmp(&b.path))
    }
}

/// Whether `section` could be placed among `pages`, its parent's: its own
/// page is beside its folder and one of them.
fn placed(section: &Section, pages: &[RelPath]) -> bool {
    section.page_beside() && section.page.as_ref().is_some_and(|p| pages.contains(p))
}

/// `title`, `file`'s, as a reader sees it, whatever the build: its phrases
/// substituted with the values the content model declares when its type's
/// `title` takes them, and as plain text when `title` sets `inline`.
fn plain_title(file: &FileIndex, model: &ContentModel, title: &str) -> String {
    let Some(field) = file
        .content_type(model)
        .and_then(|t| t.frontmatter.fields.iter().find(|f| f.name == "title"))
    else {
        return title.to_owned();
    };
    let values = |key: &str| {
        if field.phrases {
            model.phrase(key).map(str::to_owned)
        } else {
            None
        }
    };
    if field.inline.is_some() {
        ascribe_model::inline::plain_text(&ascribe_model::inline::parse(title, &values))
    } else if field.phrases {
        crate::build::substitute_text(title, &|key| model.phrase(key))
    } else {
        title.to_owned()
    }
}

struct Sharer<'a> {
    project: &'a Project,
    published: BTreeMap<&'a RelPath, &'a ResolvedPage>,
}

impl<'a> Sharer<'a> {
    /// `section` as the build has it; `None` when it keeps no page, unless
    /// it's the root.
    fn section(&self, section: &'a Section, root: bool) -> Option<SharedSection<'a>> {
        let page = section.page.as_ref().and_then(|p| self.page(p));
        let pages: Vec<NavPage<'a>> = section.pages.iter().filter_map(|p| self.page(p)).collect();
        let mut sections: Vec<SharedSection<'a>> = Vec::new();
        let mut after = 0;
        for (at, nested) in section.sections.iter().enumerate() {
            if let Some(shared) = self.section(nested, false) {
                sections.push(shared);
                if at < section.after {
                    after += 1;
                }
            }
        }
        if !root && page.is_none() && pages.is_empty() && sections.is_empty() {
            return None;
        }
        let (label, formatted) = match (&section.label, root) {
            (Some(label), _) => (label.clone(), None),
            (None, true) => (ROOT_LABEL.to_owned(), None),
            (None, false) => self.section_label(section),
        };
        Some(SharedSection {
            section,
            folder: &section.folder,
            label,
            formatted,
            page,
            pages,
            sections,
            after,
        })
    }

    /// A section's label when the file gives none: its own page's title, as
    /// the build has it or else as written, or its folder's name as
    /// [`folder_label`] has it.
    fn section_label(&self, section: &'a Section) -> (String, Option<&'a [Segment]>) {
        if let Some(own) = &section.page {
            if let Some(page) = self.published.get(own) {
                if let Some(title) = &page.title {
                    return (title.clone(), page.formatted_title());
                }
            } else if let Some(title) = self.project.file(own).and_then(|f| f.title.clone()) {
                return (title, None);
            }
        }
        (folder_label(&section.folder), None)
    }

    /// The page at `path`, when the build publishes and offers it.
    fn page(&self, path: &RelPath) -> Option<NavPage<'a>> {
        let page = *self.published.get(path)?;
        if page.listing == ascribe_model::Listing::Unlisted {
            return None;
        }
        let model = self.project.model();
        let (label, formatted) = match &page.nav_label {
            Some(own) => (own.text.clone(), own.formatted.as_deref()),
            None => (
                page.title.clone().unwrap_or_else(|| stem(path).to_owned()),
                page.formatted_title(),
            ),
        };
        Some(NavPage {
            page,
            label,
            formatted,
            type_name: self
                .project
                .file(path)
                .and_then(|f| f.content_type(model))
                .map(|t| t.name.as_str()),
        })
    }
}

/// A page's label as the source has it, before a build: its `nav-label`,
/// else its title, else its file name without `.md`, read by [`as_title`].
pub fn file_label(file: &FileIndex, model: &ContentModel) -> String {
    let own = file
        .frontmatter
        .as_ref()
        .and_then(|f| f.get(NAV_LABEL))
        .and_then(|l| l.as_str());
    match own.or(file.title.as_deref()) {
        Some(text) => as_title(file, model, text),
        None => stem(&file.path).to_owned(),
    }
}

/// `text` read as `file`'s title is before a build: as plain text when its
/// type's `title` sets `inline`, as the navigation has it (decision #594),
/// else as written.
fn as_title(file: &FileIndex, model: &ContentModel, text: &str) -> String {
    let inline = file
        .content_type(model)
        .and_then(|t| t.frontmatter.fields.iter().find(|f| f.name == "title"))
        .is_some_and(|f| f.inline.is_some());
    if inline {
        ascribe_model::inline::plain_text(&ascribe_model::inline::parse(text, &|_| None))
    } else {
        text.to_owned()
    }
}

/// The folder a path is in, ending in `/`, or `""` at the content root.
fn parent(path: &str) -> &str {
    match path.rfind('/') {
        Some(at) => &path[..=at],
        None => "",
    }
}

/// The page beside `folder` with its name: `checks/diagnostics.md` for
/// `checks/diagnostics/`. None for the root.
fn beside(folder: &str) -> Option<String> {
    let name = folder.strip_suffix('/')?;
    Some(format!("{name}.md"))
}

/// A page's file name without `.md`.
fn stem(path: &RelPath) -> &str {
    let name = path.as_str().rsplit('/').next().unwrap_or_default();
    name.strip_suffix(".md").unwrap_or(name)
}
