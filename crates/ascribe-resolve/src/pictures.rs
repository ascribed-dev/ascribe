//! Pictures that know when they're stale: an image's record,
//! `<image>.taken.toml` beside it ([`ascribe_model::pictures`]), compared
//! with the picture, the files it names, and the release lines the model
//! declares (decision #1423).
//!
//! Everything is read through the project's [`FileSystem`], and nothing
//! needs history: a file changed since the record when its hash differs.

use std::cmp::Ordering;

use ascribe_core::RelPath;
use ascribe_core::availability::{Version, parse_version};
use ascribe_model::ContentModel;
use ascribe_model::examples::{changed_files, example_hash};
use ascribe_model::pictures::{PictureRecord, record_path};

use crate::fs::{FileSystem, Probe};
use crate::snippet::parse_address;

/// An image that has a record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    /// The record's path, relative to the project root.
    pub record: RelPath,
    /// What the record says, against the project as it is.
    pub state: PictureState,
}

/// Where a picture stands against its record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PictureState {
    /// The record can't be read: its first problem, as a clause.
    Unreadable(String),
    /// The record reads.
    Read(Comparison),
}

/// A record compared with the project.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparison {
    /// `command`: how to take the picture again.
    pub command: Option<String>,
    /// The picture's bytes hash otherwise than `image`.
    pub image_changed: bool,
    /// The `[files]` that changed since, or that aren't there, by address,
    /// in address order. A source in another repository has copies of only
    /// the files snippets show, so its files aren't compared.
    pub changed_files: Vec<String>,
    /// How far behind each `[release]` line is, in target order.
    pub releases: Vec<Behind>,
}

/// How far a recorded release line is behind its target's current line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Behind {
    /// The release target.
    pub target: String,
    /// The line the record names.
    pub line: String,
    /// The target's current line: its first `live` line.
    pub current: String,
    /// How many of the target's declared lines are later than the recorded
    /// one and no later than the current one. 0 when the target has no
    /// live line.
    pub lines: usize,
}

/// The record of the image at `image` (relative to the project root),
/// compared with the project: `None` when the image has no record.
pub fn picture(image: &RelPath, model: &ContentModel, fs: &dyn FileSystem) -> Option<Picture> {
    let record = RelPath::parse(&record_path(image.as_str())).ok()?;
    if fs.probe(&record) != Probe::File {
        return None;
    }
    let state = match read(image, &record, model, fs) {
        Ok(comparison) => PictureState::Read(comparison),
        Err(detail) => PictureState::Unreadable(detail),
    };
    Some(Picture { record, state })
}

fn read(
    image: &RelPath,
    record: &RelPath,
    model: &ContentModel,
    fs: &dyn FileSystem,
) -> Result<Comparison, String> {
    let bytes = fs.read_file(record).map_err(|e| e.to_string())?;
    let text = String::from_utf8(bytes).map_err(|_| "it isn't UTF-8".to_owned())?;
    let parsed = PictureRecord::parse(&text).map_err(|problems| {
        problems
            .into_iter()
            .next()
            .map_or_else(|| "it can't be read".to_owned(), |p| p.detail)
    })?;

    // What the record names must be what the model declares.
    let mut releases = Vec::new();
    for (target, line) in &parsed.release {
        let Some(declared) = model.releases_of(target) else {
            return Err(format!(
                "`[release]` names `{target}`, which `[releases]` doesn't declare"
            ));
        };
        let recorded = parse_version(line, 0).map_err(|_| format!("`{line}` isn't a version"))?;
        let current = declared.live.first();
        let lines = current.map_or(0, |current| {
            let mut later: Vec<&Version> = Vec::new();
            let declared_lines = declared
                .planned
                .iter()
                .chain(&declared.live)
                .chain(declared.archived.iter().map(|a| &a.line));
            for v in declared_lines {
                if v.is_planned()
                    || v.compare(&recorded) != Ordering::Greater
                    || v.compare(current) == Ordering::Greater
                    || later.iter().any(|seen| seen.compare(v) == Ordering::Equal)
                {
                    continue;
                }
                later.push(v);
            }
            later.len()
        });
        releases.push(Behind {
            target: target.clone(),
            line: line.clone(),
            current: current.map(|c| c.text.clone()).unwrap_or_default(),
            lines,
        });
    }
    let mut local = std::collections::BTreeMap::new();
    for (file, hash) in &parsed.files {
        let address = parse_address(file)
            .map_err(|_| format!("`{file}` isn't a file's address, as a `@snippet` names it"))?;
        let Some(source) = model.source(&address.source) else {
            return Err(format!(
                "`[files]` names source `{}`, which `[sources]` doesn't declare",
                address.source
            ));
        };
        if source.git.is_some() {
            continue;
        }
        local.insert(file.clone(), hash.clone());
    }
    let read_file = |file: &str| {
        let address = parse_address(file).ok()?;
        let source = model.source(&address.source)?;
        RelPath::parse(&source.path)
            .ok()?
            .join(&address.path)
            .ok()
            .filter(|p| fs.probe(p) == Probe::File)
            .and_then(|p| fs.read_file(&p).ok())
    };
    let changed = changed_files(&local, read_file);
    let image_changed = fs
        .read_file(image)
        .map_or(true, |bytes| example_hash(&bytes) != parsed.image);
    Ok(Comparison {
        command: parsed.command,
        image_changed,
        changed_files: changed,
        releases,
    })
}

/// The `[files]` of the record of the image at `image`, as paths relative to
/// the project root: empty when it has no record, or one that can't be read.
pub fn recorded_files(image: &RelPath, model: &ContentModel, fs: &dyn FileSystem) -> Vec<RelPath> {
    let Ok(record) = RelPath::parse(&record_path(image.as_str())) else {
        return Vec::new();
    };
    if fs.probe(&record) != Probe::File {
        return Vec::new();
    }
    let Some(parsed) = fs
        .read_file(&record)
        .ok()
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| PictureRecord::parse(&text).ok())
    else {
        return Vec::new();
    };
    parsed
        .files
        .keys()
        .filter_map(|file| {
            let address = parse_address(file).ok()?;
            let source = model.source(&address.source)?;
            RelPath::parse(&source.path).ok()?.join(&address.path).ok()
        })
        .collect()
}
