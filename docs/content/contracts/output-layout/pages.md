---
type: reference
title: "Output-layout contract: page records and navigation"
nav-label: "Page records and navigation"
description: "The format of `_ascribe/pages.json` and `_ascribe/nav.json`: what a site writes each page's head, sitemap, robots.txt, and sidebar from."
---

Part of the [output-layout contract](../output-layout.md), which says where each file is written, who owns it, and how a build replaces it.

## 1.3 The page records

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
| `pages.*.listing_from` | Where `listing` comes from. `level` is `default` when nothing sets it, `page` for the page's own `listing`, and for a rule of `[listing]` ([content-model contract §17](../content-model/output.md#17-listing)), its level: `site` for `default`, `folder`, or `type`. A rule's has `folder` or `type`, the key it's under; `rule`, the rule as written in `ascribe.toml`, `key = value`; and `line`, its line there, from 1. Of the rules a page is under, the strictest is named, and of rules as strict, the narrowest: the deepest folder, then the type, then `default`. A page as strict as its rule, or stricter, has `page`. |
| `pages.*.markdown` | The address of the page's Markdown version, from the host's root, when the build publishes one (`[consumer] agents = true`). Absent otherwise. |
| `pages.*.breadcrumbs` | The page's place in the site, from the top down to the page itself: one step for each folder of its route that is the route of a page the build publishes, then the page. Each step has `route`, from the host's root as the page keys have it, and `title`, that page's title. A folder with no page at its route isn't a step, and neither is a page with no title. The folders are the route's within the build, so under a base path the first step is the page at the base path. The steps are drawn from the route alone, not from the navigation (§1.6). |
| `robots` | What the project says to crawlers. |
| `robots.lines` | The project's `[crawlers] lines` ([content-model contract §18](../content-model/output.md#18-crawlers)), in order, each path in an `Allow` or `Disallow` line with the base path before it, so that each is from the host's root, and every other line as written. Lines before any `User-agent` line are for every crawler. Empty when the project has none. |
| `robots.purposes` | What the project says of each purpose in `[crawlers]` ([content-model contract §18](../content-model/output.md#18-crawlers)), keyed by `training`, `search`, or `on-request`, each `allow` or `disallow`. Only the purposes it sets; empty when it sets none. A site whose projects share one `robots.txt` reads it to find two that disagree. |
| `robots.groups` | A group of `robots.txt` for each purpose the project disallows, in the order `training`, `search`, `on-request`: `purpose`; `user_agents`, every crawler of that purpose Ascribe knows, each to be written as a `User-agent` line; and `lines`, the group's rules, `Disallow: /`. Empty when the project disallows none. A site writes these groups before the `*` group, and each purpose once. |

A page that's `unlisted` isn't in `llms.txt`. A later version may add keys to the file, to an entry, or to `robots`; it doesn't change these.

In an older line of a versioned build ([§1.5](versions.md#15-the-versions-file)), a page's `canonical` is the route in the current line of the same page, or of the page the current line publishes in its place, following `replaces` (SPEC §2.1); a page the current line has neither of keeps its own. A site lists a page in its sitemap only when `canonical` is its own address. `listing_from.level` is `older-lines` for `[listing] older-lines`, which only a page of an older line is under, and is named after the type's rule and before `default`.

## 1.6 The navigation

The site output holds `_ascribe/nav.json`: the build's share of the project's navigation (SPEC §7.8), the sections and pages in order with their labels, for a site to draw its sidebar from, joined to the page records (§1.3) on `source`. It's `generated` in the manifest, and written for every build, with an empty root section when the build has no pages. Its fields, and how a reader places a nested section, are the [navigation contract](../navigation.md). A versioned build's lines each have their own, in their own roots. The JSON output holds the same file, its formatted labels as pieces, as its pages' formatted titles are.
