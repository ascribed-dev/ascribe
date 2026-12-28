//! The targets a broken link most likely meant: what `ascribe link` lists as
//! closest, and what `ascribe check` offers as the link's fixes, so the two
//! agree.

use std::collections::BTreeSet;

use ascribe_core::{Applicability, Arg, FileId, Fix, Issue, RelPath, Span, TextEdit, diagnostics};
use ascribe_model::{ApiReference, edit_distance, edit_distance_within};

use crate::index::{FileKind, Target};
use crate::links::{encode_destination, link_path};
use crate::project::{Missing, Project, Resolution};
use crate::slug::{default_slugger, slugger_by_name};

/// How many targets are suggested for one link.
const CLOSEST: usize = 5;

/// A target a link could name instead of the one it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Closest {
    /// The page or file, as a content path.
    pub path: RelPath,
    /// The heading id, when it's a heading.
    pub id: Option<String>,
    /// The destination to write on the page the link is on.
    pub href: String,
}

/// The targets a link written on `from` most likely meant, best first, when
/// `resolution` says it doesn't work; none when it does, or for a route,
/// whose page is the route check's fix.
///
/// - A missing page: a file whose name differs only in case, then the pages
///   with a heading of the link's `#id`, wherever they are and whatever
///   they're called (a page that was renamed or moved keeps its headings),
///   then pages within a few edits of the path or of its file name.
/// - A heading the page lacks: the page's headings, one whose text slugs to
///   the id but that was given another with `@id` first, then those the id
///   was cut down from, then those cut down to it, then the rest, each
///   closest id first (see [`closest_headings`]).
/// - A fragment: the pages that include it.
/// - A file that isn't a page, named with the wrong case: the file.
/// - An operation the spec lacks: the one it was renamed to, then the spec's
///   operations, closest first, by id, or by method and path for one with
///   no id.
pub fn closest_targets(
    project: &Project,
    from: &RelPath,
    target: &Target,
    resolution: &Resolution,
) -> Vec<Closest> {
    ranked(project, from, target, resolution).targets
}

/// [`closest_targets`], and whether the first clearly wins: it's the only
/// one of the best kind there is, such as the only heading whose id the
/// written one was cut down from.
struct Ranked {
    targets: Vec<Closest>,
    clear: bool,
    /// The text of the heading the first target is, when it clearly wins
    /// because its text slugs to the id written and an `@id` gave it
    /// another: the link was written to the id it used to have.
    renamed: Option<String>,
}

impl Ranked {
    fn none() -> Ranked {
        Ranked {
            targets: Vec::new(),
            clear: false,
            renamed: None,
        }
    }

    /// Targets where the first wins when it's the only one.
    fn alone(targets: Vec<Closest>) -> Ranked {
        Ranked {
            clear: targets.len() == 1,
            targets,
            renamed: None,
        }
    }
}

fn ranked(project: &Project, from: &RelPath, target: &Target, resolution: &Resolution) -> Ranked {
    let (written, fragment) = match target {
        Target::Local(local) => (local.written.as_str(), local.fragment.as_deref()),
        Target::External | Target::Sourced(_) => return Ranked::none(),
    };
    match resolution {
        Resolution::Source {
            target: path,
            fragment: true,
            ..
        } => Ranked::alone(
            project
                .including_pages(path)
                .iter()
                .take(CLOSEST)
                .map(|page| closest(from, page, None))
                .collect(),
        ),
        Resolution::Source {
            target: path,
            id: Some(id),
            ..
        } if project.page_heading(path, id).is_none() => closest_headings(project, from, path, id),
        Resolution::SourceMissing { actual } => {
            closest_pages(project, from, written, fragment, actual.as_ref())
        }
        Resolution::Operation { api, id } => {
            let (Some(spec), Target::Local(local)) = (project.apis().spec(api), target) else {
                return Ranked::none();
            };
            if spec.named(id).is_some() {
                return Ranked::none();
            }
            let by_path = project
                .model()
                .api(api)
                .is_some_and(|a| !matches!(a.reference, ApiReference::Template(_)));
            let path = local.path.clone().unwrap_or_default();
            // The operation check names its own closest.
            Ranked {
                targets: crate::openapi::closest_operations(project.apis(), api, id, by_path)
                    .into_iter()
                    .map(|closest| Closest {
                        path: path.clone(),
                        href: format!("{written}#{}", encode_destination(&closest)),
                        id: Some(closest),
                    })
                    .collect(),
                clear: false,
                renamed: None,
            }
        }
        Resolution::AssetMissing(Missing::Case(actual)) => Ranked::alone(vec![Closest {
            path: actual.clone(),
            id: None,
            href: encode_destination(&link_path(actual, from)),
        }]),
        _ => Ranked::none(),
    }
}

/// The fixes a broken link is offered: one for each of its
/// [`closest_targets`], which replaces the destination written at
/// `destination` in `file`. None when the destination isn't written in the
/// link itself (a reference form's is in its definition).
pub fn closest_fixes(
    project: &Project,
    from: &RelPath,
    target: &Target,
    resolution: &Resolution,
    file: FileId,
    destination: Option<Span>,
) -> Vec<Fix> {
    let Some(span) = destination else {
        return Vec::new();
    };
    closest_targets(project, from, target, resolution)
        .into_iter()
        .map(|closest| link_fix(closest, file, span))
        .collect()
}

/// Offers a broken link's [`closest_fixes`] on `issue`, and, when one target
/// clearly wins, names it in the message of a `link-id-missing` or a
/// `link-target-missing` that has no other variant: "did you mean
/// `keys.md#rotate-keys`?", or, for a heading whose old id the link was
/// written to, says its id now. The concise output and the edit hook show
/// only the message, so the guess is there without asking for the fixes.
pub fn offer_closest(
    issue: &mut Issue,
    project: &Project,
    from: &RelPath,
    target: &Target,
    resolution: &Resolution,
    file: FileId,
    destination: Option<Span>,
) {
    let ranked = ranked(project, from, target, resolution);
    let named = [
        diagnostics::LINK_ID_MISSING,
        diagnostics::LINK_TARGET_MISSING,
    ];
    if ranked.clear
        && issue.variant.is_none()
        && named.contains(&issue.slug)
        && let Some(first) = ranked.targets.first()
    {
        match (&ranked.renamed, &first.id) {
            (Some(heading), Some(id)) if issue.slug == diagnostics::LINK_ID_MISSING => {
                issue.variant = Some("renamed");
                issue.args.push(Arg {
                    name: "heading",
                    value: heading.clone(),
                });
                issue.args.push(Arg {
                    name: "renamed",
                    value: id.clone(),
                });
            }
            _ => issue.variant = Some("closest"),
        }
        issue.args.push(Arg {
            name: "closest",
            value: first.href.clone(),
        });
    }
    if let Some(span) = destination {
        issue.fixes = ranked
            .targets
            .into_iter()
            .map(|closest| link_fix(closest, file, span))
            .collect();
    }
}

/// The fix that replaces the destination at `span` with `closest`'s.
fn link_fix(closest: Closest, file: FileId, span: Span) -> Fix {
    Fix {
        title: format!("Link to `{}`", closest.href),
        file,
        edits: vec![TextEdit::replace(span, closest.href)],
        // A guess at what the link meant, which only the author can
        // confirm.
        applicability: Applicability::Unsafe,
    }
}

/// The destination of a link from `from` to `path`, and the heading `id` on
/// it: `#id` on the page itself. What the editor's completion writes.
pub fn link_href(from: &RelPath, path: &RelPath, id: Option<&str>) -> String {
    match id {
        Some(id) if path == from => format!("#{}", encode_destination(id)),
        Some(id) => format!(
            "{}#{}",
            encode_destination(&link_path(path, from)),
            encode_destination(id)
        ),
        None => encode_destination(&link_path(path, from)),
    }
}

fn closest(from: &RelPath, path: &RelPath, id: Option<&str>) -> Closest {
    Closest {
        href: link_href(from, path, id),
        path: path.clone(),
        id: id.map(str::to_owned),
    }
}

/// The headings of the page at `path` whose ids are closest to `id`: the
/// page exists, so its headings are the likely targets, however far.
///
/// An id is often a guess from a heading's first words, or the id a heading
/// had before it was given another, so the headings come in four kinds,
/// each closest id first:
///
/// 1. those whose text slugs to `id`, with the project's slugger and
///    without the number a repeat would get, but that have another id from
///    `@id`: the link was written before the `@id` was;
/// 2. those `id` was cut down from: each of its words starts one of theirs,
///    in order (`ask-instead` for `ask-instead-of-guessing`);
/// 3. those cut down to `id` (`sign-webhook-events` for `sign-webhooks`);
/// 4. the rest.
///
/// The first clearly wins when it's the only one of the first kind there
/// is, or, with none of the first three, the only one within a few edits and
/// [`near_enough`] to be the one meant.
fn closest_headings(project: &Project, from: &RelPath, path: &RelPath, id: &str) -> Ranked {
    let Some(file) = project.file(path) else {
        return Ranked::none();
    };
    let slugger =
        slugger_by_name(&project.model().consumer.slugger).unwrap_or_else(default_slugger);
    let mut scored: Vec<(u8, usize, String, &str)> = project
        .link_headings(file)
        .into_iter()
        .map(|(_, h)| {
            let candidate = &h.source_id;
            // A fresh scope never numbers, so this is the slug the text
            // alone gives.
            let renamed = h.explicit_id.is_some() && slugger.new_scope().slug(&h.text) == id;
            let kind = if renamed {
                0
            } else if shares_words(id, candidate) {
                1
            } else if shares_words(candidate, id) {
                2
            } else {
                3
            };
            (
                kind,
                edit_distance(id, candidate),
                candidate.clone(),
                h.text.as_str(),
            )
        })
        .collect();
    scored.sort();
    let clear = match scored.as_slice() {
        [] => false,
        [(kind @ (0..=2), ..), rest @ ..] => rest.first().is_none_or(|(k, ..)| k != kind),
        [(_, distance, ..), rest @ ..] => {
            let limit = (id.chars().count() / 3).max(3);
            near_enough(*distance, id) && rest.first().is_none_or(|(_, d, ..)| *d > limit)
        }
    };
    let renamed = match scored.first() {
        Some((0, _, _, text)) if clear => Some((*text).to_owned()),
        _ => None,
    };
    Ranked {
        targets: scored
            .into_iter()
            .take(CLOSEST)
            .map(|(_, _, id, _)| closest(from, path, Some(&id)))
            .collect(),
        clear,
        renamed,
    }
}

/// The ids of `page`'s headings a link's `#id` most likely meant when the
/// page has no heading `id`, best first, as [`closest_targets`] ranks them
/// for a link to the page: what `ascribe resolve <page>#<id>` names.
pub fn closest_heading_ids(project: &Project, page: &RelPath, id: &str) -> Vec<String> {
    closest_headings(project, page, page, id)
        .targets
        .into_iter()
        .filter_map(|closest| closest.id)
        .collect()
}

/// The id of `page`'s heading a section named `id` clearly meant, when one
/// clearly wins as [`closest_heading_ids`] ranks them: the one a fix may
/// name without the author choosing.
pub fn clear_heading_id(project: &Project, page: &RelPath, id: &str) -> Option<String> {
    let ranked = closest_headings(project, page, page, id);
    if !ranked.clear {
        return None;
    }
    ranked.targets.into_iter().next().and_then(|c| c.id)
}

/// Whether a target `distance` edits from `written` is near enough to name
/// as the one meant: a third of its length at most, so `keys.md` is for
/// `key.md`, and `index.md` isn't for `new.md`.
fn near_enough(distance: usize, written: &str) -> bool {
    distance * 3 <= written.chars().count()
}

/// Whether each of `short`'s words starts one of `long`'s, in order, or one
/// of `long`'s starts it: `ask-instead` and `ask-instead-of-guessing`,
/// `sign-webhook` and `sign-webhooks-now`.
fn shares_words(short: &str, long: &str) -> bool {
    let words = |id: &str| -> Vec<String> {
        id.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let short = words(short);
    let mut long = words(long).into_iter();
    !short.is_empty()
        && short
            .iter()
            .all(|word| long.any(|other| word_matches(word, &other)))
}

/// Whether `word`, from the shorter id, stands for `other`: the same word,
/// its first three letters or more (`inst` for `install`), or a word that
/// starts it and is most of it (`webhook` for `webhooks`). A short word
/// such as `a` or `in` starts too many to stand for any of them.
fn word_matches(word: &str, other: &str) -> bool {
    let length = |w: &str| w.chars().count();
    word == other
        || (other.starts_with(word) && length(word) >= 3)
        || (word.starts_with(other) && length(other) >= 3 && length(other) * 3 >= length(word) * 2)
}

/// The pages a link to the missing page `written`, with the heading `id`,
/// most likely meant: a file whose name differs only in case first, then
/// pages with a heading whose id is `id`, then pages whose file name is
/// [`near_enough`] to the written one's, closest path first. Each keeps the
/// `#id` when it has the heading.
///
/// A page that's only somewhat like the path isn't offered: a fix an agent
/// may apply without reading it is right when it's there, so none is better
/// than an unrelated page.
fn closest_pages(
    project: &Project,
    from: &RelPath,
    written: &str,
    id: Option<&str>,
    actual: Option<&RelPath>,
) -> Ranked {
    let written = written.trim_start_matches("./");
    let name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_owned();
    let headed = id
        .map(|id| pages_with_heading(project, id))
        .unwrap_or_default();
    let has_heading = |path: &RelPath| headed.contains(path);
    let written_name = name(written);
    // The most edits the file name may be from the one written: a third of
    // its length.
    let name_bound = written_name.chars().count() / 3;
    // Every page but the case twin whose file name is near enough, or that
    // has the heading, ranked by how far its path is from the one written.
    // A sibling in the same folder is near by path however unlike its name
    // is, so the name decides which pages are offered.
    let mut scored: Vec<(usize, &RelPath)> = project
        .pages()
        .filter(|f| f.kind == FileKind::Page && Some(&f.path) != actual)
        .filter_map(|f| {
            let candidate = link_path(&f.path, from);
            if !has_heading(&f.path) {
                edit_distance_within(&written_name, &name(&candidate), name_bound)?;
            }
            Some((edit_distance(written, &candidate), &f.path))
        })
        .collect();
    scored.sort();
    let with_heading = scored
        .iter()
        .filter(|(_, path)| has_heading(path))
        .map(|(_, path)| *path);
    let near = scored
        .iter()
        .filter(|(_, path)| !has_heading(path))
        .map(|(_, path)| *path);
    // The first clearly wins when it's the case twin, the only page with the
    // heading, or, with none, the only page near.
    let clear = actual.is_some()
        || match with_heading.clone().count() {
            0 => scored.len() == 1,
            count => count == 1,
        };
    let targets = actual
        .into_iter()
        .chain(with_heading)
        .chain(near)
        .take(CLOSEST)
        .map(|path| closest(from, path, id.filter(|_| has_heading(path))))
        .collect();
    Ranked {
        targets,
        clear,
        renamed: None,
    }
}

/// The pages with a heading whose id is `id`, their own or from a fragment
/// they include. Only the files that have such a heading are expanded, so
/// looking costs little in a large project.
fn pages_with_heading(project: &Project, id: &str) -> BTreeSet<RelPath> {
    let mut candidates: BTreeSet<RelPath> = BTreeSet::new();
    for file in project.files().filter(|f| f.heading_by_id(id).is_some()) {
        match file.kind {
            FileKind::Page => {
                candidates.insert(file.path.clone());
            }
            FileKind::Fragment => candidates.extend(project.including_pages(&file.path)),
        }
    }
    // An include of one section of a fragment may leave the heading out.
    candidates.retain(|page| project.page_heading(page, id).is_some());
    candidates
}
