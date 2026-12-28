//! Loading `ascribe.toml`: the walk over the TOML tree, and the sections that
//! define names (project, dimensions, lifecycle, features, notes, phrases).
//! Fields and attributes are in `fields.rs`; types, glossary, images,
//! widgets, consumer, builds, and editor are in `sections.rs`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ascribe_core::availability::{AvailabilitySpec, parse_availability};
use ascribe_core::{DiagnosticSlug, FileId, Issue, Location, Place, Span, diagnostics};
use toml::de::{DeTable, DeValue};

use crate::SourceBound;
use crate::from::TakenFiles;
use crate::model::*;
use crate::names::{self, is_key, is_name_word, list, suggest};
use crate::settings;
use crate::toml_util::{V, describe, entries, join, sp};

/// This Ascribe's version, which an unknown key's message names.
const VERSION: &str = env!("CARGO_PKG_VERSION");

pub(crate) struct Loader<'s> {
    pub src: &'s str,
    pub file: FileId,
    pub project_dir: Option<&'s Path>,
    /// Where a source may be when no repository is around the project.
    pub bound: SourceBound<'s>,
    /// Where the files `[from]` names are read; `None` takes nothing.
    pub files: Option<&'s dyn TakenFiles>,
    /// The checks `[checks]` may name: the registry's configurable ones.
    pub configurable: &'s [DiagnosticSlug],
    /// The checks `[[intended]]` may name, with where each reports its
    /// problems: the registry's review checks.
    pub review: &'s [(DiagnosticSlug, Place)],
    pub issues: Vec<Issue>,
    pub warnings: Vec<Issue>,
    /// The errors in `[checks]`, set aside from [`Loader::issues`]: they
    /// leave out their entries, and don't stop the model loading.
    pub set_aside: Vec<Issue>,
}

pub(crate) fn load(
    src: &str,
    file: FileId,
    project_dir: Option<&Path>,
) -> Result<ContentModel, Vec<Issue>> {
    load_configurable(src, file, project_dir, diagnostics::CONFIGURABLE)
}

/// [`load`] in `project_dir`, with a source bounded by `bound` when no
/// repository is around the project.
pub(crate) fn load_bounded(
    src: &str,
    file: FileId,
    project_dir: &Path,
    bound: SourceBound<'_>,
    files: Option<&dyn TakenFiles>,
) -> Result<ContentModel, Vec<Issue>> {
    load_with(
        src,
        file,
        Some(project_dir),
        bound,
        files,
        diagnostics::CONFIGURABLE,
        diagnostics::ACKNOWLEDGEABLE,
    )
}

/// [`load`], with `review` as the checks `[[intended]]` may name.
#[cfg(test)]
pub(crate) fn load_reviewing(
    src: &str,
    file: FileId,
    review: &[(DiagnosticSlug, Place)],
) -> Result<ContentModel, Vec<Issue>> {
    load_with(
        src,
        file,
        None,
        SourceBound::Anywhere,
        None,
        diagnostics::CONFIGURABLE,
        review,
    )
}

/// [`load`], with `configurable` as the checks `[checks]` may name.
pub(crate) fn load_configurable(
    src: &str,
    file: FileId,
    project_dir: Option<&Path>,
    configurable: &[DiagnosticSlug],
) -> Result<ContentModel, Vec<Issue>> {
    load_with(
        src,
        file,
        project_dir,
        SourceBound::Anywhere,
        None,
        configurable,
        diagnostics::ACKNOWLEDGEABLE,
    )
}

fn load_with(
    src: &str,
    file: FileId,
    project_dir: Option<&Path>,
    bound: SourceBound<'_>,
    files: Option<&dyn TakenFiles>,
    configurable: &[DiagnosticSlug],
    review: &[(DiagnosticSlug, Place)],
) -> Result<ContentModel, Vec<Issue>> {
    let mut l = Loader {
        src,
        file,
        project_dir,
        bound,
        files,
        configurable,
        review,
        issues: Vec::new(),
        warnings: Vec::new(),
        set_aside: Vec::new(),
    };
    let model = l.run();
    let mut all: Vec<Issue> = Vec::new();
    all.append(&mut l.issues);
    let has_errors = !all.is_empty();
    match model {
        Some(mut m) if !has_errors => {
            m.warnings = std::mem::take(&mut l.warnings);
            m.warnings.sort_by_key(|i| i.location.span.start());
            m.set_aside = std::mem::take(&mut l.set_aside);
            m.set_aside.sort_by_key(|i| i.location.span.start());
            Ok(m)
        }
        _ => {
            // A model that doesn't load lists every problem, `[checks]`'s
            // too.
            all.append(&mut l.set_aside);
            all.append(&mut l.warnings);
            all.sort_by_key(|i| i.location.span.start());
            Err(all)
        }
    }
}

/// A declared name that plays a role in availability specs (SPEC §7.2).
struct RoleName {
    name: String,
    role: String,
    span: Span,
    builtin: bool,
}

/// Keys a table had and doesn't now, each with its table and the variant of
/// `model-unknown-key` that says what replaced it: before 1.0, an old key
/// isn't kept as an alias.
const REPLACED: &[(&str, &str, &str)] = &[
    ("consumer", "headers", "consumer-headers"),
    ("ascribe.toml", "permalinks", "permalinks-moved"),
];

/// The most keys an unknown key's message names: a table with more says
/// where its keys are listed instead.
const NAMED_KEYS: usize = 8;

/// `keys` for a message, each in backticks, the last after "and":
/// `` `a`, `b`, and `c` ``.
fn code_list(keys: &[&str]) -> String {
    let quoted: Vec<String> = keys.iter().map(|k| format!("`{k}`")).collect();
    match quoted.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

impl<'s> Loader<'s> {
    // ---- helpers ---------------------------------------------------------

    pub(crate) fn loc(&self, span: Span) -> Location {
        Location::new(self.file, span)
    }

    pub fn issue(&self, slug: ascribe_core::DiagnosticSlug, span: Span) -> Issue {
        Issue::new(slug, self.loc(span))
    }

    /// `model-unknown-key` for `key` in `table`, as a message names it. The
    /// message names this Ascribe's version: a key a later version added is
    /// unknown to this one, and which keys those are can't be known here.
    pub(crate) fn unknown_key(&self, span: Span, key: &str, table: &str) -> Issue {
        self.issue(diagnostics::MODEL_UNKNOWN_KEY, span)
            .with_arg("key", key)
            .with_arg("table", table)
            .with_arg("version", VERSION)
    }

    pub fn push(&mut self, issue: Issue) {
        self.issues.push(issue);
    }

    pub fn text_of(&self, span: Span) -> &'s str {
        self.src.get(span.range()).unwrap_or("")
    }

    pub(crate) fn wrong_type(&mut self, path: &str, v: &V<'_>, expected: &str) {
        let mut issue = self
            .issue(diagnostics::MODEL_WRONG_TYPE, sp(v))
            .with_arg("key", path)
            .with_arg("expected", expected)
            .with_arg("found", describe(v.get_ref()));
        if expected == "a string" {
            let value = match v.get_ref() {
                DeValue::Integer(i) => Some(i.as_str().to_owned()),
                DeValue::Float(f) => Some(f.as_str().to_owned()),
                _ => None,
            };
            if let Some(value) = value {
                issue = issue.with_variant("quote").with_arg("value", value);
            }
        }
        self.push(issue);
    }

    pub fn as_table<'a, 'i>(&mut self, path: &str, v: &'a V<'i>) -> Option<&'a DeTable<'i>> {
        match v.get_ref() {
            DeValue::Table(t) => Some(t),
            _ => {
                self.wrong_type(path, v, "a table");
                None
            }
        }
    }

    pub fn string(&mut self, path: &str, v: &V<'_>, non_empty: bool) -> Option<String> {
        match v.get_ref() {
            DeValue::String(s) => {
                if non_empty && s.trim().is_empty() {
                    self.push(
                        self.issue(diagnostics::MODEL_EMPTY_TEXT, sp(v))
                            .with_arg("key", path),
                    );
                    return None;
                }
                Some(s.to_string())
            }
            _ => {
                self.wrong_type(path, v, "a string");
                None
            }
        }
    }

    pub fn boolean(&mut self, path: &str, v: &V<'_>) -> Option<bool> {
        match v.get_ref() {
            DeValue::Boolean(b) => Some(*b),
            _ => {
                self.wrong_type(path, v, "a boolean");
                None
            }
        }
    }

    /// An array of strings, each with its span.
    pub fn strings(&mut self, path: &str, v: &V<'_>) -> Option<Vec<(String, Span)>> {
        let DeValue::Array(items) = v.get_ref() else {
            self.wrong_type(path, v, "an array of strings");
            return None;
        };
        let mut out = Vec::new();
        let mut ok = true;
        for item in items.iter() {
            match item.get_ref() {
                DeValue::String(s) => out.push((s.to_string(), sp(item))),
                _ => {
                    self.wrong_type(&format!("{path}[]"), item, "a string");
                    ok = false;
                }
            }
        }
        ok.then_some(out)
    }

    /// A string that must be one of `allowed`.
    pub fn choice(&mut self, path: &str, v: &V<'_>, allowed: &[&str]) -> Option<String> {
        let s = self.string(path, v, false)?;
        if allowed.contains(&s.as_str()) {
            Some(s)
        } else {
            self.push(
                self.issue(diagnostics::MODEL_INVALID_VALUE, sp(v))
                    .with_arg("key", path)
                    .with_arg("value", s)
                    .with_arg("values", list(allowed)),
            );
            None
        }
    }

    /// Reports unknown keys in a table whose keys the registry has: `table`
    /// names it as the registry does (`types.<name>`), and `path` as a
    /// message does (`types.guide`).
    pub(crate) fn check_table(&mut self, path: &str, t: &DeTable<'_>, table: &str) {
        let allowed = settings::taken(table);
        self.check_keys(path, t, &allowed, &settings::keys(table));
    }

    /// Reports unknown keys in a field's table form, or an attribute's when
    /// `attribute`.
    pub(crate) fn check_field(&mut self, path: &str, t: &DeTable<'_>, attribute: bool) {
        let allowed = settings::field_keys(attribute);
        self.check_keys(path, t, &allowed, &allowed);
    }

    /// Reports unknown keys in a check's table: the registry's, and `own`,
    /// the check's own settings.
    pub(crate) fn check_check(&mut self, path: &str, t: &DeTable<'_>, own: &[&str]) {
        let mut allowed = settings::keys("checks.<check>");
        allowed.extend(own);
        self.check_keys(path, t, &allowed, &allowed);
    }

    /// Reports unknown keys in a table whose keys are `allowed`. A key that's
    /// nothing like any of them is told the table's keys, `shown`, when
    /// they're few enough to name: `allowed` less the old keys reported
    /// apart. Private, so every table's keys come from the registry.
    fn check_keys(&mut self, path: &str, t: &DeTable<'_>, allowed: &[&str], shown: &[&str]) {
        for (key, span, _) in entries(t) {
            if allowed.contains(&key) {
                continue;
            }
            let mut issue = self.unknown_key(span, key, path);
            if let Some((_, _, variant)) = REPLACED
                .iter()
                .find(|(table, old, _)| *table == path && *old == key)
            {
                issue = issue.with_variant(variant);
            } else if let Some(s) = suggest(key, allowed.iter().copied()) {
                issue = issue.with_variant("suggestion").with_arg("suggestion", s);
            } else if shown.is_empty() {
                // No keys to name: the plain message, which `[checks]` and a
                // field's `values` report too, outside this function.
            } else if shown.len() <= NAMED_KEYS {
                issue = issue
                    .with_variant("takes")
                    .with_arg("keys", code_list(shown));
            } else {
                issue = issue.with_variant("listed");
            }
            self.push(issue);
        }
    }

    pub fn require<'a, 'i>(
        &mut self,
        path: &str,
        t: &'a DeTable<'i>,
        table_span: Span,
        key: &str,
    ) -> Option<&'a V<'i>> {
        let v = t.get(key);
        if v.is_none() {
            self.push(
                self.issue(diagnostics::MODEL_MISSING_KEY, table_span)
                    .with_arg("table", path)
                    .with_arg("key", key),
            );
        }
        v
    }

    /// Checks a name against a grammar; reports `model-invalid-name`.
    pub(crate) fn name_ok(&mut self, name: &str, span: Span, role: &str, rule: NameRule) -> bool {
        let (ok, text) = match rule {
            NameRule::Key => (is_key(name), names::KEY_RULE),
            NameRule::NameWord => (is_name_word(name), names::NAME_WORD_RULE),
            NameRule::Widget => (names::is_widget_name(name), names::WIDGET_RULE),
            NameRule::Build => (names::is_build_name(name), names::BUILD_RULE),
        };
        if !ok {
            self.push(
                self.issue(diagnostics::MODEL_INVALID_NAME, span)
                    .with_arg("name", name)
                    .with_arg("role", role)
                    .with_arg("rule", text),
            );
        }
        ok
    }

    // ---- the run ----------------------------------------------------------

    fn run(&mut self) -> Option<ContentModel> {
        let parsed = match DeTable::parse(self.src) {
            Ok(t) => t,
            Err(e) => {
                // A merge conflict's markers are what's wrong, said plainly.
                let conflicts = ascribe_core::conflict::issues(self.src, self.file);
                if !conflicts.is_empty() {
                    self.issues.extend(conflicts);
                    return None;
                }
                let span = e
                    .span()
                    .map_or(Span::empty(0), |r| Span::new(r.start, r.end));
                self.push(
                    self.issue(diagnostics::MODEL_TOML_SYNTAX, span)
                        .with_arg("detail", e.message().trim()),
                );
                return None;
            }
        };
        let root_span = sp(&parsed);
        let mut root = parsed.into_inner();
        // What `[from]` takes is put in the tree before anything reads it,
        // so every rule holds it as it holds what's written here.
        let tables = self.froms(&root);
        let texts = self.taken_texts(&tables);
        let taken = self.take(&mut root, &tables, &texts);
        let root = &root;
        self.check_table("ascribe.toml", root, "");

        let spec = self.spec(root, root_span);
        let project = self.project(root.get("project"));
        let (mut dimensions, mut dim_spans) = self.dimensions(root.get("dimensions"));
        self.release_dimension(root.get("releases"), &mut dimensions, &mut dim_spans);
        let (lifecycle, declared_states) = self.lifecycle(root.get("lifecycle"));
        let features = self.features_raw(root.get("features"));
        let notes = self.notes(root.get("notes"));
        let (mut phrases, phrase_lines) = self.phrases(root.get("phrases"));
        self.check_roles(
            &dimensions,
            &dim_spans,
            &lifecycle,
            &declared_states,
            &features,
        );
        let features = self.features_checked(features, &dimensions, &lifecycle);

        let fragments = self.fragments(root.get("fragments"));
        let frontmatter = self.shared_frontmatter(root.get("frontmatter"));
        let types = self.types(root.get("types"), &frontmatter);
        let glossary = self.glossary(root.get("glossary"), &fragments);
        let (image_attributes, enlarge_images) = self.images(root.get("images"));
        let widgets = self.widgets(root.get("widgets"));
        let consumer = self.consumer(root.get("consumer"));
        let (releases, planned_label) = self.releases(root.get("releases"), &dimensions);
        self.phrase_lines(&mut phrases, &phrase_lines, &releases);
        let builds = self.builds(root.get("builds"), &dimensions, &releases);
        let editor_build = self.editor(root.get("editor"), root.get("builds"), &builds);
        self.versions(root.get("versions"));
        self.project_paths(&project, root.get("project"));
        let sources = self.sources(root.get("sources"), &project.value.content_root);
        let apis = self.apis(root.get("apis"));
        // `[checks]` only sets how loudly each check speaks: an error in it
        // leaves out its entry, and the model still loads (decision #1473).
        let before = self.issues.len();
        let checks = self.checks(root.get("checks"));
        let mut set_aside = self.issues.split_off(before);
        self.set_aside.append(&mut set_aside);
        let intended = self.intended(root.get("intended"), &phrases, &features);
        let crawlers = self.crawlers(root.get("crawlers"));
        let search = self.search(root.get("search"));
        let listing = self.listing(root.get("listing"), &types, &project.value.content_root);

        Some(ContentModel {
            spec: spec?,
            project: project.value,
            frontmatter,
            types,
            fragments,
            dimensions,
            version_scheme: VersionScheme::Numeric,
            releases,
            planned_label,
            lifecycle,
            features,
            notes,
            phrases,
            glossary,
            image_attributes,
            enlarge_images,
            widgets,
            consumer,
            builds,
            sources,
            apis,
            editor_build,
            checks,
            intended,
            crawlers,
            search,
            listing,
            taken,
            warnings: Vec::new(),
            set_aside: Vec::new(),
        })
    }

    fn spec(&mut self, root: &DeTable<'_>, root_span: Span) -> Option<String> {
        let v = self.require(
            "ascribe.toml",
            root,
            Span::new(root_span.start(), root_span.start()),
            "spec",
        )?;
        let s = self.string("spec", v, false)?;
        if SUPPORTED_SPECS.contains(&s.as_str()) {
            Some(s)
        } else {
            let supported = SUPPORTED_SPECS
                .iter()
                .map(|s| format!("\"{s}\""))
                .collect::<Vec<_>>()
                .join(", ");
            self.push(
                self.issue(diagnostics::MODEL_SPEC_UNSUPPORTED, sp(v))
                    .with_arg("spec", s)
                    .with_arg("supported", supported),
            );
            None
        }
    }

    /// `[versions]`: checks `scheme`, and returns `current`.
    fn versions(&mut self, v: Option<&V<'_>>) {
        let Some(t) = v.and_then(|v| self.as_table("versions", v)) else {
            return;
        };
        // `current` is checked apart, so its error can name `[releases]`.
        self.check_table("versions", t, "versions");
        if let Some(s) = t.get("scheme") {
            self.choice(
                "versions.scheme",
                s,
                &settings::choices("versions", "scheme"),
            );
        }
        if let Some((_, span, _)) = entries(t).find(|(key, _, _)| *key == "current") {
            self.push(self.issue(diagnostics::MODEL_VERSIONS_CURRENT, span));
        }
    }

    // ---- project -----------------------------------------------------------

    fn project(&mut self, v: Option<&V<'_>>) -> ProjectInfo {
        let mut info = ProjectInfo {
            value: Project {
                content_root: settings::default_text("project", "content-root").into(),
                output_dir: settings::default_text("project", "output-dir").into(),
                guide: Vec::new(),
                name: None,
                preview_banner: settings::default_switch("project", "preview-banner"),
                exclude: Vec::new(),
            },
            content_span: None,
            output_span: None,
        };
        let Some(v) = v else { return info };
        let Some(t) = self.as_table("project", v) else {
            return info;
        };
        self.check_table("project", t, "project");
        if let Some(g) = t.get("guide") {
            info.value.guide = self.type_files("project.guide", g);
        }
        if let Some(v) = t.get("name") {
            info.value.name = self.string("project.name", v, true);
        }
        if let Some(v) = t.get("preview-banner")
            && let Some(b) = self.boolean("project.preview-banner", v)
        {
            info.value.preview_banner = b;
        }
        if let Some(v) = t.get("exclude") {
            info.value.exclude = self.path_patterns("project.exclude", v);
        }
        for (key, slot) in [("content-root", 0), ("output-dir", 1)] {
            let Some(item) = t.get(key) else { continue };
            let path = format!("project.{key}");
            let Some(s) = self.string(&path, item, true) else {
                continue;
            };
            if is_absolute(&s) {
                self.push(
                    self.issue(diagnostics::MODEL_PATH_ABSOLUTE, sp(item))
                        .with_arg("key", path),
                );
                continue;
            }
            if slot == 0 {
                info.value.content_root = s;
                info.content_span = Some(sp(item));
            } else {
                info.value.output_dir = s;
                info.output_span = Some(sp(item));
            }
        }
        info
    }

    /// The output directory / content root relation, and the content root's
    /// existence.
    fn project_paths(&mut self, project: &ProjectInfo, table: Option<&V<'_>>) {
        let fallback = table.map_or(Span::empty(0), sp);
        let content_span = project.content_span.unwrap_or(fallback);
        let output_span = project.output_span.unwrap_or(fallback);
        let content = &project.value.content_root;
        let output = &project.value.output_dir;
        let (c, o) = (self.resolve(content), self.resolve(output));
        if c == o {
            self.push(
                self.issue(diagnostics::MODEL_OUTPUT_OVERLAPS_CONTENT, output_span)
                    .with_variant("same")
                    .with_arg("path", content.as_str()),
            );
        } else if let Some(rest) = inside(&o, &c) {
            // A folder whose name starts with `.` is never read (SPEC §2.1),
            // so an output folder in one, such as the default
            // `.ascribe/build` with the content root at the project's folder,
            // can't be read back as source.
            if !hidden(rest) {
                self.push(
                    self.issue(diagnostics::MODEL_OUTPUT_OVERLAPS_CONTENT, output_span)
                        .with_arg("output", output.as_str())
                        .with_arg("content", content.as_str()),
                );
            }
        } else if inside(&c, &o).is_some() {
            self.push(
                self.issue(diagnostics::MODEL_OUTPUT_OVERLAPS_CONTENT, content_span)
                    .with_variant("content-inside-output")
                    .with_arg("output", output.as_str())
                    .with_arg("content", content.as_str()),
            );
        }
        self.content_root_exists(content, content_span);
    }

    /// Whether the content root is there, and is a folder.
    fn content_root_exists(&mut self, content: &str, content_span: Span) {
        // Outside FileSystem: the content model is checked before there's a
        // project. This asks only whether the folder it names is there.
        if let Some(dir) = self.project_dir {
            let root = dir.join(content);
            if !root.exists() {
                self.push(
                    self.issue(diagnostics::MODEL_CONTENT_ROOT_MISSING, content_span)
                        .with_arg("path", content),
                );
            } else if !root.is_dir() {
                self.push(
                    self.issue(diagnostics::MODEL_CONTENT_ROOT_MISSING, content_span)
                        .with_variant("not-directory")
                        .with_arg("path", content),
                );
            }
        }
    }

    // ---- sources ------------------------------------------------------------

    /// `[sources.<name>]` (SPEC §7.3, §7.4). `content_root` is the project's,
    /// which a source's copies must stay out of.
    fn sources(&mut self, v: Option<&V<'_>>, content_root: &str) -> Vec<Source> {
        let mut out = Vec::new();
        let Some(v) = v else { return out };
        let Some(t) = self.as_table("sources", v) else {
            return out;
        };
        for (name, name_span, item) in entries(t) {
            self.name_ok(name, name_span, "source", NameRule::Key);
            // A link's `<source>:<path>` would read as a URL too (SPEC §7.3).
            if ascribe_core::LINK_SCHEMES.contains(&name) {
                self.push(
                    self.issue(diagnostics::MODEL_SOURCE_SCHEME, name_span)
                        .with_arg("source", name),
                );
                continue;
            }
            let path = format!("sources.{name}");
            let Some(st) = self.as_table(&path, item) else {
                continue;
            };
            self.check_table(&path, st, "sources.<name>");
            let include = st
                .get("include")
                .map(|p| self.patterns(&format!("{path}.include"), p))
                .unwrap_or_default();
            let ignore = st
                .get("ignore")
                .map(|p| self.patterns(&format!("{path}.ignore"), p))
                .unwrap_or_default();
            let (folder, git) = match (st.get("path"), st.get("git")) {
                (Some(_), Some(git)) => {
                    let issue = self.issue(diagnostics::MODEL_SOURCE_REMOTE, sp(git));
                    self.push(issue.with_arg("source", name));
                    continue;
                }
                (None, None) => {
                    let issue = self.issue(diagnostics::MODEL_SOURCE_REMOTE, name_span);
                    self.push(issue.with_variant("neither").with_arg("source", name));
                    continue;
                }
                (Some(folder), None) => {
                    if let Some(branch) = st.get("branch") {
                        let issue = self.issue(diagnostics::MODEL_SOURCE_REMOTE, sp(branch));
                        self.push(issue.with_variant("branch").with_arg("source", name));
                        continue;
                    }
                    let Some(folder_text) = self.string(&format!("{path}.path"), folder, true)
                    else {
                        continue;
                    };
                    if is_absolute(&folder_text) {
                        self.push(
                            self.issue(diagnostics::MODEL_PATH_ABSOLUTE, sp(folder))
                                .with_arg("key", format!("{path}.path")),
                        );
                        continue;
                    }
                    self.source_folder(name, &folder_text, sp(folder));
                    (folder_text, None)
                }
                (None, Some(git)) => {
                    let Some(remote) = self.remote(name, &path, st, git) else {
                        continue;
                    };
                    let copies = Source::copies_folder(name);
                    let content = self.resolve(content_root);
                    if content == Path::new(".") || self.resolve(&copies).starts_with(&content) {
                        self.push(
                            self.issue(diagnostics::MODEL_SOURCE_REMOTE, name_span)
                                .with_variant("inside-content")
                                .with_arg("source", name)
                                .with_arg("content", content_root),
                        );
                        continue;
                    }
                    (copies, Some(remote))
                }
            };
            out.push(Source {
                name: name.to_owned(),
                path: folder,
                include,
                ignore,
                git,
                span: name_span,
            });
        }
        out
    }

    /// A source's `git` and `branch` (SPEC §7.4). Only what's written is
    /// checked: whether the repository is there is for `git` to say, when
    /// its files are copied.
    fn remote(&mut self, name: &str, path: &str, st: &DeTable<'_>, git: &V<'_>) -> Option<Remote> {
        let url = self.string(&format!("{path}.git"), git, true)?;
        if !is_git_url(&url) {
            self.push(
                self.issue(diagnostics::MODEL_SOURCE_REMOTE, sp(git))
                    .with_variant("url")
                    .with_arg("source", name)
                    .with_arg("url", url),
            );
            return None;
        }
        let branch = match st.get("branch") {
            None => None,
            Some(v) => {
                let branch = self.string(&format!("{path}.branch"), v, true)?;
                if !is_branch_name(&branch) {
                    self.push(
                        self.issue(diagnostics::MODEL_SOURCE_REMOTE, sp(v))
                            .with_variant("branch-name")
                            .with_arg("source", name)
                            .with_arg("branch", branch),
                    );
                    return None;
                }
                Some(branch)
            }
        };
        Some(Remote { url, branch })
    }

    /// A source's folder exists, is a directory, and is in the project's git
    /// repository, when it's in one. With none, it's inside a folder
    /// [`SourceBound::Within`] names, when the model is loaded with one: the
    /// editor's workspace, or the folder `ascribe mcp` was started in.
    /// Only when the project directory is known.
    fn source_folder(&mut self, name: &str, folder: &str, span: Span) {
        // Outside FileSystem: the content model is checked before there's a
        // project. This asks only whether the folder it names is there.
        let Some(dir) = self.project_dir else { return };
        let full = dir.join(folder);
        if !full.exists() {
            self.push(
                self.issue(diagnostics::MODEL_SOURCE_PATH_MISSING, span)
                    .with_arg("source", name)
                    .with_arg("path", folder),
            );
            return;
        }
        if !full.is_dir() {
            self.push(
                self.issue(diagnostics::MODEL_SOURCE_PATH_MISSING, span)
                    .with_variant("not-directory")
                    .with_arg("source", name)
                    .with_arg("path", folder),
            );
            return;
        }
        match repository_root(dir) {
            Some(repository) => {
                if !self.resolve(folder).starts_with(&repository) {
                    self.push(
                        self.issue(diagnostics::MODEL_SOURCE_OUTSIDE_REPOSITORY, span)
                            .with_arg("source", name)
                            .with_arg("path", folder),
                    );
                }
            }
            None => {
                if let SourceBound::Within(opened) = self.bound {
                    let resolved = self.resolve(folder);
                    // Outside FileSystem: the folders the user opened, compared
                    // as the source's folder is, with links resolved.
                    let inside = opened.iter().any(|o| {
                        let o = o
                            .canonicalize()
                            .unwrap_or_else(|_| ascribe_core::path::normalize(o));
                        resolved.starts_with(o)
                    });
                    if !inside {
                        self.push(
                            self.issue(diagnostics::MODEL_SOURCE_OUTSIDE_REPOSITORY, span)
                                .with_variant("opened")
                                .with_arg("source", name)
                                .with_arg("path", folder),
                        );
                    }
                }
            }
        }
    }

    /// A path relative to the project root, normalized (`.` and `..`), and,
    /// when the project directory is known, with symbolic links resolved for
    /// as much of it as exists.
    pub(crate) fn resolve(&self, rel: &str) -> PathBuf {
        let base = self.project_dir.map(Path::to_path_buf).unwrap_or_default();
        let mut joined = ascribe_core::path::normalize(&base.join(rel));
        // `docs` and `..` cancel out to nothing, which is the current
        // directory.
        if joined.as_os_str().is_empty() {
            joined = PathBuf::from(".");
        }
        if self.project_dir.is_none() {
            return joined;
        }
        // Outside FileSystem: where a folder the content model names really is,
        // to compare it with others.
        // Canonicalize the longest existing prefix.
        let mut existing = joined.clone();
        let mut rest = Vec::new();
        while !existing.exists() {
            match existing.file_name() {
                Some(name) => rest.push(name.to_owned()),
                None => break,
            }
            if !existing.pop() {
                break;
            }
        }
        let mut out = existing.canonicalize().unwrap_or(existing);
        for name in rest.into_iter().rev() {
            out.push(name);
        }
        out
    }

    // ---- dimensions --------------------------------------------------------

    fn dimensions(&mut self, v: Option<&V<'_>>) -> (Vec<Dimension>, Vec<DimSpans>) {
        let mut out = Vec::new();
        let mut spans = Vec::new();
        let Some(v) = v else { return (out, spans) };
        let Some(t) = self.as_table("dimensions", v) else {
            return (out, spans);
        };
        let mut value_owner: HashMap<String, String> = HashMap::new();
        for (name, name_span, item) in entries(t) {
            let path = join("dimensions", name);
            self.name_ok(name, name_span, "dimension", NameRule::Key);
            let Some(dt) = self.as_table(&path, item) else {
                continue;
            };
            self.check_table(&path, dt, "dimensions.<name>");
            let label = match dt.get("label") {
                Some(l) => self.string(&format!("{path}.label"), l, true),
                None => None,
            }
            .unwrap_or_else(|| name.to_owned());
            let mut values: Vec<(String, Span)> = Vec::new();
            if let Some(vv) = self.require(&path, dt, sp(item), "values") {
                {
                    if let Some(vals) = self.strings(&format!("{path}.values"), vv) {
                        if vals.is_empty() {
                            self.push(
                                self.issue(diagnostics::MODEL_DIMENSION_EMPTY, sp(vv))
                                    .with_arg("dimension", name),
                            );
                        }
                        for (val, span) in vals {
                            if !self.name_ok(&val, span, "dimension value", NameRule::NameWord) {
                                continue;
                            }
                            if values.iter().any(|(x, _)| *x == val) {
                                self.push(
                                    self.issue(diagnostics::MODEL_DIMENSION_VALUE_DUPLICATE, span)
                                        .with_arg("value", val)
                                        .with_arg("dimension", name),
                                );
                                continue;
                            }
                            if let Some(other) = value_owner.get(&val)
                                && other != name
                            {
                                self.push(
                                    self.issue(diagnostics::MODEL_DIMENSION_VALUE_SHARED, span)
                                        .with_arg("value", val.as_str())
                                        .with_arg("a", other.as_str())
                                        .with_arg("b", name),
                                );
                                continue;
                            }
                            value_owner.insert(val.clone(), name.to_owned());
                            values.push((val, span));
                        }
                    }
                }
            }
            let names_of: Vec<String> = values.iter().map(|(v, _)| v.clone()).collect();
            let mut labels: HashMap<String, String> = HashMap::new();
            if let Some(lv) = dt.get("labels")
                && let Some(lt) = self.as_table(&format!("{path}.labels"), lv)
            {
                for (k, kspan, x) in entries(lt) {
                    let lpath = join(&format!("{path}.labels"), k);
                    if !names_of.iter().any(|n| n == k) {
                        self.push(
                            self.issue(diagnostics::MODEL_LABEL_UNDECLARED, kspan)
                                .with_arg("dimension", name)
                                .with_arg("value", k)
                                .with_arg("values", list(&names_of)),
                        );
                        continue;
                    }
                    if let Some(s) = self.string(&lpath, x, true) {
                        labels.insert(k.to_owned(), s);
                    }
                }
            }
            let mut versionless: Vec<String> = Vec::new();
            if let Some(vl) = dt.get("versionless")
                && let Some(items) = self.strings(&format!("{path}.versionless"), vl)
            {
                for (val, span) in items {
                    if names_of.contains(&val) {
                        versionless.push(val);
                    } else {
                        self.push(
                            self.issue(diagnostics::MODEL_VERSIONLESS_UNDECLARED, span)
                                .with_arg("dimension", name)
                                .with_arg("value", val)
                                .with_arg("values", list(&names_of)),
                        );
                    }
                }
            }
            spans.push(DimSpans {
                name_span,
                value_spans: values.iter().map(|(_, s)| *s).collect(),
            });
            out.push(Dimension {
                name: name.to_owned(),
                label,
                values: values
                    .into_iter()
                    .map(|(value, _)| DimensionValue {
                        label: labels.get(&value).cloned().unwrap_or_else(|| value.clone()),
                        versionless: versionless.contains(&value),
                        value,
                    })
                    .collect(),
                implicit: false,
            });
        }
        (out, spans)
    }

    // ---- lifecycle, notes, phrases ------------------------------------------

    fn lifecycle(&mut self, v: Option<&V<'_>>) -> (Vec<LifecycleState>, Vec<(String, Span)>) {
        let mut declared: Vec<(String, Span)> = Vec::new();
        let mut states: Vec<LifecycleState> = [
            ("preview", true, "preview"),
            ("beta", true, "beta"),
            ("ga", true, "GA"),
            ("deprecated", true, "deprecated"),
            ("removed", false, "removed"),
        ]
        .into_iter()
        .map(|(name, available, label)| LifecycleState {
            name: name.into(),
            available,
            label: label.into(),
            builtin: true,
        })
        .collect();
        let Some(v) = v else {
            return (states, declared);
        };
        let Some(t) = self.as_table("lifecycle", v) else {
            return (states, declared);
        };
        for (name, name_span, item) in entries(t) {
            let path = join("lifecycle", name);
            self.name_ok(name, name_span, "lifecycle state", NameRule::NameWord);
            let Some(st) = self.as_table(&path, item) else {
                continue;
            };
            self.check_table(&path, st, "lifecycle.<state>");
            let available = st.get("available").and_then(|a| {
                self.boolean(&format!("{path}.available"), a)
                    .map(|b| (b, sp(a)))
            });
            let label = st
                .get("label")
                .and_then(|l| self.string(&format!("{path}.label"), l, true));
            let existing = states.iter().position(|s| s.name == name);
            if name == "ga"
                && let Some((false, span)) = available
            {
                self.push(self.issue(diagnostics::MODEL_LIFECYCLE_GA_UNAVAILABLE, span));
            }
            match existing {
                Some(i) => {
                    // `ga` stays available (already reported above).
                    if let Some((a, _)) = available
                        && (name != "ga" || a)
                    {
                        states[i].available = a;
                    }
                    if let Some(l) = label {
                        states[i].label = l;
                    }
                }
                None => {
                    let Some((available, _)) = available else {
                        if st.get("available").is_none() {
                            self.push(
                                self.issue(
                                    diagnostics::MODEL_LIFECYCLE_AVAILABLE_REQUIRED,
                                    name_span,
                                )
                                .with_arg("state", name),
                            );
                        }
                        continue;
                    };
                    declared.push((name.to_owned(), name_span));
                    states.push(LifecycleState {
                        name: name.to_owned(),
                        available,
                        label: label.unwrap_or_else(|| name.to_owned()),
                        builtin: false,
                    });
                }
            }
        }
        (states, declared)
    }

    fn notes(&mut self, v: Option<&V<'_>>) -> Vec<NoteType> {
        let mut notes: Vec<NoteType> = [
            ("note", "Note"),
            ("tip", "Tip"),
            ("important", "Important"),
            ("warning", "Warning"),
            ("caution", "Caution"),
        ]
        .into_iter()
        .map(|(name, label)| NoteType {
            name: name.into(),
            label: label.into(),
            builtin: true,
        })
        .collect();
        let Some(v) = v else { return notes };
        let Some(t) = self.as_table("notes", v) else {
            return notes;
        };
        for (name, name_span, item) in entries(t) {
            let path = join("notes", name);
            self.name_ok(name, name_span, "note type", NameRule::Key);
            let Some(nt) = self.as_table(&path, item) else {
                continue;
            };
            self.check_table(&path, nt, "notes.<type>");
            let label = nt
                .get("label")
                .and_then(|l| self.string(&format!("{path}.label"), l, true));
            match notes.iter().position(|n| n.name == name) {
                Some(i) => {
                    if let Some(l) = label {
                        notes[i].label = l;
                    }
                }
                None => match label {
                    Some(label) => notes.push(NoteType {
                        name: name.to_owned(),
                        label,
                        builtin: false,
                    }),
                    None => {
                        if nt.get("label").is_none() {
                            let mut cap = name.to_owned();
                            if let Some(first) = cap.get_mut(0..1) {
                                first.make_ascii_uppercase();
                            }
                            self.push(
                                self.issue(diagnostics::MODEL_NOTE_LABEL_REQUIRED, name_span)
                                    .with_arg("type", name)
                                    .with_arg("Type", cap),
                            );
                        }
                    }
                },
            }
        }
        notes
    }

    /// `[phrases]`, and for each phrase whose value is a target's line,
    /// where the target is named, for [`Loader::phrase_lines`].
    fn phrases(&mut self, v: Option<&V<'_>>) -> (Vec<Phrase>, Vec<Span>) {
        let mut out = Vec::new();
        let mut lines = Vec::new();
        let Some(v) = v else {
            return (out, lines);
        };
        let Some(t) = self.as_table("phrases", v) else {
            return (out, lines);
        };
        for (key, key_span, item) in entries(t) {
            self.name_ok(key, key_span, "phrase", NameRule::Key);
            match item.get_ref() {
                DeValue::String(s) => out.push(Phrase {
                    key: key.to_owned(),
                    value: s.to_string(),
                    line: None,
                    span: key_span,
                }),
                DeValue::Table(lt) if lt.get("line").is_some() => {
                    let path = join("phrases", key);
                    self.check_table(&path, lt, "phrases.<key>");
                    let Some(lv) = lt.get("line") else { continue };
                    if let Some(target) = self.string(&format!("{path}.line"), lv, true) {
                        out.push(Phrase {
                            key: key.to_owned(),
                            value: String::new(),
                            line: Some(target),
                            span: key_span,
                        });
                        lines.push(sp(lv));
                    }
                }
                other => {
                    let raw = self.text_of(sp(item)).to_owned();
                    let shown = match other {
                        DeValue::Table(_) | DeValue::Array(_) => String::new(),
                        _ => raw,
                    };
                    self.push(
                        self.issue(diagnostics::MODEL_PHRASE_VALUE_TYPE, sp(item))
                            .with_arg("key", key)
                            .with_arg("found", describe(other))
                            .with_arg("value", shown),
                    );
                }
            }
        }
        (out, lines)
    }

    /// Gives each phrase whose value is a target's line that target's
    /// current line, or reports a target with none. `spans` are where each
    /// such phrase names its target, in order.
    fn phrase_lines(&mut self, phrases: &mut [Phrase], spans: &[Span], releases: &[Releases]) {
        let lined = phrases.iter_mut().filter(|p| p.line.is_some());
        for (phrase, span) in lined.zip(spans) {
            let target = phrase.line.as_deref().unwrap_or_default();
            match releases
                .iter()
                .find(|r| r.target == target)
                .and_then(Releases::current)
            {
                Some(current) => phrase.value.clone_from(&current.text),
                None => self.push(
                    self.issue(diagnostics::MODEL_PHRASE_LINE, *span)
                        .with_arg("key", phrase.key.as_str())
                        .with_arg("target", target),
                ),
            }
        }
    }

    // ---- names and roles -----------------------------------------------------

    /// The one-role rule (SPEC §7.2), and the warning for names that differ
    /// only in case.
    fn check_roles(
        &mut self,
        dimensions: &[Dimension],
        dim_spans: &[DimSpans],
        lifecycle: &[LifecycleState],
        declared_states: &[(String, Span)],
        features: &[RawFeature],
    ) {
        let mut all: Vec<RoleName> = Vec::new();
        for s in lifecycle.iter().filter(|s| s.builtin) {
            all.push(RoleName {
                name: s.name.clone(),
                role: "a lifecycle state (built in)".into(),
                span: Span::empty(0),
                builtin: true,
            });
        }
        // The version word holds its name as a built-in state does (SPEC
        // §4.4): `ascribe planned` must read one way.
        all.push(RoleName {
            name: ascribe_core::availability::PLANNED.to_owned(),
            role: "the version word for a target's planned line (built in)".into(),
            span: Span::empty(0),
            builtin: true,
        });
        for (name, span) in declared_states {
            all.push(RoleName {
                name: name.clone(),
                role: "a lifecycle state".into(),
                span: *span,
                builtin: false,
            });
        }
        for (d, spans) in dimensions.iter().zip(dim_spans) {
            all.push(RoleName {
                name: d.name.clone(),
                role: "a dimension name".into(),
                span: spans.name_span,
                builtin: false,
            });
            for (v, span) in d.values.iter().zip(&spans.value_spans) {
                all.push(RoleName {
                    name: v.value.clone(),
                    role: format!("a dimension value (in dimensions.{})", d.name),
                    span: *span,
                    builtin: false,
                });
            }
        }
        for f in features {
            all.push(RoleName {
                name: f.key.clone(),
                role: "a feature key".into(),
                span: f.key_span,
                builtin: false,
            });
        }
        let mut first: HashMap<String, usize> = HashMap::new();
        let mut folded: HashMap<String, usize> = HashMap::new();
        for (i, r) in all.iter().enumerate() {
            let prior = first.get(&r.name).copied();
            match prior {
                Some(p) if all[p].role.split(" (").next() != r.role.split(" (").next() => {
                    let (a, b) = if all[p].builtin || all[p].span.start() <= r.span.start() {
                        (&all[p], r)
                    } else {
                        (r, &all[p])
                    };
                    let at = if b.builtin { a.span } else { b.span };
                    self.push(
                        self.issue(diagnostics::MODEL_NAME_MULTIPLE_ROLES, at)
                            .with_arg("name", r.name.as_str())
                            .with_arg("role-a", a.role.as_str())
                            .with_arg("role-b", b.role.as_str()),
                    );
                    continue;
                }
                Some(_) => continue,
                None => {
                    first.insert(r.name.clone(), i);
                }
            }
            let lower = r.name.to_lowercase();
            match folded.get(&lower) {
                Some(&p) if all[p].name != r.name => {
                    let at = if r.builtin { all[p].span } else { r.span };
                    self.warnings.push(
                        self.issue(diagnostics::MODEL_NAME_CASE, at)
                            .with_arg("a", all[p].name.as_str())
                            .with_arg("b", r.name.as_str()),
                    );
                }
                Some(_) => {}
                None => {
                    folded.insert(lower, i);
                }
            }
        }
    }

    // ---- features -------------------------------------------------------------

    fn features_raw(&mut self, v: Option<&V<'_>>) -> Vec<RawFeature> {
        let mut out = Vec::new();
        let Some(v) = v else { return out };
        let Some(t) = self.as_table("features", v) else {
            return out;
        };
        for (key, key_span, item) in entries(t) {
            let path = join("features", key);
            self.name_ok(key, key_span, "feature", NameRule::NameWord);
            let Some(ft) = self.as_table(&path, item) else {
                continue;
            };
            self.check_table(&path, ft, "features.<key>");
            let name = self
                .require(&path, ft, sp(item), "name")
                .and_then(|n| self.string(&format!("{path}.name"), n, true));
            let available = self.require(&path, ft, sp(item), "available");
            let spec = available.and_then(|a| {
                let text = self.string(&format!("{path}.available"), a, true)?;
                Some((text, sp(a)))
            });
            let (Some(name), Some((text, value_span))) = (name, spec) else {
                continue;
            };
            out.push(RawFeature {
                key: key.to_owned(),
                key_span,
                name,
                text,
                value_span,
            });
        }
        out
    }

    fn features_checked(
        &mut self,
        raw: Vec<RawFeature>,
        dimensions: &[Dimension],
        lifecycle: &[LifecycleState],
    ) -> Vec<Feature> {
        let keys: Vec<String> = raw.iter().map(|f| f.key.clone()).collect();
        let mut out = Vec::new();
        for f in raw {
            // Where the spec text starts in the file: after the opening quote
            // (one or three characters, plus a newline that a multi-line
            // string drops). Specs contain no escapes in practice.
            let raw_text = self.text_of(f.value_span);
            let quote = if raw_text.starts_with("\"\"\"") || raw_text.starts_with("'''") {
                3
            } else {
                1
            };
            let offset = f.value_span.start() + quote;
            let spec: AvailabilitySpec = match parse_availability(&f.text, offset) {
                Ok(spec) => spec,
                Err(e) => {
                    let span = if f.text.is_empty() {
                        f.value_span
                    } else {
                        e.span
                    };
                    self.push(
                        self.issue(diagnostics::MODEL_AVAILABILITY_SYNTAX, span)
                            .with_arg("key", f.key.as_str())
                            .with_arg("spec", f.text.as_str())
                            .with_arg("detail", e.detail),
                    );
                    continue;
                }
            };
            // A feature's spec names its versions: `planned` would follow
            // the planned line, and no release rewrites a feature (SPEC §4.4).
            if let Some(word) = spec.versions().find(|v| v.is_planned()).map(|v| v.span) {
                self.push(
                    self.issue(diagnostics::MODEL_AVAILABILITY_SYNTAX, word)
                        .with_arg("key", f.key.as_str())
                        .with_arg("spec", f.text.as_str())
                        .with_arg(
                            "detail",
                            "`planned` is written in a page's mark, not a feature's spec; write the planned line's version",
                        ),
                );
                continue;
            }
            if let Some(n) = spec.bare_name()
                && keys.contains(&n.text)
            {
                self.push(
                    self.issue(diagnostics::MODEL_FEATURE_NESTED, n.span)
                        .with_arg("key", f.key.as_str())
                        .with_arg("other", n.text.as_str()),
                );
                continue;
            }
            for problem in check_entries(dimensions, lifecycle, &spec.entries) {
                self.push(self.feature_problem(&f.key, problem));
            }
            out.push(Feature {
                key: f.key,
                name: f.name,
                available_text: f.text,
                available: spec,
                span: f.key_span,
            });
        }
        out
    }

    fn feature_problem(&self, key: &str, problem: AvailabilityProblem) -> Issue {
        match problem {
            AvailabilityProblem::UnknownTarget(n) => self
                .issue(diagnostics::MODEL_AVAILABILITY_UNKNOWN_NAME, n.span)
                .with_arg("key", key)
                .with_arg("name", n.text),
            AvailabilityProblem::UnknownState(n) => self
                .issue(diagnostics::MODEL_AVAILABILITY_UNKNOWN_NAME, n.span)
                .with_variant("state")
                .with_arg("key", key)
                .with_arg("name", n.text),
            AvailabilityProblem::VersionlessVersion { target, version } => self
                .issue(diagnostics::MODEL_AVAILABILITY_VERSIONLESS, version.span)
                .with_arg("key", key)
                .with_arg("target", target.text),
            AvailabilityProblem::DimensionVersion {
                target,
                version,
                example,
            } => self
                .issue(diagnostics::MODEL_AVAILABILITY_VERSIONLESS, version.span)
                .with_variant("dimension")
                .with_arg("key", key)
                .with_arg("target", target.text)
                .with_arg("example", example),
            AvailabilityProblem::HistoryOrder {
                target,
                later,
                earlier,
                span,
            } => self
                .issue(diagnostics::MODEL_AVAILABILITY_HISTORY_ORDER, span)
                .with_arg("key", key)
                .with_arg("target", target.text)
                .with_arg("later", later)
                .with_arg("earlier", earlier),
        }
    }
}

/// Which name grammar to check.
#[derive(Clone, Copy)]
pub(crate) enum NameRule {
    Key,
    NameWord,
    Widget,
    Build,
}

pub(crate) struct ProjectInfo {
    pub value: Project,
    pub content_span: Option<Span>,
    pub output_span: Option<Span>,
}

pub(crate) struct DimSpans {
    pub(crate) name_span: Span,
    pub(crate) value_spans: Vec<Span>,
}

struct RawFeature {
    key: String,
    key_span: Span,
    name: String,
    text: String,
    value_span: Span,
}

/// The root of the git repository `dir` is in, canonical: the nearest
/// directory, from `dir` up, that holds a `.git` (a directory, or a file for
/// a worktree or a submodule). Only the file system is read, not history.
pub(crate) fn repository_root(dir: &Path) -> Option<PathBuf> {
    // Outside FileSystem: the repository around the project, not a file in it.
    let dir = dir.canonicalize().ok()?;
    dir.ancestors()
        .find(|d| d.join(".git").exists())
        .map(Path::to_path_buf)
}

/// Whether `url` is a repository URL Ascribe gives `git` (SPEC §7.4): one
/// of the schemes `git` fetches over, or the `user@host:path` form. Nothing
/// that `git` would read as an option, or as another transport (`ext::`).
pub(crate) fn is_git_url(url: &str) -> bool {
    if url.starts_with('-') || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let schemes = ["https://", "http://", "ssh://", "git://", "file://"];
    if let Some(rest) = schemes.iter().find_map(|s| url.strip_prefix(s)) {
        return !rest.is_empty();
    }
    // `user@host:path`: a user, a host, and a path, with no `/` before the
    // `:` (which would make it a local path).
    let Some((login, path)) = url.split_once(':') else {
        return false;
    };
    let Some((user, host)) = login.split_once('@') else {
        return false;
    };
    !user.is_empty() && !host.is_empty() && !path.is_empty() && !login.contains('/')
}

/// Whether `branch` is a branch name `git` accepts: the rules of `git
/// check-ref-format --branch` that matter here, without running `git`.
pub(crate) fn is_branch_name(branch: &str) -> bool {
    !branch.is_empty()
        && !branch.starts_with('-')
        && !branch.starts_with('/')
        && !branch.ends_with('/')
        && !branch.ends_with('.')
        && !branch.ends_with(".lock")
        && !branch.contains("..")
        && !branch.contains("//")
        && !branch.contains("@{")
        && branch != "@"
        && !branch
            .chars()
            .any(|c| c.is_control() || " ~^:?*[\\".contains(c))
        && !branch.split('/').any(|s| s.starts_with('.'))
}

/// The rest of `path` from `folder`, when `path` is inside `folder` and isn't
/// it. Without a project folder both are relative and normalized, and `.`,
/// the project's folder, holds every other relative path that doesn't start
/// with `..`.
fn inside<'a>(path: &'a Path, folder: &Path) -> Option<&'a Path> {
    if path == folder {
        return None;
    }
    if folder == Path::new(".") && path.is_relative() {
        let up = path.components().next() == Some(std::path::Component::ParentDir);
        return (!up).then_some(path);
    }
    path.strip_prefix(folder).ok()
}

/// Whether a path has a segment whose name starts with `.`, which the content
/// walk never enters (SPEC §2.1).
fn hidden(path: &Path) -> bool {
    path.components().any(|c| match c {
        std::path::Component::Normal(name) => name.to_string_lossy().starts_with('.'),
        _ => false,
    })
}

pub(crate) fn is_absolute(s: &str) -> bool {
    let b = s.as_bytes();
    s.starts_with('/')
        || s.starts_with('\\')
        || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
}
