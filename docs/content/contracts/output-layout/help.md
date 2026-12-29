---
type: reference
title: "Output-layout contract: the help file"
nav-label: "The help file"
description: "The format of `_ascribe/help.json`: each permalink's section of the docs, for a product to show its user."
---

Part of the [output-layout contract](../output-layout.md), which says where each file is written, who owns it, and how a build replaces it.

## 1.7 The help file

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
| `line` | For a line of a versioned build ([content-model.md §16](../content-model/output.md#16-buildsname)), the line, as `[releases.<target>] live` writes it. Absent for a build that isn't versioned, and for a versioned build with one live line, which writes what it would unversioned. |
| `help` | One entry for each name the build answers to, keyed by name and sorted by name: each permalink the build publishes, and each alias of one (SPEC §7.6), under its own name with the entry of the permalink it ends at. A retired permalink has none. A name the build publishes twice (`permalink-duplicate`) has its first page's. |
| `help.*.title` | The heading's text, or the page's title for a page's own permalink, as plain text: phrases substituted, and code spans as their text, without backticks. |
| `help.*.summary` | The section's summary, its `@summary` (SPEC §4.12): its text, or the paragraph it marks, as `text` writes it. A page's own permalink has its description, or its opening's `@summary` when it has none. Absent when there's none: nothing is taken from a section that has no `@summary`. |
| `help.*.text` | The section as the plain Markdown output writes it (SPEC §9.4): Markdown, with each image written as its alt text, since a product showing a bundled copy can't load an image from the docs' host. A heading's section runs from the block after the heading to the next heading at its level or above, or to the end of the container it's in (a variant arm, a note), whichever comes first; the heading itself is `title`. A page's own permalink has the page's blocks before its first heading, its opening, which may be empty. Links are absolute with `[consumer] site`, and routes from the host's root without it. Availability is written as the build has it: with badges, each availability mark in the section is an `Available:` line. |
| `help.*.choices` | For a section with a switcher (SPEC §9.4), its text with each arm chosen: keyed by each dimension the section's switchers are on, then by each value their arms name, both in the content model's order. Each is `text` as a build that selects that value, and nothing else, writes it (SPEC §9.3): a switcher on the dimension is the chosen arm's content, and every other group in the section is as it was. A product that knows its reader's choice, such as their package manager, shows `choices.pm.pnpm`, and one that doesn't shows `text`. A labeled group isn't along a dimension, so it adds no key. `summary` is the section's, the same for every choice. Absent when the section has no switcher on a dimension, as in a build that selects every dimension its arms are on. |
| `help.*.address` | The permalink's address: `[consumer] site`, the permalinks' path ([§1.2](addresses.md#12-the-permalinks-list)'s `path`), the name, and a final `/` when `trailing-slash` is `"always"`. Absent without `site`. |
| `help.*.source` | The source path of the page the section is on, relative to the content root: [§1.2](addresses.md#12-the-permalinks-list)'s `source`. A heading in a fragment is cut from that page. |

An entry's `text` and each of its `choices` are rendered from the page's resolved blocks by the plain Markdown output's own renderer, so each reads as the section does in the page's plain Markdown output, with that value selected for a choice. A later version adds keys and changes none of these: a formatted title, as `pages.json` has, would be a key beside `title`.

A site serves each entry at an address of its own, for a product to fetch its line's: `<path><name>.json`, where `path` is the permalinks file's ([§1.2](addresses.md#12-the-permalinks-list)), for the current line and a build that isn't versioned, and `<base>go/<name>.json`, where `base` is the line's ([§1.5](versions.md#15-the-versions-file)), for an older line. The answer is this file with `help` holding that one entry: `{"version": 1, "build": "site", "line": "3.4", "help": {"connect": {…}}}`.

Beside it, at the same address with `.md` for `.json`, a site serves the entry's section as Markdown, for an agent to read the section a permalink names in one fetch: `# `, `title`, a blank line, and `text`, or the heading alone when `text` is empty. A site that answers a page's address asked for with `Accept: text/markdown` with the page's Markdown version answers a permalink's address the same way, since `<path><name>.md` is where it looks. A permalink's forwarding page names both as its alternates, `<link rel="alternate" type="text/markdown">` and `type="application/json"`, and the headers list ([§1.4](host.md#14-the-headers)) gives each address `Access-Control-Allow-Origin: *`, and the JSON a `Link` to the Markdown.
