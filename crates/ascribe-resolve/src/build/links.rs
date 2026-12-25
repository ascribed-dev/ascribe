//! Links (SPEC §5.2, §9.2 step 6): resolving each file-path link from its
//! source id to the target heading's page id, filling empty link text from
//! the target's title, and computing each link's route.
//!
//! What a destination names comes from the source index
//! ([`crate::Resolution`], which is `ascribe_resolve::references`, the same
//! rules `ascribe check` runs). This pass adds what only a build knows: which
//! pages the build publishes, and what a heading's page id is there. It
//! records the links whose target a build removes (`link-id-removed`,
//! `link-page-dropped`) for the page-level checks to report, and carries the
//! assets the
//! surviving content references.

use std::sync::Arc;

use ascribe_core::{Builtin, Issue, Location, RelPath, Span, diagnostics};
use ascribe_model::{Build, Segment};
use ascribe_syntax::{BlockKind, DirectiveLine, Inline, InlineKind, PrimaryValue};

use super::BuildResolver;
use super::inlines::{find_mut, own_lists_mut, own_ranges};
use super::lines::Landing;
use super::tree::{
    DropReason, EmbeddedOperation, LinkTarget, ResolvedBlock, ResolvedKind, ResolvedLink,
    ResolvedPage,
};
use crate::expand::PageProblem;
use crate::index::{FileIndex, RefKind, Reference, Target};
use crate::project::{PageAsset, Resolution};
use crate::references::{operation_target, reference_target};

/// Resolves every link and image of a page, and collects its assets.
pub(crate) fn resolve(resolver: &BuildResolver<'_>, page: &mut ResolvedPage) {
    let mut cx = Links {
        resolver,
        page_path: page.path.clone(),
        assets: Vec::new(),
        problems: Vec::new(),
    };
    cx.blocks(&mut page.blocks);
    page.assets = cx.assets;
    page.problems.extend(cx.problems);
}

struct Links<'a, 'p> {
    resolver: &'a BuildResolver<'p>,
    /// The page being resolved.
    page_path: RelPath,
    assets: Vec<PageAsset>,
    problems: Vec<PageProblem>,
}

impl<'p> Links<'_, 'p> {
    fn blocks(&mut self, blocks: &mut [ResolvedBlock]) {
        for block in blocks {
            self.block(block);
            for children in block.child_lists_mut() {
                self.blocks(children);
            }
        }
    }

    fn block(&mut self, block: &mut ResolvedBlock) {
        let project = self.resolver.project();
        let Some(index) = project.file_by_id(block.file) else {
            return;
        };
        if let ResolvedKind::Leaf(leaf) = &block.kind
            && let BlockKind::Directive(line) = &leaf.kind
            && line.name == Builtin::Operation.name()
        {
            block.operation = self.embedded(index, line).map(Arc::new);
            return;
        }
        if block.table.is_some() {
            self.table(index, block);
            return;
        }
        let ranges = own_ranges(block);
        if ranges.is_empty() {
            return;
        }
        let resolutions = project.resolutions(&index.path);
        let mut links = Vec::new();
        for (at, reference) in index.references.iter().enumerate() {
            // An example's marker links nothing in the built page.
            if reference.example || !ranges.iter().any(|r| r.contains_span(reference.span)) {
                continue;
            }
            let Some(resolution) = resolutions.get(at) else {
                continue;
            };
            let (target, title) = self.target(index, reference, resolution, block);
            links.push((reference, target, title));
        }
        let mut resolved = Vec::with_capacity(links.len());
        for (reference, target, title) in links {
            let mut destination = reference.destination.clone();
            for list in own_lists_mut(block) {
                if let Some(node) = find_mut(list, reference.span) {
                    destination = patch(node, &target, title);
                    break;
                }
            }
            resolved.push(ResolvedLink {
                span: reference.span,
                kind: reference.kind,
                destination,
                target,
            });
        }
        block.links = resolved;
    }

    /// The links in a table a `@table` became (SPEC §4.14): each is
    /// resolved from the file the directive is written in, as a link there
    /// is. They come from the data file, so they're paired with the table's
    /// link nodes in order ([`crate::table::links_mut`]), not by span.
    fn table(&mut self, index: &FileIndex, block: &mut ResolvedBlock) {
        let project = self.resolver.project();
        let links: Vec<_> = project
            .table_links(&index.path)
            .iter()
            .filter(|l| block.span.contains_span(l.reference.span))
            .map(|l| {
                let (target, title) = self.target(index, &l.reference, &l.resolution, block);
                (&l.reference, target, title)
            })
            .collect();
        let ResolvedKind::Leaf(leaf) = &mut block.kind else {
            return;
        };
        let BlockKind::Table(table) = &mut leaf.kind else {
            return;
        };
        let nodes = crate::table::links_mut(table);
        // The table and its links are read from the same data, so they
        // agree; a table that doesn't is left as it's written.
        if nodes.len() != links.len() {
            return;
        }
        let mut resolved = Vec::with_capacity(links.len());
        for (node, (reference, target, title)) in nodes.into_iter().zip(links) {
            let destination = patch(node, &target, title);
            resolved.push(ResolvedLink {
                span: reference.span,
                kind: reference.kind,
                destination,
                target,
            });
        }
        block.links = resolved;
    }

    /// What one reference points at in this build, and the title a page link
    /// takes for its text if it has none.
    fn target(
        &mut self,
        index: &FileIndex,
        reference: &Reference,
        resolution: &Resolution,
        block: &ResolvedBlock,
    ) -> (LinkTarget, Option<Vec<Segment>>) {
        let target = match resolution {
            Resolution::External => LinkTarget::External,
            Resolution::Asset { path, fragment } => {
                self.assets.push(PageAsset {
                    path: path.clone(),
                    kind: reference.kind,
                    fragment: fragment.clone(),
                    written_in: index.path.clone(),
                    location: Location::new(index.file, reference.span),
                    via: block.via.clone(),
                });
                LinkTarget::Asset {
                    path: path.clone(),
                    fragment: fragment.clone(),
                }
            }
            Resolution::Source {
                target,
                id,
                fragment,
            } => {
                return self.page_link(index, reference, block, target, id.as_deref(), *fragment);
            }
            Resolution::Operation { api, id } => self.resolver.operation_link(api, id),
            Resolution::Sourced { source, path, id } => LinkTarget::Sourced {
                source: source.clone(),
                path: path.clone(),
                id: id.clone(),
            },
            // The file-level problem is the source index's.
            _ => LinkTarget::Unresolved,
        };
        (target, None)
    }

    /// What an `@operation` puts in the page (SPEC §4.13): the operation its
    /// link names, as a link to it is resolved. `None` when the link names
    /// no operation the spec has, which the file's problems say.
    fn embedded(&self, index: &FileIndex, line: &DirectiveLine) -> Option<EmbeddedOperation> {
        let Some(PrimaryValue::Identifier(primary)) = &line.primary else {
            return None;
        };
        let project = self.resolver.project();
        let model = project.model();
        let target = reference_target(RefKind::Link, &primary.text, &[], &index.path, model);
        let Some(Resolution::Operation { api, id }) =
            operation_target(&target, model, project.layout())
        else {
            return None;
        };
        let LinkTarget::Operation {
            operation_id,
            method,
            path,
            address,
            ..
        } = self.resolver.operation_link(&api, &id)
        else {
            return None;
        };
        let operation = project.apis().spec(&api)?.named(&id)?.operation();
        Some(EmbeddedOperation {
            api,
            operation_id,
            method,
            path,
            summary: operation.summary.clone(),
            deprecated: operation.deprecated,
            address,
        })
    }

    fn page_link(
        &mut self,
        index: &FileIndex,
        reference: &Reference,
        block: &ResolvedBlock,
        target: &RelPath,
        id: Option<&str>,
        is_fragment: bool,
    ) -> (LinkTarget, Option<Vec<Segment>>) {
        // SPEC §5.2: a `#id` alone in a fragment names a heading of the
        // fragment itself, which the page that includes it publishes. Any
        // other link to a fragment is an error.
        let names_itself = matches!(&reference.target, Target::Local(l) if l.written.is_empty());
        if is_fragment && !names_itself {
            return (LinkTarget::Unresolved, None);
        }
        let page = if is_fragment {
            self.page_path.clone()
        } else {
            target.clone()
        };
        let here = Location::new(
            index.file,
            reference.destination_span.unwrap_or(reference.span),
        );
        let project = self.resolver.project();
        if project.file(target).is_none() {
            return (LinkTarget::Unresolved, None);
        }
        let text_empty = reference.text_empty && reference.kind == RefKind::Link;
        if !is_fragment && !self.resolver.is_published(target) {
            // In a line of a versioned build, the page that takes its place,
            // or the page in another line (SPEC §5.2).
            return match self.resolver.landing(target) {
                Some(Landing::Replaced(page)) => {
                    self.landed(block, here, &page, id, None, text_empty)
                }
                Some(Landing::Line(line)) => {
                    let current = self
                        .resolver
                        .build_def()
                        .line
                        .as_ref()
                        .is_some_and(|l| l.current);
                    if current && let Some(to) = &line.line {
                        self.problem(
                            Issue::new(diagnostics::LINK_INTO_OLDER_LINE, here)
                                .with_arg("path", target.to_string())
                                .with_arg("line", to.line.text.clone()),
                            block,
                        );
                    }
                    self.landed(block, here, target, id, Some(line), text_empty)
                }
                None => {
                    let issue = Issue::new(diagnostics::LINK_PAGE_DROPPED, here);
                    // No build publishes a draft, so the message names none.
                    let draft = project.dropped(target, self.resolver.build_def())
                        == Some(DropReason::Draft);
                    let issue = if draft {
                        issue.with_variant("draft")
                    } else {
                        issue.with_arg("build", self.resolver.build_name())
                    };
                    self.problem(issue.with_arg("path", target.to_string()), block);
                    (LinkTarget::Unresolved, None)
                }
            };
        }
        match id {
            None => {
                let title = self.resolver.title_of(&page);
                let url = self.resolver.router().link(&page, None);
                let target = LinkTarget::Page {
                    page,
                    id: None,
                    url,
                    text_filled: text_empty && title.is_some(),
                    line: None,
                };
                (target, title)
            }
            Some(id) => {
                // The heading is the target's own or comes from a fragment it
                // includes (SPEC §4.2). A missing id is reported by the source
                // index (`link-id-missing`).
                let Some((written_in, heading)) = project.page_heading(target, id) else {
                    return (LinkTarget::Unresolved, None);
                };
                let Some(written_in) = project.file(&written_in) else {
                    return (LinkTarget::Unresolved, None);
                };
                let page_id = self
                    .resolver
                    .page_id_of(&page, written_in.file, heading.span);
                let Some(page_id) = page_id else {
                    self.problem(
                        Issue::new(diagnostics::LINK_ID_REMOVED, here)
                            .with_arg("build", self.resolver.build_name())
                            .with_arg("id", id)
                            .with_arg("path", target.to_string()),
                        block,
                    );
                    return (LinkTarget::Unresolved, None);
                };
                let url = self.resolver.router().link(&page, Some(&page_id));
                let target = LinkTarget::Page {
                    page,
                    id: Some(page_id),
                    url,
                    text_filled: text_empty && !heading.text.is_empty(),
                    line: None,
                };
                (target, Some(vec![Segment::Text(heading.text.clone())]))
            }
        }
    }

    /// A link that lands somewhere other than where it's written to, in a
    /// line of a versioned build: on `page`, in this line or, for a link
    /// out, in `line`. Its `#id` is kept when `page` has a heading with that
    /// id there, and dropped with advice otherwise; empty text takes the
    /// title `page` has where it lands.
    fn landed(
        &mut self,
        block: &ResolvedBlock,
        here: Location,
        page: &RelPath,
        id: Option<&str>,
        line: Option<&'p Build>,
        text_empty: bool,
    ) -> (LinkTarget, Option<Vec<Segment>>) {
        let project = self.resolver.project();
        let other = line.map(|l| self.resolver.line_resolver(l));
        let resolver = other.as_deref().unwrap_or(self.resolver);
        let mut heading = None;
        if let Some(id) = id {
            let found = project.page_heading(page, id).and_then(|(written_in, h)| {
                let file = project.file(&written_in)?.file;
                let page_id = resolver.page_id_of(page, file, h.span)?;
                Some((page_id, h.text.clone()))
            });
            if found.is_none() {
                self.problem(
                    Issue::new(diagnostics::LINK_FRAGMENT_DROPPED, here)
                        .with_arg("build", self.resolver.build_name())
                        .with_arg("page", page.to_string())
                        .with_arg("id", id),
                    block,
                );
            }
            heading = found;
        }
        let page_id = heading.as_ref().map(|(page_id, _)| page_id.as_str());
        let url = match line {
            Some(line) => self.resolver.line_link(line, page, page_id),
            None => self.resolver.router().link(page, page_id),
        };
        let (title, text_filled) = match &heading {
            Some((_, text)) => (
                Some(vec![Segment::Text(text.clone())]),
                text_empty && !text.is_empty(),
            ),
            None => {
                let title = resolver.title_of(page);
                let filled = text_empty && title.is_some();
                (title, filled)
            }
        };
        let target = LinkTarget::Page {
            page: page.clone(),
            id: page_id.map(str::to_owned),
            url,
            text_filled,
            line: line
                .and_then(|l| l.line.as_ref())
                .map(|l| l.line.text.clone()),
        };
        (target, title)
    }

    fn problem(&mut self, issue: Issue, block: &ResolvedBlock) {
        self.problems.push(PageProblem {
            issue,
            via: block.via.clone(),
        });
    }
}

/// Rewrites the link node for its resolved target: a page link's destination
/// becomes its URL, and empty text becomes the target's title. Returns the
/// destination as it was.
fn patch(node: &mut Inline, target: &LinkTarget, title: Option<Vec<Segment>>) -> String {
    let span: Span = node.span;
    match &mut node.kind {
        InlineKind::Link(link) => {
            let before = link.destination.clone();
            if let LinkTarget::Page {
                url, text_filled, ..
            } = target
            {
                link.destination = url.clone();
                if *text_filled && let Some(title) = title {
                    link.children = title
                        .into_iter()
                        .map(|segment| Inline {
                            span,
                            kind: match segment {
                                Segment::Text(text) => InlineKind::Text(text),
                                Segment::Code(code) => InlineKind::Code(code),
                            },
                        })
                        .collect();
                }
            }
            before
        }
        InlineKind::Image(image) => image.destination.clone(),
        _ => String::new(),
    }
}
