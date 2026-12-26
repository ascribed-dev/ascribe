//! Build resolution (SPEC §9.2 steps 2 to 7, §9.3): turning expanded pages
//! into **resolved pages** for a given build.
//!
//! A [`BuildResolver`] holds one project, one build, and a [`Router`]. It runs
//! the passes below on a page, in SPEC §9.2's order, each a function of its
//! own with clear inputs and outputs:
//!
//! | Step | Pass | Module |
//! |---|---|---|
//! | 1 | Includes ([`Project::expand`]) | `expand.rs` |
//! | 2 | Availability: feature keys and inherited scopes | `availability.rs` |
//! | 3 | Build modes: variant selection and availability filter | `modes.rs` |
//! | 4 | Phrases | `phrases.rs` |
//! | 5 | Heading ids: every heading's page id | `ids.rs` |
//! | 6 | Links, and the assets that survive | `links.rs` |
//! | 7 | Glossary | `glossary.rs` |
//!
//! Passes 2 to 5 depend only on the page, so a page's headings and page ids
//! are known without resolving its links; that's what lets a link find its
//! target's page id, or find that the build removed the target. The resolver
//! runs those passes for a target page when a link needs it, and keeps the
//! result.
//!
//! What it does not do is **report** anything. Page-level problems are
//! recorded on the page ([`ResolvedPage::problems`]) for the page-level
//! checks:
//! `include-cycle` and `include-id-missing` from expansion,
//! `available-exceeds-scope`, `variant-no-arm-survives` (a group with no
//! surviving arm), `link-id-removed`, and `link-page-dropped`.
//!
//! ```
//! use std::sync::Arc;
//! use ascribe_core::{FileId, RelPath};
//! use ascribe_resolve::{DefaultRouter, Layout, MemoryFs, Project};
//!
//! let model = ascribe_model::load_str(
//!     "spec = \"0.1\"\n[dimensions.deployment]\nvalues = [\"cloud\", \"self-managed\"]\n\
//!      [builds.cloud]\nvariants = { deployment = \"cloud\" }\navailability = \"badge\"\n",
//!     FileId::new(0),
//! )
//! .expect("a valid model");
//! let layout = Layout::from_model(&model);
//! let fs = MemoryFs::new(&layout).with_source(
//!     "index.md",
//!     "---\ntitle: Home\n---\n\n@variant {deployment=cloud}:\nCloud.\n@variant {deployment=self-managed}:\nServer.\n@end\n",
//! );
//! let project = Project::load(Arc::new(model.clone()), layout, &fs);
//! let build = model.build("cloud").expect("a build");
//! let router = DefaultRouter::new();
//! let page = project
//!     .resolve_page(&RelPath::parse("index.md").expect("a path"), build, &router)
//!     .expect("a page the build publishes");
//! // One arm survives, so its content replaces the group.
//! assert_eq!(page.blocks.len(), 1);
//! ```

mod availability;
mod glossary;
mod ids;
mod inlines;
mod lines;
mod links;
mod modes;
mod permalinks;
mod phrases;
mod router;
mod section;
mod summary;
mod tree;

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};

use ascribe_core::{FileId, RelPath, Router, Slugger, Span};
use ascribe_model::{Build, Listing, Segment};
use ascribe_syntax::{Block, BlockKind};

pub use availability::{InLine, in_release_line};
pub(crate) use glossary::Terms;
pub use glossary::glossary_targets;
pub(crate) use inlines::prose_lists;
pub use modes::select;
pub use permalinks::{DeclaredPermalink, Destination, Permalink, permalinks};
pub(crate) use phrases::substitute_text;
pub use router::DefaultRouter;
pub use section::PageSection;
pub use summary::{FoundSummary, SectionSummary, SummaryForm, find_summaries};
pub use tree::{
    Annotation, Availability, DRAFT, DropReason, DroppedPage, EmbeddedOperation, FormattedField,
    GlossaryUse, HeadingIds, LinkTarget, NAV_LABEL, NavLabel, PagePermalink, Removal, Removed,
    ResolvedArm, ResolvedBlock, ResolvedBuild, ResolvedItem, ResolvedKind, ResolvedLink,
    ResolvedPage, ResolvedRow, Scope, Substitution,
};

use crate::index::FileKind;
use crate::project::Project;
use crate::slug::{default_slugger, slugger_by_name};

impl Project {
    /// A resolver for one build, to resolve several pages of it. It keeps what
    /// it works out about each page, so resolving every page of a build costs
    /// one pass over each.
    pub fn resolver<'p>(&'p self, build: &'p Build, router: &'p dyn Router) -> BuildResolver<'p> {
        BuildResolver::new(self, build, router)
    }

    /// A resolver for one build, as [`Project::resolver`], that shares what
    /// it works out of the pages links lead to with the other resolvers of
    /// `shared`, which must be of this project and build, with the same
    /// routing: several threads each resolving some of a build's pages then
    /// resolve the pages they link to once between them.
    pub fn resolver_sharing<'p>(
        &'p self,
        build: &'p Build,
        router: &'p dyn Router,
        shared: &'p SharedTargets,
    ) -> BuildResolver<'p> {
        let mut resolver = BuildResolver::new(self, build, router);
        resolver.shared = Some(shared);
        resolver
    }

    /// Resolves one page for a build. `None` if the file isn't a page of the
    /// project, or the build doesn't publish it ([`Project::dropped`]).
    pub fn resolve_page(
        &self,
        page: &RelPath,
        build: &Build,
        router: &dyn Router,
    ) -> Option<ResolvedPage> {
        self.resolver(build, router).page(page)
    }

    /// Resolves every page of a build, and lists the pages it drops.
    pub fn resolve_build(&self, build: &Build, router: &dyn Router) -> ResolvedBuild {
        self.resolver(build, router).build()
    }

    /// Why the build doesn't publish a page, if it doesn't (SPEC §9.3): it's
    /// a draft, its `variant` frontmatter conflicts with a selection, or its
    /// `available` frontmatter makes it unavailable in a filter build. `None`
    /// for a page the build publishes, and for a file that isn't a page.
    pub fn dropped(&self, page: &RelPath, build: &Build) -> Option<DropReason> {
        let index = self.file(page)?;
        (index.kind == FileKind::Page)
            .then(|| modes::drop_reason(self.model(), index, build))
            .flatten()
    }

    /// Whether any page is a draft (SPEC §2.1), which no build the content
    /// model declares publishes.
    pub fn has_drafts(&self) -> bool {
        self.pages().any(crate::index::FileIndex::is_draft)
    }

    /// What a build's modes take out of a page it publishes, and why: the
    /// same decisions [`Project::resolve_page`] makes, in the order the passes
    /// meet them.
    /// Only the outermost removal is listed; nothing inside removed content
    /// is. `None` if the file isn't a page, or the build doesn't publish it.
    pub fn removed(&self, page: &RelPath, build: &Build) -> Option<Vec<Removed>> {
        let index = self.file(page)?;
        if index.kind != FileKind::Page || self.dropped(page, build).is_some() {
            return None;
        }
        let model = self.model();
        let expanded = self.expand(page)?;
        let blocks = availability::annotate(
            self,
            &expanded.blocks,
            availability::page_availability(model, index),
            &mut Vec::new(),
        );
        let (_, removed) = modes::apply(blocks, build, model, &mut Vec::new());
        Some(removed)
    }

    /// Every spec written on a page, its frontmatter's and its fragments'
    /// included, before any build's modes, each with the scope it sits in
    /// ([`Availability::enclosing`]), in the order the page meets them. A
    /// fragment included twice gives its specs once for each place. Empty
    /// when the file isn't a page.
    pub fn scopes(&self, page: &RelPath) -> Vec<Arc<Availability>> {
        let Some(index) = self.file(page) else {
            return Vec::new();
        };
        if index.kind != FileKind::Page {
            return Vec::new();
        }
        let Some(expanded) = self.expand(page) else {
            return Vec::new();
        };
        let page_spec = availability::page_availability(self.model(), index);
        let blocks =
            availability::annotate(self, &expanded.blocks, page_spec.clone(), &mut Vec::new());
        let mut out: Vec<Arc<Availability>> = page_spec.into_iter().collect();
        // A spec's enclosing ones come first, so each is met in page order.
        fn note(out: &mut Vec<Arc<Availability>>, a: &Arc<Availability>) {
            if out.iter().any(|b| Arc::ptr_eq(a, b)) {
                return;
            }
            if let Some(e) = &a.enclosing {
                note(out, e);
            }
            out.push(a.clone());
        }
        for block in &blocks {
            block.visit(&mut |b| {
                if let Some(a) = &b.availability {
                    note(&mut out, a);
                }
                for row in &b.rows {
                    note(&mut out, &row.availability);
                }
            });
        }
        out
    }
}

/// Page ids of a page's headings, by the file and span each is written at.
type HeadingTable = HashMap<(FileId, Span), String>;

/// Resolves the pages of one build. See the [module documentation](self).
pub struct BuildResolver<'p> {
    project: &'p Project,
    build: &'p Build,
    router: &'p dyn Router,
    slugger: Box<dyn Slugger>,
    /// Pages after passes 2 to 5, by path.
    staged: RefCell<BTreeMap<RelPath, Option<Rc<ResolvedPage>>>>,
    /// The page id of each heading of a staged page, by where it's written,
    /// so a link finds its target's heading without walking the page.
    headings: RefCell<BTreeMap<RelPath, Arc<HeadingTable>>>,
    /// Every page's `replaces` that names a page, read once.
    replacements: OnceCell<BTreeMap<RelPath, RelPath>>,
    /// Resolvers for the other lines of a versioned build, by name, made
    /// when a link leads out of this line.
    others: RefCell<HashMap<String, Rc<BuildResolver<'p>>>>,
    /// The glossary's terms as this build links them, worked out once.
    terms: OnceCell<Arc<Vec<glossary::BuildTerm>>>,
    /// What other resolvers of the same build have worked out of pages
    /// for links to them, when it's shared ([`Project::resolver_sharing`]).
    shared: Option<&'p SharedTargets>,
}

/// What a build's resolvers work out of a page for links to it, shared by
/// resolvers of the same project, build, and router, as on several threads:
/// a page's title, its headings' page ids, and the glossary's terms. A
/// resolver that doesn't share works them out again for itself, by
/// resolving the pages linked to.
#[derive(Default)]
pub struct SharedTargets {
    /// Each page's title as links show it, by path.
    titles: Mutex<HashMap<RelPath, Option<Vec<Segment>>>>,
    /// The page ids of each page's headings, by path.
    headings: Mutex<HashMap<RelPath, Option<Arc<HeadingTable>>>>,
    /// The glossary's terms as the build links them.
    terms: OnceLock<Arc<Vec<glossary::BuildTerm>>>,
}

impl SharedTargets {
    /// What's known of `path` in `map`, or else what `work_out` says,
    /// kept. The lock isn't held while it's worked out, which may ask for
    /// other pages; two resolvers that ask at once both work out the same.
    fn known<T: Clone>(
        map: &Mutex<HashMap<RelPath, T>>,
        path: &RelPath,
        work_out: impl FnOnce() -> T,
    ) -> T {
        let lock = || {
            map.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        };
        if let Some(hit) = lock().get(path) {
            return hit.clone();
        }
        let value = work_out();
        lock().insert(path.clone(), value.clone());
        value
    }
}

impl<'p> BuildResolver<'p> {
    /// A resolver for `build`, routing links with `router`.
    pub fn new(project: &'p Project, build: &'p Build, router: &'p dyn Router) -> Self {
        let slugger =
            slugger_by_name(&project.model().consumer.slugger).unwrap_or_else(default_slugger);
        BuildResolver {
            project,
            build,
            router,
            slugger,
            staged: RefCell::new(BTreeMap::new()),
            headings: RefCell::new(BTreeMap::new()),
            replacements: OnceCell::new(),
            others: RefCell::new(HashMap::new()),
            terms: OnceCell::new(),
            shared: None,
        }
    }

    /// The definition of the glossary term with this id in this build (SPEC
    /// §5.4): the paragraph that opens its section, as plain text. `None`
    /// when the build doesn't link the term.
    pub fn term_definition(&self, id: &str) -> Option<String> {
        self.terms()
            .iter()
            .find(|t| t.term.id == id)
            .map(|t| t.definition.clone())
    }

    /// The glossary's terms as this build links them: each with its URL and
    /// its definition. A term whose pages the build doesn't publish, or
    /// whose heading it removes, isn't listed.
    pub(crate) fn terms(&self) -> Arc<Vec<glossary::BuildTerm>> {
        self.terms
            .get_or_init(|| match self.shared {
                Some(shared) => shared
                    .terms
                    .get_or_init(|| Arc::new(glossary::build_terms(self)))
                    .clone(),
                None => Arc::new(glossary::build_terms(self)),
            })
            .clone()
    }

    pub(crate) fn project(&self) -> &'p Project {
        self.project
    }

    /// A link to an operation: its address in the API's reference, when the
    /// spec has it, by its id when it has one, however the link names it.
    /// When the spec doesn't have it, or can't be read, or the reference has
    /// no address for an operation with no id, the file-level problem is the
    /// source index's.
    pub fn operation_link(&self, api: &str, fragment: &str) -> LinkTarget {
        let project = self.project();
        let model = project.model();
        let (Some(declared), Some(named)) = (
            model.api(api),
            project.apis().spec(api).and_then(|s| s.named(fragment)),
        ) else {
            return LinkTarget::Unresolved;
        };
        let operation = named.operation();
        let address = match &operation.operation_id {
            Some(id) => declared.reference.address(id, operation.tag.as_deref()),
            None => match declared
                .reference
                .path_address(&operation.method, &operation.path)
            {
                Some(address) => address,
                None => return LinkTarget::Unresolved,
            },
        };
        // The reference is the site's, not a line's: an older line's link
        // goes to the same address.
        let address = if ascribe_model::is_absolute_address(&address) {
            address
        } else {
            format!(
                "{}/{}",
                self.site_base().trim_end_matches('/'),
                address.trim_start_matches('/')
            )
        };
        LinkTarget::Operation {
            api: api.to_owned(),
            operation_id: operation.operation_id.clone(),
            method: operation.method.clone(),
            path: operation.path.clone(),
            address,
        }
    }

    pub(crate) fn router(&self) -> &'p dyn Router {
        self.router
    }

    pub(crate) fn build_def(&self) -> &'p Build {
        self.build
    }

    pub(crate) fn build_name(&self) -> &str {
        &self.build.name
    }

    /// Whether the build publishes this file: it's a page, and not dropped.
    pub fn is_published(&self, path: &RelPath) -> bool {
        self.project
            .file(path)
            .is_some_and(|f| f.kind == FileKind::Page)
            && self.project.dropped(path, self.build).is_none()
    }

    /// A page's title as links show it: the frontmatter `title`, with the
    /// phrases the content model allows substituted, and in pieces when it
    /// sets `inline`.
    pub(crate) fn title_of(&self, path: &RelPath) -> Option<Vec<Segment>> {
        match self.shared {
            Some(shared) => SharedTargets::known(&shared.titles, path, || self.staged_title(path)),
            None => self.staged_title(path),
        }
    }

    fn staged_title(&self, path: &RelPath) -> Option<Vec<Segment>> {
        let page = self.stage(path)?;
        match page.formatted_title() {
            Some(segments) => Some(segments.to_vec()),
            None => page.title.clone().map(|t| vec![Segment::Text(t)]),
        }
    }

    /// A page after passes 2 to 5 (availability, build modes, phrases,
    /// heading ids), before its links. `None` for a file that isn't a page
    /// the build publishes.
    pub(crate) fn stage(&self, path: &RelPath) -> Option<Rc<ResolvedPage>> {
        if let Some(hit) = self.staged.borrow().get(path) {
            return hit.clone();
        }
        let staged = self.run_passes(path).map(Rc::new);
        self.staged
            .borrow_mut()
            .insert(path.clone(), staged.clone());
        staged
    }

    /// The page id, on `page` in this build, of the heading written at `span`
    /// in `file`. `None` if the build doesn't publish the page, or removes the
    /// heading. A fragment included twice has its headings twice; this is the
    /// first.
    pub(crate) fn page_id_of(&self, page: &RelPath, file: FileId, span: Span) -> Option<String> {
        if let Some(table) = self.headings.borrow().get(page) {
            return table.get(&(file, span)).cloned();
        }
        let table = match self.shared {
            Some(shared) => {
                SharedTargets::known(&shared.headings, page, || self.heading_table(page))
            }
            None => self.heading_table(page),
        }?;
        let found = table.get(&(file, span)).cloned();
        self.headings.borrow_mut().insert(page.clone(), table);
        found
    }

    /// The page id of each heading of `page` in this build, by where it's
    /// written. `None` if the build doesn't publish the page.
    fn heading_table(&self, page: &RelPath) -> Option<Arc<HeadingTable>> {
        let staged = self.stage(page)?;
        let mut table = HeadingTable::new();
        for (block, ids) in staged.headings() {
            table
                .entry((block.file, block.span))
                .or_insert_with(|| ids.page_id.clone());
        }
        Some(Arc::new(table))
    }

    fn run_passes(&self, path: &RelPath) -> Option<ResolvedPage> {
        let project = self.project;
        let model = project.model();
        let index = project.file(path)?;
        if !self.is_published(path) {
            return None;
        }
        // Step 1: includes. Read where the project keeps it, not copied:
        // the passes after it make their own blocks.
        let expanded = project.expansion(path)?;
        // Step 2: availability.
        let page_availability = availability::page_availability(model, index);
        let mut scope_problems = Vec::new();
        let blocks = availability::annotate(
            project,
            &expanded.blocks,
            page_availability.clone(),
            &mut scope_problems,
        );
        // A summary can't differ by arm, in a build that keeps the arms or
        // one that picks one of them.
        let mut blocks = blocks;
        let mut summary_problems = Vec::new();
        summary::out_of_arms(&mut blocks, false, &mut summary_problems);
        // Step 3: build modes.
        let mut mode_problems = Vec::new();
        let (mut blocks, _) = modes::apply(blocks, self.build, model, &mut mode_problems);
        // A problem is about what the build publishes: one in content the
        // build removed isn't recorded.
        let live = modes::live(&blocks);
        let mut problems: Vec<_> = expanded
            .problems
            .iter()
            .filter(|p| modes::survives(&blocks, p))
            .cloned()
            .collect();
        problems.extend(
            scope_problems
                .into_iter()
                .filter(|(spec, _)| live.contains(&Arc::as_ptr(spec)))
                .map(|(_, problem)| problem),
        );
        problems.extend(mode_problems);
        problems.extend(summary_problems);
        problems.extend(self.replaces_problems(index));
        // A line shows no version from before the window.
        let mut page_availability = page_availability;
        modes::show_for_line(self.build, &mut blocks, &mut page_availability);
        // Step 4: phrases.
        phrases::substitute_blocks(project, self.build, &mut blocks);
        let (frontmatter, formatted) = match &index.frontmatter {
            Some(f) => {
                let (value, formatted) =
                    phrases::frontmatter(model, self.build, index.content_type(model), f);
                (Some(value), formatted)
            }
            None => (None, Vec::new()),
        };
        let title = frontmatter
            .as_ref()
            .and_then(|f| f.get("title"))
            .and_then(|t| t.as_str())
            .map(str::to_owned);
        let own = frontmatter
            .as_ref()
            .and_then(|f| f.get(Listing::KEY))
            .and_then(|l| l.as_str())
            .and_then(Listing::from_name);
        let type_name = index.content_type(model).map(|t| t.name.as_str());
        let older_line = self.build.line.as_ref().is_some_and(|l| !l.current);
        let (listing, listing_from) = model.listing_in(path.as_str(), type_name, own, older_line);
        if older_line {
            problems.extend(listing_loosened_in_line(model, index, type_name, own));
        }
        // Step 5: heading ids.
        ids::assign(project, &mut blocks, self.slugger.as_ref());
        // Acknowledgements (SPEC §4.9) are for the checks, and memos
        // (SPEC §4.10) for the people who maintain the page: no output shows
        // either, so a page reads as it would without them.
        drop_unpublished(&mut blocks);
        let frontmatter = frontmatter.and_then(without_acknowledgements);
        let permalink = permalinks::of_page(index);
        let nav_label = index
            .frontmatter
            .as_ref()
            .and_then(|f| phrases::nav_label(model, self.build, index.content_type(model), f));
        Some(ResolvedPage {
            path: path.clone(),
            file: index.file,
            build: self.build.name.clone(),
            route: self.router.route(path),
            frontmatter,
            title,
            formatted,
            nav_label,
            availability: page_availability,
            permalink,
            listing,
            listing_from,
            current_page: None,
            blocks,
            assets: Vec::new(),
            summaries: Vec::new(),
            problems,
        })
    }

    /// Resolves one page: every pass, links and glossary included. `None` if
    /// the file isn't a page the build publishes.
    pub fn page(&self, path: &RelPath) -> Option<ResolvedPage> {
        let staged = self.stage(path)?;
        // A resolver that shares what links need of a page with others has
        // no more use for the page once it resolves it, so it takes the
        // page rather than copying it. Asked again, it stages it again.
        let mut page = if self.shared.is_some() {
            self.staged.borrow_mut().remove(path);
            Rc::try_unwrap(staged).unwrap_or_else(|staged| (*staged).clone())
        } else {
            (*staged).clone()
        };
        // Step 6: links, and the assets that survive.
        links::resolve(self, &mut page);
        // Step 7: glossary.
        glossary::link_terms(self, &mut page);
        // Each section's summary, its links and phrases resolved.
        page.summaries = summary::section_summaries(&page.blocks);
        page.current_page = self.current_page(path);
        Some(page)
    }

    /// Resolves every page of the build, in path order, and lists the pages
    /// it drops.
    pub fn build(&self) -> ResolvedBuild {
        let mut pages = Vec::new();
        let mut dropped = Vec::new();
        for index in self.project.pages() {
            match self.project.dropped(&index.path, self.build) {
                Some(reason) => dropped.push(DroppedPage {
                    path: index.path.clone(),
                    reason,
                }),
                None => pages.extend(self.page(&index.path)),
            }
        }
        ResolvedBuild {
            build: self.build.name.clone(),
            pages,
            dropped,
        }
    }
}

/// A page of an older line whose own `listing` is looser than `[listing]
/// older-lines` (`listing-loosened-in-line`). A page looser than a rule it's under in
/// every build is the file-level check's to report, so it isn't reported
/// here again.
fn listing_loosened_in_line(
    model: &ascribe_model::ContentModel,
    index: &crate::index::FileIndex,
    type_name: Option<&str>,
    own: Option<Listing>,
) -> Option<crate::expand::PageProblem> {
    let own = own?;
    let rule = model.listing.older_lines.as_ref()?;
    if own >= rule.listing
        || model
            .listing_rule(index.path.as_str(), type_name)
            .is_some_and(|r| own < r.listing)
    {
        return None;
    }
    let span = crate::replaces::frontmatter_value_span(index, Listing::KEY)?;
    let issue = ascribe_core::Issue::new(
        ascribe_core::diagnostics::LISTING_LOOSENED_IN_LINE,
        ascribe_core::Location::new(index.file, span),
    )
    .with_arg("listing", own.name())
    .with_arg("rule", rule.text.clone())
    .with_arg("line", rule.line.to_string())
    .with_arg("strict", rule.listing.name());
    Some(crate::expand::PageProblem {
        issue,
        via: Arc::from(Vec::new()),
    })
}

/// The frontmatter key and the directive that acknowledge a problem as
/// intended (SPEC §4.9).
const INTENDED: &str = "intended";

/// The directive that keeps a note for the people who maintain a page
/// (SPEC §4.10).
const MEMO: &str = "memo";

/// Removes what no output shows from `blocks` and the blocks in them: the
/// `@intended` lines, and `@memo` in either form.
fn drop_unpublished(blocks: &mut Vec<ResolvedBlock>) {
    blocks.retain(|b| match &b.kind {
        ResolvedKind::Leaf(Block {
            kind: BlockKind::Directive(line),
            ..
        }) => line.name != INTENDED && line.name != MEMO,
        ResolvedKind::Container { opener, .. } => opener.name != MEMO,
        _ => true,
    });
    for block in blocks {
        for list in block.child_lists_mut() {
            drop_unpublished(list);
        }
    }
}

/// The frontmatter without its `intended` key; none when that was its only
/// key.
fn without_acknowledgements(
    mut frontmatter: ascribe_core::yaml::Value,
) -> Option<ascribe_core::yaml::Value> {
    if let ascribe_core::yaml::Value::Mapping(map) = &mut frontmatter
        && map.remove(INTENDED).is_some()
        && map.is_empty()
    {
        return None;
    }
    Some(frontmatter)
}
