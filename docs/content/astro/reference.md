---
type: reference
title: "The `@ascribed/astro` integration"
description: "What the Astro integration takes, what it does to a site's build and dev server, what it publishes, and what the package exports."
permalink: astro-reference
---

This page lists what `@ascribed/astro` takes and does once a site is set up: its options, what it adds to Astro's build and dev server, `init`, and everything the package exports. [Publish a site with Astro](index.md) sets a site up. [The layout's components and functions](layout.md) lists what a layout draws a page with, and [several projects, versions, and permalinks in one site](one-site.md) what the integration does for each.

## Options

| Option | Meaning |
|---|---|
| `build` | The build whose site output is the collection: a build name in `ascribe.toml`. Required, unless `projects` is given. |
| `project` | The folder holding `ascribe.toml`, relative to the Astro root. By default, the root. |
| `projects` | [Several projects](one-site.md#several-projects): a list of entries, each `{ name, build, project }`, in place of `build` and `project`. |
| `binary` | The `ascribe` binary to run, relative to the Astro root. By default, the `ASCRIBE_BIN` environment variable, then the binary `@ascribed/cli` installed. |
| `anchors` | Mark each block of the page with the source file and lines it came from (`data-ascribe-source`; see the [site-render contract](../contracts/site-render.md#7-source-anchors)), for review: `"dev"` in `astro dev` only, `true` in `astro build` too. Use `"dev"` unless the build is for reviewers: `true` puts source file paths, fragments' included, in the published pages. By default, `false`, though `review` turns them on in `astro dev`. |
| `review` | [Review in the site preview](../review/site-preview.md): the **Ascribe review** app in `astro dev`'s toolbar. `false` leaves it out. By default, `true`. `astro build` never has it. With `projects`, it reviews one entry: the one an entry's name names (`review: "docs"`), or the first for `true`. |
| `codeTitles` | Show a code block's title above it, and what a [tested example](../examples/tested.md) was tested with ([code block titles](#code-block-titles)). `false` leaves both out, for a site that shows them itself. By default, `true`. |
| `sitemap` | `{ exclude: [...] }`: routes of the site's own pages, from the host's root, to leave out of the [sitemap](../publishing/site.md#the-sitemap), such as `["/drafts"]`. |

## What the integration does

In `astro build`, and in `astro dev` unless a section says otherwise, the integration checks the site's routing against `ascribe.toml`, adds to Astro's Markdown processing, publishes the build's files and outputs, and writes the host's files.

### Checks the site's routing

- **Fails the Astro build** when `ascribe build` reports an error (the compiler's report is the error), and when `ascribe.toml`'s `[consumer]` `site`, `base-path`, or `trailing-slash` disagrees with Astro's `site`, `base`, or `trailingSlash` ([Troubleshooting](../troubleshooting.md#astro-site-mismatch)). `base-path` agrees with Astro's `base` when it's that path or a path under it ([A home page in front of the docs](more-than-docs.md#a-home-page-in-front-of-the-docs)).
- **Gives Astro its `site`, `base`, and `trailingSlash`** from `[consumer]` when `astro.config.mjs` leaves them out, so the site's address is written once. A setting `astro.config.mjs` does give must still agree. With [`projects`](one-site.md#several-projects), `base` stays the site's.
- **Replaces Astro's defaults,** `base: "/"` and `trailingSlash: "ignore"`, since Astro can't tell an integration a setting left out from one set to its default. A `trailingSlash` it gives also ends the route of Astro's image endpoint, `image.endpoint.route`, the same way, as Astro does with its own setting, so images load in `astro dev`.
- **Writes each page where a static host serves it at its address,** by Astro's `build.format`. With `trailing-slash = "never"`, it gives Astro `build.format: "file"`, so a page is written as `x.html` and served at `x`, not as `x/index.html`, which a host serves at `x/`, answering `x` with a redirect. With `"always"`, a page stays `x/index.html`.
- **Fails the build on a `build.format` that disagrees.** Astro's default, `"directory"`, is replaced for `"never"`, since it can't be told from a format left out. The home page is the output folder's `index.html` either way, so under a base path a host may still serve it at `/docs/`, not `/docs`.

### Markdown processing

- **Adds its Markdown plugin** to Astro's Markdown processor, to apply heading ids, image attributes, glossary terms' `data-ascribe-term`, and source anchors: to the default Sätteri processor's `hastPlugins`, or to a `unified()` processor's `rehypePlugins` ([Markdown processors](#markdown-processors)).
- **Shows code block titles** and tested lines, with a Shiki transformer it adds to Astro's code highlighting ([code block titles](#code-block-titles)).
- **Gives each highlighted block's `<code>` its language** as a class ([code block languages](#code-block-languages)).

### Files and outputs it publishes

- **Serves the files pages link to** (other than pages and images) at `<base-path>_ascribe/files/`.
- **Publishes the outputs for agents**, on by default with a `[consumer] site`: `llms.txt` and each page's Markdown ([Publish for AI agents](agents.md)).
- **Gives each permalink an address** that forwards to its page or heading ([permalinks](one-site.md#permalinks)), and serves each line's [help entry](one-site.md#help-entries) for it as JSON and Markdown.
- **Writes what a search engine reads,** from every project's page records, `_ascribe/pages.json`: each page's head, through `Head.astro`, and the site's `sitemap.xml` and `robots.txt`. [The head, sitemap, `robots.txt`, and headers](../publishing/site.md) says what each holds, and [Search engines and crawlers](../publishing/index.md) what a project tells search engines and agents.
- **Serves every line of a versioned build** from one collection, builds every line, and serves each line's linked files, outputs for agents, and headers at its base path ([versions](one-site.md#versions)). A permalink forwards to the current line.
- **Copies the generated schema** into `.astro/integrations/_ascribed_astro/schema.ts` after each build, for a project outside the Astro root ([the collection](index.md#the-collection)).

### Host files

- **Sends each Markdown version's response headers** in `astro dev`, and with `[consumer] host = "netlify"` writes them into the built site's `_headers`, or fails the build when the site's own `public/_headers` lacks them ([response headers](../publishing/site.md#response-headers)).
- **Writes the redirects** with `[consumer] host = "netlify"`: each project's `_redirects`, from the moves [`ascribe.addresses`](../publishing/redirects.md) records, merged into the built site's, ahead of the site's own `public/_redirects`. It fails the build when a redirect's address is a page the site publishes ([the host's files](../publishing/site.md#the-hosts-files)).

### In `astro dev`

- Saving a page, a fragment, an image or other file under the content root, an asset elsewhere in the project that a page uses, or `ascribe.toml` rebuilds. Changes are batched, and builds run one at a time.
- After a successful rebuild, Astro reloads the collection and the page. A versioned build rebuilds every line.
- After a failed one, the problems are in Astro's terminal, and pages answer with HTTP 503 until a save builds cleanly again, so you never see a stale page ([Troubleshooting](../troubleshooting.md#astro-dev-503)).
- A change to `[project] output-dir` needs a restart of `astro dev`, and says so.
- It writes where it's running (`url` and `build`) to `.ascribe/dev.json` in the project, for the editor's [Open Site Preview](../editor/preview.md#site-preview), and removes the file when it stops. The `url` is the project's base path on the dev server.

## Code block titles

A code block's title, such as a [`@snippet`](../writing/directives.md#snippet)'s `title`, is in its info string (`` ```mjs title="astro.config.mjs" ``). So is a tested example's `tested`, what it was tested with. Astro's highlighting ignores both, so the integration adds a Shiki transformer that puts such a block in a figure with the title as its caption, and the tested line under it in a `<div class="ascribe-code-tested">`, whose "Tested with" lead-in is the [element library's stylesheet's](elements.md#generated-text):

```html
<figure class="code-title">
  <figcaption>astro.config.mjs</figcaption>
  <pre class="astro-code">…</pre>
</figure>
```

The figure has your browser's default margins, and the caption no style of its own; style `figure.code-title` and its `figcaption` to suit your site. Titles need Astro's default highlighting, Shiki; with `syntaxHighlight: "prism"` or `false`, they aren't shown.

## Code block languages

Astro's highlighting marks a block's language only as the `<pre>`'s `data-language`. A tool that converts a page's HTML to text or Markdown, as many AI agents do before they read it, looks for a `language-…` class on the `<code>`, as Markdown renders it before highlighting, and without one writes the block with no language. So the integration adds a second Shiki transformer, whatever `codeTitles` is, that gives the `<code>` that class: `<code class="language-sh">`. A block with no language, or one in a language Shiki doesn't know, which Astro highlights as `plaintext`, gets none.

## `ascribe-astro init`
@id: init

`npx @ascribed/astro init`, or `ascribe-astro init` where the package is installed, writes the files a site starts from ([Publish a site with Astro](index.md) says what each does).

| Option | Meaning |
|---|---|
| `--project <dir>` | The folder holding `ascribe.toml`, from the current folder. By default, the current folder. |
| `--build <name>` | The build the site shows. By default, the project's one build. |
| `-h`, `--help` | Print the usage, and write nothing. |

It exits with `0` when it wrote the files, or printed the usage, and `2` when it wrote nothing: for an option it doesn't know, a command other than `init`, or a failure such as a file that's already there, which it names.

## Markdown processors

The integration supports Astro's default processor (Sätteri) and `unified()`, and adds its plugin to whichever the site uses. Any other processor is an error at startup, since heading ids and image attributes would be lost.

For a processor you configure yourself, the plugins are exported:

| Plugin | Import |
|---|---|
| Sätteri, for `hastPlugins` | `satteriAscribeAttributes`, from `@ascribed/astro/satteri` or `@ascribed/astro` |
| rehype, for `unified()`'s `rehypePlugins` | The default export of `@ascribed/astro/rehype`, or `rehypeAscribeAttributes` from `@ascribed/astro` |

Their types come from `satteri` 0.11 and `@types/hast`, optional peer dependencies: a Sätteri processor already has the first, and a `unified()` one the second.

## What the package exports
@id: exports

Each entry point, and the page that documents it:

| Import | What it is |
|---|---|
| `@ascribed/astro` | The integration, its default export, with its [options](#options), and the [Markdown plugins](#markdown-processors) by name. Its types are `AscribeOptions`, which is `OneProjectOptions` or `ProjectsOptions`, and `ProjectEntry`, an entry of `projects`. |
| `@ascribed/astro/content` | The [functions](layout.md#functions) a layout and `src/content.config.ts` call, and their types. |
| `@ascribed/astro/<Name>.astro` | The [components](layout.md#components): `Elements`, `Head`, `Availability`, `Versions`, `VersionBanner`, and `MissingPermalink`. |
| `@ascribed/astro/satteri`, `@ascribed/astro/rehype` | The [Markdown plugins](#markdown-processors). |
| `ascribe-astro` | The [`init`](#init) command. |

Everything these pages name is the package's API. The package also exports `@ascribed/astro/internal/permalinks` and `@ascribed/astro/internal/redirects`, only because its own components ship as source and import them by the package's name. Nothing under `@ascribed/astro/internal/` is part of the API: it can change or go in any release.
