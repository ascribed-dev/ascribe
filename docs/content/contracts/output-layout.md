---
type: reference
title: Output-layout contract
description: "Where `ascribe build` writes each build's output, how it records what it wrote, and how it replaces a previous output."
permalink: output-layout-contract
---

This contract says where `ascribe build` writes each build's output, how it records what it wrote, and how it replaces a previous build's output without ever deleting a file it didn't write. It's implemented once for every emitter, and the site emitter uses the same code; the Astro integration reads the output it describes.

## 1. Directory layout

```text
<output-dir>/                   [project] output-dir, default .ascribe/build
  .lock                         held while a build writes (§4)
  .staging/                     work in progress (§4)
  <build>/
    <emitter>/                  one emitter's output: the emitter root
    <emitter>.manifest.json     what that emitter root holds (§3)
  _ascribe/                     what the builds share, with [releases] (§1.5)
    versions.json
    manifest.json               what this folder holds (§3)
```

- `<build>` is the build's name from `ascribe.toml`, as written (`site`, `cloud`, `self-managed-3.3`). Build names are unique ignoring case (content-model.md, `model-build-name-case`), and start with a letter, so they can't clash with `.lock`, `.staging`, or `_ascribe`. A versioned build ([content-model.md §16](content-model/output.md#16-buildsname)) has one `<build>` for each live line: its current line is named as the build is, and each other `<build>@<line>`, such as `site@3.4`.
- `<emitter>` is `site`, `plain`, or `json`.
- Each emitter root is complete on its own: its pages, and a copy of every asset they use ([asset contract](assets.md)). Nothing is shared between emitter roots or builds, with one exception: `_ascribe/versions.json` (§1.5), which says what each line of a versioned build knows about the others.

Besides pages and assets, Ascribe writes these files. Each but the shared manifest itself is `generated` in its folder's manifest (§3), and each path is in the emitter root but the last two, which are in `<output-dir>`:

| File | Section | Written |
|---|---|---|
| `_ascribe/schema.ts` | SPEC §9.6 | In the site output, for every build |
| `_ascribe/permalinks.json` | §1.2 | In the site output, for every build |
| `_ascribe/pages.json` | §1.3 | In the site output, for every build |
| `_ascribe/headers.json` | §1.4 | In the site output, for every build |
| `_ascribe/nav.json` | §1.6 | In the site and JSON outputs, for every build |
| `_ascribe/help.json` | §1.7 | In the site output, for every build |
| `_ascribe/redirects.json` | §1.8 | In the site output, for every build |
| `_ascribe/host/_redirects`, `_ascribe/host/_headers` | §1.9 | In the site output, with `[consumer] host` |
| `llms.txt`, `<folder>/llms.txt` | §1.1 | In the plain output, with `[consumer] agents = true` |
| `_ascribe/versions.json` | §1.5 | In `<output-dir>`, for a project with `[releases]` |
| `_ascribe/manifest.json` | §1.5, §3 | In `<output-dir>`, beside `versions.json` |

### 1.1 Inside an emitter root

Pages mirror their source paths relative to the content root:

| Emitter | Page `guides/install.md` is written to |
|---|---|
| `site` | `guides/install.md` |
| `plain` | `guides/install.md` |
| `json` | `guides/install.json`, in the format the [JSON output contract](json-output.md) gives |

Only pages the build publishes are written (SPEC §9.3); fragments never are.

**With `[consumer] agents = true`** ([content-model.md §15](content-model/output.md#15-consumer)), the `plain` root is laid out by URL instead, so that copying it to the site's base path publishes what agents read:

| Emitter | Page `Guides/My Setup.md` is written to |
|---|---|
| `plain` | `guides/my-setup.md`: the page's Astro entry id with `.md` |

A folder's `index.md`, whose entry id is the folder's, is written as the folder's name with `.md` (`tips/index.md` is `tips.md`), and the root `index.md` stays `index.md`.

Each of these pages opens with a blockquote pointing at `llms.txt`. After the page's title, and its availability line when it has one, comes a blockquote saying what the page is for: its page type with its first letter capitalized, then ` · ` and its description, the field its type marks `role = "description"`, as plain text on one line, as `llms.txt` shows it: `> Reference · Every option of ascribe.toml.` A page of the implicit `page` type, in a project that declares no types, has the description alone, a page without a description the type alone, and a page with neither no blockquote (decision #1028).

For a project with `[releases]`, the opening blockquote, and the summary of each `llms.txt`, ends with the releases the build describes, each target by its label: a line of a versioned build its line, `This documentation describes Self-managed 3.5.`; a build that filters for a version, that version, and a build that filters for a target without lines, none; any other build, each target's live lines, and when a target has a planned line, a sentence saying that what's marked planned is in none of them: `This documentation describes Ascribe 0.4.4. Anything marked planned isn't in that release yet.` The word is `[releases] planned-label`. A page of a versioned build with more than one live line, which a blockquote naming its line follows (SPEC §9.4), leaves the line to that blockquote. A project without `[releases]` writes neither.

A link in these pages to a page the build publishes, a glossary link included, is the absolute URL of that page's Markdown version (`https://docs.example.com/docs/guides/my-setup.md`), and its fragment, when it names a heading, is the anchor a Markdown reader gives that heading there: the `github` slug of the heading's text as the page's Markdown writes it, numbered across the page as the slugger numbers. That's the heading's page id (SPEC §5.5), unless the heading has an `@id`, or is in a variant arm, whose label its heading ends with in the Markdown (SPEC §9.4); either way it's the heading the page id names on the page. A link out of a line of a versioned build, a link to an operation, and the sections in `_ascribe/help.json` (§1.7) keep the HTML address, as the `plain` output without agents does (decision #1023).

Beside the pages it holds `llms.txt`, and one `<folder>/llms.txt` per section when the index is split ([content-model.md §15](content-model/output.md#15-consumer)); both are `generated` in the manifest. Every asset the pages use is under `_ascribe/files/`, mirroring its source path, with its `url` in the manifest. The `site` and `json` roots don't change.

Assets go where the [asset contract §3](assets.md#3-where-copies-go) puts them: at their mirrored path, or, for links in the site output, under `_ascribe/files/`.

**`_ascribe/` is reserved** in every emitter root for files Ascribe places other than pages and assets inside the content root: assets from outside the content root (`_ascribe/up/`), the published files of the site output and of the plain output with agents (`_ascribe/files/`), the host's files (`_ascribe/host/`, §1.9), and the generated files the table above lists. In the site output, `_ascribe/gone/` is reserved too: no file is written there, but that's where a site serves the page saying an address was retired (§1.8, `gone[].page`).

### 1.2 The permalinks file (`_ascribe/permalinks.json`)
@id: 12-the-permalinks-list

The site output holds `_ascribe/permalinks.json`: every permalink the build publishes (SPEC §2.1, §4.1), for the site to give each one an address that forwards to its page or heading. It's `generated` in the manifest, and written for every build, with an empty table when the build has none, so a consumer can tell "no permalinks" from an Ascribe that doesn't write the file.

```json
{
  "version": 1,
  "path": "/go/",
  "dimensions": { "pm": ["npm", "pnpm", "yarn"] },
  "permalinks": {
    "cli-check": { "route": "/reference/cli/", "fragment": "cli-check", "source": "reference/cli.md" },
    "cli-reference": { "route": "/reference/cli/", "source": "reference/cli.md" },
    "check": { "route": "/reference/cli/", "fragment": "cli-check", "source": "reference/cli.md", "alias": "cli-check" },
    "old-check": { "route": "/reference/cli/", "fragment": "cli-check", "source": "reference/cli.md", "retired": "Merged into the CLI reference" }
  },
  "removed": {
    "legacy-sync": { "reason": "The sync agent was removed in 4.0" }
  }
}
```

| Field | Meaning |
|---|---|
| `version` | The list's format version: `1`. A reader rejects versions it doesn't know. |
| `path` | Where the addresses are published: `[consumer] permalink-path`, or `go/` under `base-path`, as a path from the site's root ending in `/` ([content-model contract §15](content-model/output.md#15-consumer)). A permalink's address is `path`, its name, and a final `/` when `trailing-slash` is `"always"`. |
| `dimensions` | The content model's dimensions, keyed by name and sorted by name, each with its values in declaration order: the parameters an address takes, each setting the reader's choice for a dimension (`?pm=pnpm`). |
| `permalinks` | One entry per permalink, keyed by its name, sorted by name. A name is unique in a build (`permalink-duplicate`). |
| `permalinks.*.route` | The route of the page the permalink is on, as the site output's links write it. |
| `permalinks.*.fragment` | The heading's anchor on that page, without `#`. Absent for a page's own permalink, which leads to the top of the page. |
| `permalinks.*.source` | The page's source path, relative to the content root. |
| `permalinks.*.alias` | For a name `ascribe.addresses` moves to another permalink (SPEC §7.6), the name it leads to, as written there, without `go:`. It's listed with the page and anchor of the permalink its moves end at, when the build publishes that permalink, and not listed otherwise. |
| `permalinks.*.moved` | For a name `ascribe.addresses` moves to a page the build publishes, where, as written there; `route`, `fragment`, and `source` are that place's. A name moved to a page the build doesn't publish isn't listed. |
| `removed` | The names `ascribe.addresses` retires, or moves to a retired one, keyed by name and sorted. Each has `reason`, why it was retired. Their addresses show that what was there was removed, and why. Absent when there are none. |

An address forwards to `route`, then `#` and `fragment` when there is one. A later version may add keys to the file or to an entry; it doesn't change these.

### 1.3 The page records

The site output holds `_ascribe/pages.json`: a record of each page the build publishes (SPEC §9.4), saying what every reader that isn't a person is told about it, and what the project says to crawlers, for a site to write each page's head, its sitemap, and its `robots.txt` from. `llms.txt` is written from the same records. It's `generated` in the manifest, and written for every build, with an empty table when the build has no pages.

```json
{
  "version": 1,
  "site": "https://docs.example.com",
  "pages": {
    "/guides/install/": {
      "source": "guides/install.md",
      "title": "Install the agent",
      "description": "Install and connect the sync agent.",
      "canonical": "https://docs.example.com/guides/install/",
      "listing": "listed",
      "listing_from": { "level": "default" },
      "markdown": "/guides/install.md",
      "breadcrumbs": [
        { "route": "/", "title": "Loom documentation" },
        { "route": "/guides/", "title": "Guides" },
        { "route": "/guides/install/", "title": "Install the agent" }
      ]
    }
  },
  "robots": {
    "lines": ["Disallow: /drafts/"],
    "purposes": { "training": "disallow", "search": "allow" },
    "groups": [
      {
        "purpose": "training",
        "user_agents": ["GPTBot", "ClaudeBot"],
        "lines": ["Disallow: /"]
      }
    ]
  }
}
```

| Field | Meaning |
|---|---|
| `version` | The file's format version: `1`. A reader rejects versions it doesn't know. |
| `site` | The project's address, `[consumer] site`, without a final `/`. Absent when it isn't set. |
| `pages` | One entry per page the build publishes, keyed by its route, sorted by route. An entry doesn't repeat its route. |
| `pages.*` key | The page's route, from the host's root, as the site output's links write it. |
| `pages.*.source` | The page's source path, relative to the content root, with `/`, as the page's frontmatter `source` has it. |
| `pages.*.title` | The page's title, as plain text: the site output's `title`, never its formatted form. Absent when the page has none. |
| `pages.*.description` | The page's description, the field its type marks `role = "description"`, as plain text on one line, as `llms.txt` shows it. Absent when it has none. |
| `pages.*.canonical` | The page's own address, absolute: `site`, then the route. Absent when `site` is. |
| `pages.*.listing` | The page's `listing` (SPEC §2.1): `listed`, `unquoted`, or `unlisted`, the strictest of its own and the rules of `[listing]` it's under. Every page has one; a page that nothing sets is `listed`. |
| `pages.*.listing_from` | Where `listing` comes from. `level` is `default` when nothing sets it, `page` for the page's own `listing`, and for a rule of `[listing]` ([content-model contract §17](content-model/output.md#17-listing)), its level: `site` for `default`, `folder`, or `type`. A rule's has `folder` or `type`, the key it's under; `rule`, the rule as written in `ascribe.toml`, `key = value`; and `line`, its line there, from 1. Of the rules a page is under, the strictest is named, and of rules as strict, the narrowest: the deepest folder, then the type, then `default`. A page as strict as its rule, or stricter, has `page`. |
| `pages.*.markdown` | The address of the page's Markdown version, from the host's root, when the build publishes one (`[consumer] agents = true`). Absent otherwise. |
| `pages.*.breadcrumbs` | The page's place in the site, from the top down to the page itself: one step for each folder of its route that is the route of a page the build publishes, then the page. Each step has `route`, from the host's root as the page keys have it, and `title`, that page's title. A folder with no page at its route isn't a step, and neither is a page with no title. The folders are the route's within the build, so under a base path the first step is the page at the base path. The steps are drawn from the route alone, not from the navigation (§1.6). |
| `robots` | What the project says to crawlers. |
| `robots.lines` | The project's `[crawlers] lines` ([content-model contract §18](content-model/output.md#18-crawlers)), in order, each path in an `Allow` or `Disallow` line with the base path before it, so that each is from the host's root, and every other line as written. Lines before any `User-agent` line are for every crawler. Empty when the project has none. |
| `robots.purposes` | What the project says of each purpose in `[crawlers]` ([content-model contract §18](content-model/output.md#18-crawlers)), keyed by `training`, `search`, or `on-request`, each `allow` or `disallow`. Only the purposes it sets; empty when it sets none. A site whose projects share one `robots.txt` reads it to find two that disagree. |
| `robots.groups` | A group of `robots.txt` for each purpose the project disallows, in the order `training`, `search`, `on-request`: `purpose`; `user_agents`, every crawler of that purpose Ascribe knows, each to be written as a `User-agent` line; and `lines`, the group's rules, `Disallow: /`. Empty when the project disallows none. A site writes these groups before the `*` group, and each purpose once. |

A page that's `unlisted` isn't in `llms.txt`. A later version may add keys to the file, to an entry, or to `robots`; it doesn't change these.

In an older line of a versioned build (§1.5), a page's `canonical` is the route in the current line of the same page, or of the page the current line publishes in its place, following `replaces` (SPEC §2.1); a page the current line has neither of keeps its own. A site lists a page in its sitemap only when `canonical` is its own address. `listing_from.level` is `older-lines` for `[listing] older-lines`, which only a page of an older line is under, and is named after the type's rule and before `default`.

### 1.4 The headers

The site output holds `_ascribe/headers.json`: the response headers the build's files need from the host, as rules, each a path and the headers it gets. A Markdown version ([content-model contract §15](content-model/output.md#15-consumer)) has no head to carry what its page's head says, and a help entry's own addresses (§1.7) are read by a product on another origin, so the host sends them, and the host is the site's: with `[consumer] host = "netlify"`, the build writes them in Netlify's format too (§1.9), which `@ascribed/astro` places at the site's root, and a site built another way reads the list. It's `generated` in the manifest, and written for every build, with an empty list when the build publishes no Markdown versions and no permalinks, so a consumer can tell "no rules" from an Ascribe that doesn't write the file.

```json
{
  "version": 1,
  "headers": [
    {
      "path": "/docs/guides/install.md",
      "headers": { "Link": "<https://docs.example.com/docs/guides/install/>; rel=\"canonical\"" }
    },
    {
      "path": "/docs/internal/runbook.md",
      "headers": {
        "Link": "<https://docs.example.com/docs/internal/runbook/>; rel=\"canonical\"",
        "X-Robots-Tag": "noindex"
      }
    }
  ]
}
```

| Field | Meaning |
|---|---|
| `version` | The file's format version: `1`. A reader rejects versions it doesn't know. |
| `headers` | One rule for each page's Markdown version, and one for each of each help entry's addresses, its JSON's and its Markdown's, sorted by `path`. |
| `headers[].path` | The path the rule is for, from the host's root, matched exactly and never as a pattern: the page record's `markdown` (§1.3), or a help entry's address (§1.7). |
| `headers[].headers` | Each header's value, keyed by its name, sorted by name. For a Markdown version, `Link` is `<canonical>; rel="canonical"`, the page's own address from its record, so a search engine lists the page and not its Markdown version. `X-Robots-Tag` is the rule the page's head gives a crawler: `noindex` for a page that's `unlisted`, `nosnippet` for one that's `unquoted`, and absent for one that's `listed`. For a help entry's addresses, `Access-Control-Allow-Origin` is `*`, since the text is already public and a product on any origin may read it, and the JSON's `Link` is `<markdown>; rel="alternate"; type="text/markdown"`, the path of the same entry as Markdown. |

Whatever answers a request for a page's Markdown sends the same headers, whether it serves the file or answers the page's own address asked for with `Accept: text/markdown`. A later version may add keys to the file, or more headers to a rule; it doesn't change these. The redirects are in a file of their own (§1.8).

### 1.5 The versions file

A project with `[releases]` ([content-model.md §12.1](content-model/variation.md#121-releasestarget)) has `<output-dir>/_ascribe/versions.json`: for each versioned build, its lines and which of them publishes each page, at which route, so a site can link a page to the same page in another line. It's above the builds' folders, the one file they share, and it's owned through the folder's own manifest, `_ascribe/manifest.json`, in the format of §3, so the rules of §2 and §4 hold for it as for an emitter root. Every `ascribe build` of a project with `[releases]` writes it, for every versioned build, whichever builds it was asked for. The first build of a project without `[releases]` removes it, then the manifest, then the folder when nothing else is in it. An `_ascribe` folder that has files and no manifest isn't Ascribe's: a build that would write there fails and leaves it alone, and one that wouldn't leaves it alone too.

```json
{
  "version": 1,
  "builds": {
    "site": {
      "target": "self-managed",
      "label": "Self-managed",
      "lines": [
        { "line": "3.5", "status": "current", "build": "site", "base": "/docs/" },
        { "line": "3.4", "status": "live", "build": "site@3.4", "base": "/docs/3.4/", "ends": "2027-01-31" },
        { "line": "3.3", "status": "archived", "url": "https://archive.example.com/3.3/", "ended": "2026-06-30" }
      ],
      "pages": {
        "configure-legacy.md": { "lines": { "3.4": "/docs/3.4/configure-legacy/" }, "replaced-by": "configure.md" },
        "configure.md": { "lines": { "3.5": "/docs/configure/" }, "replaces": "configure-legacy.md" },
        "install.md": { "lines": { "3.5": "/docs/install/", "3.4": "/docs/3.4/install/" } },
        "webhooks.md": { "lines": { "3.5": "/docs/webhooks/" } }
      }
    }
  }
}
```

| Field | Meaning |
|---|---|
| `version` | The file's format version: `1`. A reader rejects versions it doesn't know. |
| `builds` | Each versioned build, by the name it's declared with, sorted by name. Empty when no build is versioned. |
| `builds.<name>.target` | The target the build is versioned by. |
| `builds.<name>.label` | The target's label (content-model.md, `labels`), or its name when it has none: what a banner calls the line, as in "Self-managed 3.4". |
| `builds.<name>.lines` | Its live lines, newest first, then its archived lines, newest first. |
| `lines[].line` | The line, as `[releases.<target>]` writes it. |
| `lines[].status` | `current` for the newest live line, `live` for each other, `archived` for a line in `archived`. |
| `lines[].build` | A live line's: the name of the line's output, `<build>/` under `<output-dir>`. An archived line has no output, and no `build` or `base`. |
| `lines[].base` | A live line's: the path the line's pages are under, starting and ending with `/`: the base path, then the line's number for every line but the current one. |
| `lines[].ends` | A live line's last day of support, `YYYY-MM-DD`, from `[releases.<target>] ends`. Absent when the project doesn't say. |
| `lines[].url` | An archived line's address, from its `url`. Absent when it has none. |
| `lines[].ended` | The day an archived line's support ended, from its `ended`. Absent when the project doesn't say. |
| `builds.<name>.pages` | Each page a line publishes, by its source path from the content root, sorted by path. |
| `pages.<path>.lines` | Its route in each line that publishes it, by line, newest first. A line that doesn't publish the page isn't in it. |
| `pages.<path>.replaces` | The page it says it replaces (SPEC §2.1), when that page is in `pages` too. Absent otherwise. |
| `pages.<path>.replaced-by` | The page that says it replaces this one, when that page is in `pages` too; the first by path when more than one does. Absent otherwise. A site lists a page's lines together with those of the pages these lead to, so a page's old and new addresses link to each other. |

A later version adds keys and changes none of these.

### 1.6 The navigation

The site output holds `_ascribe/nav.json`: the build's share of the project's navigation (SPEC §7.8), the sections and pages in order with their labels, for a site to draw its sidebar from, joined to the page records (§1.3) on `source`. It's `generated` in the manifest, and written for every build, with an empty root section when the build has no pages. Its fields, and how a reader places a nested section, are the [navigation contract](navigation.md). A versioned build's lines each have their own, in their own roots. The JSON output holds the same file, its formatted labels as pieces, as its pages' formatted titles are.

### 1.7 The help file

The site output holds `_ascribe/help.json`: each permalink's section of the docs (SPEC §4.1), for a product to show where its user is, in a tooltip, a side panel, or beside an error, by the name it already links to. It's `generated` in the manifest, and written for every build, with an empty table when the build publishes no permalink, so a product can tell "no help" from an Ascribe that doesn't write the file. A product bundles the file from its own line's build, which `line` lets it check.

```json
{
  "version": 1,
  "build": "site",
  "line": "3.5",
  "help": {
    "connect": {
      "title": "Connect to Quill",
      "text": "A reader sees one of the next 2 sections at a time, chosen by deployment.\n\n### Deployment: Quill Cloud\n\n…",
      "choices": {
        "deployment": {
          "cloud": "Sign in to Quill Cloud and copy an API key from **Settings → Keys**, …",
          "self-managed": "Point the agent at your server. …"
        }
      },
      "address": "https://docs.quill.dev/go/connect/",
      "source": "install-agent.md"
    },
    "prerequisites": {
      "title": "Prerequisites",
      "summary": "The agent needs Node.js and a docs repository that Quill can read.",
      "text": "Before you install the agent, make sure you have:\n\n- …\n\nChecklist of prerequisites",
      "address": "https://docs.quill.dev/go/prerequisites/",
      "source": "install-agent.md"
    }
  }
}
```

| Field | Meaning |
|---|---|
| `version` | The file's format version: `1`. A reader rejects versions it doesn't know. |
| `build` | The build's name, as `ascribe.toml` declares it: a line of a versioned build has its build's name, and the line in `line`. |
| `line` | For a line of a versioned build ([content-model.md §16](content-model/output.md#16-buildsname)), the line, as `[releases.<target>] live` writes it. Absent for a build that isn't versioned, and for a versioned build with one live line, which writes what it would unversioned. |
| `help` | One entry for each name the build answers to, keyed by name and sorted by name: each permalink the build publishes, and each alias of one (SPEC §7.6), under its own name with the entry of the permalink it ends at. A retired permalink has none. A name the build publishes twice (`permalink-duplicate`) has its first page's. |
| `help.*.title` | The heading's text, or the page's title for a page's own permalink, as plain text: phrases substituted, and code spans as their text, without backticks. |
| `help.*.summary` | The section's summary, its `@summary` (SPEC §4.12): its text, or the paragraph it marks, as `text` writes it. A page's own permalink has its description, or its opening's `@summary` when it has none. Absent when there's none: nothing is taken from a section that has no `@summary`. |
| `help.*.text` | The section as the plain Markdown output writes it (SPEC §9.4): Markdown, with each image written as its alt text, since a product showing a bundled copy can't load an image from the docs' host. A heading's section runs from the block after the heading to the next heading at its level or above, or to the end of the container it's in (a variant arm, a note), whichever comes first; the heading itself is `title`. A page's own permalink has the page's blocks before its first heading, its opening, which may be empty. Links are absolute with `[consumer] site`, and routes from the host's root without it. Availability is written as the build has it: with badges, each availability mark in the section is an `Available:` line. |
| `help.*.choices` | For a section with a switcher (SPEC §9.4), its text with each arm chosen: keyed by each dimension the section's switchers are on, then by each value their arms name, both in the content model's order. Each is `text` as a build that selects that value, and nothing else, writes it (SPEC §9.3): a switcher on the dimension is the chosen arm's content, and every other group in the section is as it was. A product that knows its reader's choice, such as their package manager, shows `choices.pm.pnpm`, and one that doesn't shows `text`. A labeled group isn't along a dimension, so it adds no key. `summary` is the section's, the same for every choice. Absent when the section has no switcher on a dimension, as in a build that selects every dimension its arms are on. |
| `help.*.address` | The permalink's address: `[consumer] site`, the permalinks' path (§1.2's `path`), the name, and a final `/` when `trailing-slash` is `"always"`. Absent without `site`. |
| `help.*.source` | The source path of the page the section is on, relative to the content root: §1.2's `source`. A heading in a fragment is cut from that page. |

An entry's `text` and each of its `choices` are rendered from the page's resolved blocks by the plain Markdown output's own renderer, so each reads as the section does in the page's plain Markdown output, with that value selected for a choice. A later version adds keys and changes none of these: a formatted title, as `pages.json` has, would be a key beside `title`.

A site serves each entry at an address of its own, for a product to fetch its line's: `<path><name>.json`, where `path` is the permalinks file's (§1.2), for the current line and a build that isn't versioned, and `<base>go/<name>.json`, where `base` is the line's (§1.5), for an older line. The answer is this file with `help` holding that one entry: `{"version": 1, "build": "site", "line": "3.4", "help": {"connect": {…}}}`.

Beside it, at the same address with `.md` for `.json`, a site serves the entry's section as Markdown, for an agent to read the section a permalink names in one fetch: `# `, `title`, a blank line, and `text`, or the heading alone when `text` is empty. A site that answers a page's address asked for with `Accept: text/markdown` with the page's Markdown version answers a permalink's address the same way, since `<path><name>.md` is where it looks. A permalink's forwarding page names both as its alternates, `<link rel="alternate" type="text/markdown">` and `type="application/json"`, and the headers list (§1.4) gives each address `Access-Control-Allow-Origin: *`, and the JSON a `Link` to the Markdown.

### 1.8 The redirects

The site output holds `_ascribe/redirects.json`: where the addresses the build used to publish lead now, and which were retired, from the project's `ascribe.addresses` (SPEC §7.10) alone. The base revision isn't read: a source's old address is made from its path by the build's routing today, so a pair is written as long as its entry is there. It's `generated` in the manifest, and written for every build, with empty lists when the project has no `ascribe.addresses`, so a consumer can tell "no redirects" from an Ascribe that doesn't write the file.

```json
{
  "version": 1,
  "build": "site",
  "redirects": [
    { "from": "/docs/guides/keys/", "to": "/docs/security/keys/", "status": 301, "entry": "guides/keys.md" },
    { "from": "/docs/guides/keys.md", "to": "/docs/security/keys.md", "status": 301, "entry": "guides/keys.md" }
  ],
  "gone": [
    { "path": "/docs/reference/legacy-sync/", "reason": "The sync agent was removed in 4.0", "entry": "reference/legacy-sync.md", "page": "/docs/_ascribe/gone/reference/legacy-sync/" }
  ]
}
```

| Field | Meaning |
|---|---|
| `version` | The file's format version: `1`. A reader rejects versions it doesn't know. |
| `build` | The build's name, as §1.7's `build` is. |
| `redirects` | One pair for each address a `[moved]` entry's key had, sorted by `from`. For a key that's a page, its route and, when the build publishes Markdown versions, its Markdown version's, each leading to the value's own; for a key that's an address from the host's root, that address, leading to the value's route. An entry whose value isn't a page the build publishes writes nothing, and neither does a key that's a heading's id: a fragment never reaches the host. A key that's a page has its addresses under each former `base-path` too. Then a pair for each address a `[former]` value moved (SPEC §7.10): under a former `base-path`, each page's, its Markdown version's, and each `llms.txt` file's, and each permalink's while `permalink-path` is its default; under a former `permalink-path`, each permalink's; with `agents = [true]` and `agents` off, each Markdown version's, leading to its page, and each `llms.txt` file's, leading to the page at the base path. Each leads to the address now, so a second change composes with the first. |
| `redirects[].from` | The old address, from the host's root, in the published case and slash form. A pair whose `from` the build publishes is left out, since a page is there, and so is one whose `from` and `to` agree once case and a final `/` are ignored: the host finds the page anyway. Each `from` is in one pair, so the pairs are flat. |
| `redirects[].to` | Where it leads now, from the host's root: the value's route, with `#` and the id when the value names a heading, or its Markdown version's. |
| `redirects[].status` | The HTTP status: `301`. It's in the format so a later version can write another. |
| `redirects[].entry` | The `ascribe.addresses` key the pair comes from; for a pair a `[former]` value makes, `former.base-path`, `former.permalink-path`, or `former.agents`. |
| `gone` | Each address of each `[retired]` key, as `redirects` finds a key's addresses, sorted by `path`, leaving out one the build publishes. |
| `gone[].path` | The address, from the host's root. |
| `gone[].reason` | Why it was retired: the entry's value. |
| `gone[].entry` | The `ascribe.addresses` key it comes from. |
| `gone[].page` | Where the page saying the address was retired is served, from the host's root: the build's base path, `_ascribe/gone/`, and the key's address from the base path (from the host's root for an address outside it), the same for a page's address and its Markdown version's. It's under the base path because that's where a site generator serves the build. `@ascribed/astro` builds one page at each, with the reason, a link to the docs' home, and `noindex`; another site generator reads `gone` and writes its own. |

A later version adds keys and changes none of these.

### 1.9 The host's files

With `[consumer] host` ([content-model.md §15](content-model/output.md#15-consumer)), the site output holds the host's own files in `_ascribe/host/`, each `generated` in the manifest, for whatever deploys the site to copy to the root of what's deployed. `@ascribed/astro` reads them, merges every project's, and writes them at the built site's root. Without `host`, the folder isn't written.

With `host = "netlify"`:

- `_ascribe/host/_redirects` has a line for each pair of §1.8, in its order: `from`, `to`, and `status`, separated by a space. Then a line for each `gone` address, in its order: `path`, `page`, and `404`, which serves the page at the address with that status. Then, for a build that isn't an older line, the rules for each name in the permalinks file (§1.2), sorted by name, at its address: for each of `dimensions`, in the content model's order, the address, `<dimension>=:<dimension>`, the address again, and `200!`, which serves the forwarding page for an address with that parameter, so its script takes the reader's choice; then the address, `route` with `#` and `fragment` when there is one, and `301!`. A name in `removed` has one line instead: the address, the address again, and `410!`, which serves its page, saying why, with that status. `!` forces each past the forwarding page at the address. An address a pair of §1.8 already has gets none. Netlify uses the first rule that matches, and matches a rule with or without a final `/`.
- `_ascribe/host/_headers` has each rule of §1.4, in its order: the path on a line of its own, then each header indented by two spaces, as `Name: value`.

```text
/docs/guides/keys/ /docs/security/keys/ 301
/docs/guides/keys.md /docs/security/keys.md 301
/docs/reference/legacy-sync/ /docs/_ascribe/gone/reference/legacy-sync/ 404
/docs/go/connect/ pm=:pm /docs/go/connect/ 200!
/docs/go/connect/ /docs/install-agent/#connect 301!
/docs/go/legacy-sync/ /docs/go/legacy-sync/ 410!
```

## 2. What Ascribe owns

Ascribe owns exactly these, and touches nothing else under `<output-dir>`:

- the files listed in a manifest (§3), the shared folder's included (§1.5);
- the manifests themselves;
- `<output-dir>/.staging/` and everything in it;
- `<output-dir>/.lock`.

Everything else under `<output-dir>` belongs to the user, even inside an emitter root. A user's file is never deleted, moved, or overwritten, and a build that would need to overwrite one fails instead (§4). A directory is removed only when a build empties it by removing files it owned.

**Links.** A build writes and removes only through real folders. It fails, naming the link and touching nothing, when a symbolic link (or, on Windows, a junction) is any of these:

- a folder on the way from the project's folder to `<output-dir>`, or `<output-dir>` itself;
- `<output-dir>/.lock`, `.staging/`, or a folder in it on the way to a build's staging;
- `<build>/`, an emitter root, or a manifest;
- a folder between an emitter root and a file the build writes or removes, or that file.

A link is never followed, replaced, or removed. The folders above the project's folder aren't looked at.

**`output-dir` outside the project.** `output-dir` may lead outside the project's folder with `..` (content-model contract). Ascribe then writes there as it would inside, under the same rules, and the folders on the way out of the project aren't checked for links: whoever set `output-dir` chose that folder.

## 3. The manifest

Each emitter root has a manifest beside it, `<output-dir>/<build>/<emitter>.manifest.json`, listing every file in the root that Ascribe wrote. It's JSON:

```json
{
  "format": "ascribe-manifest",
  "version": 1,
  "build": "site",
  "emitter": "site",
  "files": [
    { "path": "_ascribe/files/downloads/quill.yaml", "kind": "asset", "source": "downloads/quill.yaml",
      "url": "/docs/_ascribe/files/downloads/quill.yaml" },
    { "path": "_ascribe/up/shared/logo.png", "kind": "asset", "source": "../shared/logo.png" },
    { "path": "guides/img/settings.png", "kind": "asset", "source": "guides/img/settings.png" },
    { "path": "guides/install.md", "kind": "page", "source": "guides/install.md" }
  ]
}
```

| Field | Meaning |
|---|---|
| `format` | Always `"ascribe-manifest"`. A file at a manifest's path without it isn't a manifest, and isn't Ascribe's (§4). |
| `version` | The manifest format's version: `1`. A reader rejects versions it doesn't know. |
| `build`, `emitter` | Which output this is: the `<build>` and `<emitter>` of the emitter root. The shared folder's manifest (§1.5) has `"_ascribe"` for both. |
| `anchors` | `true` when the site output has source anchors (`ascribe build --anchors`; [site-render contract §7](site-render.md#7-source-anchors)). Absent otherwise. |
| `files` | Every file in the emitter root that Ascribe wrote, sorted by `path`. |
| `files[].path` | The file's path relative to the emitter root, `/`-separated. A manifest is read as input, not trusted as Ascribe's own: a path that's absolute, has a `.` or `..` segment, or that the operating system reads as on a drive (`C:/x`, `C:x` on Windows) isn't a manifest's, and fails the build. |
| `files[].kind` | `"page"`, `"asset"`, or `"generated"` (anything else Ascribe writes, such as a schema). |
| `files[].source` | For a page or asset, its source path relative to the content root, starting with `..` for a file outside it. Absent for generated files. |
| `files[].url` | For an asset under `_ascribe/files/` (the site output's, or the plain Markdown output's with `agents = true`), its root-relative URL, which the consumer must serve it at ([asset contract §3.2](assets.md#32-placement-in-each-output)). Absent otherwise. |

The manifest lists files only. Directories are implied by their paths.

## 4. Replacing a previous build's output

A build writes to a staging directory and replaces the previous output only when it has succeeded. Each build-and-emitter pair is replaced separately: building one build, or one emitter, doesn't touch the others.

1. **Lock.** Take an exclusive advisory lock on `<output-dir>/.lock` (creating it if needed), held until the build ends and released by the operating system if the process dies. If another build holds it, fail: "another ascribe build is writing to `<output-dir>`".
2. **Read the previous manifest**, if there is one. A file at the manifest's path that isn't a manifest (§3) fails the build: Ascribe can't tell what it owns. So does a link on the way to where the build writes or removes (§2, **Links**), before anything is touched.
3. **Emit into staging:** `<output-dir>/.staging/<build>/<emitter>/`, removing any leftover staging for that pair first. If emitting fails, or the build has errors (SPEC §8.2: "a build MUST fail on errors"), remove the staging directory and stop. The previous output is untouched.
4. **Check before touching anything.** Fail, naming every problem, and leave the output untouched, if:
   - a file would be written where a file exists that the previous manifest doesn't list (a user's file is in the way);
   - a file would be written where a directory exists (even one holding only Ascribe's files: a directory is removed only when a build empties it), or a directory is needed where a file exists that the previous manifest doesn't list. A file the previous manifest lists, in the way of a directory, is Ascribe's: it's removed just before the directory is made;
   - two new files have the same path, or paths that differ only in case (they'd be one file on macOS and Windows).
5. **Record ownership first.** Write the manifest listing every file in the previous manifest *and* every new file. Write each manifest by writing a temporary file in `.staging/` and renaming it into place, so it's never half-written.
6. **Move the new files into place**, replacing the previous build's files at the same paths. A file whose content hasn't changed may be left as it is, so watchers such as Astro's dev server see only real changes.
7. **Remove stale files:** those in the previous manifest that this build didn't produce. Then remove any directory that this step emptied.
8. **Write the final manifest**, listing only this build's files, the same way as in step 5.
9. **Clean up:** remove the staging directory and release the lock.

**The invariant:** at every moment, every file Ascribe has written into an emitter root is listed in the manifest on disk. So if a build is interrupted, the root holds either the previous output or a mix of old and new files that are all listed, and the next build removes what it no longer produces. A user's file is never at risk, because Ascribe only deletes files a manifest lists.

A file listed in a manifest that the user has since edited is still Ascribe's: the next build overwrites or removes it. The output directory is generated; edit the source instead.

**An output no longer declared is left in place, except an archived line's.** A line moved to `[releases.<target>] archived` has its output removed by the next build, through its manifests, so `site@3.4/` goes once 3.4 is archived. Otherwise a build replaces only the outputs it writes, so a `<build>/` folder that `ascribe.toml` no longer declares, such as that of a build removed or renamed, or of a line taken out of `[releases]` altogether, stays as the last build that wrote it left it, with its manifests. Whatever deploys the output removes it, or deploys only the folders the current builds write.
