//! What a file refers to: `@include` targets, `@snippet` addresses, link
//! destinations, and image sources (SPEC §4.2, §4.8, §5.2, §5.3).
//!
//! Every rule about what a reference names, and whether it's there, lives in
//! `ascribe_resolve::references`: the same code the source index runs, so
//! `ascribe check` and the source index can't disagree. That covers phrase
//! substitution in destinations, the boundary and exact-case rules for
//! local files, routes, and where a diagnostic points.
//! This module runs those rules on each reference of a file, and adds
//! the image checks that need the content model.

use ascribe_core::RelPath;
use ascribe_core::{Issue, Location, Span, diagnostics};
use ascribe_model::examples::shown_text;
use ascribe_model::pictures::record_path;
use ascribe_model::short_commit;
use ascribe_resolve::openapi::operation_issue;
use ascribe_resolve::pictures::{PictureState, picture};
use ascribe_resolve::{
    ExampleStatus, RefKind, Resolution, SnippetUse, destination_phrases, destination_span, example,
    include_fixes, include_issue, include_target, offer_closest, reference_issue, reference_target,
    resolve_reference, resolve_snippet, snippet_issues, sourced_link_issue,
};
use ascribe_syntax::{DirectiveLine, Image, Inline, InlineKind, Link, LinkForm, Phrase};

use super::attrs::{Owner, required_missing};
use super::{Ctx, with_fragment_cause};
use crate::Project;

impl Ctx<'_> {
    /// `@include: path#id` (SPEC §4.2): the target must be a source file of
    /// the project. Whether the id exists is a page-level check.
    pub(super) fn check_include(&mut self, primary: &str, span: Span) {
        let include = include_target(primary, &self.file.path);
        let at = self.location(span);
        let Some(mut issue) =
            include_issue(&include.written, include.target.as_ref(), self.project, at)
        else {
            return;
        };
        if issue.variant != Some("not-source")
            && let Some(target) = &include.target
        {
            issue.fixes =
                include_fixes(&include.written, target, &self.file.path, self.project, at);
        }
        self.report(issue);
    }

    /// A `@snippet`'s address names a file of a source, and a region of it
    /// whose tags are sound (SPEC §4.8).
    pub(super) fn check_snippet(&mut self, line: &DirectiveLine) {
        let snippet = SnippetUse::of(line);
        let project = self.project;
        let issues = snippet_issues(
            &snippet,
            self.model,
            project.file_system(),
            project.code_files(),
            self.id,
        );
        if issues.is_empty() {
            self.check_example(&snippet);
        }
        for issue in issues {
            self.report(not_at_pin(issue, &snippet, project));
        }
    }

    /// A snippet of a file that's a tested example: its observation is
    /// current, or the snippet says why the page has no tested line.
    fn check_example(&mut self, snippet: &SnippetUse) {
        let (Some(primary), Some(Ok(address))) = (snippet.primary, &snippet.address) else {
            return;
        };
        let checks = &self.model.checks;
        if checks.is_off(diagnostics::EXAMPLE_STALE)
            && checks.is_off(diagnostics::EXAMPLE_UNOBSERVED)
        {
            return;
        }
        let project = self.project;
        let (fs, code) = (project.file_system(), project.code_files());
        let Some(source) = self.model.source(&address.source) else {
            return;
        };
        let Ok(resolved) = resolve_snippet(snippet, address, self.model, fs, code) else {
            return;
        };
        let Some(file) = code.by_id(resolved.file) else {
            return;
        };
        let Some(found) = example(source, &address.path, &file.text, fs, code) else {
            return;
        };
        let slug = match found.status {
            ExampleStatus::Current => return,
            ExampleStatus::Stale => diagnostics::EXAMPLE_STALE,
            ExampleStatus::Unobserved => diagnostics::EXAMPLE_UNOBSERVED,
        };
        let issue = Issue::new(slug, self.location(primary))
            .with_arg("path", address.file())
            .with_arg("folder", found.folder.to_string());
        // The test runs in the other repository, and its observation arrives
        // with the next update.
        let issue = if found.remote {
            issue
                .with_variant("other-repository")
                .with_arg("source", address.source.clone())
        } else if let Some(from) = found.changed_from.first() {
            // A saved output whose own text is as recorded, made from a
            // file that changed since.
            issue
                .with_variant("made-from")
                .with_arg("from", from.clone())
        } else {
            issue
        };
        self.report(issue);
    }

    /// An `@operation`'s link (SPEC §4.13), checked as a link is (SPEC
    /// §5.2), which must name an operation of a declared API: a link to a
    /// declared spec with a fragment.
    pub(super) fn check_operation(&mut self, primary: &str, span: Span) {
        let path = &self.file.path;
        let target = reference_target(RefKind::Link, primary, &[], path, self.model);
        let resolution = resolve_reference(
            RefKind::Link,
            &target,
            path,
            self.model,
            self.project,
            self.project.file_system(),
            self.project.layout(),
        );
        let at = Location::new(self.id, span);
        if let Some(mut issue) = reference_issue(
            RefKind::Link,
            &target,
            primary,
            &resolution,
            path,
            at,
            Some(span),
        ) {
            if issue.slug == diagnostics::LINK_TARGET_MISSING {
                offer_closest(
                    &mut issue,
                    self.project.index(),
                    path,
                    &target,
                    &resolution,
                    self.id,
                    Some(span),
                );
            }
            self.report(issue);
            return;
        }
        if matches!(resolution, Resolution::Operation { .. }) {
            if let Some(issue) = operation_issue(
                self.project.index(),
                path,
                &target,
                &resolution,
                at,
                Some(span),
            ) {
                self.report(issue);
            }
            return;
        }
        let issue = Issue::new(diagnostics::OPERATION_LINK_NOT_OPERATION, at)
            .with_arg("link", primary.to_owned());
        self.report(issue);
    }

    /// A link's destination (SPEC §5.2): a file that exists, a page and not
    /// a fragment, and not a route.
    pub(super) fn check_link(&mut self, span: Span, link: &Link) {
        self.check_reference(Reference {
            kind: RefKind::Link,
            span,
            form: link.form,
            destination: &link.destination,
            phrases: &link.destination_phrases,
            label: link.label,
            children: &link.children,
            alt: None,
            in_table: false,
        });
    }

    /// The links in a `@table`'s Markdown cells (SPEC §4.14), checked as
    /// links in prose are, from this file, at the directive line `span`:
    /// they're written in the data file, not here.
    pub(super) fn check_table_links(&mut self, span: Span, links: &[Inline]) {
        for inline in links {
            let InlineKind::Link(link) = &inline.kind else {
                continue;
            };
            self.check_reference(Reference {
                kind: RefKind::Link,
                span,
                form: link.form,
                destination: &link.destination,
                phrases: &link.destination_phrases,
                label: None,
                children: &link.children,
                alt: None,
                in_table: true,
            });
        }
    }

    /// An image: the source exists, it has alt text, and its attributes
    /// match the model's (SPEC §5.3).
    pub(super) fn check_image(&mut self, span: Span, image: &Image) {
        if image.children.is_empty() && self.source_str(image.alt).trim().is_empty() {
            let issue = Issue::new(diagnostics::IMAGE_ALT_MISSING, self.location(span));
            self.report(issue);
        }

        let declared = self.model.image_attributes.clone();
        if let Some(attributes) = &image.attributes {
            self.check_block(&attributes.block, &declared, Owner::Image);
        }
        for missing in required_missing(&declared, image.attributes.as_ref().map(|a| &a.block)) {
            let issue = Issue::new(diagnostics::IMAGE_ATTRIBUTE_MISSING, self.location(span))
                .with_arg("key", missing.key.clone());
            self.report(issue);
        }

        self.check_reference(Reference {
            kind: RefKind::Image,
            span,
            form: image.form,
            destination: &image.destination,
            phrases: &image.destination_phrases,
            label: image.label,
            children: &image.children,
            alt: Some(image.alt),
            in_table: false,
        });
    }

    /// Runs the shared reference rules on one link or image.
    fn check_reference(&mut self, r: Reference<'_>) {
        // A reference form's phrases are its definition's.
        let phrases = destination_phrases(
            self.source(),
            r.form,
            r.phrases,
            r.label,
            r.children,
            r.alt,
            r.destination,
            &self.definitions,
        );
        let target = reference_target(r.kind, r.destination, phrases, &self.file.path, self.model);
        let resolution = resolve_reference(
            r.kind,
            &target,
            &self.file.path,
            self.model,
            self.project,
            self.project.file_system(),
            self.project.layout(),
        );
        let at = Location::new(self.id, r.span);
        // A table's link is in its data file, so only its directive is here.
        let destination_at = if r.in_table {
            None
        } else {
            destination_span(
                self.source(),
                r.span,
                r.form,
                r.children,
                r.alt,
                r.destination,
            )
        };
        if let Some(mut issue) = reference_issue(
            r.kind,
            &target,
            r.destination,
            &resolution,
            &self.file.path,
            at,
            destination_at,
        ) {
            // A broken link is offered the targets `ascribe link` lists as
            // closest, and its message names one that clearly wins. Looking
            // for them takes the source index, so it's only made for a link
            // that's broken.
            let broken = [
                diagnostics::LINK_TARGET_MISSING,
                diagnostics::LINK_TO_FRAGMENT,
            ];
            if broken.contains(&issue.slug) {
                offer_closest(
                    &mut issue,
                    self.project.index(),
                    &self.file.path,
                    &target,
                    &resolution,
                    self.id,
                    destination_at,
                );
            }
            // A link to a fragment says why the file is one, since a writer
            // who links it often meant a page (SPEC §2.2).
            if issue.slug == diagnostics::LINK_TO_FRAGMENT
                && let Resolution::Source { target, .. } = &resolution
                && let Some(cause) = self.model.fragment_cause(target.as_str())
            {
                issue = with_fragment_cause(issue, cause);
            }
            self.report(issue);
        }
        // A file through a source (SPEC §5.2): whether it's there, and has
        // the heading, is read from the file system here.
        if let Resolution::Sourced { source, path, id } = &resolution
            && let Some(issue) = sourced_link_issue(
                source,
                path,
                id.as_deref(),
                self.model,
                self.project.file_system(),
                Location::new(self.id, destination_at.unwrap_or(r.span)),
            )
        {
            self.report(issue);
        }
        if r.kind == RefKind::Image
            && let Resolution::Asset { path, .. } = &resolution
        {
            self.check_picture(path, at);
        }
        // Whether the spec has the operation takes the specs the source
        // index read, so it's only asked of a link to one.
        if matches!(resolution, Resolution::Operation { .. })
            && let Some(issue) = operation_issue(
                self.project.index(),
                &self.file.path,
                &target,
                &resolution,
                at,
                destination_at,
            )
        {
            self.report(issue);
        }
    }

    /// An image with a record beside it (`<image>.taken.toml`): the record
    /// can be read, and says the picture is current (decision #1423).
    fn check_picture(&mut self, image: &RelPath, at: Location) {
        let checks = &self.model.checks;
        if checks.is_off(diagnostics::IMAGE_STALE)
            && checks.is_off(diagnostics::IMAGE_RECORD_INVALID)
        {
            return;
        }
        let project = self.project;
        let fs = project.file_system();
        let Some(found) = picture(&project.layout().project_path(image), self.model, fs) else {
            return;
        };
        let comparison = match found.state {
            PictureState::Unreadable(detail) => {
                let issue = Issue::new(diagnostics::IMAGE_RECORD_INVALID, at)
                    .with_arg("record", record_path(image.as_str()))
                    .with_arg("path", image.to_string())
                    .with_arg("detail", detail);
                self.report(issue);
                return;
            }
            PictureState::Read(comparison) => comparison,
        };
        let allowed = checks
            .limit(diagnostics::IMAGE_STALE)
            .or_else(|| crate::levels::default_limit(diagnostics::IMAGE_STALE))
            .unwrap_or(0);
        let issue = Issue::new(diagnostics::IMAGE_STALE, at).with_arg("path", image.to_string());
        let (issue, variant) = if comparison.image_changed {
            (issue, None)
        } else if let Some(file) = comparison.changed_files.first() {
            (issue.with_arg("file", file.clone()), Some("files"))
        } else if let Some(behind) = comparison
            .releases
            .iter()
            .find(|b| u64::try_from(b.lines).unwrap_or(u64::MAX) > allowed)
        {
            let lines = if behind.lines == 1 {
                "1 line".to_owned()
            } else {
                format!("{} lines", behind.lines)
            };
            let issue = issue
                .with_arg("target", behind.target.clone())
                .with_arg("line", behind.line.clone())
                .with_arg("current", behind.current.clone())
                .with_arg("behind", lines);
            (issue, Some("release"))
        } else {
            return;
        };
        let issue = match (variant, &comparison.command) {
            (None, None) => issue,
            (None, Some(command)) => issue
                .with_variant("command")
                .with_arg("command", shown_text(command)),
            (Some("files"), None) => issue.with_variant("files"),
            (Some("files"), Some(command)) => issue
                .with_variant("files-command")
                .with_arg("command", shown_text(command)),
            (Some(_), None) => issue.with_variant("release"),
            (Some(_), Some(command)) => issue
                .with_variant("release-command")
                .with_arg("command", shown_text(command)),
        };
        self.report(issue);
    }

    /// The code blocks marked as examples of an operation's request or
    /// response: their links, checked as links are, and their code against
    /// the bodies' schemas. The source index holds this file's text too, so
    /// only its file ids need to become this project's.
    pub(super) fn check_marked_examples(&mut self) {
        let index = self.project.index();
        for mut issue in index.example_problems(&self.file.path) {
            issue.location.file = self.id;
            for fix in &mut issue.fixes {
                fix.file = self.id;
            }
            self.report(issue);
        }
    }

    fn source_str(&self, span: Span) -> &str {
        self.source().get(span.range()).unwrap_or_default()
    }
}

/// A link or image, as the shared rules need it.
struct Reference<'a> {
    kind: RefKind,
    span: Span,
    form: LinkForm,
    destination: &'a str,
    phrases: &'a [Phrase],
    label: Option<Span>,
    children: &'a [Inline],
    alt: Option<Span>,
    /// Whether it's in a `@table`'s Markdown cell, read from a data file.
    in_table: bool,
}

/// A file a snippet names that has no copy, when `ascribe sources` found it
/// isn't in the repository at the pin (SPEC §7.4): `fetch` can't copy it, so
/// the issue says so instead.
fn not_at_pin(issue: Issue, snippet: &SnippetUse, project: &Project) -> Issue {
    if issue.slug != diagnostics::SNIPPET_FILE_MISSING || issue.variant != Some("no-copy") {
        return issue;
    }
    let Some(Ok(address)) = &snippet.address else {
        return issue;
    };
    match project.pin(&address.source) {
        Some(pin) if pin.missing.contains(&address.path) => issue
            .with_variant("not-at-pin")
            .with_arg("commit", short_commit(&pin.commit).to_owned()),
        _ => issue,
    }
}
