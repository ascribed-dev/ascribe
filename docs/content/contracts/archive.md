---
type: reference
title: Archive and export contract
description: "What `ascribe versions export` and `ascribe export` write into a folder, how they record what they wrote, and what each page holds."
---

This contract says what two commands write: a build rendered by Ascribe alone into a folder of HTML that needs nothing else. [`ascribe versions export`](../versions/release.md#cli-versions-export) writes one line of a versioned build, an archive, to keep once the line has left; [`ascribe export`](../command/preview.md#cli-export) writes any build, an export, for documentation that's read from a disk and never published. A folder like this is a file format people keep for years, so what's here changes only by a recorded decision. [Export and retire a line](../versions/archive.md) is the archive's guide.

Everything here holds for both, but for what this table says differs. Where a section says "the archive" or "the line", an export's folder and build are meant too.

| | `ascribe versions export` | `ascribe export` |
|---|---|---|
| Statement at the top of each page | The version is no longer maintained (§2) | None |
| A page's `<title>` ends with | The target's label and the line: `self-managed 3.4` | The documentation's name: the root page's title, or the build's name when there's no root page. The root page's own title is the name alone |
| `build` in the manifest | The line's build: `site@3.4` | The build: `handbook`, or a versioned build's name for its current line |
| `emitter` in the manifest | `archive` | `export` |
| The search box's label | "Search this version" | "Search" and the documentation's name |

Each command refuses a folder the other wrote, so an export never replaces an archive someone means to keep.

## 1. The folder

The archive is written into the folder `--to` names, at its top, not under a build's folder:

```text
archive/3.4/
├── archive.manifest.json   the files Ascribe owns here
├── .lock                   held while the archive is written
├── index.html              the contents page, or the root page when the line has one
├── contents.html           the contents page, when index.html is the root page
├── all.html                every page in reading order, in one document
├── style.css               the stylesheet
├── search.js               the search script
├── search-index.js         the search index
├── images.js               the pictures' script
├── robots.txt              User-agent: *, Disallow: /
├── install.html            one file for each page
├── guide/
│   └── index.html
└── images/diagram.png      each asset, at its mirrored path
```

- **A page** is written at its source path from the content root with `.html` for its extension: `guide/index.md` is `guide/index.html`.
- **An asset** a page uses, an image or a linked file, is copied to its mirrored path, as the plain Markdown output places it ([assets contract §3.1](assets.md#31-the-mirrored-path)), and referred to relatively.
- **The manifest,** `archive.manifest.json`, is a build's manifest ([output layout contract §3](output-layout.md#3-the-manifest)) with `build` the line's build, such as `site@3.4`, and `emitter` `archive`, or for an export the build and `export`, listing every file above but itself and `.lock`.

The folder is replaced by the output layout contract's rules: a file is written only where nothing that isn't Ascribe's is in the way, a file the previous manifest lists and this archive doesn't have is removed, and a file no manifest lists is never touched. A folder with anything in it besides `.lock` and no manifest isn't an archive Ascribe wrote, and is refused before anything is written there, and so is a folder whose manifest's `emitter` is the other command's. The archive of a line is the same bytes when made twice from one commit.

## 2. A page

Each page is one complete HTML document that Ascribe gives two scripts, the search's (§6) and the pictures' (§7):

- `<html lang="en">`. The content model has no setting for a project's language yet; once it has one, the archive takes its language from it.
- `<meta name="robots" content="noindex">`, and a content security policy of `script-src 'self' file:`. No inline script runs, and no event handler or `javascript:` link. A script file does: the search's, the pictures', and any a page's own raw HTML names with `<script src>` that the browser can load, from where the folder is served, or, opened from a disk, from anywhere on the reader's disk.
- `<script src="…/images.js" defer>`, its address relative to the page (§7).
- A `<title>` of the page's title and the line: `Install the Quill agent · self-managed 3.4`. An export's ends with the documentation's name in place of the line: `Setup · Team handbook`, and its root page's is the name alone.
- One stylesheet, `style.css`, linked relatively: the element library's stylesheet, then the archive's own. Every element of the [element contract](../astro/elements.md) renders as it does without its script; tabs show one after another, each under its label.
- A skip link first, `<a class="archive-skip" href="#archive-main">Skip to content</a>`, out of sight until it has focus, so a keyboard reaches the page without going through the statement and the sidebar, which come before it at a phone's width.
- The statement, `<header class="archive-statement">`: "Documentation for self-managed 3.4. This version is no longer maintained.", with the target's label ([content model contract §11](content-model/variation.md#11-dimensionsname)) and the line, and with `--current` a `<span class="archive-current">` holding a link to that address. An export has none.
- The sidebar, `<nav class="archive-sidebar">`: the search script's `<script>` (§6), a link to the contents page, then the line's [navigation](../navigation/index.md) as its site's sidebar has it: the content root's pages, then each top section under its label, but for the top sections `ascribe.nav` lists before `folder = ""`, which come before the content root's pages. The content root's pages have no name when they come first and `ascribe.nav` gives `folder = ""` no `label`; otherwise they're under the root's label, `Start` unless the file gives another. A top section has its own page first, then its pages, each nested section a list of its own in its place, headed by a link to its own page with the section's label. Each page is named by its label, its `nav-label` or else its title. A page that's `unlisted` isn't in it. The page shown has `aria-current="page"`.
- The page, `<main id="archive-main" class="archive-page">`: the title as an `<h1>`, the page's availability as `<ascribe-availability scope="page">`, the page's level 2 and 3 headings as `<nav class="archive-on-this-page">`, the content as `render_site_html` renders the site output, and `<nav class="archive-pager">` with `rel="prev"` and `rel="next"` links in the navigation's reading order (the [navigation contract, §3](navigation.md#3-reading-order)), each named by the page's label. An `unlisted` page has none.

## 3. Links

Every link between files of the archive is relative, starting `./` or `../`, so the folder works opened from a disk and served at any address.

- A link to a page of the line, with its `#id`, leads to that page's file.
- A link to a page the line doesn't have goes to the page that takes its place there (`replaces`), as in the line's output. A link that would lead out of the line to another line, and a link to an address under the site that no page of the line has, is written as its text, and the command lists each.
- A link with a scheme, to another site, is kept.

## 4. The other files

- **The contents page** lists the pages as the sidebar does, with a heading for each top section and for the content root's pages when the sidebar names them, and links to `all.html`. It's `index.html`, or `contents.html` when the line's root page is `index.html`.
- **`all.html`** holds every page once, in reading order, the `unlisted` ones last, in path order, each an `<article>` with its title and availability, its links relative to the top of the folder, in `<main id="archive-main" class="archive-all">`. It has the skip link, the statement, and the pictures' script, and no sidebar, so no search. It's for printing the set, so its ids aren't unique: two pages with a heading of the same name both have its id, and a link to it in `all.html` goes to the first.
- **`robots.txt`** is `User-agent: *` and `Disallow: /`, for a host that serves the folder at its own origin.

## 5. Print

The stylesheet's print rules hide the skip link, the sidebar, the search box, the statement's link, and the previous and next links; keep the statement, where there's one; write each link's address in parentheses after its text, but for a picture's link to its own file (§7); and start each page of `all.html` on a new sheet.

## 6. Search

Every page with a sidebar, the contents page too, can search the archive. Nothing is requested from outside the folder, and nothing is stored in the browser.

- **The script,** `search.js`, is the same file in every archive one version of Ascribe writes. The sidebar starts with `<script src="…/search.js" data-index="…/search-index.js" data-root="…/" defer>`, each address relative to the page. The script puts the box in that element's place, a `<div class="archive-search" role="search">` with a labeled search field, a `role="status"` line that says how many results there are, and the results as links; with scripts off there's no box.
- **The index,** `search-index.js`, is a script that sets `globalThis.ascribeArchiveIndex`, since a page opened from a disk can't fetch a file. The box adds it to the page the first time it's used. Its value is JSON: `version` (1), and `pages`, every page in `all.html`'s order, each with `href`, its file's address from the top of the folder; `title`, as text; and `sections`, its text by heading, the text before its first heading first, each with `id`, the heading's id on the page (empty before the first heading); `heading`, as text; and `text`, whitespace collapsed. A page's text is taken from the resolved page, not its HTML: paragraphs, list items, table cells, code blocks, and directives' titles, without raw HTML. The archive of a line is the same bytes when made twice from one commit, its index included.
- **A query** finds the pages and headings that have every one of its words, ignoring case, a word matching inside a longer one: first each page whose title has them, then each heading that has them, then each heading whose text has them, each in `all.html`'s order and each address once. A result links to the page at its heading, and shows the words around the match with the query's words marked. Twenty are listed, and the status line says how many there are.
- **The command says the index's size,** and when it's over 8 MB, that a reader's first search waits for it to load. It writes it whatever its size.

## 7. Pictures

A picture the reader would see noticeably larger opens over the page, with nothing written in the page for it (decision [#1431]({repo}/blob/main/project-docs/decisions/1431-full-size-pictures.md)). With `[images] enlarge = false` in the project's `ascribe.toml`, no page has the script, the folder doesn't have `images.js`, and every picture is as written.

- **The script,** `images.js`, is the same file in every archive one version of Ascribe writes, and every page has it, `all.html` too. It's the element library's own (element contract [§13]({repo}/blob/v{version}/packages/elements/CONTRACT.md#13-a-picture-opened-larger)), which an archive's pages run alone, since they don't load the library's script. Once a picture in the page's `<main>` has loaded, and again when the window is resized or a `<details>` opened, it puts each `<img>` there, one written as raw HTML too, that the overlay would draw at least 1.25 times as wide as the page shows it in an `<a class="ascribe-enlarge">` that links to the file, around its `<picture>` when it has one, and takes a picture it linked out of the link again once that no longer holds. The link is named by the picture's alt text, or by its file's name when that's empty.
- **The overlay.** A click on the link, or Enter, opens the file over the page in a modal `<dialog class="ascribe-enlarged">`, named like the link, with a **Close** button and the picture, as large as the window allows and never larger than its file. A picture that, fitted to the window's height, would be narrower than the page shows it is fitted to the window's width alone, from the top, and the overlay scrolls while the page behind it doesn't. Focus moves to the button; Escape, the button, or a click outside the picture closes it, and focus returns to the link. A click with a modifier key follows the link. The file is chosen when the overlay opens: the first `<source>` of the picture's `<picture>` whose `media` matches then, such as `(prefers-color-scheme: dark)`, or else the `<img>`'s own file, so a reader who switches color scheme after the page loaded gets the other file; the link's address follows the switch too.
- **A picture that's left as it is,** with no link and no zoom pointer: one already inside a link or a button, which keeps it; one the overlay would draw less than 1.25 times as wide, such as one shown at its file's width or a little under it, or one the window has no more room for than the page; one that isn't shown, until it is; and every picture with scripts off.
- **Nothing is requested** from outside the folder, and nothing is stored in the browser. The script runs under the page's `script-src 'self' file:`, from a disk as from a server.
