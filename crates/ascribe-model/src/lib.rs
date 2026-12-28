//! Loads and validates a documentation set's content model, `ascribe.toml`.
//!
//! [`load`] reads the file, checks it against every loading rule (each a
//! `model-` diagnostic in the registry), and returns a typed
//! [`ContentModel`], or the [`Issue`]s that stopped it. Every issue is
//! reported by registry slug, at the span of the offending key or value in
//! `ascribe.toml`.
//!
//! | Module | Contents |
//! |---|---|
//! | [`model`] | [`ContentModel`], its parts, and the queries other crates ask |
//! | [`types`] | Field types, and [`validate_frontmatter`] |
//! | [`inline`] | Code spans in a field that sets `inline = "code"` |
//! | [`pattern`] | [`Pattern`]: the glob syntax of `files` and fragment patterns |
//! | [`examples`] | [`ExamplesConfig`] and [`Observation`]: a source's `ascribe.examples.toml`, and what `ascribe observe` writes beside it |
//! | [`lock`] | [`Lock`]: `ascribe.lock`, the pins of sources in other repositories |
//! | [`nav`] | [`NavFile`]: `ascribe.nav`, the order of the project's sections and pages |
//! | [`permalinks`] | [`PermalinkList`]: `ascribe.permalinks`, the project's permalinks and where each is declared |
//! | [`vale`] | [`vale::Preset`]: the Vale configurations `[checks.vale] preset` names |
//! | `from` | [`TakenFiles`]: reading what `[from]` takes from another project's `ascribe.toml` |
//! | [`settings`] | [`settings::settings`]: every key of `ascribe.toml`, from `settings.toml`, which the loader reads its keys and defaults from |
//! | `search` | `[search]`: readers' words for the project's own, which `ascribe search` reads |
//! | `crawlers` | [`known_crawlers`]: the crawlers Ascribe knows, by purpose, from `data/crawlers.toml` |
//!
//! The availability-spec parser is in `ascribe_core::availability`; this
//! crate checks specs against the model ([`ContentModel::check_availability`]).
//!
//! # Loading
//!
//! ```
//! let model = ascribe_model::load_str("spec = \"0.1\"\n", ascribe_core::FileId::new(0))
//!     .expect("the minimal model is valid");
//! assert_eq!(model.project.content_root, "docs");
//! assert_eq!(model.builds[0].name, "site");
//! ```
//!
//! Warnings (`model-name-case`, `model-build-filter-excluded`) don't stop
//! loading; they are in [`ContentModel::warnings`]. When loading fails, the
//! returned issues include the warnings found before the failure.

pub mod addresses;
mod apis;
mod checks;
mod crawlers;
pub mod examples;
mod fields;
mod from;
pub mod inline;
mod intended;
mod listing;
mod loader;
pub mod lock;
pub mod model;
mod names;
pub mod nav;
pub mod nav_text;
pub mod pattern;
pub mod permalinks;
mod permalinks_out;
pub mod pictures;
mod search;
mod sections;
pub mod settings;
mod toml_util;
pub mod types;
pub mod vale;

use std::path::{Path, PathBuf};

pub use addresses::{
    ADDRESSES_FILE, ADDRESSES_HEADER, ADDRESSES_VERSION, AddressFile, End, Former,
    PERMALINK_PREFIX, RETIRED_PLACEHOLDER, RecordedPermalink, RecordedPermalinks,
    is_retired_placeholder, permalink_key, permalink_name,
};
pub use ascribe_core::Issue;
pub use crawlers::{
    KNOWN_CRAWLERS_FILE, KnownCrawler, crawler_tokens, known_crawlers, parse_known, user_agent,
};
pub use examples::{
    EXAMPLES_FILE, ExamplesConfig, Observation, OutputEntry, SavedOutput, example_hash,
};
pub use fields::{FieldPlace, field_default_span, own_field_place};
pub use from::{TakenFiles, TakenName, from_files, taken_from, taken_inside};
pub use inline::{InlineMarkup, Segment};
pub use lock::{LOCK_FILE, LOCK_VERSION, Lock, LockedFile, LockedSource, file_hash, short_commit};
pub use model::*;
pub use names::{
    KEY_RULE, NAME_WORD_RULE, edit_distance, edit_distance_within, is_key, is_name_word, suggest,
};
pub use nav::{NAV_FILE, NAV_VERSION, NavFile, NavPart, NavSection};
pub use pattern::{Pattern, PatternError};
pub use permalinks::{
    Current, ListedAlias, ListedMoved, ListedPermalink, ListedRetired, PERMALINKS_FILE,
    PERMALINKS_VERSION, PermalinkList, Synced,
};
pub use permalinks_out::{MovedOut, permalinks_out};
pub use types::{
    Field, FieldRole, FieldType, FrontmatterSchema, SchemaOwner, validate_frontmatter,
};

use ascribe_core::FileId;

/// The content model's file name, at the project root.
pub const MODEL_FILE: &str = "ascribe.toml";

/// Reads and validates `ascribe.toml` at `path`.
///
/// Issues are located in file `FileId::new(0)`; use [`load_with_file`] when
/// the caller owns a file table. The filesystem rules run relative to the
/// file's directory (the project root): the content root must exist, and
/// the glossary's pages must exist.
///
/// An unreadable file is reported as `model-toml-syntax` at offset 0.
pub fn load(path: impl AsRef<Path>) -> Result<ContentModel, Vec<Issue>> {
    load_with_file(path, FileId::new(0))
}

/// [`load`], locating issues in `file`.
pub fn load_with_file(path: impl AsRef<Path>, file: FileId) -> Result<ContentModel, Vec<Issue>> {
    let path = path.as_ref();
    // Outside FileSystem: the content model is read before there's a project,
    // since it says where the content root is.
    let text = match std::fs::read(path) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(e) => {
                return Err(vec![syntax_issue(
                    file,
                    format!("the file isn't valid UTF-8 ({e})"),
                )]);
            }
        },
        Err(e) => {
            return Err(vec![syntax_issue(
                file,
                format!("can't read {}: {e}", path.display()),
            )]);
        }
    };
    let dir = path.parent().map(|p| {
        if p.as_os_str().is_empty() {
            Path::new(".")
        } else {
            p
        }
    });
    loader::load(&text, file, dir)
}

/// Validates model text without touching the file system: the filesystem
/// rules (`model-content-root-missing`, and the existence half of
/// `model-glossary-page`) are skipped, and `[from]` is checked as written,
/// with nothing taken. For unsaved editor buffers and tests.
pub fn load_str(text: &str, file: FileId) -> Result<ContentModel, Vec<Issue>> {
    loader::load(text, file, None)
}

/// [`load_str`], with the project directory, so the filesystem rules run.
/// `[from]` takes nothing: [`load_str_taking`] reads what it takes.
pub fn load_str_in(
    text: &str,
    file: FileId,
    project_dir: &Path,
) -> Result<ContentModel, Vec<Issue>> {
    loader::load(text, file, Some(project_dir))
}

/// Where a source's `path` may lead when no git repository is around the
/// project. With a repository, a source is inside it, whoever loads the
/// model (`model-source-outside-repository`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SourceBound<'a> {
    /// Anywhere the model says: the commands a person runs, who chose the
    /// project.
    #[default]
    Anywhere,
    /// Inside one of these folders: what the user opened, for the language
    /// server its workspace folders, and for `ascribe mcp` the folder it was
    /// started in.
    Within(&'a [PathBuf]),
}

/// [`load_str_in`], with a local source bounded by `bound` when no git
/// repository is around the project. A source outside it is
/// `model-source-outside-repository`, with the variant `opened`.
pub fn load_str_bounded(
    text: &str,
    file: FileId,
    project_dir: &Path,
    bound: SourceBound<'_>,
) -> Result<ContentModel, Vec<Issue>> {
    loader::load_bounded(text, file, project_dir, bound, None)
}

/// [`load_str_bounded`], with what `[from]` takes read through `files`
/// (SPEC §7.9): the project's `FileSystem`, which the caller has.
pub fn load_str_taking(
    text: &str,
    file: FileId,
    project_dir: &Path,
    bound: SourceBound<'_>,
    files: &dyn TakenFiles,
) -> Result<ContentModel, Vec<Issue>> {
    loader::load_bounded(text, file, project_dir, bound, Some(files))
}

fn syntax_issue(file: FileId, detail: String) -> Issue {
    Issue::new(
        ascribe_core::diagnostics::MODEL_TOML_SYNTAX,
        ascribe_core::Location::new(file, 0..0),
    )
    .with_arg("detail", detail)
}
