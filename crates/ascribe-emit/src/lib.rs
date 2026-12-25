//! Emitters for Ascribe's outputs: site markdown, plain markdown, and JSON, plus Zod schema generation, and the archive of a line.
//!
//! # What an emitter does
//!
//! An [`Emitter`] renders pages from the **resolved tree**
//! ([`ascribe_resolve::ResolvedPage`]). It writes what survived the build and
//! never works out what a build mode would keep (SPEC §9.2), so a selection
//! build that keeps several arms of a group emits all of them, and a filter
//! build emits the availability annotations still attached.
//!
//! [`emit`] walks an [`ascribe_resolve::ResolvedBuild`] and returns an
//! [`Emission`]: every page, and one copy of every asset the surviving pages
//! use: images mirrored beside the pages that use them, other files under
//! the output's own directory, and references rewritten to match.
//!
//! # Writing the output
//!
//! [`OutputDir`] owns the output directory: it locks the output directory, stages the files, replaces the previous
//! output only when the new one is complete, removes files the previous
//! manifest listed that this build no longer produces, and never touches a
//! file a manifest didn't list.
//!
//! ```no_run
//! use std::path::Path;
//! use ascribe_emit::{EmitContext, Emitter, OutputDir, PlainEmitter, emit};
//! # fn demo(project: &ascribe_resolve::Project, build: &ascribe_model::Build, resolved: &ascribe_resolve::ResolvedBuild) -> Result<(), Box<dyn std::error::Error>> {
//! let root = Path::new(".");
//! let cx = EmitContext::new(project, root, build);
//! let plain = PlainEmitter::new(project.model());
//! let emission = emit(&plain, &cx, resolved)?;
//! let output = OutputDir::lock(&root.join(".ascribe/build"))?;
//! output.replace(&build.name, plain.name(), &emission.files)?;
//! # Ok(()) }
//! ```
//!
//! [`write_outputs`] does all of that for each build of a project, as
//! `ascribe build` does once the checks have passed.
//!
//! The JSON output's schema is in the crate's README.

pub mod archive;
pub mod assets;
mod emitter;
mod error;
mod json;
pub mod labels;
mod plain;
pub mod render;
pub mod site;
mod store;
mod versions;
mod write;
pub mod zod;

pub use archive::{
    ARCHIVE_ALL, ARCHIVE_STYLESHEET, Archive, ArchiveOptions, IMAGES_SCRIPT, RELOAD_SCRIPT,
    RELOAD_STAMP, Unlinked, archive, export, page_file as archive_page_file, preview,
};
pub use assets::Placement;
pub use emitter::{
    Emission, EmitContext, EmittedPage, Emitter, PageContext, PlacedAsset, Position, emit,
    emit_page,
};
pub use error::EmitError;
#[cfg(feature = "json-schema")]
pub use json::page_schema;
pub use json::{
    FormattedPiece, JSON_SCHEMA_VERSION, JsonEmitter, PieceKind, formatted_pieces, formatted_title,
};
pub use plain::{PlainEmitter, plain_markdown, plain_section, section_summary};
pub use render::render_site_html;
pub use site::{AstroProfile, Help, HelpEntry, SiteEmitter, help, help_header, split_frontmatter};
pub use store::{
    Contents, EmittedFile, FileKind, OutputDir, OutputOptions, Replaced, StoreError,
    locking_unsupported,
};
pub use versions::{VERSIONS_PATH, VERSIONS_VERSION, line_base, versions_json};
pub use write::{Output, WriteEvent, WriteOptions, Written, outputs_in_memory, write_outputs};
