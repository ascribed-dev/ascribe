//! The archive of Quill's `self-managed 3.4`, in memory: what's in the
//! folder, and that it needs nothing else. The end-to-end suite opens it in
//! a browser (`examples/astro-site/test/e2e/archive.test.ts`).

#![allow(clippy::expect_used, clippy::panic)]

use crate::support;

use std::collections::BTreeMap;

use ascribe_core::RelPath;
use ascribe_emit::{
    Archive, ArchiveOptions, Contents, FileKind, IMAGES_SCRIPT, RELOAD_SCRIPT, RELOAD_STAMP,
    archive, export, preview,
};
use support::{load, load_changed, quill};

fn archived(current: Option<&str>) -> Archive {
    let root = quill();
    let project = load(&root);
    let line = ascribe_model::named_line("self-managed 3.4")
        .expect("a line")
        .1;
    let build = project
        .model()
        .line_build("site", &line)
        .expect("the line's build");
    let options = ArchiveOptions {
        current: current.map(str::to_owned),
    };
    archive(&project, &root, &build, &options).expect("archived")
}

/// Each text file by its path.
fn texts(archive: &Archive) -> BTreeMap<String, String> {
    archive
        .files
        .iter()
        .filter_map(|f| match &f.contents {
            Contents::Text(text) => Some((f.path.to_string(), text.clone())),
            Contents::Copy(_) => None,
        })
        .collect()
}

/// The value of every `name="…"` in `html`.
fn values<'a>(html: &'a str, name: &str) -> Vec<&'a str> {
    let open = format!(" {name}=\"");
    html.match_indices(&open)
        .filter_map(|(at, _)| {
            let start = at + open.len();
            html[start..].find('"').map(|len| &html[start..start + len])
        })
        .collect()
}

/// The preview of Quill's `self-managed 3.4` line.
fn previewed() -> (Archive, String) {
    let root = quill();
    let project = load(&root);
    let line = ascribe_model::named_line("self-managed 3.4")
        .expect("a line")
        .1;
    let build = project
        .model()
        .line_build("site", &line)
        .expect("the line's build");
    let previewed = preview(&project, &root, &build).expect("previewed");
    (previewed, build.name)
}

/// `ascribe preview`'s rendering of a build is the archive's: the same
/// files, the same bytes but for the statement at the top of each page,
/// what each page's title says it's of, the search box's label, and the
/// reload script each page loads, with that script and its stamp beside
/// them.
#[test]
fn a_preview_is_the_archive_with_its_own_statement() {
    let (previewed, build) = previewed();
    let archived = archived(None);
    let paths = |a: &Archive| {
        a.files
            .iter()
            .map(|f| f.path.to_string())
            .collect::<Vec<_>>()
    };
    let mut expected = paths(&archived);
    expected.push(RELOAD_SCRIPT.to_owned());
    expected.sort();
    // The stamp last, so it's written after the files it stands for.
    expected.push(RELOAD_STAMP.to_owned());
    assert_eq!(paths(&previewed), expected);
    assert_eq!(previewed.pages, archived.pages);
    let statement =
        "<p>Documentation for self-managed 3.4. This version is no longer maintained.</p>";
    let previewing = format!(
        "<p>A preview of build <code>{build}</code>, written by <code>ascribe preview</code>. The published site has its own look.</p>",
    );
    let archived = texts(&archived);
    for (path, text) in texts(&previewed) {
        if path == RELOAD_SCRIPT || path == RELOAD_STAMP {
            continue;
        }
        let root = match path.matches('/').count() {
            0 => "./".to_owned(),
            depth => "../".repeat(depth),
        };
        let expected = archived[&path]
            .replace(statement, &previewing)
            .replace(
                " · self-managed 3.4</title>",
                &format!(" · {build} preview</title>"),
            )
            .replace(
                "/\" defer></script>",
                &format!("/\" data-label=\"Search build {build}\" defer></script>"),
            )
            .replace(
                "\n<title>",
                &format!(
                    "\n<script src=\"{root}{RELOAD_SCRIPT}\" data-stamp=\"{root}{RELOAD_STAMP}\" defer></script>\n<title>"
                ),
            );
        assert_eq!(text, expected, "{path}");
    }
}

/// With `[project] name`, a preview's titles and search box name the
/// project, not the build, and `preview-banner = false` leaves its statement
/// out; everything else is the same (decision #1430).
#[test]
fn a_named_preview_names_the_project_and_can_drop_its_statement() {
    let root = quill();
    let (plain, build) = previewed();
    let line = ascribe_model::named_line("self-managed 3.4")
        .expect("a line")
        .1;
    for banner in [true, false] {
        let project = load_changed(&root, |model| {
            model.project.name = Some("Field handbook".to_owned());
            model.project.preview_banner = banner;
        });
        let line_build = project
            .model()
            .line_build("site", &line)
            .expect("the line's build");
        let named = preview(&project, &root, &line_build).expect("previewed");
        assert_eq!(named.name, "Field handbook");
        let statement = format!(
            "<header class=\"archive-statement\">\n<p>A preview of build <code>{build}</code>, written by <code>ascribe preview</code>. The published site has its own look.</p>\n</header>\n",
        );
        let plain = texts(&plain);
        for (path, text) in texts(&named) {
            if path == RELOAD_STAMP {
                continue;
            }
            let mut expected = plain[&path]
                .replace(
                    &format!(" · {build} preview</title>"),
                    " · Field handbook</title>",
                )
                .replace(
                    &format!("data-label=\"Search build {build}\""),
                    "data-label=\"Search Field handbook\"",
                );
            if !banner {
                expected = expected.replace(&statement, "");
            }
            assert_eq!(text, expected, "{path}, banner {banner}");
        }
    }
}

/// `ascribe export`'s rendering of a build is the archive's: the same
/// files, the same bytes but for the statement, which it has none of, what
/// each page's title says it's of, the documentation's name, and the
/// search box's label (decision #1426).
#[test]
fn an_export_is_the_archive_with_no_statement_and_the_docs_name() {
    let root = quill();
    let project = load(&root);
    let line = ascribe_model::named_line("self-managed 3.4")
        .expect("a line")
        .1;
    let build = project
        .model()
        .line_build("site", &line)
        .expect("the line's build");
    let exported = export(&project, &root, &build).expect("exported");
    let archived = archived(None);
    let paths = |a: &Archive| {
        a.files
            .iter()
            .map(|f| f.path.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(paths(&exported), paths(&archived));
    // Quill has no root page, so the documentation is named by its build.
    let name = exported.name.clone();
    assert_eq!(name, "site");
    let statement = "<header class=\"archive-statement\">\n<p>Documentation for self-managed 3.4. This version is no longer maintained.</p>\n</header>\n";
    let archived = texts(&archived);
    for (path, text) in texts(&exported) {
        let expected = archived[&path]
            .replace(statement, "")
            .replace(
                &format!("<title>{name} · self-managed 3.4</title>"),
                &format!("<title>{name}</title>"),
            )
            .replace(" · self-managed 3.4</title>", &format!(" · {name}</title>"))
            .replace(
                "/\" defer></script>",
                &format!("/\" data-label=\"Search {name}\" defer></script>"),
            );
        assert_eq!(text, expected, "{path}");
    }
}

/// With `[images] enlarge = false`, no page loads the pictures' script, the
/// folder doesn't have it, and no picture is marked for it: pictures are
/// left as written. Everything else is as it was.
#[test]
fn with_enlarge_off_an_archive_has_no_pictures_script() {
    let root = quill();
    let line = ascribe_model::named_line("self-managed 3.4")
        .expect("a line")
        .1;
    let archive_with = |enlarge: bool| {
        let project = load_changed(&root, |model| model.enlarge_images = enlarge);
        let build = project
            .model()
            .line_build("site", &line)
            .expect("the line's build");
        let options = ArchiveOptions { current: None };
        archive(&project, &root, &build, &options).expect("archived")
    };
    let on = texts(&archive_with(true));
    let off = texts(&archive_with(false));
    assert!(on.contains_key(IMAGES_SCRIPT));
    assert!(!off.contains_key(IMAGES_SCRIPT));
    let mut pictures = 0;
    for (path, html) in off.iter().filter(|(p, _)| p.ends_with(".html")) {
        assert!(!html.contains(IMAGES_SCRIPT), "{path}");
        assert!(!html.contains("data-ascribe-enlarge"), "{path}");
        pictures += html.matches("<img ").count();
        let with = on.get(path).expect("the same page with it on");
        let script = "<script src=\"";
        let unmarked = with
            .lines()
            .filter(|line| !(line.starts_with(script) && line.contains(IMAGES_SCRIPT)))
            .collect::<Vec<_>>()
            .join("\n")
            .replace(" data-ascribe-enlarge=\"\"", "");
        assert_eq!(
            unmarked,
            html.lines().collect::<Vec<_>>().join("\n"),
            "{path}"
        );
    }
    assert!(pictures > 0, "the line's pages have no picture to check");
}

/// The reload script is the preview's alone: no page of an archive loads
/// it, and the archive's folder doesn't have it or its stamp.
#[test]
fn an_archive_has_no_reload_script() {
    let archive = archived(Some("https://quill.example/docs/"));
    for file in &archive.files {
        let path = file.path.as_str();
        assert!(path != RELOAD_SCRIPT && path != RELOAD_STAMP, "{path}");
    }
    for (path, text) in texts(&archive) {
        assert!(!text.contains(RELOAD_SCRIPT), "{path}");
        assert!(!text.contains("data-stamp"), "{path}");
    }
}

/// The preview's stamp is its last file, so the store moves it into place
/// after the files it stands for: a page that reloads on a new stamp gets
/// the new pages, stylesheet, and search index.
#[test]
fn a_preview_s_stamp_is_its_last_file() {
    let (previewed, _) = previewed();
    let last = previewed.files.last().expect("a file");
    assert_eq!(last.path.as_str(), RELOAD_STAMP);
    let rest: Vec<&str> = previewed.files[..previewed.files.len() - 1]
        .iter()
        .map(|f| f.path.as_str())
        .collect();
    assert!(rest.is_sorted(), "{rest:?}");
}

/// The preview's stamp is one line, the same for the same files.
#[test]
fn a_preview_s_stamp_is_one_line_the_same_for_the_same_files() {
    let stamp = |a: &Archive| texts(a)[RELOAD_STAMP].clone();
    let (first, _) = previewed();
    let (again, _) = previewed();
    let line = stamp(&first);
    assert_eq!(line.lines().count(), 1, "{line}");
    assert!(line.ends_with('\n'), "{line}");
    assert_eq!(line, stamp(&again));
}

#[test]
fn the_folder_has_the_pages_their_assets_and_its_own_files() {
    let archive = archived(None);
    let paths: Vec<String> = archive.files.iter().map(|f| f.path.to_string()).collect();
    assert_eq!(
        paths,
        [
            "_fragments/prerequisites.png",
            "all.html",
            "configure-legacy.html",
            "images.js",
            "index.html",
            "install-agent.html",
            "keys.html",
            "playground.png",
            "quickstart.html",
            "robots.txt",
            "search-index.js",
            "search.js",
            "style.css",
            "upgrade.html",
        ]
    );
    assert_eq!(archive.pages, 5);
    assert_eq!(archive.contents.as_str(), "index.html");
    assert_eq!(
        texts(&archive)["robots.txt"],
        "User-agent: *\nDisallow: /\n"
    );
}

#[test]
fn every_link_and_image_in_the_folder_leads_to_a_file_in_it() {
    let archive = archived(None);
    let files: Vec<String> = archive.files.iter().map(|f| f.path.to_string()).collect();
    for (path, html) in texts(&archive).iter().filter(|(p, _)| p.ends_with(".html")) {
        let dir = RelPath::parse(path)
            .expect("a path")
            .parent()
            .expect("a folder");
        for value in values(html, "href").into_iter().chain(values(html, "src")) {
            if value.starts_with('#') || value.starts_with("https://") {
                continue;
            }
            let file = value.split('#').next().unwrap_or_default();
            let target = dir.join(file).expect("a path");
            assert!(
                files.contains(&target.to_string()),
                "{path} links to {value}, which isn't in the folder"
            );
        }
    }
}

#[test]
fn every_page_says_what_it_is_keeps_crawlers_out_and_runs_only_its_own_scripts() {
    let archive = archived(Some("https://docs.quill.dev/"));
    for (path, html) in texts(&archive).iter().filter(|(p, _)| p.ends_with(".html")) {
        assert!(
            html.contains(
                "Documentation for self-managed 3.4. This version is no longer maintained."
            ),
            "{path}"
        );
        assert!(
            html.contains(
                "<a href=\"https://docs.quill.dev/\">Read the current documentation.</a>"
            ),
            "{path}"
        );
        assert!(
            html.contains("<meta name=\"robots\" content=\"noindex\">"),
            "{path}"
        );
        assert!(
            html.contains(
                "<meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'self' file:\">"
            ),
            "{path}"
        );
        let root = match path.matches('/').count() {
            0 => "./".to_owned(),
            depth => "../".repeat(depth),
        };
        // The script that opens a picture larger, in every page's head,
        // with `[images] enlarge` on, as it is by default.
        let images = format!("<script src=\"{root}{IMAGES_SCRIPT}\" defer></script>\n<title>");
        assert!(html.contains(&images), "{path}");
        let scripts = html.matches("<script").count();
        if path == "all.html" {
            assert_eq!(scripts, 1, "{path}");
        } else {
            assert_eq!(scripts, 2, "{path}");
            assert!(
                html.contains(
                    "<script src=\"./search.js\" data-index=\"./search-index.js\" data-root=\"./\" defer></script>"
                ),
                "{path}"
            );
        }
    }
}

#[test]
fn the_search_index_has_each_page_by_heading_with_its_code() {
    let archive = archived(None);
    assert_eq!(
        archive.search_index,
        texts(&archive)["search-index.js"].len()
    );
    let script = &texts(&archive)["search-index.js"];
    let json = script
        .split_once(" = ")
        .and_then(|(_, rest)| rest.strip_suffix(";\n"))
        .expect("the index's JSON");
    let index: serde_json::Value = serde_json::from_str(json).expect("JSON");
    let pages = index["pages"].as_array().expect("pages");
    let hrefs: Vec<&str> = pages.iter().filter_map(|p| p["href"].as_str()).collect();
    assert_eq!(
        hrefs,
        [
            "keys.html",
            "configure-legacy.html",
            "install-agent.html",
            "quickstart.html",
            "upgrade.html",
        ],
        "in reading order"
    );
    let install = &pages[2];
    assert_eq!(install["title"], "Install the Quill agent");
    let section = install["sections"]
        .as_array()
        .expect("sections")
        .iter()
        .find(|s| s["id"] == "install-agent")
        .expect("the heading");
    assert_eq!(section["heading"], "Install the agent");
    let text = section["text"].as_str().expect("text");
    assert!(text.contains("npm install -g @quill/agent"), "{text}");
    assert!(text.contains("quill --version"), "{text}");
}

#[test]
fn a_link_out_of_the_line_is_its_text_and_listed() {
    let archive = archived(None);
    let upgrade = &texts(&archive)["upgrade.html"];
    assert!(upgrade.contains("3.5 adds webhooks, and"), "{upgrade}");
    assert!(!upgrade.contains("data-ascribe-release-line"));
    let unlinked: Vec<String> = archive
        .unlinked
        .iter()
        .map(|u| format!("{} {} {:?} {}", u.page, u.href, u.line, u.text))
        .collect();
    assert_eq!(unlinked, ["upgrade.md /webhooks/ Some(\"3.5\") webhooks"]);
}

#[test]
fn every_page_is_in_the_sidebar_of_every_other_and_in_all_html_once() {
    let archive = archived(None);
    let texts = texts(&archive);
    let pages: Vec<&str> = archive
        .files
        .iter()
        .filter(|f| f.kind == FileKind::Page)
        .map(|f| f.path.as_str())
        .collect();
    for (path, html) in texts
        .iter()
        .filter(|(p, _)| p.ends_with(".html") && *p != "all.html")
    {
        let sidebar = &html[html.find("archive-sidebar").expect("a sidebar")..];
        let sidebar = &sidebar[..sidebar.find("</nav>").expect("its end")];
        for page in &pages {
            assert!(
                sidebar.contains(&format!("href=\"./{page}\"")),
                "{path}: {page}"
            );
        }
    }
    let all = &texts["all.html"];
    assert_eq!(all.matches("<article>").count(), pages.len());
    assert!(!all.contains("archive-sidebar"));
}

#[test]
fn an_archive_is_the_same_bytes_made_twice() {
    let (a, b) = (archived(None), archived(None));
    assert_eq!(texts(&a), texts(&b));
}

/// A project with folders and a root page, its line 2.0 planned.
const FOLDERS: &str = r#"spec = "0.1"

[dimensions.product]
values = ["app"]

[releases.app]
live = ["1.0"]
planned = ["2.0"]

[builds.site]
availability = "badge"
versions = "app"
"#;

#[test]
fn sections_are_named_by_their_own_page_and_the_contents_page_moves_aside_for_the_root() {
    let project = support::memory_project(
        FOLDERS,
        &[
            (
                "index.md",
                "---\ntitle: Home\n---\n\nSee [b](guide/b.md).\n",
            ),
            ("guide/index.md", "---\ntitle: The guide\n---\n\nText.\n"),
            (
                "guide/b.md",
                "---\ntitle: B\n---\n\nBack [home](../index.md).\n",
            ),
            (
                "guide/a.md",
                "---\ntitle: A\navailable: app 2.0\n---\n\nNew.\n",
            ),
            ("ref/z.md", "---\ntitle: Z\n---\n\nText.\n"),
        ],
    );
    let line = ascribe_model::named_line("app 2.0").expect("a line").1;
    let build = project
        .model()
        .line_build("site", &line)
        .expect("a planned line's build");
    assert_eq!(build.name, "site@2.0");
    let archive = archive(
        &project,
        std::path::Path::new("/nowhere"),
        &build,
        &ArchiveOptions::default(),
    )
    .expect("archived");
    assert_eq!(archive.contents.as_str(), "contents.html");
    let texts = texts(&archive);
    let b = &texts["guide/b.html"];
    assert!(b.contains("<a href=\"../index.html\">home</a>"), "{b}");
    assert!(
        b.contains("<link rel=\"stylesheet\" href=\"../style.css\">"),
        "{b}"
    );
    let sidebar = &b[b.find("archive-sidebar").expect("a sidebar")..];
    let sidebar = &sidebar[..sidebar.find("</nav>").expect("its end")];
    assert_eq!(
        values(sidebar, "href"),
        [
            "../contents.html",
            "../index.html",
            "./index.html",
            "./a.html",
            "./b.html",
            "../ref/z.html"
        ]
    );
    assert!(
        sidebar.contains("<p class=\"archive-folder\">The guide</p>"),
        "{sidebar}"
    );
    assert!(
        sidebar.contains("<p class=\"archive-folder\">Ref</p>"),
        "{sidebar}"
    );
    assert!(
        b.contains("<a rel=\"prev\" href=\"./a.html\">Previous: A</a>"),
        "{b}"
    );
    assert!(
        b.contains("<a rel=\"next\" href=\"../ref/z.html\">Next: Z</a>"),
        "{b}"
    );
    let all = &texts["all.html"];
    assert!(all.contains("<a href=\"./index.html\">home</a>"), "{all}");
}

/// The source paths of `_ascribe/nav.json`'s pages as `sidebar()` in
/// `@ascribed/astro` draws them: the root's own page and its pages that
/// aren't beside a top folder, and each top section's group, the root's
/// after the top sections its `after` counts.
fn sidebar_order(nav: &serde_json::Value) -> Vec<String> {
    let root = &nav["root"];
    let source = |page: &serde_json::Value| page["source"].as_str().map(str::to_owned);
    let sections = root["sections"].as_array().cloned().unwrap_or_default();
    let after = root["after"]
        .as_u64()
        .map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX))
        .min(sections.len());
    let beside: Vec<String> = sections.iter().filter_map(|s| source(&s["page"])).collect();
    let mut out = Vec::new();
    for section in &sections[..after] {
        reading_order(section, true, &mut out);
    }
    out.extend(source(&root["page"]));
    out.extend(
        root["pages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(source)
            .filter(|page| !beside.contains(page)),
    );
    for section in &sections[after..] {
        reading_order(section, true, &mut out);
    }
    out
}

/// The source paths of a section of `_ascribe/nav.json` in its group's
/// order: its own page, then its pages, each nested section whose own page
/// is one of them right after it, then the other nested sections.
fn reading_order(section: &serde_json::Value, own: bool, out: &mut Vec<String>) {
    let source = |page: &serde_json::Value| page["source"].as_str().map(str::to_owned);
    if own && let Some(page) = source(&section["page"]) {
        out.push(page);
    }
    let pages = section["pages"].as_array().cloned().unwrap_or_default();
    let nested = section["sections"].as_array().cloned().unwrap_or_default();
    let mut read = vec![false; nested.len()];
    for page in &pages {
        out.extend(source(page));
        for (at, n) in nested.iter().enumerate() {
            if !read[at] && source(&n["page"]).is_some() && source(&n["page"]) == source(page) {
                read[at] = true;
                reading_order(n, false, out);
            }
        }
    }
    for (n, read) in nested.iter().zip(read) {
        if !read {
            reading_order(n, true, out);
        }
    }
}

#[test]
fn an_archive_lists_the_pages_its_line_s_site_sidebar_lists_in_its_order() {
    let nav = "version = 1\n\n\
        [[sections]]\nfolder = \"ref/\"\nlabel = \"Look it up\"\n\n\
        [[sections]]\nfolder = \"guide/\"\npages = [\"b.md\", \"deep.md\"]\n";
    // Both lines live, so 1.0 is an older line, without what 2.0 adds.
    let model = FOLDERS.replace(
        "live = [\"1.0\"]\nplanned = [\"2.0\"]",
        "live = [\"2.0\", \"1.0\"]",
    );
    assert_ne!(model, FOLDERS, "the lines moved");
    let project = support::memory_project_with_files(
        &model,
        &[
            ("index.md", "---\ntitle: Home\n---\n\nText.\n"),
            ("guide/index.md", "---\ntitle: The guide\n---\n\nText.\n"),
            (
                "guide/a.md",
                "---\ntitle: A\navailable: app 2.0\n---\n\nNew.\n",
            ),
            ("guide/b.md", "---\ntitle: B\n---\n\nText.\n"),
            ("guide/deep.md", "---\ntitle: Deep\n---\n\nText.\n"),
            ("guide/deep/x.md", "---\ntitle: X\n---\n\nText.\n"),
            ("ref.md", "---\ntitle: Reference\n---\n\nText.\n"),
            ("ref/z.md", "---\ntitle: Z\n---\n\nText.\n"),
            ("zfaq.md", "---\ntitle: Zebra FAQ\n---\n\nText.\n"),
        ],
        &[("ascribe.nav", nav)],
    );
    for (line, expected) in [
        (
            "app 1.0",
            vec![
                "index.md",
                "zfaq.md",
                "ref.md",
                "ref/z.md",
                "guide/index.md",
                "guide/b.md",
                "guide/deep.md",
                "guide/deep/x.md",
            ],
        ),
        (
            "app 2.0",
            vec![
                "index.md",
                "zfaq.md",
                "ref.md",
                "ref/z.md",
                "guide/index.md",
                "guide/b.md",
                "guide/deep.md",
                "guide/deep/x.md",
                "guide/a.md",
            ],
        ),
    ] {
        let line = ascribe_model::named_line(line).expect("a line").1;
        let build = project
            .model()
            .line_build("site", &line)
            .expect("the line's build");
        // The line's site output, and its sidebar's reading order.
        let index = project.for_build(&build);
        let router = ascribe_resolve::AstroRouter::from_consumer(&index.model().consumer);
        let resolved = index.resolve_build(&build, &router);
        let cx = ascribe_emit::EmitContext::new(&index, std::path::Path::new("/nowhere"), &build);
        let site = ascribe_emit::emit(
            &ascribe_emit::SiteEmitter::new(index.model()),
            &cx,
            &resolved,
        )
        .expect("the site emits");
        let nav_json = site
            .files
            .iter()
            .find(|f| f.path.as_str() == "_ascribe/nav.json")
            .and_then(|f| match &f.contents {
                Contents::Text(text) => serde_json::from_str::<serde_json::Value>(text).ok(),
                Contents::Copy(_) => None,
            })
            .expect("the site's navigation");
        assert_eq!(
            sidebar_order(&nav_json),
            expected,
            "the site's sidebar of {line:?}"
        );
        // The archive's sidebar, on its contents page.
        let archive = archive(
            &project,
            std::path::Path::new("/nowhere"),
            &build,
            &ArchiveOptions::default(),
        )
        .expect("archived");
        let texts = texts(&archive);
        let contents = &texts["contents.html"];
        let side = &contents[contents.find("archive-sidebar").expect("a sidebar")..];
        let side = &side[..side.find("</nav>").expect("its end")];
        let hrefs: Vec<String> = values(side, "href")
            .into_iter()
            .skip(1)
            .map(|h| h.trim_start_matches("./").replace(".html", ".md"))
            .collect();
        assert_eq!(hrefs, expected, "the archive's sidebar of {line:?}");
        assert!(
            side.contains("<p class=\"archive-folder\">Look it up</p>"),
            "{side}"
        );
        assert!(
            side.contains("<li><a href=\"./guide/deep.html\">Deep</a>\n<ul>\n<li><a href=\"./guide/deep/x.html\">X</a></li>\n</ul>\n</li>"),
            "the nested section in its page's place: {side}"
        );
        // Previous and next go down the sidebar: from the root's last page
        // into the first group, `ref.md` beside `ref/` heading it.
        let faq = &texts["zfaq.html"];
        assert!(
            faq.contains("<a rel=\"next\" href=\"./ref.html\">Next: Reference</a>"),
            "{faq}"
        );
        let z = &texts["ref/z.html"];
        assert!(
            z.contains("<a rel=\"next\" href=\"../guide/index.html\">Next: The guide</a>"),
            "{z}"
        );
        let x = &texts["guide/deep/x.html"];
        assert!(
            x.contains("<a rel=\"prev\" href=\"../deep.html\">Previous: Deep</a>"),
            "{x}"
        );
    }
}

#[test]
fn an_archive_places_the_root_s_group_where_ascribe_nav_lists_it() {
    // `ref/` listed before `folder = ""`: the root's group comes after it,
    // in the site's sidebar and the archive's, and the home page still
    // opens reading order (decision #1558).
    let nav = "version = 1\n\n\
        [[sections]]\nfolder = \"ref/\"\n\n\
        [[sections]]\nfolder = \"\"\n";
    let project = support::memory_project_with_files(
        FOLDERS,
        &[
            ("index.md", "---\ntitle: Home\n---\n\nText.\n"),
            ("guide/index.md", "---\ntitle: The guide\n---\n\nText.\n"),
            ("ref.md", "---\ntitle: Reference\n---\n\nText.\n"),
            ("ref/z.md", "---\ntitle: Z\n---\n\nText.\n"),
            ("zfaq.md", "---\ntitle: Zebra FAQ\n---\n\nText.\n"),
        ],
        &[("ascribe.nav", nav)],
    );
    let expected = [
        "ref.md",
        "ref/z.md",
        "index.md",
        "zfaq.md",
        "guide/index.md",
    ];
    let line = ascribe_model::named_line("app 1.0").expect("a line").1;
    let build = project
        .model()
        .line_build("site", &line)
        .expect("the line's build");
    let index = project.for_build(&build);
    let router = ascribe_resolve::AstroRouter::from_consumer(&index.model().consumer);
    let resolved = index.resolve_build(&build, &router);
    let cx = ascribe_emit::EmitContext::new(&index, std::path::Path::new("/nowhere"), &build);
    let site = ascribe_emit::emit(
        &ascribe_emit::SiteEmitter::new(index.model()),
        &cx,
        &resolved,
    )
    .expect("the site emits");
    let nav_json = site
        .files
        .iter()
        .find(|f| f.path.as_str() == "_ascribe/nav.json")
        .and_then(|f| match &f.contents {
            Contents::Text(text) => serde_json::from_str::<serde_json::Value>(text).ok(),
            Contents::Copy(_) => None,
        })
        .expect("the site's navigation");
    assert_eq!(nav_json["root"]["after"], 1);
    assert_eq!(sidebar_order(&nav_json), expected);
    let archive = archive(
        &project,
        std::path::Path::new("/nowhere"),
        &build,
        &ArchiveOptions::default(),
    )
    .expect("archived");
    let texts = texts(&archive);
    let contents = &texts["contents.html"];
    let side = &contents[contents.find("archive-sidebar").expect("a sidebar")..];
    let side = &side[..side.find("</nav>").expect("its end")];
    let hrefs: Vec<String> = values(side, "href")
        .into_iter()
        .skip(1)
        .map(|h| h.trim_start_matches("./").replace(".html", ".md"))
        .collect();
    assert_eq!(hrefs, expected, "the archive's sidebar");
    // The home page has no previous, and leads into the first group.
    let home = &texts["index.html"];
    assert!(!home.contains("rel=\"prev\""), "{home}");
    assert!(
        home.contains("<a rel=\"next\" href=\"./ref.html\">Next: Reference</a>"),
        "{home}"
    );
    let faq = &texts["zfaq.html"];
    assert!(
        faq.contains("<a rel=\"prev\" href=\"./ref/z.html\">Previous: Z</a>"),
        "{faq}"
    );
}

#[test]
fn parts_order_nav_json_and_the_archive_alike() {
    // Two parts: `ref/` in Reference, listed first, and the root's group and
    // `guide/` in Write. Write's groups come first, in `nav.json`'s sections,
    // in its `parts`, and in the archive's sidebar (decision #1613).
    let nav = "version = 1\n\n\
        [[parts]]\nlabel = \"Write\"\n\n\
        [[parts]]\nlabel = \"Reference\"\n\n\
        [[sections]]\nfolder = \"ref/\"\npart = \"Reference\"\n\n\
        [[sections]]\nfolder = \"\"\n";
    let project = support::memory_project_with_files(
        FOLDERS,
        &[
            ("index.md", "---\ntitle: Home\n---\n\nText.\n"),
            ("guide/index.md", "---\ntitle: The guide\n---\n\nText.\n"),
            ("ref/z.md", "---\ntitle: Z\n---\n\nText.\n"),
            ("zfaq.md", "---\ntitle: Zebra FAQ\n---\n\nText.\n"),
        ],
        &[("ascribe.nav", nav)],
    );
    let expected = ["index.md", "zfaq.md", "guide/index.md", "ref/z.md"];
    let line = ascribe_model::named_line("app 1.0").expect("a line").1;
    let build = project
        .model()
        .line_build("site", &line)
        .expect("the line's build");
    let index = project.for_build(&build);
    let router = ascribe_resolve::AstroRouter::from_consumer(&index.model().consumer);
    let resolved = index.resolve_build(&build, &router);
    let cx = ascribe_emit::EmitContext::new(&index, std::path::Path::new("/nowhere"), &build);
    let site = ascribe_emit::emit(
        &ascribe_emit::SiteEmitter::new(index.model()),
        &cx,
        &resolved,
    )
    .expect("the site emits");
    let nav_json = site
        .files
        .iter()
        .find(|f| f.path.as_str() == "_ascribe/nav.json")
        .and_then(|f| match &f.contents {
            Contents::Text(text) => serde_json::from_str::<serde_json::Value>(text).ok(),
            Contents::Copy(_) => None,
        })
        .expect("the site's navigation");
    assert_eq!(
        nav_json["root"]["parts"],
        serde_json::json!([
            { "label": "Write", "groups": 2 },
            { "label": "Reference", "groups": 1 },
        ])
    );
    assert!(nav_json["root"].get("after").is_none());
    assert!(nav_json["root"]["sections"][0].get("parts").is_none());
    assert_eq!(sidebar_order(&nav_json), expected);
    let archive = archive(
        &project,
        std::path::Path::new("/nowhere"),
        &build,
        &ArchiveOptions::default(),
    )
    .expect("archived");
    let texts = texts(&archive);
    let contents = &texts["contents.html"];
    let side = &contents[contents.find("archive-sidebar").expect("a sidebar")..];
    let side = &side[..side.find("</nav>").expect("its end")];
    let hrefs: Vec<String> = values(side, "href")
        .into_iter()
        .skip(1)
        .map(|h| h.trim_start_matches("./").replace(".html", ".md"))
        .collect();
    assert_eq!(hrefs, expected, "the archive's sidebar");
    let guide = &texts["guide/index.html"];
    assert!(
        guide.contains("<a rel=\"next\" href=\"../ref/z.html\">Next: Z</a>"),
        "{guide}"
    );
}

/// The archive's text files of the line `app 1.0` of a project in memory
/// with `pages` and `ascribe.nav` as `nav`.
fn archived_with_nav(pages: &[(&str, &str)], nav: &str) -> BTreeMap<String, String> {
    let project = support::memory_project_with_files(FOLDERS, pages, &[("ascribe.nav", nav)]);
    let line = ascribe_model::named_line("app 1.0").expect("a line").1;
    let build = project
        .model()
        .line_build("site", &line)
        .expect("the line's build");
    let archive = archive(
        &project,
        std::path::Path::new("/nowhere"),
        &build,
        &ArchiveOptions::default(),
    )
    .expect("archived");
    texts(&archive)
}

/// The pages of the project the root's group's headings are tried on.
const HEADED_PAGES: &[(&str, &str)] = &[
    ("index.md", "---\ntitle: Home\n---\n\nText.\n"),
    ("about.md", "---\ntitle: About\n---\n\nText.\n"),
    ("guides/index.md", "---\ntitle: Guides\n---\n\nText.\n"),
    ("guides/setup.md", "---\ntitle: Setup\n---\n\nText.\n"),
    ("records/index.md", "---\ntitle: Records\n---\n\nText.\n"),
    ("records/first.md", "---\ntitle: First\n---\n\nText.\n"),
];

/// The sidebar of `html`, from its `<nav>` to its end.
fn sidebar_of(html: &str) -> &str {
    let side = &html[html.find("archive-sidebar").expect("a sidebar")..];
    &side[..side.find("</nav>").expect("its end")]
}

#[test]
fn a_labeled_root_group_after_a_section_is_headed_by_its_label() {
    // `folder = ""` after `guides/` with a label: its group is headed with
    // it, in the sidebar and on the contents page, so its pages don't read
    // as more of the guides (decision #1634).
    let nav = "version = 1\n\n\
        [[sections]]\nfolder = \"guides/\"\n\n\
        [[sections]]\nfolder = \"\"\nlabel = \"More\"\n\n\
        [[sections]]\nfolder = \"records/\"\n";
    let texts = archived_with_nav(HEADED_PAGES, nav);
    let side = sidebar_of(&texts["about.html"]);
    let headings: Vec<&str> = side
        .match_indices("<p class=\"archive-folder\">")
        .map(|(at, open)| {
            let rest = &side[at + open.len()..];
            &rest[..rest.find("</p>").expect("its end")]
        })
        .collect();
    assert_eq!(headings, ["Guides", "More", "Records"], "{side}");
    let more = side.find(">More</p>").expect("the root's heading");
    let about = side.find("href=\"./about.html\"").expect("the root's page");
    assert!(more < about, "{side}");
    let contents = &texts["contents.html"];
    let main = &contents[contents.find("<h1>Contents</h1>").expect("its heading")..];
    let h2s: Vec<&str> = main
        .match_indices("<h2>")
        .map(|(at, open)| {
            let rest = &main[at + open.len()..];
            &rest[..rest.find("</h2>").expect("its end")]
        })
        .collect();
    assert_eq!(h2s, ["Guides", "More", "Records"], "{main}");
}

#[test]
fn an_unlabeled_root_group_after_a_section_is_headed_start() {
    let nav = "version = 1\n\n\
        [[sections]]\nfolder = \"guides/\"\n\n\
        [[sections]]\nfolder = \"\"\n";
    let texts = archived_with_nav(HEADED_PAGES, nav);
    let side = sidebar_of(&texts["about.html"]);
    assert!(
        side.contains("<p class=\"archive-folder\">Start</p>"),
        "{side}"
    );
    assert!(texts["contents.html"].contains("<h2>Start</h2>"));
}

#[test]
fn a_first_unlabeled_root_group_has_no_heading() {
    // Listed first with no label, or not listed: no heading, as every
    // archive made before decision #1634 has it.
    for nav in [
        "version = 1\n\n[[sections]]\nfolder = \"\"\n\n[[sections]]\nfolder = \"guides/\"\n",
        "version = 1\n\n[[sections]]\nfolder = \"guides/\"\n",
    ] {
        let texts = archived_with_nav(HEADED_PAGES, nav);
        let side = sidebar_of(&texts["about.html"]);
        assert!(!side.contains(">Start</p>"), "{side}");
        let first = side
            .find("<p class=\"archive-folder\">")
            .expect("a section's heading");
        let about = side.find("href=\"./about.html\"").expect("the root's page");
        assert!(about < first, "{side}");
        assert!(!texts["contents.html"].contains("<h2>Start</h2>"));
    }
}

#[test]
fn a_labeled_first_root_group_is_headed_by_its_label() {
    let nav = "version = 1\n\n\
        [[sections]]\nfolder = \"\"\nlabel = \"Overview\"\n\n\
        [[sections]]\nfolder = \"guides/\"\n";
    let texts = archived_with_nav(HEADED_PAGES, nav);
    let side = sidebar_of(&texts["about.html"]);
    let overview = side
        .find("<p class=\"archive-folder\">Overview</p>")
        .expect("the root's heading");
    let about = side.find("href=\"./about.html\"").expect("the root's page");
    assert!(overview < about, "{side}");
    assert!(texts["contents.html"].contains("<h2>Overview</h2>"));
}
