//! Tested examples: a source's `ascribe.examples.toml`, which says which of
//! its files are examples and how to test them, and the observations
//! `ascribe observe` writes beside it, which say what a test run passed and
//! where.
//!
//! This module reads both files and writes the second. It runs nothing: the
//! commands a config names are started by `ascribe observe` alone, in the
//! binary. On the docs side both files are data, and every string read from
//! them is made safe to show with [`shown_text`] before it reaches a page.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use ascribe_core::Span;
use sha2::{Digest, Sha256};
use toml::de::{DeTable, DeValue};

use crate::names::is_key;
use crate::pattern::{Pattern, PatternError};
use crate::toml_util::{V, describe, entries, sp};

/// The config's file name, at a source's root.
pub const EXAMPLES_FILE: &str = "ascribe.examples.toml";

/// The folder beside the config that holds its observations. Nothing in it
/// is an example, whatever `include` says.
pub const OBSERVATIONS_FOLDER: &str = "examples.observations";

/// The name of the observation `ascribe observe` writes without `--name`.
pub const DEFAULT_OBSERVATION: &str = "default";

/// The observation format's newest `version`. `ascribe observe` writes it
/// only for an observation that needs it, one with saved outputs or no test
/// command, and [`FIRST_OBSERVATION_VERSION`] otherwise, so an older Ascribe
/// still reads every observation it could before (decision #1424).
pub const OBSERVATION_VERSION: i64 = 2;

/// The observation format's first `version`, which every Ascribe that reads
/// observations reads.
pub const FIRST_OBSERVATION_VERSION: i64 = 1;

/// The longest line an environment command's output is kept to, in
/// characters.
pub const KEPT_LINE_LIMIT: usize = 200;

/// The longest a label or a value is shown, in characters, before it's cut
/// with `…`.
pub const SHOWN_LIMIT: usize = 60;

/// The environment entries every observation has, which a config can't
/// declare.
pub const NOTED_ENTRIES: [&str; 2] = ["os", "arch"];

/// Past this many values, an entry of the tested line says how many there
/// are and names the lowest and highest.
pub const LISTED_VALUES: usize = 3;

/// The path of an observation, relative to the config's folder.
pub fn observation_path(name: &str) -> String {
    format!("{OBSERVATIONS_FOLDER}/{name}.toml")
}

/// Whether `name` can name an observation: lowercase words of letters and
/// digits, joined by `-`, as in `node-22`.
pub fn is_observation_name(name: &str) -> bool {
    !name.is_empty()
        && name.split('-').all(|word| {
            !word.is_empty()
                && word
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        })
}

/// The name of the observation at `path`, relative to the config's folder:
/// a file in [`OBSERVATIONS_FOLDER`] whose name is an observation's name and
/// `.toml`. `None` for any other path.
pub fn observation_name(path: &str) -> Option<&str> {
    let name = path
        .strip_prefix(OBSERVATIONS_FOLDER)?
        .strip_prefix('/')?
        .strip_suffix(".toml")?;
    is_observation_name(name).then_some(name)
}

/// Whether the file at `path`, relative to a source's folder, is the
/// source's config or one of its observations: the files that travel with a
/// source whatever its `include` says, and that no snippet can address.
pub fn is_examples_file(path: &str) -> bool {
    path == EXAMPLES_FILE
        || path
            .strip_prefix(OBSERVATIONS_FOLDER)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Where an example stands against an observation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Status {
    /// The observation lists the file with the hash it has now.
    Current,
    /// The observation lists the file with another hash.
    Stale,
    /// No observation lists the file.
    Unobserved,
}

impl Status {
    /// Where an example stands against several observations, from where it
    /// stands against each: current when any has it as it is now, stale
    /// when some list it and none as it is now, unobserved when none lists
    /// it (decision 11 of the tested examples plan).
    pub fn across(statuses: impl IntoIterator<Item = Status>) -> Status {
        statuses.into_iter().min().unwrap_or(Status::Unobserved)
    }
}

/// A problem in a config or an observation, at the value it's about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// Where in the file.
    pub span: Span,
    /// What's wrong, as a clause in lower case.
    pub detail: String,
}

/// `ascribe.examples.toml`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExamplesConfig {
    /// The files that are examples, relative to the config's folder.
    pub include: Vec<Pattern>,
    /// Files `include` matches that aren't examples.
    pub ignore: Vec<Pattern>,
    /// The line of shell that tests them, read only by `ascribe observe`.
    pub test: Option<String>,
    /// What to note about where the test ran, in the order written.
    pub environment: Vec<EnvironmentEntry>,
    /// Whether the tested line names the operating systems: `show-os`,
    /// `true` unless the config says otherwise. Observations note the
    /// operating system either way.
    pub show_os: bool,
    /// The commands whose output `ascribe observe` saves, from the
    /// `[[output]]` tables, in the order written.
    pub outputs: Vec<OutputEntry>,
}

/// An `[[output]]` entry: a command whose standard output `ascribe observe`
/// saves to a file, which is then an example (decision #1424).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputEntry {
    /// The line of shell, run as the test is.
    pub command: String,
    /// The file its standard output is saved to, from the config's folder.
    pub to: String,
    /// The exit status it's expected to end with: `status`, `0` unless the
    /// config says otherwise.
    pub status: i32,
    /// The files the output depends on, from the config's folder: their
    /// hashes are recorded with it, so a change to one makes it stale
    /// without anything being run.
    pub from: Vec<Pattern>,
}

/// An `[environment]` entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EnvironmentEntry {
    /// Its key, which the observation records its line under.
    pub key: String,
    /// What a reader sees beside its value: the `label`, or the key.
    pub label: String,
    /// The line of shell that prints it.
    pub command: String,
}

impl ExamplesConfig {
    /// Reads a config's text.
    ///
    /// # Errors
    ///
    /// Every problem found, each at the value it's about.
    pub fn parse(text: &str) -> Result<ExamplesConfig, Vec<Problem>> {
        let mut problems = Vec::new();
        let config = read_config(text, &mut problems);
        match config {
            Some(config) if problems.is_empty() => Ok(config),
            _ => Err(problems),
        }
    }

    /// Whether the file at `path`, relative to the config's folder, is an
    /// example: an `[[output]]`'s `to`, or a file `include` matches and
    /// `ignore` doesn't that isn't an observation.
    pub fn is_example(&self, path: &str) -> bool {
        self.output(path).is_some()
            || (!path.starts_with(&format!("{OBSERVATIONS_FOLDER}/"))
                && self.include.iter().any(|p| p.matches(path))
                && !self.ignore.iter().any(|p| p.matches(path)))
    }

    /// The `[[output]]` saved to `path`, from the config's folder.
    pub fn output(&self, path: &str) -> Option<&OutputEntry> {
        self.outputs.iter().find(|o| o.to == path)
    }
}

fn read_config(text: &str, problems: &mut Vec<Problem>) -> Option<ExamplesConfig> {
    let parsed = parse_toml(text, problems)?;
    let root = parsed.get_ref();
    for (key, span, _) in entries(root) {
        if !matches!(
            key,
            "include" | "ignore" | "test" | "show-os" | "environment" | "output"
        ) {
            problems.push(Problem {
                span,
                detail: format!(
                    "it has no key `{key}`; its keys are `include`, `ignore`, `test`, `show-os`, `[environment]`, and `[[output]]`"
                ),
            });
        }
    }
    let outputs = root
        .get("output")
        .map(|v| outputs(v, problems))
        .unwrap_or_default();
    let include = match root.get("include") {
        // A config that only saves outputs needs no `include`: each output
        // is an example.
        None if root.contains_key("output") => Vec::new(),
        None => {
            problems.push(Problem {
                span: Span::empty(0),
                detail: "it has no `include`, which says which files are examples".to_owned(),
            });
            Vec::new()
        }
        Some(v) => {
            let patterns = patterns("include", v, problems);
            if patterns.is_empty() && matches!(v.get_ref(), DeValue::Array(a) if a.is_empty()) {
                problems.push(Problem {
                    span: sp(v),
                    detail: "`include` is empty, so no file is an example".to_owned(),
                });
            }
            patterns
        }
    };
    let ignore = root
        .get("ignore")
        .map(|v| patterns("ignore", v, problems))
        .unwrap_or_default();
    let test = match root.get("test") {
        None => None,
        Some(v) => match v.get_ref() {
            DeValue::String(s) if !s.trim().is_empty() => Some(s.to_string()),
            DeValue::String(_) => {
                problems.push(Problem {
                    span: sp(v),
                    detail: "`test` is empty".to_owned(),
                });
                None
            }
            other => {
                problems.push(Problem {
                    span: sp(v),
                    detail: format!("`test` is {}, not a string", describe(other)),
                });
                None
            }
        },
    };
    let show_os = match root.get("show-os") {
        None => true,
        Some(v) => match v.get_ref() {
            DeValue::Boolean(b) => *b,
            other => {
                problems.push(Problem {
                    span: sp(v),
                    detail: format!("`show-os` is {}, not `true` or `false`", describe(other)),
                });
                true
            }
        },
    };
    let mut environment = Vec::new();
    if let Some(v) = root.get("environment") {
        match v.get_ref() {
            DeValue::Table(table) => {
                for (key, key_span, entry) in entries(table) {
                    if let Some(entry) = environment_entry(key, key_span, entry, problems) {
                        environment.push(entry);
                    }
                }
            }
            other => problems.push(Problem {
                span: sp(v),
                detail: format!("`environment` is {}, not a table", describe(other)),
            }),
        }
    }
    Some(ExamplesConfig {
        include,
        ignore,
        test,
        environment,
        show_os,
        outputs,
    })
}

/// The `[[output]]` tables, each with a `to` no other has.
fn outputs(v: &V<'_>, problems: &mut Vec<Problem>) -> Vec<OutputEntry> {
    let DeValue::Array(items) = v.get_ref() else {
        problems.push(Problem {
            span: sp(v),
            detail: format!(
                "`output` is {}, not a list of tables: write each as `[[output]]`",
                describe(v.get_ref())
            ),
        });
        return Vec::new();
    };
    let mut out: Vec<OutputEntry> = Vec::new();
    for item in items.iter() {
        let Some((entry, to_span)) = output_entry(item, problems) else {
            continue;
        };
        if out.iter().any(|o| o.to == entry.to) {
            problems.push(Problem {
                span: to_span,
                detail: format!(
                    "two `[[output]]` entries save to `{}`; each saves to a file of its own",
                    entry.to
                ),
            });
            continue;
        }
        out.push(entry);
    }
    out
}

fn output_entry(v: &V<'_>, problems: &mut Vec<Problem>) -> Option<(OutputEntry, Span)> {
    let DeValue::Table(table) = v.get_ref() else {
        problems.push(Problem {
            span: sp(v),
            detail: format!(
                "an `[[output]]` is {}, not a table with a `command` and a `to`",
                describe(v.get_ref())
            ),
        });
        return None;
    };
    for (name, span, _) in entries(table) {
        if !matches!(name, "command" | "to" | "status" | "from") {
            problems.push(Problem {
                span,
                detail: format!(
                    "an `[[output]]` has no key `{name}`; its keys are `command`, `to`, `status`, and `from`"
                ),
            });
        }
    }
    let mut string = |name: &str| -> Option<(String, Span)> {
        let Some(value) = table.get(name) else {
            problems.push(Problem {
                span: sp(v),
                detail: format!("an `[[output]]` has no `{name}`"),
            });
            return None;
        };
        match value.get_ref() {
            DeValue::String(s) if !s.trim().is_empty() => Some((s.to_string(), sp(value))),
            other => {
                let found = match other {
                    DeValue::String(_) => "empty",
                    other => describe(other),
                };
                problems.push(Problem {
                    span: sp(value),
                    detail: format!("an `[[output]]`'s `{name}` is {found}, not a string"),
                });
                None
            }
        }
    };
    let command = string("command");
    let to = string("to");
    let to = to.and_then(|(to, span)| match output_path_problem(&to) {
        None => Some((to, span)),
        Some(why) => {
            problems.push(Problem {
                span,
                detail: format!("`to = \"{to}\"` {why}"),
            });
            None
        }
    });
    let status = match table.get("status") {
        None => Some(0),
        Some(value) => match value.get_ref() {
            DeValue::Integer(i) if i.as_str().parse::<i32>().is_ok() => i.as_str().parse().ok(),
            other => {
                problems.push(Problem {
                    span: sp(value),
                    detail: format!(
                        "an `[[output]]`'s `status` is {}, not an exit status",
                        describe(other)
                    ),
                });
                None
            }
        },
    };
    let from = table
        .get("from")
        .map(|value| patterns("from", value, problems))
        .unwrap_or_default();
    let (to, to_span) = to?;
    Some((
        OutputEntry {
            command: command?.0,
            to,
            status: status?,
            from,
        },
        to_span,
    ))
}

/// Why `to` can't name the file an output is saved to, as a clause: `None`
/// when it can.
fn output_path_problem(to: &str) -> Option<&'static str> {
    if to.starts_with('/') || to.contains('\\') || to.contains(':') {
        return Some("isn't a path from the config's folder, with `/` between segments");
    }
    if to
        .split('/')
        .any(|segment| matches!(segment, "" | "." | ".."))
    {
        return Some("has an empty, `.`, or `..` segment");
    }
    if to.contains(['*', '?', '[', ']', '{', '}']) {
        return Some("has a pattern's character, and names one file");
    }
    if is_examples_file(to) {
        return Some(
            "is the config, or in `examples.observations/`, which `ascribe observe` writes",
        );
    }
    None
}

fn patterns(key: &str, v: &V<'_>, problems: &mut Vec<Problem>) -> Vec<Pattern> {
    let DeValue::Array(items) = v.get_ref() else {
        problems.push(Problem {
            span: sp(v),
            detail: format!(
                "`{key}` is {}, not a list of patterns",
                describe(v.get_ref())
            ),
        });
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items.iter() {
        let DeValue::String(text) = item.get_ref() else {
            problems.push(Problem {
                span: sp(item),
                detail: format!(
                    "a pattern in `{key}` is {}, not a string",
                    describe(item.get_ref())
                ),
            });
            continue;
        };
        match Pattern::new(text) {
            Ok(pattern) => out.push(pattern),
            Err(e) => problems.push(Problem {
                span: sp(item),
                detail: format!("`{text}` in `{key}` isn't a pattern: {}", pattern_error(&e)),
            }),
        }
    }
    out
}

fn pattern_error(e: &PatternError) -> String {
    match e {
        PatternError::LeadingSlash => {
            "it starts with `/`, and patterns are from the config's folder".to_owned()
        }
        PatternError::Parent => "it has a `..` segment".to_owned(),
        PatternError::Syntax(s) => s.clone(),
    }
}

fn environment_entry(
    key: &str,
    key_span: Span,
    v: &V<'_>,
    problems: &mut Vec<Problem>,
) -> Option<EnvironmentEntry> {
    if NOTED_ENTRIES.contains(&key) {
        problems.push(Problem {
            span: key_span,
            detail: format!(
                "`environment.{key}` is noted in every observation without being asked for, so a config can't declare it"
            ),
        });
        return None;
    }
    if !is_key(key) {
        problems.push(Problem {
            span: key_span,
            detail: format!(
                "`{key}` isn't an environment entry's name: a lowercase letter, then lowercase letters, digits, or hyphens"
            ),
        });
        return None;
    }
    let DeValue::Table(table) = v.get_ref() else {
        problems.push(Problem {
            span: sp(v),
            detail: format!(
                "`environment.{key}` is {}, not a table with a `command` and a `label`",
                describe(v.get_ref())
            ),
        });
        return None;
    };
    for (name, span, _) in entries(table) {
        if !matches!(name, "label" | "command") {
            problems.push(Problem {
                span,
                detail: format!(
                    "`environment.{key}` has no key `{name}`; its keys are `label` and `command`"
                ),
            });
        }
    }
    let mut string = |name: &str| -> Option<String> {
        let value = table.get(name)?;
        match value.get_ref() {
            DeValue::String(s) if !s.trim().is_empty() => Some(s.to_string()),
            other => {
                let found = match other {
                    DeValue::String(_) => "empty",
                    other => describe(other),
                };
                problems.push(Problem {
                    span: sp(value),
                    detail: format!("`environment.{key}.{name}` is {found}, not a string"),
                });
                None
            }
        }
    };
    let label = string("label");
    let command = string("command");
    if !table.contains_key("command") {
        problems.push(Problem {
            span: sp(v),
            detail: format!("`environment.{key}` has no `command`"),
        });
    }
    Some(EnvironmentEntry {
        key: key.to_owned(),
        label: label.unwrap_or_else(|| key.to_owned()),
        command: command?,
    })
}

/// An observation: what a test run passed, and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation {
    /// The version of `ascribe` that wrote it.
    pub ascribe: String,
    /// The test command, as the config had it: `None` when the config has
    /// no test, only outputs.
    pub command: Option<String>,
    /// The environment: `os` and `arch`, then each config entry's kept line,
    /// in the order written.
    pub environment: Vec<(String, String)>,
    /// Each example's hash ([`example_hash`]), by path from the config's
    /// folder. A saved output is one of them.
    pub files: BTreeMap<String, String>,
    /// Each saved output, by the path it's saved to.
    pub outputs: BTreeMap<String, SavedOutput>,
}

/// A saved output, as an observation records it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedOutput {
    /// The command that printed it, as the config had it.
    pub command: String,
    /// The exit status it ended with, as the config expected.
    pub status: i32,
    /// The hash of each file the config says it depends on, by path from the
    /// config's folder.
    pub from: BTreeMap<String, String>,
}

impl Observation {
    /// Reads an observation's text.
    ///
    /// # Errors
    ///
    /// Every problem found, each at the value it's about.
    pub fn parse(text: &str) -> Result<Observation, Vec<Problem>> {
        let mut problems = Vec::new();
        let observation = read_observation(text, &mut problems);
        match observation {
            Some(observation) if problems.is_empty() => Ok(observation),
            _ => Err(problems),
        }
    }

    /// Where each file `[files]` lists is in the observation's text, by
    /// path: the span of its key. Empty when the text isn't TOML.
    pub fn file_spans(text: &str) -> BTreeMap<String, Span> {
        let Ok(parsed) = DeTable::parse(text) else {
            return BTreeMap::new();
        };
        match parsed.get_ref().get("files").map(|v| v.get_ref()) {
            Some(DeValue::Table(table)) => entries(table)
                .map(|(path, span, _)| (path.to_owned(), span))
                .collect(),
            _ => BTreeMap::new(),
        }
    }

    /// Where the example at `path` (from the config's folder), whose bytes
    /// are `bytes`, stands against this observation.
    pub fn status(&self, path: &str, bytes: &[u8]) -> Status {
        match self.files.get(path) {
            None => Status::Unobserved,
            Some(hash) if *hash == example_hash(bytes) => Status::Current,
            Some(_) => Status::Stale,
        }
    }

    /// The files the saved output at `path` was made from that changed since
    /// this observation, in path order: each whose bytes, as `read` gives
    /// them by path from the config's folder, hash otherwise, or that `read`
    /// can't find. Empty when it records no output at `path`.
    pub fn changed_from(&self, path: &str, read: impl Fn(&str) -> Option<Vec<u8>>) -> Vec<String> {
        self.outputs
            .get(path)
            .map(|output| changed_files(&output.from, read))
            .unwrap_or_default()
    }

    /// The format's version this observation is written in: the first,
    /// unless it has saved outputs or no test command.
    pub fn version(&self) -> i64 {
        if self.outputs.is_empty() && self.command.is_some() {
            FIRST_OBSERVATION_VERSION
        } else {
            OBSERVATION_VERSION
        }
    }

    /// An environment entry's value.
    pub fn value(&self, key: &str) -> Option<&str> {
        self.environment
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// The observation as `ascribe observe` writes it: the same text for the
    /// same observation on every platform, the files by path.
    pub fn to_toml(&self) -> String {
        let mut out = String::from("# Written by `ascribe observe`. Don't edit it by hand.\n");
        let _ = writeln!(out, "version = {}", self.version());
        let _ = writeln!(out, "ascribe = {}", quoted(&self.ascribe));
        if let Some(command) = &self.command {
            let _ = writeln!(out, "command = {}", quoted(command));
        }
        out.push_str("\n[environment]\n");
        for (key, value) in &self.environment {
            let _ = writeln!(out, "{key} = {}", quoted(value));
        }
        out.push_str("\n[files]\n");
        for (path, hash) in &self.files {
            let _ = writeln!(out, "{} = {}", quoted(path), quoted(hash));
        }
        for (path, output) in &self.outputs {
            let _ = writeln!(out, "\n[outputs.{}]", quoted(path));
            let _ = writeln!(out, "command = {}", quoted(&output.command));
            let _ = writeln!(out, "status = {}", output.status);
            if !output.from.is_empty() {
                let _ = writeln!(out, "\n[outputs.{}.from]", quoted(path));
                for (file, hash) in &output.from {
                    let _ = writeln!(out, "{} = {}", quoted(file), quoted(hash));
                }
            }
        }
        out
    }

    /// What the page says it was tested with, for this observation alone
    /// ([`tested_line`]).
    pub fn tested_line(&self, config: &ExamplesConfig) -> String {
        tested_line(config, &[self])
    }
}

/// What the page says an example was tested with, from the observations
/// that are current for it: each of `config`'s entries, in the config's
/// order, then the operating systems, as in `Node 22.4.0 and 24.9.0 on
/// Linux`. With `show-os = false`, the entries alone: `Node 22.4.0`, or
/// nothing when no entry has a value, which a page shows as `Tested`.
///
/// An entry is said once, with each distinct shown value the observations
/// have for it, in order: by version where every value is a dotted number,
/// by text otherwise. One no observation has a value for is left out, and
/// past [`LISTED_VALUES`] values it's said as how many and the lowest and
/// highest: `Node, 5 versions from 18.20.0 to 24.9.0`. The operating systems
/// are merged the same way, and listed unless the config's `show-os` is
/// `false` (decision #1147). Every label and value is made
/// safe to show and cut ([`shown_text`]).
pub fn tested_line(config: &ExamplesConfig, observations: &[&Observation]) -> String {
    // Each entry's words, and whether they list more than one value.
    let parts: Vec<(String, bool)> = config
        .environment
        .iter()
        .filter_map(|entry| {
            let values = merged(
                observations
                    .iter()
                    .filter_map(|o| o.value(&entry.key))
                    .map(shown_value),
            );
            let label = shown_text(&entry.label);
            match values.as_slice() {
                [] => None,
                [first, .., last] if values.len() > LISTED_VALUES => {
                    let kind = if values.iter().all(|v| dotted(v).is_some()) {
                        "versions"
                    } else {
                        "values"
                    };
                    Some((
                        format!(
                            "{label}, {} {kind} from {} to {}",
                            values.len(),
                            shown_text(first),
                            shown_text(last)
                        ),
                        false,
                    ))
                }
                _ => {
                    let shown: Vec<String> = values.iter().map(|v| shown_text(v)).collect();
                    Some((format!("{label} {}", and_list(&shown)), shown.len() > 1))
                }
            }
        })
        .collect();
    let systems: Vec<String> = observations
        .iter()
        .map(|o| os_name(o.value("os").unwrap_or_default()))
        .collect();
    let systems: Vec<String> = merged(systems.iter().map(String::as_str))
        .into_iter()
        .map(str::to_owned)
        .collect();
    let os = and_list(&systems);
    // Two entries, one of which lists values, are parted by a comma too, so
    // the line reads as two: `Node 22.4.0 and 24.9.0, and TypeScript 5.9.2`.
    let entries = match parts.as_slice() {
        [(a, listed_a), (b, listed_b)] if *listed_a || *listed_b => format!("{a}, and {b}"),
        _ => and_list(&parts.into_iter().map(|(p, _)| p).collect::<Vec<_>>()),
    };
    if !config.show_os {
        entries
    } else if entries.is_empty() {
        os
    } else {
        format!("{entries} on {os}")
    }
}

/// The distinct values, in order: by version when every one is a dotted
/// number, by text otherwise.
fn merged<'a>(values: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for value in values {
        if !out.contains(&value) {
            out.push(value);
        }
    }
    let numbers: Option<Vec<Vec<u64>>> = out.iter().map(|v| dotted(v)).collect();
    match numbers {
        Some(numbers) => {
            let mut paired: Vec<(Vec<u64>, &str)> = numbers.into_iter().zip(out).collect();
            paired.sort();
            paired.into_iter().map(|(_, v)| v).collect()
        }
        None => {
            out.sort_by(|a, b| {
                a.to_lowercase()
                    .cmp(&b.to_lowercase())
                    .then_with(|| a.cmp(b))
            });
            out
        }
    }
}

/// A dotted number's parts: `[24, 9, 0]` from `24.9.0`. `None` for anything
/// else, a number with no dot included.
fn dotted(value: &str) -> Option<Vec<u64>> {
    let parts: Option<Vec<u64>> = value.split('.').map(|p| p.parse().ok()).collect();
    parts.filter(|p| p.len() > 1 && value.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
}

fn read_observation(text: &str, problems: &mut Vec<Problem>) -> Option<Observation> {
    let parsed = parse_toml(text, problems)?;
    let root = parsed.get_ref();
    // A format this version doesn't know is said once, naming what wrote
    // it, and nothing else in it is read: its keys may mean other things.
    let mut version = FIRST_OBSERVATION_VERSION;
    match root.get("version") {
        None => problems.push(Problem {
            span: Span::empty(0),
            detail: "it has no `version`".to_owned(),
        }),
        Some(v) => match v.get_ref() {
            DeValue::Integer(i)
                if (FIRST_OBSERVATION_VERSION..=OBSERVATION_VERSION)
                    .any(|known| i.as_str() == known.to_string()) =>
            {
                version = i.as_str().parse().unwrap_or(FIRST_OBSERVATION_VERSION);
            }
            DeValue::Integer(i) => {
                let writer = root
                    .get("ascribe")
                    .and_then(|a| match a.get_ref() {
                        DeValue::String(s) => Some(shown_text(s)),
                        _ => None,
                    })
                    .map_or_else(|| ",".to_owned(), |a| format!(", written by Ascribe {a},"));
                problems.push(Problem {
                    span: sp(v),
                    detail: format!(
                        "it's version {}{writer} and this version of Ascribe reads versions {FIRST_OBSERVATION_VERSION} to {OBSERVATION_VERSION}",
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
    // Version 2 adds saved outputs, and leaves out `command` when there's
    // no test.
    let second = version >= 2;
    for (key, span, _) in entries(root) {
        if !matches!(
            key,
            "version" | "ascribe" | "command" | "environment" | "files"
        ) && !(second && key == "outputs")
        {
            problems.push(Problem {
                span,
                detail: format!("it has no key `{key}`"),
            });
        }
    }
    let mut string = |key: &str| -> Option<String> {
        let Some(v) = root.get(key) else {
            problems.push(Problem {
                span: Span::empty(0),
                detail: format!("it has no `{key}`"),
            });
            return None;
        };
        match v.get_ref() {
            DeValue::String(s) => Some(s.to_string()),
            other => {
                problems.push(Problem {
                    span: sp(v),
                    detail: format!("`{key}` is {}, not a string", describe(other)),
                });
                None
            }
        }
    };
    let ascribe = string("ascribe");
    let command = if second && !root.contains_key("command") {
        None
    } else {
        Some(string("command"))
    };
    let mut environment = Vec::new();
    match root.get("environment").map(|v| (v, v.get_ref())) {
        Some((_, DeValue::Table(table))) => {
            for (key, _, value) in entries(table) {
                match value.get_ref() {
                    DeValue::String(s) => environment.push((key.to_owned(), s.to_string())),
                    other => problems.push(Problem {
                        span: sp(value),
                        detail: format!("`environment.{key}` is {}, not a string", describe(other)),
                    }),
                }
            }
        }
        Some((v, other)) => problems.push(Problem {
            span: sp(v),
            detail: format!("`environment` is {}, not a table", describe(other)),
        }),
        None => problems.push(Problem {
            span: Span::empty(0),
            detail: "it has no `[environment]`".to_owned(),
        }),
    }
    let mut files = BTreeMap::new();
    match root.get("files").map(|v| (v, v.get_ref())) {
        Some((_, DeValue::Table(table))) => {
            for (path, _, hash) in entries(table) {
                match hash.get_ref() {
                    DeValue::String(s) if is_example_hash(s) => {
                        files.insert(path.to_owned(), s.to_string());
                    }
                    DeValue::String(s) => problems.push(Problem {
                        span: sp(hash),
                        detail: format!(
                            "the hash of `{path}`, `{s}`, isn't `sha256-lf:` and 64 lowercase hexadecimal digits"
                        ),
                    }),
                    other => problems.push(Problem {
                        span: sp(hash),
                        detail: format!("the hash of `{path}` is {}, not a string", describe(other)),
                    }),
                }
            }
        }
        Some((v, other)) => problems.push(Problem {
            span: sp(v),
            detail: format!("`files` is {}, not a table", describe(other)),
        }),
        None => {}
    }
    let outputs = match root.get("outputs").filter(|_| second) {
        None => BTreeMap::new(),
        Some(v) => read_outputs(v, problems),
    };
    let command = match command {
        None => None,
        Some(command) => Some(command?),
    };
    Some(Observation {
        ascribe: ascribe?,
        command,
        environment,
        files,
        outputs,
    })
}

/// An observation's `[outputs]`: each saved output by path, with the
/// command that printed it, its status, and the hashes of its `from`.
fn read_outputs(v: &V<'_>, problems: &mut Vec<Problem>) -> BTreeMap<String, SavedOutput> {
    let DeValue::Table(table) = v.get_ref() else {
        problems.push(Problem {
            span: sp(v),
            detail: format!("`outputs` is {}, not a table", describe(v.get_ref())),
        });
        return BTreeMap::new();
    };
    let mut out = BTreeMap::new();
    for (path, _, entry) in entries(table) {
        let DeValue::Table(entry_table) = entry.get_ref() else {
            problems.push(Problem {
                span: sp(entry),
                detail: format!(
                    "the output `{path}` is {}, not a table",
                    describe(entry.get_ref())
                ),
            });
            continue;
        };
        for (key, span, _) in entries(entry_table) {
            if !matches!(key, "command" | "status" | "from") {
                problems.push(Problem {
                    span,
                    detail: format!("the output `{path}` has no key `{key}`"),
                });
            }
        }
        let command = match entry_table.get("command").map(|c| (c, c.get_ref())) {
            Some((_, DeValue::String(s))) => Some(s.to_string()),
            Some((c, other)) => {
                problems.push(Problem {
                    span: sp(c),
                    detail: format!(
                        "the output `{path}`'s `command` is {}, not a string",
                        describe(other)
                    ),
                });
                None
            }
            None => {
                problems.push(Problem {
                    span: sp(entry),
                    detail: format!("the output `{path}` has no `command`"),
                });
                None
            }
        };
        let status = match entry_table.get("status").map(|c| (c, c.get_ref())) {
            Some((_, DeValue::Integer(i))) if i.as_str().parse::<i32>().is_ok() => {
                i.as_str().parse().ok()
            }
            Some((c, other)) => {
                problems.push(Problem {
                    span: sp(c),
                    detail: format!(
                        "the output `{path}`'s `status` is {}, not an exit status",
                        describe(other)
                    ),
                });
                None
            }
            None => {
                problems.push(Problem {
                    span: sp(entry),
                    detail: format!("the output `{path}` has no `status`"),
                });
                None
            }
        };
        let mut from = BTreeMap::new();
        match entry_table.get("from").map(|f| (f, f.get_ref())) {
            None => {}
            Some((_, DeValue::Table(files))) => {
                for (file, _, hash) in entries(files) {
                    match hash.get_ref() {
                        DeValue::String(s) if is_example_hash(s) => {
                            from.insert(file.to_owned(), s.to_string());
                        }
                        _ => problems.push(Problem {
                            span: sp(hash),
                            detail: format!(
                                "the hash of `{file}` in the output `{path}`'s `from` isn't `sha256-lf:` and 64 lowercase hexadecimal digits"
                            ),
                        }),
                    }
                }
            }
            Some((f, other)) => problems.push(Problem {
                span: sp(f),
                detail: format!(
                    "the output `{path}`'s `from` is {}, not a table",
                    describe(other)
                ),
            }),
        }
        if let (Some(command), Some(status)) = (command, status) {
            out.insert(
                path.to_owned(),
                SavedOutput {
                    command,
                    status,
                    from,
                },
            );
        }
    }
    out
}

pub(crate) fn parse_toml<'i>(
    text: &'i str,
    problems: &mut Vec<Problem>,
) -> Option<toml::Spanned<DeTable<'i>>> {
    match DeTable::parse(text) {
        Ok(parsed) => Some(parsed),
        Err(e) => {
            let span = e
                .span()
                .map_or(Span::empty(0), |r| Span::new(r.start, r.end));
            problems.push(Problem {
                span,
                detail: e.message().trim().to_owned(),
            });
            None
        }
    }
}

/// An example file's hash, as an observation records it: SHA-256 of its
/// bytes with each CR LF read as LF, so a file hashes the same on a Windows
/// checkout and a Linux one (decision #458a). `sha256-lf:` and 64 lowercase
/// hexadecimal digits.
pub fn example_hash(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    let mut start = 0;
    for (i, pair) in bytes.windows(2).enumerate() {
        if pair == b"\r\n" {
            hasher.update(&bytes[start..i]);
            start = i + 1;
        }
    }
    hasher.update(&bytes[start..]);
    let mut out = String::with_capacity(10 + 64);
    out.push_str("sha256-lf:");
    for byte in hasher.finalize() {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

/// The files of `recorded`, each path with the hash ([`example_hash`]) its
/// bytes had, that changed since: each whose bytes, as `read` gives them by
/// path, hash otherwise, or that `read` can't find. In path order. A saved
/// output's `from` is compared with it, and so can any record of the files
/// something was made from.
pub fn changed_files(
    recorded: &BTreeMap<String, String>,
    read: impl Fn(&str) -> Option<Vec<u8>>,
) -> Vec<String> {
    recorded
        .iter()
        .filter(|(file, hash)| read(file).is_none_or(|bytes| example_hash(&bytes) != **hash))
        .map(|(file, _)| file.clone())
        .collect()
}

pub(crate) fn is_example_hash(text: &str) -> bool {
    text.strip_prefix("sha256-lf:").is_some_and(|hex| {
        hex.len() == 64
            && hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

/// What's kept of an environment command's output: its first line, trimmed,
/// cut at [`KEPT_LINE_LIMIT`] characters. `None` when it's empty.
pub fn kept_line(output: &str) -> Option<String> {
    let line = output.lines().next()?.trim();
    if line.is_empty() {
        return None;
    }
    Some(line.chars().take(KEPT_LINE_LIMIT).collect())
}

/// What's shown of a kept line: its first dotted number (`24.9.0` from
/// `v24.9.0`, `1.22.3` from `go version go1.22.3 darwin/arm64`), or the whole
/// line when it has none.
pub fn shown_value(kept: &str) -> &str {
    let bytes = kept.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            let mut end = i;
            let mut dotted = false;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            while end + 1 < bytes.len() && bytes[end] == b'.' && bytes[end + 1].is_ascii_digit() {
                dotted = true;
                end += 1;
                while end < bytes.len() && bytes[end].is_ascii_digit() {
                    end += 1;
                }
            }
            if dotted {
                return &kept[start..end];
            }
            i = end;
        } else {
            i += 1;
        }
    }
    kept
}

/// An operating system by a name a reader knows: `Linux`, `macOS`,
/// `Windows`, or the name as recorded, made safe to show.
pub fn os_name(os: &str) -> String {
    match os {
        "linux" => "Linux".to_owned(),
        "macos" => "macOS".to_owned(),
        "windows" => "Windows".to_owned(),
        other => shown_text(other),
    }
}

/// Text from a config or an observation, made safe to put in a line a page
/// shows: control characters become spaces, runs of white space one space,
/// and anything past [`SHOWN_LIMIT`] characters is cut, with `…`. Escaping
/// for the place it's shown (HTML, Markdown, an info string) is that
/// output's.
pub fn shown_text(text: &str) -> String {
    let mut out = String::new();
    let mut count = 0;
    let mut space = false;
    for c in text.trim().chars() {
        if c.is_control() || c.is_whitespace() {
            space = true;
            continue;
        }
        let pending = usize::from(space && !out.is_empty());
        space = false;
        if count + pending >= SHOWN_LIMIT {
            out.push('…');
            return out;
        }
        if pending == 1 {
            out.push(' ');
            count += 1;
        }
        out.push(c);
        count += 1;
    }
    out
}

/// `a`, `a and b`, `a, b, and c`.
fn and_list(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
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
            '\r' => out.push_str("\\r"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = r#"
include = ["examples/**"]
ignore = ["**/node_modules/**"]
test = "npm test"

[environment]
node = { label = "Node", command = "node --version" }
typescript = { label = "TypeScript", command = "npx tsc --version" }
"#;

    fn details(problems: Vec<Problem>) -> Vec<String> {
        problems.into_iter().map(|p| p.detail).collect()
    }

    #[test]
    fn reads_a_config() {
        let config = ExamplesConfig::parse(CONFIG).expect("valid");
        assert_eq!(config.test.as_deref(), Some("npm test"));
        assert_eq!(config.environment.len(), 2);
        assert_eq!(config.environment[1].label, "TypeScript");
        assert!(config.is_example("examples/a.ts"));
        assert!(!config.is_example("examples/node_modules/x/a.ts"));
        assert!(!config.is_example("src/a.ts"));
        let all = ExamplesConfig::parse("include = [\"**\"]\n").expect("valid");
        assert!(all.is_example("a.ts"));
        assert!(!all.is_example("examples.observations/default.toml"));
        let unlabelled = ExamplesConfig::parse(
            "include = [\"*\"]\n[environment.go]\ncommand = \"go version\"\n",
        )
        .expect("valid");
        assert_eq!(unlabelled.environment[0].label, "go");
    }

    #[test]
    fn outputs_are_examples() {
        let config = ExamplesConfig::parse(
            "test = \"npm test\"\n\n[[output]]\ncommand = \"mytool --help\"\nto = \"docs/output/help.txt\"\n\n[[output]]\ncommand = \"mytool set width=-5 2>&1\"\nto = \"docs/output/refused.txt\"\nstatus = 1\nfrom = [\"src/cli/**\"]\n",
        )
        .expect("a config with only outputs needs no `include`");
        assert!(config.include.is_empty());
        assert_eq!(config.outputs.len(), 2);
        assert_eq!(config.outputs[0].status, 0);
        assert!(config.outputs[0].from.is_empty());
        assert_eq!(config.outputs[1].status, 1);
        assert_eq!(config.outputs[1].from[0].as_str(), "src/cli/**");
        assert!(config.is_example("docs/output/help.txt"));
        assert!(config.is_example("docs/output/refused.txt"));
        assert!(!config.is_example("docs/output/other.txt"));
        // An output is an example whatever `ignore` says.
        let ignored = ExamplesConfig::parse(
            "include = [\"**\"]\nignore = [\"out/**\"]\n[[output]]\ncommand = \"x\"\nto = \"out/x.txt\"\n",
        )
        .expect("valid");
        assert!(ignored.is_example("out/x.txt"));
        assert!(!ignored.is_example("out/y.txt"));
    }

    #[test]
    fn output_problems() {
        let bad = |text: &str| details(ExamplesConfig::parse(text).expect_err(text));
        let output = |body: &str| format!("include = [\"*\"]\n[[output]]\n{body}");
        assert_eq!(
            bad(&output("to = \"a.txt\"\n")),
            ["an `[[output]]` has no `command`"]
        );
        assert_eq!(
            bad(&output("command = \"x\"\n")),
            ["an `[[output]]` has no `to`"]
        );
        assert_eq!(
            bad(&output("command = \"\"\nto = \"a.txt\"\n")),
            ["an `[[output]]`'s `command` is empty, not a string"]
        );
        assert_eq!(
            bad(&output("command = \"x\"\nto = \"a.txt\"\nstderr = true\n")),
            [
                "an `[[output]]` has no key `stderr`; its keys are `command`, `to`, `status`, and `from`"
            ]
        );
        assert_eq!(
            bad(&output("command = \"x\"\nto = \"a.txt\"\nstatus = \"1\"\n")),
            ["an `[[output]]`'s `status` is a string, not an exit status"]
        );
        assert_eq!(
            bad(&output(
                "command = \"x\"\nto = \"a.txt\"\nfrom = [\"../src/**\"]\n"
            )),
            ["`../src/**` in `from` isn't a pattern: it has a `..` segment"]
        );
        for (to, why) in [
            (
                "/a.txt",
                "isn't a path from the config's folder, with `/` between segments",
            ),
            (
                "a\\\\b.txt",
                "isn't a path from the config's folder, with `/` between segments",
            ),
            ("../a.txt", "has an empty, `.`, or `..` segment"),
            ("out/*.txt", "has a pattern's character, and names one file"),
            (
                "examples.observations/a.txt",
                "is the config, or in `examples.observations/`, which `ascribe observe` writes",
            ),
            (
                "ascribe.examples.toml",
                "is the config, or in `examples.observations/`, which `ascribe observe` writes",
            ),
        ] {
            let text = output(&format!("command = \"x\"\nto = \"{to}\"\n"));
            let shown = to.replace("\\\\", "\\");
            assert_eq!(bad(&text), [format!("`to = \"{shown}\"` {why}")], "{to}");
        }
        assert_eq!(
            bad(
                "[[output]]\ncommand = \"x\"\nto = \"a\"\n[[output]]\ncommand = \"y\"\nto = \"a\"\n"
            ),
            ["two `[[output]]` entries save to `a`; each saves to a file of its own"]
        );
        assert_eq!(
            bad("output = \"x\"\n"),
            ["`output` is a string, not a list of tables: write each as `[[output]]`"]
        );
    }

    #[test]
    fn saved_outputs_are_written_and_read_back() {
        let mut observation = observation();
        observation.command = None;
        observation.outputs.insert(
            "out/help.txt".into(),
            SavedOutput {
                command: "mytool --help".into(),
                status: 0,
                from: BTreeMap::new(),
            },
        );
        observation.outputs.insert(
            "out/refused.txt".into(),
            SavedOutput {
                command: "mytool set 2>&1".into(),
                status: 1,
                from: BTreeMap::from([("src/cli.rs".into(), example_hash(b"cli\n"))]),
            },
        );
        let text = observation.to_toml();
        assert!(text.starts_with(
            "# Written by `ascribe observe`. Don't edit it by hand.\nversion = 2\nascribe = \"0.3.0\"\n\n[environment]\n"
        ));
        assert!(text.ends_with(&format!(
            "\n[outputs.\"out/help.txt\"]\ncommand = \"mytool --help\"\nstatus = 0\n\n[outputs.\"out/refused.txt\"]\ncommand = \"mytool set 2>&1\"\nstatus = 1\n\n[outputs.\"out/refused.txt\".from]\n\"src/cli.rs\" = \"{}\"\n",
            example_hash(b"cli\n")
        )));
        let read = Observation::parse(&text).expect("it reads back");
        assert_eq!(read, observation);
        assert_eq!(read.to_toml(), text);

        // Without outputs, and with a test, it's the first version, as an
        // older Ascribe reads it.
        assert!(
            super::tests::observation()
                .to_toml()
                .contains("\nversion = 1\n")
        );
        // The first version has neither outputs nor a missing command.
        let first = text.replace("version = 2", "version = 1");
        assert!(Observation::parse(&first).is_err());
    }

    #[test]
    fn a_saved_outputs_from() {
        let mut observation = observation();
        observation.outputs.insert(
            "out.txt".into(),
            SavedOutput {
                command: "x".into(),
                status: 0,
                from: BTreeMap::from([
                    ("a.rs".into(), example_hash(b"a\n")),
                    ("b.rs".into(), example_hash(b"b\n")),
                    ("c.rs".into(), example_hash(b"c\n")),
                ]),
            },
        );
        let read = |path: &str| match path {
            "a.rs" => Some(b"a\r\n".to_vec()),
            "b.rs" => Some(b"B\n".to_vec()),
            _ => None,
        };
        assert_eq!(observation.changed_from("out.txt", read), ["b.rs", "c.rs"]);
        assert!(observation.changed_from("other.txt", read).is_empty());
    }

    #[test]
    fn the_files_that_travel_with_a_source() {
        assert!(is_examples_file("ascribe.examples.toml"));
        assert!(is_examples_file("examples.observations/default.toml"));
        assert!(is_examples_file("examples.observations/x/y.toml"));
        assert!(!is_examples_file("examples.observations"));
        assert!(!is_examples_file("examples.observationsx/a.toml"));
        assert!(!is_examples_file("code/ascribe.examples.toml"));
        assert!(!is_examples_file("examples/a.ts"));
    }

    #[test]
    fn an_examples_status() {
        let observation = Observation {
            ascribe: "0.3.0".to_owned(),
            command: Some("npm test".to_owned()),
            environment: Vec::new(),
            files: BTreeMap::from([("a.ts".to_owned(), example_hash(b"a\n"))]),
            outputs: BTreeMap::new(),
        };
        assert_eq!(observation.status("a.ts", b"a\r\n"), Status::Current);
        assert_eq!(observation.status("a.ts", b"b\n"), Status::Stale);
        assert_eq!(observation.status("b.ts", b"a\n"), Status::Unobserved);
    }

    #[test]
    fn config_problems() {
        let bad = |text: &str| details(ExamplesConfig::parse(text).expect_err(text));
        assert_eq!(
            bad("test = \"x\"\n"),
            ["it has no `include`, which says which files are examples"]
        );
        assert_eq!(
            bad("include = []\n"),
            ["`include` is empty, so no file is an example"]
        );
        assert_eq!(
            bad("include = [\"/a\"]\n"),
            [
                "`/a` in `include` isn't a pattern: it starts with `/`, and patterns are from the config's folder"
            ]
        );
        assert_eq!(
            bad("include = [\"*\"]\nother = 1\n"),
            [
                "it has no key `other`; its keys are `include`, `ignore`, `test`, `show-os`, `[environment]`, and `[[output]]`"
            ]
        );
        assert_eq!(
            bad("include = [\"*\"]\n[environment.os]\ncommand = \"uname\"\n"),
            [
                "`environment.os` is noted in every observation without being asked for, so a config can't declare it"
            ]
        );
        assert_eq!(
            bad("include = [\"*\"]\n[environment.node]\nlabel = \"Node\"\n"),
            ["`environment.node` has no `command`"]
        );
        assert_eq!(
            bad("include = [\"*\"]\n[environment.node]\ncommand = \"x\"\nlang = \"y\"\n"),
            ["`environment.node` has no key `lang`; its keys are `label` and `command`"]
        );
        assert_eq!(
            bad("include = [\"*\"]\nshow-os = \"no\"\n"),
            ["`show-os` is a string, not `true` or `false`"]
        );
        assert!(bad("include = ")[0].contains("string"));
    }

    fn observation() -> Observation {
        Observation {
            ascribe: "0.3.0".into(),
            command: Some("npm test".into()),
            environment: vec![
                ("os".into(), "linux".into()),
                ("arch".into(), "x64".into()),
                ("node".into(), "v24.9.0".into()),
                ("typescript".into(), "Version 5.9.2".into()),
            ],
            files: BTreeMap::from([
                ("examples/b.ts".into(), example_hash(b"b\n")),
                ("examples/a \"q\".ts".into(), example_hash(b"a\n")),
            ]),
            outputs: BTreeMap::new(),
        }
    }

    #[test]
    fn observations_are_written_and_read_back() {
        let text = observation().to_toml();
        assert!(text.find("examples/a") < text.find("examples/b.ts"));
        let read = Observation::parse(&text).expect("it reads back");
        assert_eq!(read, observation());
        assert_eq!(read.to_toml(), text);
    }

    #[test]
    fn observation_problems() {
        let bad = |text: &str| details(Observation::parse(text).expect_err(text));
        assert_eq!(
            bad("version = 3\ncommand = \"x\"\n[environment]\n"),
            ["it's version 3, and this version of Ascribe reads versions 1 to 2"]
        );
        // A newer format is one problem, naming what wrote it, whatever else
        // it holds.
        assert_eq!(
            bad("version = 99\nascribe = \"9.0.0\"\nshape = \"new\"\n[files]\na = 1\n"),
            [
                "it's version 99, written by Ascribe 9.0.0, and this version of Ascribe reads versions 1 to 2"
            ]
        );
        assert_eq!(
            bad(
                "version = 1\nascribe = \"1\"\ncommand = \"x\"\n[environment]\n[files]\n\"a\" = \"sha256:00\"\n"
            ),
            [
                "the hash of `a`, `sha256:00`, isn't `sha256-lf:` and 64 lowercase hexadecimal digits"
            ]
        );
    }

    #[test]
    fn observation_names() {
        for name in ["default", "node-22", "a", "linux-x64-2"] {
            assert!(is_observation_name(name), "{name}");
        }
        for name in ["", "Node", "node_22", "-a", "a-", "a--b", "a.b", "é"] {
            assert!(!is_observation_name(name), "{name}");
        }
        assert_eq!(
            observation_name("examples.observations/node-22.toml"),
            Some("node-22")
        );
        assert_eq!(
            observation_name("examples.observations/.default.toml.12"),
            None
        );
        assert_eq!(observation_name("examples.observations/a/b.toml"), None);
        assert_eq!(observation_name("default.toml"), None);
    }

    #[test]
    fn file_spans_point_at_each_key() {
        let text = observation().to_toml();
        let spans = Observation::file_spans(&text);
        assert_eq!(&text[spans["examples/b.ts"].range()], "\"examples/b.ts\"");
        assert!(Observation::file_spans("x = ").is_empty());
    }

    #[test]
    fn hashes_read_crlf_as_lf() {
        assert_eq!(example_hash(b"a\r\nb\r\n"), example_hash(b"a\nb\n"));
        assert_eq!(example_hash(b"a\rb"), example_hash(b"a\rb"));
        assert_ne!(example_hash(b"a\rb"), example_hash(b"a\nb"));
        assert_eq!(example_hash(b"\r\n\r\n"), example_hash(b"\n\n"));
        assert_eq!(
            example_hash(b""),
            "sha256-lf:e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn shows_the_first_dotted_number() {
        assert_eq!(shown_value("v24.9.0"), "24.9.0");
        assert_eq!(shown_value("Version 5.9.2"), "5.9.2");
        assert_eq!(shown_value("go version go1.22.3 darwin/arm64"), "1.22.3");
        assert_eq!(shown_value("Python 3"), "Python 3");
        assert_eq!(shown_value("1. 2.x 3.4"), "3.4");
        assert_eq!(kept_line("v24.9.0\r\nmore\n"), Some("v24.9.0".to_owned()));
        assert_eq!(kept_line("\n"), None);
        assert_eq!(kept_line(&"x".repeat(500)).map(|l| l.len()), Some(200));
    }

    #[test]
    fn the_tested_line() {
        let config = ExamplesConfig::parse(CONFIG).expect("valid");
        assert_eq!(
            observation().tested_line(&config),
            "Node 24.9.0 and TypeScript 5.9.2 on Linux"
        );
        let none = ExamplesConfig::parse("include = [\"*\"]\n").expect("valid");
        assert_eq!(observation().tested_line(&none), "Linux");
        let three = ExamplesConfig::parse(
            "include = [\"*\"]\n[environment]\na = { command = \"x\" }\nb = { command = \"x\" }\nc = { command = \"x\" }\n",
        )
        .expect("valid");
        let mut obs = observation();
        obs.environment = vec![
            ("os".into(), "macos".into()),
            ("a".into(), "1.0".into()),
            ("b".into(), "2.0".into()),
            ("c".into(), "3.0".into()),
        ];
        assert_eq!(obs.tested_line(&three), "a 1.0, b 2.0, and c 3.0 on macOS");
    }

    #[test]
    fn the_tested_line_without_the_os() {
        let config = ExamplesConfig::parse(&format!("show-os = false\n{CONFIG}")).expect("valid");
        assert!(!config.show_os);
        assert_eq!(
            observation().tested_line(&config),
            "Node 24.9.0 and TypeScript 5.9.2"
        );
        let mut macos = observation();
        macos.environment[0].1 = "macos".into();
        assert_eq!(
            merged_line(&config, &[observation(), macos]),
            "Node 24.9.0 and TypeScript 5.9.2"
        );
        // With no entry, nothing: a page says `Tested`.
        let none = ExamplesConfig::parse("include = [\"*\"]\nshow-os = false\n").expect("valid");
        assert_eq!(observation().tested_line(&none), "");
        assert!(
            ExamplesConfig::parse("include = [\"*\"]\n")
                .expect("valid")
                .show_os
        );
    }

    fn observed(os: &str, values: &[(&str, &str)]) -> Observation {
        let mut environment = vec![("os".to_owned(), os.to_owned())];
        environment.extend(
            values
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned())),
        );
        Observation {
            ascribe: "0.4.0".into(),
            command: Some("npm test".into()),
            environment,
            files: BTreeMap::new(),
            outputs: BTreeMap::new(),
        }
    }

    fn merged_line(config: &ExamplesConfig, observations: &[Observation]) -> String {
        tested_line(config, &observations.iter().collect::<Vec<_>>())
    }

    #[test]
    fn the_tested_line_of_several() {
        let config = ExamplesConfig::parse(CONFIG).expect("valid");
        // One value: said once.
        let same = [
            observed("linux", &[("node", "v24.9.0")]),
            observed("linux", &[("node", "v24.9.0")]),
        ];
        assert_eq!(merged_line(&config, &same), "Node 24.9.0 on Linux");
        // Two, in version order, whatever order the observations are in.
        let two = [
            observed(
                "linux",
                &[("node", "v24.9.0"), ("typescript", "Version 5.9.2")],
            ),
            observed("linux", &[("node", "v22.4.0")]),
        ];
        assert_eq!(
            merged_line(&config, &two),
            "Node 22.4.0 and 24.9.0, and TypeScript 5.9.2 on Linux"
        );
        // A single value with "and" in it lists nothing: no comma.
        let worded = [observed(
            "linux",
            &[("node", "v24.9.0"), ("typescript", "Bread and butter")],
        )];
        assert_eq!(
            merged_line(&config, &worded),
            "Node 24.9.0 and TypeScript Bread and butter on Linux"
        );
        // By version, not by text: 9 before 10.
        let three = [
            observed("linux", &[("node", "v10.0.0")]),
            observed("linux", &[("node", "v9.1.0")]),
            observed("linux", &[("node", "v18.20.0")]),
        ];
        assert_eq!(
            merged_line(&config, &three),
            "Node 9.1.0, 10.0.0, and 18.20.0 on Linux"
        );
        // More than three: how many, the lowest, and the highest.
        let five: Vec<Observation> = ["v24.9.0", "v18.20.0", "v20.1.0", "v22.4.0", "v23.0.0"]
            .iter()
            .map(|v| observed("linux", &[("node", v)]))
            .collect();
        assert_eq!(
            merged_line(&config, &five),
            "Node, 5 versions from 18.20.0 to 24.9.0 on Linux"
        );
        // Values that aren't versions are in text order.
        let words: Vec<Observation> = ["stable", "Beta", "alpha"]
            .iter()
            .map(|v| observed("linux", &[("node", v)]))
            .collect();
        assert_eq!(
            merged_line(&config, &words),
            "Node alpha, Beta, and stable on Linux"
        );
        let many: Vec<Observation> = ["e", "d", "c", "b", "a"]
            .iter()
            .map(|v| observed("linux", &[("node", v)]))
            .collect();
        assert_eq!(
            merged_line(&config, &many),
            "Node, 5 values from a to e on Linux"
        );
        // Two operating systems.
        let systems = [
            observed("macos", &[("node", "v24.9.0")]),
            observed("linux", &[("node", "v24.9.0")]),
        ];
        assert_eq!(
            merged_line(&config, &systems),
            "Node 24.9.0 on Linux and macOS"
        );
    }

    #[test]
    fn shown_text_is_safe_and_cut() {
        assert_eq!(shown_text("a\nb\u{1b}[31m c"), "a b [31m c");
        let long = shown_text(&"x".repeat(5000));
        assert_eq!(long.chars().count(), SHOWN_LIMIT + 1);
        // A space at the limit isn't kept before the ellipsis.
        let spaced = shown_text(&format!("{} {}", "x".repeat(SHOWN_LIMIT), "y"));
        assert!(spaced.ends_with("x…"), "{spaced}");
        assert!(long.ends_with('…'));
        assert_eq!(shown_text("<script>"), "<script>");
    }
}
