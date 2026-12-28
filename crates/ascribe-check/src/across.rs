//! The content checks that need every file at once: what nothing uses, what
//! nothing links to, and image files.
//!
//! Two kinds, by when they can be answered:
//!
//! - **For every build**, from the source index, so they're file level:
//!   `fragment-unused`, `phrase-unused`, `feature-unused`, and
//!   `glossary-term-unused` count uses with the search Find All References
//!   and the editor's inventory make (`ascribe_resolve::Project::use_counts`),
//!   so a count is the same everywhere; `image-unused` and `image-large` read
//!   the image files under the content root, through the project's
//!   [`FileSystem`](ascribe_resolve::FileSystem); and
//!   `availability-left-behind` compares each feature's versions with each
//!   target's current line in `[releases]`; `release-line-ended` compares
//!   each live line's `ends` with the day the check runs as;
//!   `build-filter-line-undeclared` places each build's filter in
//!   `[releases]`; `project-exclude-unmatched` matches each pattern of
//!   `[project] exclude` against the content root's listing;
//!   `type-paths-overlap` and `type-paths-unmatched` match each type's
//!   `paths` against the pages;
//!   `crawlers-disallowed` reads `[crawlers]`; and `description-too-long`
//!   measures a description field's `default`, once, where `ascribe.toml`
//!   writes it, since every page that leaves the field to it shares it;
//!   and `frontmatter-field-repeated` compares each type's own fields with
//!   `[frontmatter]`'s; `api-operation-unreferenced` counts the links that
//!   name each operation of a declared spec
//!   (`ascribe_resolve::Project::api_coverage`).
//! - **Per build**, from the build's resolved pages, so they're page level:
//!   `page-orphan`, a page no other page the build publishes links to or
//!   includes, which only the sidebar reaches, or nothing for one that's
//!   `unlisted`, and `title-duplicate` and `description-duplicate`, two pages
//!   the build publishes with one title, or one description. [`PageChecker`](crate::PageChecker) runs them on each build it
//!   resolves.
//!
//! Each is advice, and a project can set its level or turn it off in
//! `[checks]`; one turned off isn't run. The exception is
//! `type-paths-overlap`, an error that always runs.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use ascribe_core::availability::{AvailabilitySpec, Detail, Version};
use ascribe_core::intended::{ENTRY_ARG, EntryKind, entry_arg};
use ascribe_core::{
    Applicability, Date, DiagnosticSlug, FileId, Fix, Issue, Location, RelPath, Span, TextEdit,
    diagnostics,
};
use ascribe_model::{
    AvailabilityMode, CheckLevel, Checks, ContentModel, ContentType, FieldRole, Listing,
    Permission, Placement, Purpose, TypeMatch, in_line,
};
use ascribe_resolve::{FileIndex, LinkTarget, ResolvedPage, Usable};

use crate::page::Found;
use crate::project::image_id;
use crate::releases;
use crate::yaml::YamlIndex;
use crate::{Diagnostic, Project};

/// The extensions of the files the image checks look at, in lowercase.
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "apng", "avif", "bmp", "gif", "ico", "jpeg", "jpg", "png", "svg", "tif", "tiff", "webp",
];

/// The size over which `image-large` reports an image when the project sets
/// no `limit`: 500 KB.
pub const IMAGE_LIMIT: u64 = 500_000;

/// The checks of this module that run for every build.
const FILE_LEVEL: &[DiagnosticSlug] = &[
    diagnostics::FRAGMENT_UNUSED,
    diagnostics::PHRASE_UNUSED,
    diagnostics::FEATURE_UNUSED,
    diagnostics::GLOSSARY_TERM_UNUSED,
    diagnostics::IMAGE_UNUSED,
    diagnostics::IMAGE_LARGE,
    diagnostics::AVAILABILITY_LEFT_BEHIND,
    diagnostics::AVAILABLE_VERSION_AHEAD,
    diagnostics::AVAILABLE_LINE_UNDECLARED,
    diagnostics::AVAILABLE_SAME_IN_EVERY_LINE,
    diagnostics::AVAILABLE_IN_NO_LINE,
    diagnostics::RELEASE_LINE_ENDED,
    diagnostics::CRAWLERS_DISALLOWED,
    diagnostics::DESCRIPTION_TOO_LONG,
    diagnostics::FRONTMATTER_FIELD_REPEATED,
    diagnostics::API_OPERATION_UNREFERENCED,
    diagnostics::BUILD_FILTER_LINE_UNDECLARED,
    diagnostics::PROJECT_EXCLUDE_UNMATCHED,
    diagnostics::CHECK_SKIP_UNMATCHED,
    diagnostics::TYPE_PATHS_UNMATCHED,
    diagnostics::TYPE_PATHS_OVERLAP,
];

/// The checks of this module the editor doesn't report: an image isn't a
/// file it shows problems in. `ascribe check --editor-build` leaves them out
/// too.
pub const NOT_IN_EDITOR: &[DiagnosticSlug] = &[diagnostics::IMAGE_UNUSED, diagnostics::IMAGE_LARGE];

/// Whether any of the checks that run for every build is on, so the source
/// index is worth making for them.
pub(crate) fn any_file_level(checks: &Checks) -> bool {
    FILE_LEVEL.iter().any(|slug| !checks.is_off(*slug))
}

/// Whether a check runs: it's on and, when only errors count, `[checks]`
/// raises it to an error, since it's advice otherwise.
fn runs(checks: &Checks, slug: DiagnosticSlug, errors_only: bool) -> bool {
    !checks.is_off(slug) && (!errors_only || checks.level(slug) == Some(CheckLevel::Error))
}

/// What the checks that run for every build found, by file: the content
/// model's entries under its id, each unused fragment under its own, and the
/// image files' under theirs, each list in source order. `index` is the
/// project's source index.
/// The image checks run only when `images` is set, and with `errors_only`
/// only the checks `[checks]` raises to an error run.
pub(crate) fn for_every_build(
    project: &Project,
    index: &ascribe_resolve::Project,
    images: bool,
    errors_only: bool,
) -> BTreeMap<FileId, Vec<Diagnostic>> {
    let checks = &project.model().checks;
    let on = |slug: DiagnosticSlug| {
        runs(checks, slug, errors_only) && (images || !NOT_IN_EDITOR.contains(&slug))
    };
    let mut issues: Vec<Issue> = Vec::new();

    if on(diagnostics::FRAGMENT_UNUSED) {
        for fragment in index.fragments() {
            if index.includers(&fragment.path).is_empty() {
                let at = Location::new(fragment.file, first_line(&fragment.source));
                issues.push(Issue::new(diagnostics::FRAGMENT_UNUSED, at));
            }
        }
    }

    let entries = [
        diagnostics::PHRASE_UNUSED,
        diagnostics::FEATURE_UNUSED,
        diagnostics::GLOSSARY_TERM_UNUSED,
    ];
    if entries.into_iter().any(on) {
        let counts = index.use_counts();
        let unused = |used: Usable| !counts.contains_key(&used);
        let model = project.model();
        let at = |span: Span| Location::new(FileId::new(0), span);
        if on(diagnostics::PHRASE_UNUSED) {
            // A `@table`'s Markdown cells use phrases too.
            let in_tables = index.table_phrases();
            for p in &model.phrases {
                if unused(Usable::Phrase(p.key.clone())) && !in_tables.contains(&p.key) {
                    issues.push(
                        Issue::new(diagnostics::PHRASE_UNUSED, at(p.span))
                            .with_arg("key", p.key.clone())
                            .with_arg(ENTRY_ARG, entry_arg(EntryKind::Phrase, &p.key)),
                    );
                }
            }
        }
        if on(diagnostics::FEATURE_UNUSED) {
            for f in &model.features {
                if unused(Usable::Feature(f.key.clone())) {
                    issues.push(
                        Issue::new(diagnostics::FEATURE_UNUSED, at(f.span))
                            .with_arg("key", f.key.clone())
                            .with_arg(ENTRY_ARG, entry_arg(EntryKind::Feature, &f.key)),
                    );
                }
            }
        }
        if on(diagnostics::GLOSSARY_TERM_UNUSED) {
            // A term is reported at its heading, on its glossary page, and
            // acknowledged with `@intended` at the top of its section.
            for t in index.glossary().terms {
                if unused(Usable::Term(t.id.clone())) {
                    issues.push(
                        Issue::new(
                            diagnostics::GLOSSARY_TERM_UNUSED,
                            Location::new(t.file, t.heading),
                        )
                        .with_arg("term", t.term.clone()),
                    );
                }
            }
        }
    }

    if on(diagnostics::AVAILABILITY_LEFT_BEHIND) {
        let model = project.model();
        for f in &model.features {
            if let Some((target, latest, current)) = left_behind(model, &f.available) {
                issues.push(
                    Issue::new(
                        diagnostics::AVAILABILITY_LEFT_BEHIND,
                        Location::new(FileId::new(0), f.span),
                    )
                    .with_arg("key", f.key.clone())
                    .with_arg("version", latest.text.clone())
                    .with_arg("target", target.to_owned())
                    .with_arg("current", current.text.clone())
                    .with_arg(ENTRY_ARG, entry_arg(EntryKind::Feature, &f.key)),
                );
            }
        }
    }

    if [
        diagnostics::AVAILABLE_VERSION_AHEAD,
        diagnostics::AVAILABLE_LINE_UNDECLARED,
        diagnostics::AVAILABLE_SAME_IN_EVERY_LINE,
        diagnostics::AVAILABLE_IN_NO_LINE,
    ]
    .into_iter()
    .any(on)
    {
        placement(project.model(), &mut issues);
    }

    if on(diagnostics::BUILD_FILTER_LINE_UNDECLARED) {
        filters_before(project.model(), &mut issues);
    }

    if on(diagnostics::RELEASE_LINE_ENDED)
        && let Some(today) = project.today()
    {
        line_ended(project.model(), today, &mut issues);
    }

    if on(diagnostics::CRAWLERS_DISALLOWED) {
        crawlers_disallowed(project.model(), &mut issues);
    }

    if on(diagnostics::DESCRIPTION_TOO_LONG) {
        long_default_descriptions(project, &mut issues);
    }

    if on(diagnostics::FRONTMATTER_FIELD_REPEATED) {
        repeated_fields(project, &mut issues);
    }

    if on(diagnostics::API_OPERATION_UNREFERENCED) {
        unreferenced_operations(project, index, &mut issues);
    }

    if on(diagnostics::IMAGE_UNUSED) || on(diagnostics::IMAGE_LARGE) {
        self::images(project, index, &on, &mut issues);
    }

    if on(diagnostics::PROJECT_EXCLUDE_UNMATCHED) {
        unmatched_excludes(project, index, &mut issues);
    }

    if on(diagnostics::CHECK_SKIP_UNMATCHED) {
        unmatched_skips(project, index, &mut issues);
    }

    // An error, so it runs when only errors count too.
    type_paths(
        project.model(),
        index,
        on(diagnostics::TYPE_PATHS_UNMATCHED),
        &mut issues,
    );

    if crate::memos::MEMO_CHECKS.iter().any(|slug| on(*slug)) && crate::memos::any(project) {
        crate::memos::check_memos(project, index, &on, &mut issues);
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

/// What `[releases]` says about the specs in `ascribe.toml`: each version
/// a feature's spec or a build's filter names that its target's list can't
/// place, and each feature's entry that no output shows the version of or
/// that no output has. A filter's version is reported at the whole filter,
/// with no fix.
fn placement(model: &ContentModel, issues: &mut Vec<Issue>) {
    let at = |span: Span| Location::new(FileId::new(0), span);
    for f in &model.features {
        let placed = releases::placement_issues(model, &f.available.entries, &at, true);
        if placed.is_empty() {
            issues.extend(releases::inert_issues(model, &f.available, &at, true, None));
        }
        issues.extend(placed);
    }
    for build in &model.builds {
        if let AvailabilityMode::Filter {
            target,
            version: Some(version),
        } = &build.availability
            && let Some(list) = model.releases_of(target)
        {
            let placed = list.place(version);
            issues.extend(releases::placement_issue(
                model, target, placed, version, &at, false,
            ));
        }
    }
}

/// `build-filter-line-undeclared`: a build filtered for a version older
/// than every line its target's `[releases]` declares, which no list holds,
/// so `ascribe versions` can't tell what the build publishes. Reported at the
/// filter's version.
fn filters_before(model: &ContentModel, issues: &mut Vec<Issue>) {
    for build in &model.builds {
        if let AvailabilityMode::Filter {
            target,
            version: Some(version),
        } = &build.availability
            && let Some(list) = model.releases_of(target)
            && matches!(list.place(version), Some(Placement::Before))
        {
            issues.push(
                Issue::new(
                    diagnostics::BUILD_FILTER_LINE_UNDECLARED,
                    Location::new(FileId::new(0), version.span),
                )
                .with_arg("build", build.name.clone())
                .with_arg("target", target.clone())
                .with_arg("version", version.text.clone()),
            );
        }
    }
}

/// `release-line-ended`: a live line whose `ends` date is before `today`,
/// at its key in `[releases.<target>.ends]`.
fn line_ended(model: &ContentModel, today: Date, issues: &mut Vec<Issue>) {
    for releases in &model.releases {
        for end in releases.ends.iter().filter(|e| e.date < today) {
            issues.push(
                Issue::new(
                    diagnostics::RELEASE_LINE_ENDED,
                    Location::new(FileId::new(0), end.line.span),
                )
                .with_arg("target", releases.target.clone())
                .with_arg("line", end.line.text.clone())
                .with_arg("date", end.date.to_string()),
            );
        }
    }
}

/// `api-operation-unreferenced`: each operation of a declared spec that no
/// link names, by its id or by its method and path, at the API's `spec` in
/// `ascribe.toml`, in the spec's order. A `deprecated` one is left out, since
/// it's on its way out.
fn unreferenced_operations(
    project: &Project,
    index: &ascribe_resolve::Project,
    issues: &mut Vec<Issue>,
) {
    let model = project.model();
    for coverage in index.api_coverage() {
        let (Some(api), Some(spec)) = (model.api(&coverage.api), index.apis().spec(&coverage.api))
        else {
            continue;
        };
        let at = Location::new(FileId::new(0), api.spec_span);
        for (operation, links) in spec.operations.iter().zip(&coverage.links) {
            if *links > 0 || operation.deprecated {
                continue;
            }
            let issue = Issue::new(diagnostics::API_OPERATION_UNREFERENCED, at)
                .with_arg("method", operation.method.to_uppercase())
                .with_arg("route", operation.path.clone())
                .with_arg("path", api.spec.clone());
            issues.push(match &operation.operation_id {
                Some(id) => issue.with_arg("operation", id.clone()),
                None => issue
                    .with_variant("no-id")
                    .with_arg("operation", operation.method_and_path()),
            });
        }
    }
}

/// `frontmatter-field-repeated`: a type's own field equal to
/// `[frontmatter]`'s, key for key, at its key in `ascribe.toml`, with a fix
/// that deletes it. The type has the same field without it, in the same
/// place, so deleting it changes nothing (SPEC §7.2).
fn repeated_fields(project: &Project, issues: &mut Vec<Issue>) {
    let model = project.model();
    for ty in &model.types {
        for field in ty.own.iter().filter(|f| model.frontmatter.contains(f)) {
            let Some(place) =
                ascribe_model::own_field_place(project.model_text(), &ty.name, &field.name)
            else {
                continue;
            };
            let at = Location::new(FileId::new(0), place.key);
            let mut issue = Issue::new(diagnostics::FRONTMATTER_FIELD_REPEATED, at)
                .with_arg("type", ty.name.clone())
                .with_arg("field", field.name.clone());
            if let Some(line) = place.line {
                issue = issue.with_fix(Fix {
                    title: format!("Delete the type's `{}`", field.name),
                    file: at.file,
                    edits: vec![TextEdit::delete(line)],
                    applicability: Applicability::Safe,
                });
            }
            issues.push(issue);
        }
    }
}

/// `description-too-long` on a description field's `default`, at the value
/// in `ascribe.toml`: a page that leaves the field out, or empty, has the
/// default as its description (decision #573), so it's measured as a page's
/// own is, and reported once rather than on each such page.
fn long_default_descriptions(project: &Project, issues: &mut Vec<Issue>) {
    let model = project.model();
    for ty in &model.types {
        let Some(field) = ty.frontmatter.field_with_role(FieldRole::Description) else {
            continue;
        };
        let Some(text) = field
            .default
            .as_ref()
            .and_then(ascribe_core::yaml::Value::as_str)
            .and_then(|raw| ascribe_resolve::llms::description_text(model, raw))
        else {
            continue;
        };
        let length = text.chars().count();
        if !crate::roles::description_too_long(model, length) {
            continue;
        }
        let Some(span) =
            ascribe_model::field_default_span(project.model_text(), &ty.name, &field.name)
        else {
            continue;
        };
        issues.push(
            Issue::new(
                diagnostics::DESCRIPTION_TOO_LONG,
                Location::new(FileId::new(0), span),
            )
            .with_arg("length", length.to_string())
            .with_arg(
                "limit",
                ascribe_resolve::llms::DESCRIPTION_LIMIT.to_string(),
            ),
        );
    }
}

/// `crawlers-disallowed`: `search` or `on-request` disallowed in
/// `[crawlers]`, at the choice, when the site's pages are listed unless they
/// say otherwise. With `[listing] default = "unlisted"` nothing is listed,
/// so keeping AI search out costs nothing more.
fn crawlers_disallowed(model: &ContentModel, issues: &mut Vec<Issue>) {
    let listed = model
        .listing
        .default
        .as_ref()
        .is_none_or(|rule| rule.listing != Listing::Unlisted);
    if !listed {
        return;
    }
    for choice in &model.crawlers.purposes {
        if choice.permission != Permission::Disallow || choice.purpose == Purpose::Training {
            continue;
        }
        let mut issue = Issue::new(
            diagnostics::CRAWLERS_DISALLOWED,
            Location::new(FileId::new(0), choice.span),
        )
        .with_arg("purpose", choice.purpose.name());
        if choice.purpose == Purpose::OnRequest {
            issue = issue.with_variant("on-request");
        }
        issues.push(issue);
    }
}

/// `image-unused` and `image-large`, for each image file under the content
/// root: files whose extension is an image's, outside folders whose names
/// start with `.`, nested projects' folders, and the output directory, as
/// the sources are found. Unused images are grouped by [`unused_folders`].
fn images(
    project: &Project,
    index: &ascribe_resolve::Project,
    on: &dyn Fn(DiagnosticSlug) -> bool,
    issues: &mut Vec<Issue>,
) {
    let checks = &project.model().checks;
    let layout = project.layout();
    let listed = project.images_or(|| {
        let root = &layout.content_root;
        project
            .file_system()
            .files_in(root)
            .into_iter()
            .filter_map(|path| {
                let content = path.relative_to(root)?;
                listed_image(project, index, &path, &content).then_some((path, content))
            })
            .collect()
    });
    let limit = checks
        .limit(diagnostics::IMAGE_LARGE)
        .unwrap_or(IMAGE_LIMIT);
    // An image raw HTML shows or a frontmatter field names is used too.
    let mentioned: HashSet<RelPath> = if listed.is_empty() || !on(diagnostics::IMAGE_UNUSED) {
        HashSet::new()
    } else {
        index.files().flat_map(|f| f.mentioned_paths()).collect()
    };
    let unused: Vec<bool> = listed
        .iter()
        .map(|(_, content)| {
            on(diagnostics::IMAGE_UNUSED)
                && index.asset_users(content).is_empty()
                && !mentioned.contains(content)
        })
        .collect();
    let folders = unused_folders(project.model(), listed, &unused);
    let at = |i: usize| Location::new(image_id(i), Span::new(0, 0));
    for (i, (path, content)) in listed.iter().enumerate() {
        let shown = path.to_string();
        let entry = entry_arg(EntryKind::Image, content.as_str());
        match folders.get(&i) {
            // The folder's first image reports the folder, and lists the
            // others; they report nothing of their own.
            Some(UnusedIn::Folder(folder, others)) => {
                let shown_folder = layout
                    .content_root
                    .join(folder.as_str())
                    .map_or_else(|_| folder.to_string(), |f| f.to_string());
                let mut issue = Issue::new(diagnostics::IMAGE_UNUSED, at(i))
                    .with_variant("folder")
                    .with_arg("folder", shown_folder)
                    .with_arg("count", (others.len() + 1).to_string());
                for &other in others {
                    issue = issue.with_related(at(other), "not shown or linked to either");
                }
                issues.push(issue);
            }
            Some(UnusedIn::Grouped) => {}
            None if unused.get(i).copied().unwrap_or(false) => {
                issues.push(
                    Issue::new(diagnostics::IMAGE_UNUSED, at(i))
                        .with_arg("path", shown.clone())
                        .with_arg(ENTRY_ARG, entry.clone()),
                );
            }
            None => {}
        }
        if on(diagnostics::IMAGE_LARGE)
            && let Some(size) = project.file_system().size(path)
            && size > limit
        {
            issues.push(
                Issue::new(diagnostics::IMAGE_LARGE, at(i))
                    .with_arg("path", shown)
                    .with_arg("size", size_text(size))
                    .with_arg("limit", size_text(limit))
                    .with_arg(ENTRY_ARG, entry),
            );
        }
    }
}

/// How an unused image is reported when a folder reports it.
enum UnusedIn {
    /// It's the first image of a folder every image of which is unused: it
    /// reports the folder (its path from the content root) and lists the
    /// folder's other unused images, by their place in the list.
    Folder(RelPath, Vec<usize>),
    /// Its folder's first image reports it.
    Grouped,
}

/// The unused images a folder reports, by their place in `listed`: those in
/// a folder under the content root every image of which, in it or in a
/// folder inside it, is unused, reported by the outermost such folder when
/// it has two or more to report. An image `[[intended]]` acknowledges is
/// left to report itself, so the acknowledgement still covers it; it
/// counts as unused, so it doesn't keep its folder from reporting the rest.
fn unused_folders(
    model: &ContentModel,
    listed: &[(RelPath, RelPath)],
    unused: &[bool],
) -> HashMap<usize, UnusedIn> {
    let acknowledged: HashSet<&str> = model
        .intended
        .iter()
        .filter(|i| i.check == diagnostics::IMAGE_UNUSED && i.kind == EntryKind::Image)
        .map(|i| i.name.as_str())
        .collect();
    // Each folder's images, and whether all of them are unused.
    let mut all_unused: HashMap<RelPath, bool> = HashMap::new();
    for (i, (_, content)) in listed.iter().enumerate() {
        let is_unused = unused.get(i).copied().unwrap_or(false);
        let mut folder = content.parent();
        while let Some(f) = folder.filter(|f| !f.is_root()) {
            let next = f.parent();
            let all = all_unused.entry(f).or_insert(true);
            *all = *all && is_unused;
            folder = next;
        }
    }
    let mut groups: BTreeMap<RelPath, Vec<usize>> = BTreeMap::new();
    for (i, (_, content)) in listed.iter().enumerate() {
        if !unused.get(i).copied().unwrap_or(false) || acknowledged.contains(content.as_str()) {
            continue;
        }
        let mut outermost = None;
        let mut folder = content.parent();
        while let Some(f) = folder.filter(|f| !f.is_root()) {
            if all_unused.get(&f).copied().unwrap_or(false) {
                outermost = Some(f.clone());
            }
            folder = f.parent();
        }
        if let Some(f) = outermost {
            groups.entry(f).or_default().push(i);
        }
    }
    let mut out = HashMap::new();
    for (folder, images) in groups {
        let [first, rest @ ..] = images.as_slice() else {
            continue;
        };
        if rest.is_empty() {
            continue;
        }
        for &other in rest {
            out.insert(other, UnusedIn::Grouped);
        }
        out.insert(*first, UnusedIn::Folder(folder, rest.to_vec()));
    }
    out
}

/// The latest version a feature's spec names, with its target and that
/// target's current line, when every target in it names one and none is
/// later than its target's current line: the feature is about releases that
/// have shipped. A target with no version, such as a versionless one, or
/// with no lines in `[releases]`, keeps it current.
fn left_behind<'s>(
    model: &'s ContentModel,
    spec: &'s AvailabilitySpec,
) -> Option<(&'s str, &'s Version, &'s Version)> {
    let mut latest: Option<(&str, &Version, &Version)> = None;
    for entry in &spec.entries {
        let version = match &entry.detail {
            Detail::Version(v)
            | Detail::State {
                version: Some(v), ..
            } => v,
            Detail::History(steps) => &steps.last()?.version,
            Detail::None | Detail::State { version: None, .. } => return None,
        };
        let target = entry.target.text.as_str();
        let current = model.releases_of(target)?.current()?;
        if version.compare(current) == Ordering::Greater && !in_line(current, version) {
            return None;
        }
        if latest.is_none_or(|(_, l, _)| version.compare(l) == Ordering::Greater) {
            latest = Some((target, version, current));
        }
    }
    latest
}

/// Whether the image checks look at the file at `content`, a path from the
/// content root: one that's there, whose extension is an image's, outside
/// folders whose names start with `.`, nested projects' folders, and the
/// output directory. `ascribe refs` takes it as a target.
pub fn image_file(project: &Project, index: &ascribe_resolve::Project, content: &RelPath) -> bool {
    let Ok(path) = project.content_root().join(content.as_str()) else {
        return false;
    };
    listed_image(project, index, &path, content)
        && project.file_system().probe(&path) == ascribe_resolve::Probe::File
}

/// Whether the file at `path`, `content` from the content root, is one the
/// image checks list, when it's there.
fn listed_image(
    project: &Project,
    index: &ascribe_resolve::Project,
    path: &RelPath,
    content: &RelPath,
) -> bool {
    let layout = project.layout();
    is_image(path)
        && !content.segments().any(|s| s.starts_with('.'))
        && !project.model().is_excluded(content.as_str())
        && !index
            .nested_projects()
            .iter()
            .any(|n| content.starts_with(n))
        && (layout.output_dir.is_root() || !path.starts_with(&layout.output_dir))
}

/// `project-exclude-unmatched`: a pattern in `[project] exclude` that
/// matches none of the files that would be sources without it, reported at
/// the pattern. The content root is listed again only when there's a
/// pattern to match.
fn unmatched_excludes(
    project: &Project,
    index: &ascribe_resolve::Project,
    issues: &mut Vec<Issue>,
) {
    let exclude = &project.model().project.exclude;
    if exclude.is_empty() {
        return;
    }
    let found = project.file_system().sources();
    let nested = index.nested_projects();
    let candidates: Vec<&RelPath> = found
        .paths
        .iter()
        .filter(|path| !ascribe_resolve::in_nested_project(path, nested))
        .collect();
    for excluded in exclude {
        if candidates
            .iter()
            .any(|path| excluded.pattern.matches(path.as_str()))
        {
            continue;
        }
        let issue = Issue::new(
            diagnostics::PROJECT_EXCLUDE_UNMATCHED,
            Location::new(FileId::new(0), excluded.span),
        )
        .with_arg("pattern", excluded.written.clone());
        let written = &excluded.written;
        // A pattern through a folder the content root leaves out by itself,
        // `node_modules` or one whose name starts with `.`, may name `.md`
        // files, but none that would be sources: say they're left out
        // already.
        let skipped = written
            .split('/')
            .any(|s| s != "." && ascribe_resolve::is_skipped_name(s));
        // A bare folder name matches only a file of that name: say how to
        // name what's in it.
        let folder = !written.contains(['*', '?', '{', '[', '/']) && !written.ends_with(".md");
        issues.push(if skipped {
            issue.with_variant("skipped")
        } else if folder {
            issue.with_variant("folder")
        } else {
            issue
        });
    }
}

/// `check-skip-unmatched`: a pattern in a check's `skip` that matches no
/// file a check reports at, a source file or an image file under the content
/// root, reported at the pattern. The image files are listed only for a
/// pattern that matches no source file.
fn unmatched_skips(project: &Project, index: &ascribe_resolve::Project, issues: &mut Vec<Issue>) {
    let checks = &project.model().checks;
    if !checks.any_skip() {
        return;
    }
    let nested = index.nested_projects();
    let found = project.file_system().sources();
    let sources: Vec<&RelPath> = found
        .paths
        .iter()
        .filter(|path| !ascribe_resolve::in_nested_project(path, nested))
        .collect();
    let mut images: Option<Vec<RelPath>> = None;
    for setting in &checks.settings {
        for skip in &setting.skip {
            let matches = |path: &RelPath| skip.pattern.matches(path.as_str());
            if sources.iter().any(|path| matches(path)) {
                continue;
            }
            let images = images.get_or_insert_with(|| {
                let root = &project.layout().content_root;
                project
                    .file_system()
                    .files_in(root)
                    .into_iter()
                    .filter_map(|path| {
                        let content = path.relative_to(root)?;
                        listed_image(project, index, &path, &content).then_some(content)
                    })
                    .collect()
            });
            if images.iter().any(matches) {
                continue;
            }
            let written = &skip.written;
            let issue = Issue::new(
                diagnostics::CHECK_SKIP_UNMATCHED,
                Location::new(FileId::new(0), skip.span),
            )
            .with_arg("pattern", written.clone())
            .with_arg("check", setting.slug.as_str());
            // A bare folder name matches only a file of that name: say how to
            // name what's in it.
            let folder = !written.contains(['*', '?', '{', '[', '/', '.']);
            issues.push(if folder {
                issue.with_variant("folder")
            } else {
                issue
            });
        }
    }
}

/// The checks of the types' `paths` (SPEC §7.2): `type-paths-overlap`, a
/// page that names no type and that the `paths` of two types match,
/// reported once for each two types, at the second's pattern that matches,
/// naming the first page; and, with `unmatched`, `type-paths-unmatched`, a
/// pattern that matches no page, at the pattern.
fn type_paths(
    model: &ContentModel,
    index: &ascribe_resolve::Project,
    unmatched: bool,
    issues: &mut Vec<Issue>,
) {
    if model.types.iter().all(|t| t.paths.is_empty()) {
        return;
    }
    let at = |span| Location::new(FileId::new(0), span);
    let matching = |ty: &ContentType, path: &str| {
        ty.paths
            .iter()
            .find(|p| p.pattern.matches(path))
            .map(|p| p.span)
    };
    let mut reported: Vec<(&str, &str)> = Vec::new();
    for page in index.pages() {
        let path = page.path.as_str();
        let TypeMatch::Overlap(first, second) = model.type_of(path, page.frontmatter.as_ref())
        else {
            continue;
        };
        if reported.contains(&(first.name.as_str(), second.name.as_str())) {
            continue;
        }
        reported.push((first.name.as_str(), second.name.as_str()));
        let (Some(here), Some(there)) = (matching(second, path), matching(first, path)) else {
            continue;
        };
        issues.push(
            Issue::new(diagnostics::TYPE_PATHS_OVERLAP, at(here))
                .with_arg("page", path.to_owned())
                .with_arg("first", first.name.clone())
                .with_arg("second", second.name.clone())
                .with_related(
                    at(there),
                    format!("the pattern of `{}` that matches it", first.name),
                ),
        );
    }
    if !unmatched {
        return;
    }
    for ty in &model.types {
        for written in &ty.paths {
            if !index
                .pages()
                .any(|page| written.pattern.matches(page.path.as_str()))
            {
                issues.push(
                    Issue::new(diagnostics::TYPE_PATHS_UNMATCHED, at(written.span))
                        .with_arg("pattern", written.written.clone())
                        .with_arg("type", ty.name.clone()),
                );
            }
        }
    }
}

/// Whether a path's extension is an image's.
fn is_image(path: &RelPath) -> bool {
    path.extension()
        .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// A size as people read it: `820 B`, `164 KB`, `1.2 MB`, with a kilobyte of
/// 1,000 bytes, as `[checks]` reads one.
pub fn size_text(bytes: u64) -> String {
    // Sizes are shown to one decimal place at most, so the conversion loses
    // nothing anyone reads.
    #[allow(clippy::cast_precision_loss)]
    let value = bytes as f64;
    if bytes < 1_000 {
        format!("{bytes} B")
    } else if bytes < 1_000_000 {
        format!("{} KB", trimmed(value / 1_000.0))
    } else {
        format!("{} MB", trimmed(value / 1_000_000.0))
    }
}

/// A number to one decimal place, without a trailing `.0`.
fn trimmed(value: f64) -> String {
    let text = format!("{value:.1}");
    text.strip_suffix(".0").unwrap_or(&text).to_owned()
}

/// `page-orphan`, `title-duplicate`, and `description-duplicate` for one build, from every page it
/// publishes, in path order, and with `errors_only` only those `[checks]`
/// raises to an error. Issues are located with the index's file ids.
pub(crate) fn for_build(
    index: &ascribe_resolve::Project,
    checks: &Checks,
    resolved: &[&ResolvedPage],
    errors_only: bool,
) -> Vec<Found> {
    let mut found = Vec::new();
    if runs(checks, diagnostics::PAGE_ORPHAN, errors_only) {
        orphans(index, resolved, &mut found);
    }
    if runs(checks, diagnostics::TITLE_DUPLICATE, errors_only) {
        duplicate_titles(index, resolved, &mut found);
    }
    if runs(checks, diagnostics::DESCRIPTION_DUPLICATE, errors_only) {
        duplicate_descriptions(index, resolved, &mut found);
    }
    found
}

/// The pages no other page of the build links to or includes, other than
/// index pages and a build's only page, each saying what reaches it: the
/// sidebar, or nothing but its address for one that's `unlisted`.
fn orphans(index: &ascribe_resolve::Project, resolved: &[&ResolvedPage], out: &mut Vec<Found>) {
    // A build's only page has no other page to be linked from.
    if resolved.len() < 2 {
        return;
    }
    let mut reached: BTreeSet<&RelPath> = BTreeSet::new();
    for page in resolved {
        page.visit(&mut |block| {
            if block.file != page.file
                && let Some(path) = index.path_of(block.file)
            {
                reached.insert(path);
            }
            for link in &block.links {
                if let LinkTarget::Page { page: target, .. } = &link.target
                    && target != &page.path
                {
                    reached.insert(target);
                }
            }
        });
    }
    for page in resolved {
        if reached.contains(&page.path) || page.path.file_name() == Some("index.md") {
            continue;
        }
        let Some(file) = index.file(&page.path) else {
            continue;
        };
        let span = title_span(file);
        let issue = Issue::new(diagnostics::PAGE_ORPHAN, Location::new(page.file, span));
        // An unlisted page is in no sidebar either (SPEC §7.8).
        let issue = if page.listing == Listing::Unlisted {
            issue.with_variant("unlisted")
        } else {
            issue
        };
        out.push(Found {
            issue,
            cause: (page.file, span, Arc::from([])),
        });
    }
}

/// The pages of the build that share a title, ignoring case and runs of
/// spaces: each is reported at its own title, naming the others.
fn duplicate_titles(
    index: &ascribe_resolve::Project,
    resolved: &[&ResolvedPage],
    out: &mut Vec<Found>,
) {
    let titled = resolved.iter().filter_map(|page| {
        let title = page.title.clone()?;
        Some((*page, title, title_span(index.file(&page.path)?)))
    });
    duplicates(
        diagnostics::TITLE_DUPLICATE,
        "a page with the same title",
        titled.collect(),
        out,
    );
}

/// The pages of the build that share a description, ignoring case and runs
/// of spaces: each is reported at its own description, naming the others.
/// A description is the field the page's type marks `role =
/// "description"`, as its line in `llms.txt` has it, when the page writes
/// it rather than leaving it to the field's default.
fn duplicate_descriptions(
    index: &ascribe_resolve::Project,
    resolved: &[&ResolvedPage],
    out: &mut Vec<Found>,
) {
    let model = index.model();
    let described = resolved.iter().filter_map(|page| {
        let text = ascribe_resolve::llms::description(model, page)?;
        let field =
            ascribe_resolve::llms::description_field(model, &page.path, page.frontmatter.as_ref())?;
        // The pages that leave the field to its default share it by design:
        // only a description a page writes is its own to change.
        page.frontmatter
            .as_ref()?
            .get(field.name.as_str())
            .and_then(ascribe_resolve::llms::own_description)?;
        let span = field_span(index.file(&page.path)?, &field.name)?;
        Some((*page, text, span))
    });
    duplicates(
        diagnostics::DESCRIPTION_DUPLICATE,
        "a page with the same description",
        described.collect(),
        out,
    );
}

/// Each group of `pages` whose text is the same, ignoring case and runs of
/// spaces: each page is reported as `slug` at its span, with `title` its
/// text and `others` the other pages' paths, and the others related to it
/// as `related`.
fn duplicates(
    slug: DiagnosticSlug,
    related: &'static str,
    pages: Vec<(&ResolvedPage, String, Span)>,
    out: &mut Vec<Found>,
) {
    let mut by_text: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, (_, text, _)) in pages.iter().enumerate() {
        let key = text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if !key.is_empty() {
            by_text.entry(key).or_default().push(i);
        }
    }
    let mut groups: Vec<Vec<usize>> = by_text.into_values().filter(|g| g.len() > 1).collect();
    groups.sort();
    for group in groups {
        let shared: Vec<&(&ResolvedPage, String, Span)> =
            group.iter().filter_map(|&i| pages.get(i)).collect();
        for (page, text, span) in &shared {
            let others: Vec<&&(&ResolvedPage, String, Span)> = shared
                .iter()
                .filter(|(p, _, _)| p.path != page.path)
                .collect();
            let named = others
                .iter()
                .map(|(p, _, _)| format!("`{}`", p.path))
                .collect::<Vec<_>>()
                .join(", ");
            let mut issue = Issue::new(slug, Location::new(page.file, *span))
                .with_arg("title", text.clone())
                .with_arg("others", named);
            for (other, _, other_span) in others {
                issue = issue.with_related(Location::new(other.file, *other_span), related);
            }
            out.push(Found {
                issue,
                cause: (page.file, *span, Arc::from([])),
            });
        }
    }
}

/// Where a frontmatter field's value is, when the page writes it.
fn field_span(file: &FileIndex, name: &str) -> Option<Span> {
    let source: &str = &file.source;
    let fm = file.document.frontmatter.as_ref()?;
    let text = source.get(fm.content.range())?;
    Some(YamlIndex::build(text, fm.content.start()).get(name)?.value)
}

/// Where a page's title is: its frontmatter `title` value, or the file's
/// first line when that can't be found.
pub(crate) fn title_span(file: &FileIndex) -> Span {
    field_span(file, "title").unwrap_or_else(|| first_line(&file.source))
}

/// A file's first line, without its line break.
fn first_line(text: &str) -> Span {
    let end = text.find(['\n', '\r']).unwrap_or(text.len());
    Span::new(0, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_people_write_them() {
        assert_eq!(size_text(820), "820 B");
        assert_eq!(size_text(164_060), "164.1 KB");
        assert_eq!(size_text(500_000), "500 KB");
        assert_eq!(size_text(1_260_000), "1.3 MB");
    }

    #[test]
    fn the_registry_states_the_default_limit() {
        let entry = crate::Registry::global()
            .get(diagnostics::IMAGE_LARGE)
            .and_then(|e| e.fix.clone())
            .unwrap_or_default();
        assert!(
            entry.contains(&format!("The limit is {}", size_text(IMAGE_LIMIT))),
            "image-large's fix names the default limit, {}",
            size_text(IMAGE_LIMIT)
        );
    }
}
