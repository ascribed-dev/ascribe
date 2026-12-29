---
type: reference
title: "Output-layout contract: permalinks and redirects"
nav-label: "Permalinks and redirects"
description: "The format of `_ascribe/permalinks.json` and `_ascribe/redirects.json`: where each permalink leads, and where each address the docs used to publish leads now."
---

Part of the [output-layout contract](../output-layout.md), which says where each file is written, who owns it, and how a build replaces it.

## 1.2 The permalinks file (`_ascribe/permalinks.json`)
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
| `path` | Where the addresses are published: `[consumer] permalink-path`, or `go/` under `base-path`, as a path from the site's root ending in `/` ([content-model contract §15](../content-model/output.md#15-consumer)). A permalink's address is `path`, its name, and a final `/` when `trailing-slash` is `"always"`. |
| `dimensions` | The content model's dimensions, keyed by name and sorted by name, each with its values in declaration order: the parameters an address takes, each setting the reader's choice for a dimension (`?pm=pnpm`). |
| `permalinks` | One entry per permalink, keyed by its name, sorted by name. A name is unique in a build (`permalink-duplicate`). |
| `permalinks.*.route` | The route of the page the permalink is on, as the site output's links write it. |
| `permalinks.*.fragment` | The heading's anchor on that page, without `#`. Absent for a page's own permalink, which leads to the top of the page. |
| `permalinks.*.source` | The page's source path, relative to the content root. |
| `permalinks.*.alias` | For a name `ascribe.addresses` moves to another permalink (SPEC §7.6), the name it leads to, as written there, without `go:`. It's listed with the page and anchor of the permalink its moves end at, when the build publishes that permalink, and not listed otherwise. |
| `permalinks.*.moved` | For a name `ascribe.addresses` moves to a page the build publishes, where, as written there; `route`, `fragment`, and `source` are that place's. A name moved to a page the build doesn't publish isn't listed. |
| `removed` | The names `ascribe.addresses` retires, or moves to a retired one, keyed by name and sorted. Each has `reason`, why it was retired. Their addresses show that what was there was removed, and why. Absent when there are none. |

An address forwards to `route`, then `#` and `fragment` when there is one. A later version may add keys to the file or to an entry; it doesn't change these.

## 1.8 The redirects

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
| `build` | The build's name, as [§1.7](help.md#17-the-help-file)'s `build` is. |
| `redirects` | The pairs, sorted by `from`: one for each address a `[moved]` entry's key had, then one for each address a `[former]` value moved (SPEC §7.10). **The pairs**, below the table, lists those addresses. Each leads to the address now, so a second change composes with the first. |
| `redirects[].from` | The old address, from the host's root, in the published case and slash form. A pair whose `from` the build publishes is left out, since a page is there, and so is one whose `from` and `to` agree once case and a final `/` are ignored: the host finds the page anyway. Each `from` is in one pair, so the pairs are flat. |
| `redirects[].to` | Where it leads now, from the host's root: the value's route, with `#` and the id when the value names a heading, or its Markdown version's. |
| `redirects[].status` | The HTTP status: `301`. It's in the format so a later version can write another. |
| `redirects[].entry` | The `ascribe.addresses` key the pair comes from; for a pair a `[former]` value makes, `former.base-path`, `former.permalink-path`, or `former.agents`. |
| `gone` | Each address of each `[retired]` key, as `redirects` finds a key's addresses, sorted by `path`, leaving out one the build publishes. |
| `gone[].path` | The address, from the host's root. |
| `gone[].reason` | Why it was retired: the entry's value. |
| `gone[].entry` | The `ascribe.addresses` key it comes from. |
| `gone[].page` | Where the page saying the address was retired is served, from the host's root: the build's base path, `_ascribe/gone/`, and the key's address from the base path (from the host's root for an address outside it), the same for a page's address and its Markdown version's. It's under the base path because that's where a site generator serves the build. `@ascribed/astro` builds one page at each, with the reason, a link to the docs' home, and `noindex`; another site generator reads `gone` and writes its own. |

**The pairs.** `redirects` has a pair for each of these addresses:

- **A `[moved]` key that's a page:** its route and, when the build publishes Markdown versions, its Markdown version's, each leading to the value's own. A key that's a page has its addresses under each former `base-path` too.
- **A `[moved]` key that's an address from the host's root:** that address, leading to the value's route.
- **A former `base-path`:** each page's address, its Markdown version's, and each `llms.txt` file's, and each permalink's while `permalink-path` is its default.
- **A former `permalink-path`:** each permalink's address.
- **`agents = [true]`, with `agents` off:** each Markdown version's address, leading to its page, and each `llms.txt` file's, leading to the page at the base path.

An entry whose value isn't a page the build publishes writes nothing, and neither does a key that's a heading's id: a fragment never reaches the host.

A later version adds keys and changes none of these.
