---
type: reference
title: "The layout's components and functions"
description: "The components and functions `@ascribed/astro` gives a layout: the page's head, the element library, the sidebar, previous and next, versions, and the data of each entry."
---

This page lists what `@ascribed/astro` gives a site's layout: its components, the data each collection entry has, and the functions that read the build's navigation, page records, and versions. [The layout](index.md#the-layout) that `init` writes uses most of them, and [the integration](reference.md) says what the package does to a site.

## Components
@id: components

Each component is a file of its own in the package, imported by its path, `@ascribed/astro/<Name>.astro`, and given the page's collection entry or a part of it:

```astro
---
import Head from "@ascribed/astro/Head.astro";
import Elements from "@ascribed/astro/Elements.astro";
---
<head>
  <Head entry={entry} />
  <Elements />
</head>
```

The package's main entry, `@ascribed/astro`, is the integration, and doesn't export them.

| Component | What it renders |
|---|---|
| `Elements.astro` | `<Elements />`: the element library's stylesheet, and the small script `<ascribe-tabs>` needs. |
| `Head.astro` | `<Head entry={entry} />`: everything the page's head says about the page, from its record: its `<title>`, description, canonical link, robots rule, link to its Markdown version, link preview, and breadcrumbs ([the head](../publishing/site.md#the-head)). |
| `Availability.astro` | `<Availability available={entry.data.available} />`: the page's `available` frontmatter as a badge, the same markup the site output gives a section's `@available`, which the element library styles. Nothing for a page with no availability. |
| `Versions.astro` | `<Versions entry={entry} />`: the lines of a [versioned build](one-site.md#versions), those that have the page, or the page it replaces or the page that replaces it, as links, the others unlinked, and the archived lines that have an address. Nothing for a build that isn't versioned. |
| `VersionBanner.astro` | `<VersionBanner entry={entry} />`: on an older line's page, which version it documents, with a link to the current line's. Nothing on the current line. |
| `MissingPermalink.astro` | `<MissingPermalink />`, on the site's 404 page: [a permalink that isn't here](one-site.md#a-permalink-that-isnt-here). |

`init`'s layout uses every one but `MissingPermalink`.

## Entry data
@id: entry-data

An entry's data, besides its frontmatter:

- `formatted`, when the content model sets `inline = "code"` on a field: the field as HTML, with each code span a `<code>`, for the heading and navigation (`set:html`). The example's model sets it on `title`, so a title can show code, as "`` `loom.yaml` options ``": `entry.data.title` is plain text, for `<title>` and search, and `entry.data.formatted.title` the HTML. See [code in a field](../content-model/index.md#53-code-in-a-field).
- `source`, the page's path from the content root, with `/`, as `guides/install.md`. An "Edit this page" link is your repository's edit address, the content root's folder in it, and `source`, wherever Ascribe's build folder is.
- `available`, the page's `available` frontmatter: a list of targets, each with the text to show.
- `line` and `current`, in a [versioned build](one-site.md#versions) only: the line the page is from, and whether that's the current line. The generated schema doesn't type them.

## Functions
@id: functions

Each function is exported from `@ascribed/astro/content`.

| Function | What it gives |
|---|---|
| `ascribeCollection({ schema, name })` | The collection, for `src/content.config.ts`: its loader, over the site output's pages, and `schema`, the generated schema you pass it. `name` is the entry's name with [several projects](one-site.md#several-projects), and is left out with one. A versioned build's collection has every live line's pages. |
| `pageRecord(entry)` | The entry's page record, from the build's `_ascribe/pages.json`: `route`, `source`, `title`, `description`, `canonical`, `listing`, `markdown`, and `breadcrumbs`, as `Head.astro` and the sitemap read them ([the head](../publishing/site.md#the-head)). `undefined` for an entry that isn't from an Ascribe collection. |
| `sidebar(entries, options)` | The [sidebar](#sidebar)'s groups. |
| `sidebarParts(entries, options)` | The same groups, sorted into the navigation's [parts](#sidebar-parts). |
| `neighbors(entry, entries, options)` | The page's [previous and next](#neighbors). |
| `lineVersions(entry)`, `pageVersions(entry)`, `versionNotice(entry)` | A [layout's own versions](#version-functions): what `Versions.astro` and `VersionBanner.astro` draw. |
| `headTags(record, options)`, `scriptJson(json)` | [A head of the layout's own](#head-tags): the tags `Head.astro` writes, as data. |

Its types are exported too, for a layout's own components: `PageRecord`, `Listing`, `ListingFrom`, and `Step` for a page record; `SidebarGroup`, `SidebarPage`, `SidebarPart`, `Neighbors`, `Formatted`, and the navigation's `Navigation`, `NavPart`, `NavGroup`, `NavSection`, and `NavPage`; `PageVersion`, `LineVersion`, and `LineNotice`; and `HeadTag`, `HeadOptions`, and `Card`.

## The sidebar
@id: sidebar

`sidebar(entries, options)` gives a layout its sidebar: the project's [navigation](../navigation/index.md), from the build's `_ascribe/nav.json` ([navigation contract](../contracts/navigation.md)), each page joined to its collection entry. `entries` is the collection, `await getCollection("docs")`.

| Option | Meaning |
|---|---|
| `entry` | The page the sidebar is on. With a [versioned build](one-site.md#versions), the sidebar shows that page's line; without it, the current line's. |
| `name` | Which project's collection, with [several projects](one-site.md#several-projects), as `ascribeCollection` takes it. By default, the project the entries were loaded from. |
| `nav` | A site's own list of groups, `{ label, pages }`, each page a source file from the content root, which overrides the project's navigation. The build fails when the list leaves out a page of the collection, names a file that isn't one, or names a page twice. |

It returns the groups in order. The content root's pages are the first group, labeled **Start** unless `ascribe.nav` says otherwise, and each top section is a group of its own; a site's list gives its groups as they are.

| Field | Meaning |
|---|---|
| `label` | The group's label, as plain text. |
| `formatted.label` | The label as HTML, when it's a title with code (`inline = "code"`). |
| `folder` | The section's folder, from the content root. Absent in a site's own list. |
| `page` | The section's own page. |
| `pages` | Its pages in order, each `{ entry, href, label, formatted? }`: the collection entry, its address, the one Ascribe's links use, and its label. |
| `sections` | Its nested sections, as groups, in order. Empty in a site's own list. A layout that draws one level leaves them out. |

A section's `index.md` is first among its `pages`. An own page beside a nested folder, such as `checks/diagnostics.md` for `checks/diagnostics/`, is among the parent's pages instead, and the nested group sits right after it. A top section's own page beside its folder, such as `guides.md` for `guides/`, is first in that section's group, not in the root's.

The build fails when the navigation names a page the collection has no entry for, which happens only when the site output is from another build than the collection; build again.

A page's label is its [`nav-label`](../navigation/index.md#a-page-s-label) when it has one, and its title otherwise.

### Parts
@id: sidebar-parts

`sidebarParts(entries, options)` gives the same groups sorted into the project's [parts](../navigation/index.md#parts), for a sidebar that shows the parts above the groups, as a row of links or a menu, and only the current part's groups. It takes the options `sidebar()` takes, and `entry` says which part is current. It returns the parts in order:

| Field | Meaning |
|---|---|
| `label` | The part's label, as `ascribe.nav` writes it. |
| `href` | The address of the part's first page in reading order, for a link that changes parts. |
| `current` | Whether the part holds `entry`. |
| `groups` | Its groups, in order, as `sidebar()` gives them. |

A project with no parts, and a site's own list, `nav`, have one part with an empty label, holding every group, so a layout draws no parts for it. A part none of whose pages the build publishes is left out. `sidebar()` gives every part's groups in order, one after another.

### Previous and next
@id: neighbors

`neighbors(entry, entries, options)` gives a page's previous and next: the pages before and after it in the navigation's [reading order](../navigation/index.md#sections-and-pages), depth first, so a nested section's pages follow its own page. `entry` is the page's collection entry and `entries` the collection; the options are `name` and `nav`, as `sidebar()` takes them. With a [versioned build](one-site.md#versions), both are in the line `entry` is on.

```astro
---
import { getCollection } from "astro:content";
import { neighbors } from "@ascribed/astro/content";

const { previous, next } = neighbors(entry, await getCollection("docs"));
---
{previous && <a rel="prev" href={previous.href}>{previous.label}</a>}
{next && <a rel="next" href={next.href}>{next.label}</a>}
```

It returns `{ previous?, next? }`, each `{ entry, href, label, formatted? }`, as a page of a sidebar group is. The first page has no `previous`, and the last no `next`; a page the navigation leaves out, such as one that's `unlisted`, has neither. With a site's own list, `nav`, they're the pages before and after it in the list's groups, in order.

## A layout's own versions
@id: version-functions

`Versions.astro` and `VersionBanner.astro` draw what three functions return, so a layout with its own version switcher or banner calls them instead. Each takes the page's collection entry, and finds nothing for an entry of a build that isn't [versioned](one-site.md#versions).

```astro
---
import { lineVersions, versionNotice } from "@ascribed/astro/content";

const versions = lineVersions(entry);
const notice = versionNotice(entry);
---
{notice && <p>This is {notice.label} {notice.line}. <a href={notice.route}>Read {notice.current}</a>.</p>}
<ul>
  {versions.map((v) => <li>{v.route ? <a href={v.route} aria-current={v.own ? "page" : undefined}>{v.line}</a> : v.line}</li>)}
</ul>
```

| Function | Returns |
|---|---|
| `lineVersions(entry)` | Every line, as `Versions.astro` lists them, newest first: each live line, then each archived line that has an address. Each is `{ line, status, route?, own }`: its number, `3.4`; `"current"`, `"live"`, or `"archived"`; where to link it, the page in that line, or the page in its place, or an archived line's address, and absent for a live line with neither; and whether it's the entry's own line. |
| `pageVersions(entry)` | Only the live lines that publish the page, or the page in its place, newest first, each `{ line, current, route, own }`: its number, whether it's the current line, the page's route there, and whether it's the entry's own line. |
| `versionNotice(entry)` | What an older line's page says, as `VersionBanner.astro` writes it, in the fields below. `undefined` on the current line. |

A page in its place is the page that replaces it there, or that it replaces, nearest first, as [`replaces`](../writing/frontmatter.md#a-page-that-replaces-another) chains them.

`versionNotice(entry)`'s fields:

| Field | Meaning |
|---|---|
| `label` | The label of the target the build is versioned by, such as `Self-managed`. |
| `line` | The page's line. |
| `ends` | The last day the line is supported, `YYYY-MM-DD`, when the project says. |
| `current` | The current line. |
| `route` | The route of the page in the current line, or of the page in its place, or else of the current line's home. |
| `samePage` | Whether `route` is the page or the one in its place, rather than the home. |

## A head of the layout's own
@id: head-tags

`Head.astro` writes what `headTags(record, options)` returns, so a layout that writes its head itself, or a test of it, can have the same tags as data. `record` is the page's record, from `pageRecord(entry)`, and `options` the component's properties, `title`, `name`, and `card` ([the head](../publishing/site.md#the-head)), with `address`, the site's address, for the addresses the record doesn't make absolute. It returns the tags in order, each one of:

- `{ tag: "title", text }`.
- `{ tag: "meta", attributes }` or `{ tag: "link", attributes }`, with the element's attributes.
- `{ tag: "script", json }`, structured data, for a `<script type="application/ld+json">`.

`scriptJson(json)` writes JSON for a `<script>` element, with each `<` written as `\u003c`, so no string in it can close the element.

## Styling

The elements render into the page (no shadow DOM), so your site's styles apply to them, and they're themed with CSS custom properties such as `--ascribe-tip-color` and `--ascribe-tab-active-color`. The [element library reference](elements.md) lists them, and shows how to style your own note types and lifecycle states. Their names don't change, but their default colors are Ascribe's and may change in a release, as the changelog notes, so set the ones your site needs fixed.

A code block's title, which the integration adds, has your browser's default margins: style it as [code block titles](reference.md#code-block-titles) says.
