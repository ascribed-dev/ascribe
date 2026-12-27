//! A page as a reader of one build sees it: the page resolved for the build,
//! then written as one of the build's outputs writes it ([`emit_page`] with
//! the [`PlainEmitter`] or the [`SiteEmitter`]), without writing anything.
//! And a permalink's help, as the build's `_ascribe/help.json` has it
//! ([`permalink`]).

use std::path::Path;

use ascribe_core::RelPath;
use ascribe_emit::{
    EmitContext, Help, HelpEntry, PlainEmitter, SiteEmitter, emit_page, help, help_header,
    plain_section, split_frontmatter,
};
use ascribe_model::{Build, edit_distance};
use ascribe_resolve::{AstroRouter, FileKind, Project, ResolvedPage, closest_heading_ids};
use serde::Serialize;

use crate::{ASCRIBE_VERSION, QueryError, SCHEMA_VERSION};

/// Which output a page is written as, by the name `ascribe build --emit`
/// gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Emit {
    /// The plain Markdown output: fully resolved CommonMark with no HTML.
    #[default]
    Plain,
    /// The site output: Markdown with Ascribe's elements, as a site's
    /// integration receives it.
    Site,
}

/// How the plain form writes a link to a page of the project, by the name
/// `ascribe resolve --links` gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Links {
    /// As the build's page writes it: the page's address on the site.
    #[default]
    Site,
    /// As the page's path from the content root, and `#` and the heading's
    /// id, as `guides/setup.md#install`: what `ascribe resolve` takes back,
    /// for a reader of the docs as files. A link to a file or out of the
    /// project is written as it is under `Site`.
    Path,
}

impl Links {
    /// The plain emitter for `project` that writes links this way.
    fn plain(self, project: &Project) -> PlainEmitter {
        let plain = PlainEmitter::new(project.model()).with_html_links();
        match self {
            Links::Site => plain,
            Links::Path => plain.with_path_links(project),
        }
    }
}

/// What `ascribe resolve <PAGE> --format json` answers.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct Resolved {
    /// The version of this schema. It changes only when a field is removed
    /// or changes meaning.
    pub schema_version: u32,
    /// The release of Ascribe that wrote it, as `0.4.5`.
    pub ascribe_version: &'static str,
    /// The page, as a path from the content root.
    pub page: String,
    /// The build.
    pub build: String,
    /// Which output `text` is written as: `plain`, the build's plain
    /// Markdown output, or `site`, its site output.
    pub emit: Emit,
    /// Why the build doesn't publish the page, when it doesn't; `text` is
    /// empty then.
    pub not_published: Option<String>,
    /// The page's route in the build's site.
    pub route: Option<String>,
    /// For one section of the page (`<page>#<id>`), the id of its heading
    /// as asked for; `text` is then the section, in the plain form. Absent
    /// for the whole page.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// The page as the output `emit` names writes it: with its frontmatter
    /// first when asked for. For one section, the section alone.
    pub text: String,
}

/// The page at content path `path`, resolved for `build` and written as the
/// output `emit` names writes it; with `frontmatter`, its frontmatter first,
/// between `---` lines: the resolved frontmatter for the plain form, the site
/// output's own for the site form. The site form has no source anchors, and
/// its assets are named where a build would put them, not copied.
/// `project_root` is the directory of `ascribe.toml`. The plain form writes
/// a link to a page as `links` says; the site form, as the site output does.
///
/// # Errors
///
/// `path` isn't a page of the project, or the page can't be written.
pub fn resolve(
    project: &Project,
    project_root: &Path,
    path: &RelPath,
    build: &Build,
    emit: Emit,
    frontmatter: bool,
    links: Links,
) -> Result<Resolved, QueryError> {
    let asked = Asked {
        id: None,
        emit,
        frontmatter,
        links,
    };
    match page_or_section(project, project_root, path, build, asked)? {
        ResolvedSection::Found(resolved) => Ok(resolved),
        // Only a section can be missing; a page that isn't there is
        // `NotASource`.
        ResolvedSection::Missing { .. } => Err(QueryError::NotASource {
            path: path.to_string(),
        }),
    }
}

/// What `ascribe resolve <page>#<id>` finds.
#[derive(Debug)]
pub enum ResolvedSection {
    /// The section, or why the build leaves it out.
    Found(Resolved),
    /// The page has no heading with the id.
    Missing {
        /// The page's heading ids closest to the one asked for, best first,
        /// as `ascribe link` ranks them.
        closest: Vec<String>,
    },
}

/// The section of the page at content path `path` whose heading has the id
/// `id`, resolved for `build`: the heading and everything under it, to the
/// next heading at its level or above, as the plain output writes it in the
/// page. The id is the one a link writes after `#`, or the heading's anchor
/// on the published page. When the page has the heading but the build
/// leaves it out, the answer's `not_published` says so, as for a page the
/// build doesn't publish. `project_root` is the directory of `ascribe.toml`.
/// A link to a page is written as `links` says.
///
/// # Errors
///
/// `path` isn't a page of the project, or the page can't be written.
pub fn resolve_section(
    project: &Project,
    project_root: &Path,
    path: &RelPath,
    id: &str,
    build: &Build,
    links: Links,
) -> Result<ResolvedSection, QueryError> {
    let asked = Asked {
        id: Some(id),
        emit: Emit::Plain,
        frontmatter: false,
        links,
    };
    page_or_section(project, project_root, path, build, asked)
}

/// What [`page_or_section`] is asked for.
struct Asked<'a> {
    /// The heading's id, for one section.
    id: Option<&'a str>,
    emit: Emit,
    frontmatter: bool,
    links: Links,
}

/// [`resolve`], or with an id, [`resolve_section`].
fn page_or_section(
    project: &Project,
    project_root: &Path,
    path: &RelPath,
    build: &Build,
    asked: Asked<'_>,
) -> Result<ResolvedSection, QueryError> {
    let Asked {
        id,
        emit,
        frontmatter,
        links,
    } = asked;
    let file = project.file(path).ok_or_else(|| QueryError::NotASource {
        path: path.to_string(),
    })?;
    if file.kind == FileKind::Fragment {
        return Err(QueryError::NotAPage {
            path: path.to_string(),
        });
    }
    let mut answer = Resolved {
        schema_version: SCHEMA_VERSION,
        ascribe_version: ASCRIBE_VERSION,
        page: path.to_string(),
        build: build.name.clone(),
        emit,
        not_published: None,
        route: None,
        id: id.map(str::to_owned),
        text: String::new(),
    };
    if let Some(reason) = project.dropped(path, build) {
        answer.not_published = Some(format!(
            "build `{}` doesn't publish `{path}`: {}",
            build.name,
            reason.explanation()
        ));
        return Ok(ResolvedSection::Found(answer));
    }
    // An older line's addresses are under its folder, as its output's are.
    let project = project.for_build(build);
    let project = project.as_ref();
    let router = AstroRouter::from_consumer(&project.model().consumer);
    let Some(page) = project.resolve_page(path, build, &router) else {
        return Err(QueryError::NotAPage {
            path: path.to_string(),
        });
    };
    let cx = EmitContext::new(project, project_root, build);
    if let Some(id) = id {
        let plain = links.plain(project);
        let section =
            anchor(&page, id).and_then(|anchor| plain_section(&cx, &plain, &page, &anchor));
        match section {
            Some(text) => answer.text = text,
            // A heading of the page that this build leaves out.
            None if project.page_heading(path, id).is_some() => {
                answer.not_published = Some(format!(
                    "build `{}` publishes `{path}` without its heading `#{id}`",
                    build.name
                ));
                return Ok(ResolvedSection::Found(answer));
            }
            None => {
                return Ok(ResolvedSection::Missing {
                    closest: closest_heading_ids(project, path, id),
                });
            }
        }
        answer.route = Some(page.route.clone());
        return Ok(ResolvedSection::Found(answer));
    }
    match emit {
        Emit::Plain => {
            // One page alone: a link keeps its page's HTML address, since
            // the anchors its fragment has in another page's Markdown are
            // the build's to work out (decision #1023); or, asked, its path.
            let plain = links.plain(project);
            let emitted = emit_page(&plain, &cx, &page)?;
            if frontmatter && let Some(value) = page.frontmatter.as_ref().filter(|v| !v.is_null()) {
                // A value parsed from YAML always writes back as YAML; were it
                // not to, the page is still worth showing without its
                // frontmatter.
                let yaml = ascribe_core::yaml::to_string(value).unwrap_or_default();
                answer.text.push_str("---\n");
                answer.text.push_str(&yaml);
                if !yaml.ends_with('\n') {
                    answer.text.push('\n');
                }
                answer.text.push_str("---\n\n");
            }
            answer.text.push_str(&emitted.text);
        }
        Emit::Site => {
            // The site output's file, as `ascribe build --emit site` writes
            // it: its frontmatter block, then the body.
            let emitted = emit_page(&SiteEmitter::new(project.model()), &cx, &page)?;
            answer.text = if frontmatter {
                emitted.text
            } else {
                split_frontmatter(&emitted.text).1.to_owned()
            };
        }
    }
    answer.route = Some(page.route.clone());
    Ok(ResolvedSection::Found(answer))
}

/// The anchor on `page` of the heading `id` names: the heading whose anchor
/// it is, else the first whose id in its own file it is, a heading of the
/// page's own file before one an include brings in.
fn anchor(page: &ResolvedPage, id: &str) -> Option<String> {
    let mut by_anchor = None;
    let mut own = None;
    let mut included = None;
    for block in &page.blocks {
        block.visit(&mut |b| {
            let Some(ids) = &b.heading else { return };
            if ids.page_id == id && by_anchor.is_none() {
                by_anchor = Some(ids.page_id.clone());
            } else if ids.source_id == id {
                let slot = if b.via.is_empty() {
                    &mut own
                } else {
                    &mut included
                };
                if slot.is_none() {
                    *slot = Some(ids.page_id.clone());
                }
            }
        });
    }
    by_anchor.or(own).or(included)
}

/// What `ascribe resolve go:<name> --format json` answers: the name's entry
/// as the build's `_ascribe/help.json` writes it, with the file's `version`,
/// `build`, and `line`.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "json-schema", derive(schemars::JsonSchema))]
pub struct ResolvedPermalink {
    /// The version of this schema. It changes only when a field is removed
    /// or changes meaning.
    pub schema_version: u32,
    /// The release of Ascribe that wrote it, as `0.4.5`.
    pub ascribe_version: &'static str,
    /// The version of `help.json`'s format, which this shares. A later
    /// version adds keys and changes none of these.
    pub version: u32,
    /// The build, without its line.
    pub build: String,
    /// The line, for a line of a versioned build that has more than one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// The permalink's name, as asked for.
    pub name: String,
    /// Its entry.
    #[serde(flatten)]
    pub entry: HelpEntry,
}

/// What a build has under a permalink's name.
#[derive(Debug)]
pub enum PermalinkHelp {
    /// Its entry.
    Found(Box<ResolvedPermalink>),
    /// The permalink is retired.
    Retired {
        /// Why, as `ascribe.addresses` writes it.
        reason: String,
    },
    /// The permalink was moved to a page.
    Moved {
        /// Where its address leads now, as `ascribe.addresses` writes it.
        to: String,
    },
    /// The build publishes no permalink by the name.
    Missing {
        /// The names it publishes closest to the one asked for, at most
        /// three.
        closest: Vec<String>,
    },
}

/// The help `build` gives for the permalink `name`: its entry in the build's
/// `_ascribe/help.json`, from the function that writes the file, so the two
/// can't disagree; a link to a page in its text is written as `links`
/// says. `project_root` is the directory of `ascribe.toml`.
pub fn permalink(
    project: &Project,
    project_root: &Path,
    name: &str,
    build: &Build,
    links: Links,
) -> PermalinkHelp {
    // An older line's addresses are under its folder, as its output's are.
    let project = project.for_build(build);
    let project = project.as_ref();
    let router = AstroRouter::from_consumer(&project.model().consumer);
    let resolved = project.resolve_build(build, &router);
    let cx = EmitContext::new(project, project_root, build);
    // The file's own text, unless links are asked for as paths.
    let plain = match links {
        Links::Site => PlainEmitter::new(project.model()),
        Links::Path => PlainEmitter::new(project.model()).with_path_links(project),
    };
    match help(&cx, &plain, &resolved, name) {
        Help::Entry(entry) => {
            let (version, build, line) = help_header(&cx);
            PermalinkHelp::Found(Box::new(ResolvedPermalink {
                schema_version: SCHEMA_VERSION,
                ascribe_version: ASCRIBE_VERSION,
                version,
                build: build.to_owned(),
                line: line.map(str::to_owned),
                name: name.to_owned(),
                entry,
            }))
        }
        Help::Retired { reason } => PermalinkHelp::Retired { reason },
        Help::Moved { to } => PermalinkHelp::Moved { to },
        Help::Missing { names } => PermalinkHelp::Missing {
            closest: closest(&names, name),
        },
    }
}

/// The names closest to `given`, at most three: within a third of its
/// length in edits, or containing it.
fn closest(names: &[String], given: &str) -> Vec<String> {
    let mut scored: Vec<(usize, &String)> = names
        .iter()
        .map(|name| (edit_distance(given, name), name))
        .filter(|(distance, name)| {
            *distance <= (given.len() / 3).max(2) || (!given.is_empty() && name.contains(given))
        })
        .collect();
    scored.sort();
    scored
        .into_iter()
        .take(3)
        .map(|(_, name)| name.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    /// The site form of every page of Quill, for each of its builds and
    /// lines, is the file `emit_page` writes for it with the build's
    /// `SiteEmitter`: whole with its frontmatter, and its body without.
    #[test]
    fn the_site_form_is_the_site_outputs_file() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/quill");
        let loaded = ascribe_check::load(&root.join("ascribe.toml"))
            .map(|w| ascribe_check::Project::new(w.snapshot()))
            .expect("Quill loads");
        let index = loaded.index();
        let mut compared = 0;
        for build in &loaded.model().builds {
            let project = index.for_build(build);
            let project = project.as_ref();
            let router = AstroRouter::from_consumer(&project.model().consumer);
            let cx = EmitContext::new(project, &root, build);
            let emitter = SiteEmitter::new(project.model());
            let paths: Vec<RelPath> = index.pages().map(|file| file.path.clone()).collect();
            for path in paths {
                let whole =
                    resolve(index, &root, &path, build, Emit::Site, true, Links::Site).unwrap();
                let body =
                    resolve(index, &root, &path, build, Emit::Site, false, Links::Site).unwrap();
                assert_eq!(whole.emit, Emit::Site);
                if whole.not_published.is_some() {
                    assert!(whole.text.is_empty() && body.text.is_empty());
                    continue;
                }
                let page = project.resolve_page(&path, build, &router).unwrap();
                let file = emit_page(&emitter, &cx, &page).unwrap().text;
                assert_eq!(whole.text, file, "{path} in {}", build.name);
                assert_eq!(
                    body.text,
                    split_frontmatter(&file).1,
                    "{path} in {}",
                    build.name
                );
                assert!(!body.text.starts_with("---\n"), "{path} in {}", build.name);
                compared += 1;
            }
        }
        assert!(compared > 10, "only {compared} pages compared");
    }

    /// With the outputs for agents on, the plain form keeps a link's HTML
    /// address, as it did before the agents' Markdown linked to Markdown: a
    /// link to a heading with an `@id` keeps the page id.
    #[test]
    fn the_plain_form_links_to_pages_by_their_html_address() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/astro-site");
        let loaded = ascribe_check::load(&root.join("ascribe.toml"))
            .map(|w| ascribe_check::Project::new(w.snapshot()))
            .expect("the example loads");
        let index = loaded.index();
        let build = &loaded.model().builds[0];
        let path = RelPath::parse("Reference/Options.md").unwrap();
        let text = resolve(index, &root, &path, build, Emit::Plain, false, Links::Site)
            .unwrap()
            .text;
        assert!(
            text.contains("(https://docs.example.com/docs/guides/my-setup#weave-config)"),
            "{text}"
        );
        assert!(!text.contains("my-setup.md"), "{text}");
    }

    /// With links as paths, the plain form writes a link to a page as the
    /// page's path from the content root and the heading's page id, which
    /// `resolve_section` takes back, and leaves a picture as it was.
    #[test]
    fn links_as_paths_are_paths_from_the_content_root() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/astro-site");
        let loaded = ascribe_check::load(&root.join("ascribe.toml"))
            .map(|w| ascribe_check::Project::new(w.snapshot()))
            .expect("the example loads");
        let index = loaded.index();
        let build = &loaded.model().builds[0];
        let path = RelPath::parse("Reference/Options.md").unwrap();
        let site = resolve(index, &root, &path, build, Emit::Plain, false, Links::Site)
            .unwrap()
            .text;
        let text = resolve(index, &root, &path, build, Emit::Plain, false, Links::Path)
            .unwrap()
            .text;
        assert!(
            text.contains("(<Guides/My Setup.md#weave-config>)"),
            "{text}"
        );
        assert!(!text.contains("guides/my-setup"), "{text}");
        // Only the link changed: the picture and the pointer to llms.txt
        // keep their addresses.
        assert_eq!(
            text.replace("(<Guides/My Setup.md#weave-config>)", ""),
            site.replace(
                "(https://docs.example.com/docs/guides/my-setup#weave-config)",
                ""
            ),
        );
        let target = RelPath::parse("Guides/My Setup.md").unwrap();
        let section =
            resolve_section(index, &root, &target, "weave-config", build, Links::Path).unwrap();
        assert!(
            matches!(&section, ResolvedSection::Found(found) if !found.text.is_empty()),
            "{section:?}"
        );
    }
}
