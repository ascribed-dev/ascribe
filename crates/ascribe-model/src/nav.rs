//! `ascribe.nav` (SPEC §7.8): the order a project's sections and pages come
//! in, and their labels, which every sidebar is drawn from.
//!
//! A section is a folder of the content root, and the file lists some of
//! them, each at most once, in order: `folder`, a path from the content root
//! ending in `/` (`""` for the root), and optionally `pages`, the file names
//! of its pages in order, `label`, and `part`. What it leaves out has a
//! default order, which `ascribe_resolve::navigation` works out.
//!
//! It may also list **parts**, `[[parts]]` tables each with a `label`, in
//! order: named sets of top sections, which a top section joins with
//! `part`, the part's label (decision #1613).
//!
//! [`NavFile::parse`] reads the file. A file that can't be read as that
//! grammar is `nav-invalid`, and the project has the default order, as if it
//! had no file. A `folder` or a `pages` entry that names nothing is passed
//! over here; it's for the checks to report.

use ascribe_core::{FileId, Issue, Location, Span, diagnostics};

use toml::de::{DeTable, DeValue};

use crate::toml_util::{V, describe, entries, sp};

/// The file's name, beside `ascribe.toml`.
pub const NAV_FILE: &str = "ascribe.nav";

/// The file's format, its `version`.
pub const NAV_VERSION: i64 = 1;

/// What the file says: its parts and its sections, each in the order it
/// lists them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NavFile {
    /// Each `[[parts]]` entry, in order.
    pub parts: Vec<NavPart>,
    /// Each `[[sections]]` entry, in order.
    pub sections: Vec<NavSection>,
}

/// One `[[parts]]` entry: a named set of top sections.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavPart {
    /// Its label, one line.
    pub label: String,
    /// Where `label`'s value is.
    pub label_span: Span,
}

/// One `[[sections]]` entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NavSection {
    /// The folder, from the content root, ending in `/`; `""` for the root.
    pub folder: String,
    /// Where `folder`'s value is.
    pub folder_span: Span,
    /// The file names of its pages, in order, each with its span; `None`
    /// when the entry has no `pages`.
    pub pages: Option<Vec<(String, Span)>>,
    /// Where `pages`' list is, brackets included, when it's one.
    pub pages_span: Option<Span>,
    /// Its label, when it sets one.
    pub label: Option<String>,
    /// The label of the part it's in, when it names one, with where the
    /// value is.
    pub part: Option<(String, Span)>,
}

impl NavFile {
    /// Reads the file's text. Issues are `nav-invalid`, or
    /// `merge-conflict-markers` for a file still in conflict, located in
    /// `file`; with any, the file isn't used.
    ///
    /// # Errors
    ///
    /// Every problem found, each at the value it's about.
    pub fn parse(text: &str, file: FileId) -> Result<NavFile, Vec<Issue>> {
        let mut reader = Reader {
            file,
            issues: Vec::new(),
        };
        let nav = reader.file(text);
        if reader.issues.is_empty() {
            Ok(nav)
        } else {
            Err(reader.issues)
        }
    }

    /// The entry for `folder`: the first, when the file lists it twice.
    pub fn section(&self, folder: &str) -> Option<&NavSection> {
        self.sections.iter().find(|s| s.folder == folder)
    }

    /// Where `folder` is among the sections the file lists, counting each
    /// folder once, by its first entry.
    pub fn position(&self, folder: &str) -> Option<usize> {
        self.sections.iter().position(|s| s.folder == folder)
    }

    /// The part labeled `label`, by its place among the parts: the first,
    /// when two have that label.
    pub fn part(&self, label: &str) -> Option<usize> {
        self.parts.iter().position(|p| p.label == label)
    }
}

struct Reader {
    file: FileId,
    issues: Vec<Issue>,
}

impl Reader {
    fn problem(&mut self, span: Span, detail: impl Into<String>) {
        self.issues.push(
            Issue::new(diagnostics::NAV_INVALID, Location::new(self.file, span))
                .with_arg("detail", detail.into()),
        );
    }

    fn file(&mut self, text: &str) -> NavFile {
        let mut nav = NavFile::default();
        let parsed = match DeTable::parse(text) {
            Ok(parsed) => parsed,
            Err(e) => {
                // A merge conflict's markers are what's wrong, said plainly.
                let conflicts = ascribe_core::conflict::issues(text, self.file);
                if !conflicts.is_empty() {
                    self.issues.extend(conflicts);
                    return nav;
                }
                let span = e
                    .span()
                    .map_or(Span::empty(0), |r| Span::new(r.start, r.end));
                self.problem(span, e.message().trim().to_owned());
                return nav;
            }
        };
        let root = parsed.get_ref();
        for (key, span, _) in entries(root) {
            if !matches!(key, "version" | "parts" | "sections") {
                self.problem(span, format!("it has no key `{key}`"));
            }
        }
        match root.get("version") {
            None => self.problem(Span::empty(0), "it has no `version`"),
            Some(v) => match v.get_ref() {
                DeValue::Integer(i) if i.as_str() == NAV_VERSION.to_string() => {}
                DeValue::Integer(i) => self.problem(
                    sp(v),
                    format!(
                        "it's version {}, and this version of Ascribe reads version {NAV_VERSION}",
                        i.as_str()
                    ),
                ),
                other => self.problem(
                    sp(v),
                    format!("`version` is {}, not a number", describe(other)),
                ),
            },
        }
        if let Some(parts) = root.get("parts") {
            match parts.get_ref() {
                DeValue::Array(list) => {
                    for item in list.iter() {
                        match item.get_ref() {
                            DeValue::Table(table) => {
                                if let Some(part) = self.part(table, sp(item)) {
                                    nav.parts.push(part);
                                }
                            }
                            other => self.problem(
                                sp(item),
                                format!("a part is {}, not a table", describe(other)),
                            ),
                        }
                    }
                }
                other => self.problem(
                    sp(parts),
                    format!(
                        "`parts` is {}, not a list of `[[parts]]` tables",
                        describe(other)
                    ),
                ),
            }
        }
        let Some(sections) = root.get("sections") else {
            return nav;
        };
        let DeValue::Array(list) = sections.get_ref() else {
            self.problem(
                sp(sections),
                format!(
                    "`sections` is {}, not a list of `[[sections]]` tables",
                    describe(sections.get_ref())
                ),
            );
            return nav;
        };
        for item in list.iter() {
            match item.get_ref() {
                DeValue::Table(table) => {
                    if let Some(section) = self.section(table, sp(item)) {
                        nav.sections.push(section);
                    }
                }
                other => self.problem(
                    sp(item),
                    format!("a section is {}, not a table", describe(other)),
                ),
            }
        }
        nav
    }

    fn part(&mut self, table: &DeTable<'_>, span: Span) -> Option<NavPart> {
        for (key, key_span, _) in entries(table) {
            if key != "label" {
                self.problem(key_span, format!("a part has no key `{key}`"));
            }
        }
        let Some(value) = table.get("label") else {
            self.problem(span, "a part has no `label`");
            return None;
        };
        let label = self.line(value, "label")?;
        Some(NavPart {
            label,
            label_span: sp(value),
        })
    }

    /// A one-line string, `key`'s value, or the problem with it.
    fn line(&mut self, value: &V<'_>, key: &str) -> Option<String> {
        match value.get_ref() {
            DeValue::String(text) if text.trim().is_empty() => {
                self.problem(sp(value), format!("`{key}` is empty"));
                None
            }
            DeValue::String(text) if text.contains(['\n', '\r']) => {
                self.problem(sp(value), format!("`{key}` is more than one line"));
                None
            }
            DeValue::String(text) => Some(text.to_string()),
            other => {
                self.problem(
                    sp(value),
                    format!("`{key}` is {}, not a string", describe(other)),
                );
                None
            }
        }
    }

    fn section(&mut self, table: &DeTable<'_>, span: Span) -> Option<NavSection> {
        for (key, key_span, _) in entries(table) {
            if !matches!(key, "folder" | "pages" | "label" | "part") {
                self.problem(key_span, format!("a section has no key `{key}`"));
            }
        }
        let folder = match table.get("folder") {
            None => {
                self.problem(span, "a section has no `folder`");
                None
            }
            Some(v) => match v.get_ref() {
                DeValue::String(text) if is_folder(text) => Some((text.to_string(), sp(v))),
                DeValue::String(text) => {
                    self.problem(
                        sp(v),
                        format!(
                            "the folder `{text}` isn't a folder's path from the content root ending in `/`, or `\"\"` for the root"
                        ),
                    );
                    None
                }
                other => {
                    self.problem(
                        sp(v),
                        format!("`folder` is {}, not a string", describe(other)),
                    );
                    None
                }
            },
        };
        let pages_span = table
            .get("pages")
            .filter(|v| matches!(v.get_ref(), DeValue::Array(_)))
            .map(sp);
        let pages = table.get("pages").and_then(|v| match v.get_ref() {
            DeValue::Array(list) => {
                let mut names = Vec::new();
                for item in list.iter() {
                    match item.get_ref() {
                        DeValue::String(name) => names.push((name.to_string(), sp(item))),
                        other => self.problem(
                            sp(item),
                            format!("a page in `pages` is {}, not a file name", describe(other)),
                        ),
                    }
                }
                Some(names)
            }
            other => {
                self.problem(
                    sp(v),
                    format!("`pages` is {}, not a list of file names", describe(other)),
                );
                None
            }
        });
        let label = table.get("label").and_then(|v| self.line(v, "label"));
        let part = table
            .get("part")
            .and_then(|v| Some((self.line(v, "part")?, sp(v))));
        let (folder, folder_span) = folder?;
        Some(NavSection {
            folder,
            folder_span,
            pages,
            pages_span,
            label,
            part,
        })
    }
}

/// A folder as the file writes it: `""`, or segments ending in `/`, none
/// empty, `.`, or `..`, with no `\`.
fn is_folder(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    let Some(path) = text.strip_suffix('/') else {
        return false;
    };
    !path.contains('\\')
        && path
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> NavFile {
        NavFile::parse(text, FileId::new(0)).expect("it reads")
    }

    fn bad(text: &str) -> Vec<String> {
        NavFile::parse(text, FileId::new(0))
            .expect_err(text)
            .iter()
            .map(|i| i.args.iter().map(|a| a.value.clone()).collect::<String>())
            .collect()
    }

    #[test]
    fn sections_in_order() {
        let nav = read(
            "version = 1\n\n[[sections]]\nfolder = \"\"\n\n[[sections]]\nfolder = \"Reference/\"\nlabel = \"API\"\npages = [\"Options.md\", \"index.md\"]\n\n[[sections]]\nfolder = \"Guides/My Setup/\"\n",
        );
        let folders: Vec<&str> = nav.sections.iter().map(|s| s.folder.as_str()).collect();
        assert_eq!(folders, ["", "Reference/", "Guides/My Setup/"]);
        let reference = nav.section("Reference/").expect("listed");
        assert_eq!(reference.label.as_deref(), Some("API"));
        let pages: Vec<&str> = reference
            .pages
            .iter()
            .flatten()
            .map(|(name, _)| name.as_str())
            .collect();
        assert_eq!(pages, ["Options.md", "index.md"]);
        assert_eq!(nav.section("").and_then(|s| s.pages.as_ref()), None);
        assert_eq!(nav.position("Guides/My Setup/"), Some(2));
        let text = "version = 1\n[[sections]]\nfolder = \"a/\"\npages = [ \"b.md\" ]\n";
        let nav = read(text);
        let a = &nav.sections[0];
        assert_eq!(&text[a.folder_span.range()], "\"a/\"");
        assert_eq!(a.pages_span.map(|s| &text[s.range()]), Some("[ \"b.md\" ]"));
        assert_eq!(
            a.pages.as_ref().map(|p| &text[p[0].1.range()]),
            Some("\"b.md\"")
        );
        assert!(read("version = 1\n").sections.is_empty());
    }

    #[test]
    fn problems() {
        assert_eq!(
            bad("version = 2\n"),
            ["it's version 2, and this version of Ascribe reads version 1"]
        );
        assert_eq!(bad(""), ["it has no `version`"]);
        assert!(bad("version = ")[0].contains("string"));
        assert_eq!(
            bad("version = \"1\"\n"),
            ["`version` is a string, not a number"]
        );
        assert_eq!(bad("version = 1\norder = 1\n"), ["it has no key `order`"]);
        assert_eq!(
            bad("version = 1\nsections = 1\n"),
            ["`sections` is a number, not a list of `[[sections]]` tables"]
        );
        assert_eq!(
            bad("version = 1\nsections = [1]\n"),
            ["a section is a number, not a table"]
        );
        assert_eq!(
            bad("version = 1\n[[sections]]\nlabel = \"A\"\n"),
            ["a section has no `folder`"]
        );
        assert_eq!(
            bad("version = 1\n[[sections]]\nfolder = \"\"\nweight = 1\n"),
            ["a section has no key `weight`"]
        );
        for folder in ["guides", "/guides/", "a//", "../a/", "a\\\\b/"] {
            assert_eq!(
                bad(&format!(
                    "version = 1\n[[sections]]\nfolder = \"{folder}\"\n"
                ))
                .len(),
                1,
                "{folder}"
            );
        }
        assert_eq!(
            bad("version = 1\n[[sections]]\nfolder = 1\n"),
            ["`folder` is a number, not a string"]
        );
        assert_eq!(
            bad("version = 1\n[[sections]]\nfolder = \"\"\npages = \"a.md\"\n"),
            ["`pages` is a string, not a list of file names"]
        );
        assert_eq!(
            bad("version = 1\n[[sections]]\nfolder = \"\"\npages = [true]\n"),
            ["a page in `pages` is a boolean, not a file name"]
        );
        assert_eq!(
            bad("version = 1\n[[sections]]\nfolder = \"\"\nlabel = \" \"\n"),
            ["`label` is empty"]
        );
        assert_eq!(
            bad("version = 1\n[[sections]]\nfolder = \"\"\nlabel = \"a\\nb\"\n"),
            ["`label` is more than one line"]
        );
    }

    #[test]
    fn parts_in_order_and_a_section_s_part() {
        let text = "version = 1\n\n[[parts]]\nlabel = \"Write\"\n\n[[parts]]\nlabel = \"Publish\"\n\n[[sections]]\nfolder = \"astro/\"\npart = \"Publish\"\n\n[[sections]]\nfolder = \"\"\n";
        let nav = read(text);
        let labels: Vec<&str> = nav.parts.iter().map(|p| p.label.as_str()).collect();
        assert_eq!(labels, ["Write", "Publish"]);
        assert_eq!(&text[nav.parts[1].label_span.range()], "\"Publish\"");
        let astro = nav.section("astro/").expect("listed");
        let (part, span) = astro.part.as_ref().expect("it names a part");
        assert_eq!(part, "Publish");
        assert_eq!(&text[span.range()], "\"Publish\"");
        assert_eq!(nav.part("Publish"), Some(1));
        assert_eq!(nav.part("Reference"), None);
        assert_eq!(nav.section("").and_then(|s| s.part.as_ref()), None);
        // Two parts with one label both read; the checks report the second.
        let nav = read("version = 1\n[[parts]]\nlabel = \"A\"\n[[parts]]\nlabel = \"A\"\n");
        assert_eq!(nav.parts.len(), 2);
        assert_eq!(nav.part("A"), Some(0));
    }

    #[test]
    fn parts_problems() {
        assert_eq!(
            bad("version = 1\nparts = 1\n"),
            ["`parts` is a number, not a list of `[[parts]]` tables"]
        );
        assert_eq!(
            bad("version = 1\nparts = [\"A\"]\n"),
            ["a part is a string, not a table"]
        );
        assert_eq!(
            bad("version = 1\n[[parts]]\nname = \"A\"\n"),
            ["a part has no key `name`", "a part has no `label`"]
        );
        assert_eq!(
            bad("version = 1\n[[parts]]\nlabel = \"\"\n"),
            ["`label` is empty"]
        );
        assert_eq!(
            bad("version = 1\n[[parts]]\nlabel = \"a\\nb\"\n"),
            ["`label` is more than one line"]
        );
        assert_eq!(
            bad("version = 1\n[[sections]]\nfolder = \"\"\npart = 1\n"),
            ["`part` is a number, not a string"]
        );
        assert_eq!(
            bad("version = 1\n[[sections]]\nfolder = \"\"\npart = \" \"\n"),
            ["`part` is empty"]
        );
    }

    #[test]
    fn names_that_match_nothing_are_kept_for_the_checks() {
        // A `pages` entry with a `/`, or the same folder twice, is read; the
        // navigation passes over what names nothing.
        let nav = read(
            "version = 1\n[[sections]]\nfolder = \"a/\"\npages = [\"b/c.md\"]\n[[sections]]\nfolder = \"a/\"\n",
        );
        assert_eq!(nav.sections.len(), 2);
        assert_eq!(nav.position("a/"), Some(0));
    }
}
