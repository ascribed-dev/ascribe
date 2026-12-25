//! A picture's record: what an image was taken from, in a file beside it
//! named `<image>.taken.toml`, which says when the picture may be stale
//! (decision #1423).
//!
//! ```toml
//! version = 1
//! image = "sha256-lf:…"
//! command = "node scripts/pictures.ts settings"
//!
//! [release]
//! app = "2.3"
//!
//! [files]
//! "code:src/settings-panel.ts" = "sha256-lf:…"
//! ```
//!
//! The project's own script writes it when it takes the picture. This module
//! reads it; what each entry is compared with is `ascribe_resolve::pictures`'s
//! work, which has the project's files and its model. Nothing in it is run:
//! `command` is shown, as text made safe with [`shown_text`].

use std::collections::BTreeMap;

use ascribe_core::Span;
use ascribe_core::availability::parse_version;
use toml::de::{DeTable, DeValue};

use crate::examples::{Problem, is_example_hash, parse_toml, shown_text};
use crate::names::is_key;
use crate::toml_util::{describe, entries, sp};

/// What a record's file name adds to its image's.
pub const RECORD_SUFFIX: &str = ".taken.toml";

/// The record format's `version`.
pub const RECORD_VERSION: i64 = 1;

/// The path of an image's record: beside it, its name and
/// [`RECORD_SUFFIX`].
pub fn record_path(image: &str) -> String {
    format!("{image}{RECORD_SUFFIX}")
}

/// The image a record is beside, when `path` is a record's.
pub fn image_of_record(path: &str) -> Option<&str> {
    path.strip_suffix(RECORD_SUFFIX)
        .filter(|image| !image.is_empty() && !image.ends_with('/'))
}

/// A picture's record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureRecord {
    /// `image`: the picture's own hash, as an observation records a file's
    /// ([`crate::examples::example_hash`]).
    pub image: String,
    /// `command`: how to take the picture again, never run.
    pub command: Option<String>,
    /// `[release]`: the line of each release target it was taken at, by
    /// target.
    pub release: BTreeMap<String, String>,
    /// `[files]`: the hash of each file it was taken from, by its address,
    /// `<source>:<path>`, as a `@snippet` names it.
    pub files: BTreeMap<String, String>,
}

impl PictureRecord {
    /// Reads a record's text.
    ///
    /// # Errors
    ///
    /// Every problem found, each at the value it's about.
    pub fn parse(text: &str) -> Result<PictureRecord, Vec<Problem>> {
        let mut problems = Vec::new();
        let record = read_record(text, &mut problems);
        match record {
            Some(record) if problems.is_empty() => Ok(record),
            _ => Err(problems),
        }
    }

    /// The record as a script would write it: the same text for the same
    /// record, keys in order.
    pub fn to_toml(&self) -> String {
        let mut out = format!(
            "version = {RECORD_VERSION}\nimage = {}\n",
            quoted(&self.image)
        );
        if let Some(command) = &self.command {
            out.push_str(&format!("command = {}\n", quoted(command)));
        }
        for (title, table) in [("release", &self.release), ("files", &self.files)] {
            if table.is_empty() {
                continue;
            }
            out.push_str(&format!("\n[{title}]\n"));
            for (key, value) in table {
                let key = if is_key(key) {
                    key.clone()
                } else {
                    quoted(key)
                };
                out.push_str(&format!("{key} = {}\n", quoted(value)));
            }
        }
        out
    }
}

/// A TOML basic string.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Whether `key` is a file's address as a `@snippet` writes it, without a
/// region: a source's name, `:`, and a path. Whether the source is declared,
/// and the path well formed, is the resolver's to say.
fn is_file_address(key: &str) -> bool {
    key.split_once(':')
        .is_some_and(|(source, path)| is_key(source) && !path.is_empty() && !path.contains('#'))
}

fn read_record(text: &str, problems: &mut Vec<Problem>) -> Option<PictureRecord> {
    let parsed = parse_toml(text, problems)?;
    let root = parsed.get_ref();
    // A format this version doesn't know is said once, and nothing else in
    // it is read: its keys may mean other things.
    match root.get("version") {
        None => problems.push(Problem {
            span: Span::empty(0),
            detail: "it has no `version`".to_owned(),
        }),
        Some(v) => match v.get_ref() {
            DeValue::Integer(i) if i.as_str() == RECORD_VERSION.to_string() => {}
            DeValue::Integer(i) => {
                problems.push(Problem {
                    span: sp(v),
                    detail: format!(
                        "it's version {} and this version of Ascribe reads version {RECORD_VERSION}",
                        shown_text(i.as_str())
                    ),
                });
                return None;
            }
            other => problems.push(Problem {
                span: sp(v),
                detail: format!("`version` is {}, not a number", describe(other)),
            }),
        },
    }
    for (key, span, _) in entries(root) {
        if !matches!(key, "version" | "image" | "command" | "release" | "files") {
            problems.push(Problem {
                span,
                detail: format!("it has no key `{}`", shown_text(key)),
            });
        }
    }
    let image = match root.get("image").map(|v| (v, v.get_ref())) {
        None => {
            problems.push(Problem {
                span: Span::empty(0),
                detail: "it has no `image`, the picture's own hash".to_owned(),
            });
            None
        }
        Some((_, DeValue::String(s))) if is_example_hash(s) => Some(s.to_string()),
        Some((v, DeValue::String(s))) => {
            problems.push(Problem {
                span: sp(v),
                detail: format!(
                    "`image`, `{}`, isn't `sha256-lf:` and 64 lowercase hexadecimal digits",
                    shown_text(s)
                ),
            });
            None
        }
        Some((v, other)) => {
            problems.push(Problem {
                span: sp(v),
                detail: format!("`image` is {}, not a string", describe(other)),
            });
            None
        }
    };
    let command = match root.get("command").map(|v| (v, v.get_ref())) {
        None => None,
        Some((_, DeValue::String(s))) if !s.trim().is_empty() => Some(s.to_string()),
        Some((v, DeValue::String(_))) => {
            problems.push(Problem {
                span: sp(v),
                detail: "`command` is empty".to_owned(),
            });
            None
        }
        Some((v, other)) => {
            problems.push(Problem {
                span: sp(v),
                detail: format!("`command` is {}, not a string", describe(other)),
            });
            None
        }
    };
    let release = read_release(root, problems);
    let files = read_files(root, problems);
    if !root.contains_key("release") && !root.contains_key("files") {
        problems.push(Problem {
            span: Span::empty(0),
            detail: "it has neither `[release]` nor `[files]`, so nothing says when the picture is stale"
                .to_owned(),
        });
    }
    Some(PictureRecord {
        image: image?,
        command,
        release,
        files,
    })
}

/// `[release]`, each value it has that reads.
fn read_release(root: &DeTable<'_>, problems: &mut Vec<Problem>) -> BTreeMap<String, String> {
    let mut release = BTreeMap::new();
    match root.get("release").map(|v| (v, v.get_ref())) {
        None => {}
        Some((_, DeValue::Table(table))) => {
            for (target, _, line) in entries(table) {
                match line.get_ref() {
                    DeValue::String(s) if parse_version(s, 0).is_ok() => {
                        release.insert(target.to_owned(), s.to_string());
                    }
                    DeValue::String(s) => problems.push(Problem {
                        span: sp(line),
                        detail: format!(
                            "the line of `{}`, `{}`, isn't a version, such as \"2.3\"",
                            shown_text(target),
                            shown_text(s)
                        ),
                    }),
                    other => problems.push(Problem {
                        span: sp(line),
                        detail: format!(
                            "the line of `{}` is {}, not a string",
                            shown_text(target),
                            describe(other)
                        ),
                    }),
                }
            }
        }
        Some((v, other)) => problems.push(Problem {
            span: sp(v),
            detail: format!("`release` is {}, not a table", describe(other)),
        }),
    }
    release
}

/// `[files]`, each value it has that reads.
fn read_files(root: &DeTable<'_>, problems: &mut Vec<Problem>) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    match root.get("files").map(|v| (v, v.get_ref())) {
        None => {}
        Some((_, DeValue::Table(table))) => {
            for (file, span, hash) in entries(table) {
                if !is_file_address(file) {
                    problems.push(Problem {
                    span,
                    detail: format!(
                        "`{}` isn't a file's address, a source's name, `:`, and a path, as a `@snippet` names it",
                        shown_text(file)
                    ),
                });
                    continue;
                }
                match hash.get_ref() {
                DeValue::String(s) if is_example_hash(s) => {
                    files.insert(file.to_owned(), s.to_string());
                }
                DeValue::String(s) => problems.push(Problem {
                    span: sp(hash),
                    detail: format!(
                        "the hash of `{}`, `{}`, isn't `sha256-lf:` and 64 lowercase hexadecimal digits",
                        shown_text(file),
                        shown_text(s)
                    ),
                }),
                other => problems.push(Problem {
                    span: sp(hash),
                    detail: format!(
                        "the hash of `{}` is {}, not a string",
                        shown_text(file),
                        describe(other)
                    ),
                }),
            }
            }
        }
        Some((v, other)) => problems.push(Problem {
            span: sp(v),
            detail: format!("`files` is {}, not a table", describe(other)),
        }),
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::examples::example_hash;

    fn hash(text: &str) -> String {
        example_hash(text.as_bytes())
    }

    fn details(text: &str) -> Vec<String> {
        PictureRecord::parse(text)
            .unwrap_err()
            .into_iter()
            .map(|p| p.detail)
            .collect()
    }

    #[test]
    fn a_record_reads() {
        let text = format!(
            "version = 1\nimage = \"{}\"\ncommand = \"node shoot.ts\"\n\n[release]\napp = \"2.3\"\n\n[files]\n\"code:src/panel.ts\" = \"{}\"\n",
            hash("png"),
            hash("ts")
        );
        let record = PictureRecord::parse(&text).unwrap();
        assert_eq!(record.image, hash("png"));
        assert_eq!(record.command.as_deref(), Some("node shoot.ts"));
        assert_eq!(record.release["app"], "2.3");
        assert_eq!(record.files["code:src/panel.ts"], hash("ts"));
        assert_eq!(record.to_toml(), text);
    }

    #[test]
    fn a_record_needs_release_or_files() {
        let text = format!("version = 1\nimage = \"{}\"\n", hash("png"));
        assert_eq!(
            details(&text),
            ["it has neither `[release]` nor `[files]`, so nothing says when the picture is stale"]
        );
    }

    #[test]
    fn a_record_says_what_it_cant_read() {
        assert_eq!(
            details("version = 2\nimage = 3\n"),
            ["it's version 2 and this version of Ascribe reads version 1"]
        );
        assert_eq!(
            details(
                "version = 1\nimage = \"md5:x\"\nshot = 1\n[release]\napp = \"latest\"\n[files]\n\"src/a.ts\" = \"x\"\n"
            ),
            [
                "it has no key `shot`",
                "`image`, `md5:x`, isn't `sha256-lf:` and 64 lowercase hexadecimal digits",
                "the line of `app`, `latest`, isn't a version, such as \"2.3\"",
                "`src/a.ts` isn't a file's address, a source's name, `:`, and a path, as a `@snippet` names it",
            ]
        );
        assert_eq!(details("version = [\n").len(), 1);
    }

    #[test]
    fn a_records_path_is_its_images_and_a_suffix() {
        assert_eq!(record_path("img/a.png"), "img/a.png.taken.toml");
        assert_eq!(image_of_record("img/a.png.taken.toml"), Some("img/a.png"));
        assert_eq!(image_of_record("img/.taken.toml"), None);
        assert_eq!(image_of_record("img/a.png"), None);
    }
}
