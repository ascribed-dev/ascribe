//! Links to a file through a source (SPEC §5.2, §7.3): `[notes](notes:guide.md#setup)`
//! names `guide.md` in the folder of the source `notes`, which may be
//! outside the project's folder, and with `#setup`, a heading of it.
//!
//! The file is found as a `@snippet`'s is ([`crate::snippet`]): through the
//! source's folder and patterns, with exact-case names, and a link on the
//! way must stay in the source. What the link becomes in an output depends
//! on the address alone ([`crate::Resolution::Sourced`]), so the file system
//! is read only here, by the file-level check, and by the editor.

use ascribe_core::{FileId, Issue, Location, RelPath, Span, diagnostics};
use ascribe_model::{ContentModel, suggest};

use crate::fs::{FileSystem, Probe};
use crate::index::index_file;
use crate::slug::{default_slugger, slugger_by_name};
use crate::snippet::{Address, SnippetError, locate};

/// Where a link through a source leads, once the file system is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourcedFile {
    /// The file is there: its path from the project root.
    Found(RelPath),
    /// No such file, or none with this exact name.
    Missing {
        /// The path, relative to the source's folder, of a file whose name
        /// differs only in case.
        actual: Option<String>,
    },
    /// The file is there, but the source's patterns don't make it readable.
    NotIncluded,
    /// The file is a link, or is in a linked folder, that leads out of the
    /// source.
    Link,
    /// The source is in another repository, which a link can't name a file
    /// through yet.
    Remote,
}

/// The file `<source>:<path>` names, found as a `@snippet`'s file is, or
/// why there's none.
pub fn sourced_file(
    source: &str,
    path: &str,
    model: &ContentModel,
    fs: &dyn FileSystem,
) -> SourcedFile {
    if model.source(source).is_some_and(|s| s.git.is_some()) {
        return SourcedFile::Remote;
    }
    let address = Address {
        source: source.to_owned(),
        path: path.to_owned(),
        region: None,
    };
    let (folder, at) = match locate(&address, model, fs) {
        Ok((_, folder, at)) => (folder, at),
        Err(SnippetError::NotIncluded) => return SourcedFile::NotIncluded,
        Err(SnippetError::Link) => return SourcedFile::Link,
        Err(_) => return SourcedFile::Missing { actual: None },
    };
    match fs.probe(&at) {
        Probe::File => SourcedFile::Found(at),
        Probe::Missing => SourcedFile::Missing { actual: None },
        Probe::CaseMismatch(actual) => SourcedFile::Missing {
            actual: actual
                .relative_to(&folder)
                .map(|rest| rest.as_str().to_owned()),
        },
    }
}

/// A Markdown file named through a source, read for its headings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkdownFile {
    /// Its text.
    pub text: String,
    /// Its headings, in order. A heading whose slug is empty is left out.
    pub headings: Vec<MarkdownHeading>,
}

/// A heading of a Markdown file named through a source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkdownHeading {
    /// Its id, by the project's slugger, as a page's is (SPEC §5.5): its
    /// `@id`, or its numbered slug.
    pub id: String,
    /// Its text, as plain text.
    pub text: String,
    /// The heading, in the file's text.
    pub span: Span,
}

impl MarkdownFile {
    /// The headings' ids, in order.
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.headings.iter().map(|h| h.id.as_str())
    }
}

/// The Markdown file at `at`, from the project root, read for its headings.
/// `None` when it can't be read as UTF-8.
pub fn markdown_file(
    at: &RelPath,
    model: &ContentModel,
    fs: &dyn FileSystem,
) -> Option<MarkdownFile> {
    let text = String::from_utf8(fs.read_file(at).ok()?).ok()?;
    let slugger = slugger_by_name(&model.consumer.slugger).unwrap_or_else(default_slugger);
    // The file is read on its own, for its headings: its id is never shown.
    let index = index_file(FileId::new(0), at, &text, model, slugger.as_ref());
    let headings = index
        .headings
        .iter()
        .filter(|h| !h.source_id.is_empty())
        .map(|h| MarkdownHeading {
            id: h.source_id.clone(),
            text: h.text.clone(),
            span: h.span,
        })
        .collect();
    Some(MarkdownFile { text, headings })
}

/// The file-level issue with a link to a file through a source, if any,
/// reported at `at`: the file isn't there, the source doesn't make it
/// readable, or, with `#id`, the Markdown file has no such heading.
pub fn sourced_link_issue(
    source: &str,
    path: &str,
    id: Option<&str>,
    model: &ContentModel,
    fs: &dyn FileSystem,
    at: Location,
) -> Option<Issue> {
    let found = match sourced_file(source, path, model, fs) {
        SourcedFile::Found(found) => found,
        missing => return Some(missing_issue(source, path, missing, model, fs, at)),
    };
    let id = id?;
    let issue = Issue::new(diagnostics::LINK_SOURCE_ID_MISSING, at)
        .with_arg("path", path.to_owned())
        .with_arg("source", source.to_owned())
        .with_arg("id", id.to_owned());
    if found.extension() != Some("md") {
        return Some(issue.with_variant("not-markdown"));
    }
    let ids: Vec<String> = markdown_file(&found, model, fs)
        .map(|file| file.ids().map(str::to_owned).collect())
        .unwrap_or_default();
    if ids.iter().any(|known| known == id) {
        return None;
    }
    Some(if ids.is_empty() {
        issue.with_variant("none")
    } else if let Some(closest) = suggest(id, ids.iter().map(String::as_str)) {
        issue.with_variant("closest").with_arg("closest", closest)
    } else {
        issue.with_arg("ids", ids.join(", "))
    })
}

fn missing_issue(
    source: &str,
    path: &str,
    missing: SourcedFile,
    model: &ContentModel,
    fs: &dyn FileSystem,
    at: Location,
) -> Issue {
    let not_included = |variant: Option<&'static str>| {
        let issue = Issue::new(diagnostics::LINK_SOURCE_FILE_NOT_INCLUDED, at)
            .with_arg("path", path.to_owned())
            .with_arg("source", source.to_owned());
        match variant {
            Some(variant) => issue.with_variant(variant),
            None => issue,
        }
    };
    let missing_at = Issue::new(diagnostics::LINK_SOURCE_FILE_MISSING, at)
        .with_arg("path", path.to_owned())
        .with_arg("source", source.to_owned());
    match missing {
        SourcedFile::NotIncluded => not_included(None),
        SourcedFile::Link => not_included(Some("link")),
        SourcedFile::Remote => not_included(Some("git")),
        SourcedFile::Missing {
            actual: Some(actual),
        } => missing_at.with_variant("case").with_arg("actual", actual),
        _ => {
            let files = source_paths(source, model, fs);
            match suggest(path, files.iter().map(String::as_str)) {
                Some(close) => missing_at
                    .with_variant("suggestion")
                    .with_arg("suggestion", close.to_owned()),
                None => missing_at,
            }
        }
    }
}

/// The paths, relative to the source's folder, of the files a source with
/// `path` makes readable: what a link through it can name, for suggesting
/// one and for completing one in the editor.
pub fn source_paths(source: &str, model: &ContentModel, fs: &dyn FileSystem) -> Vec<String> {
    let Some(declared) = model.source(source) else {
        return Vec::new();
    };
    if declared.git.is_some() {
        return Vec::new();
    }
    let Ok(folder) = RelPath::parse(&declared.path) else {
        return Vec::new();
    };
    fs.files_in(&folder)
        .into_iter()
        .filter_map(|file| file.relative_to(&folder))
        .map(|rest| rest.as_str().to_owned())
        .filter(|rest| declared.reads(rest))
        .collect()
}
