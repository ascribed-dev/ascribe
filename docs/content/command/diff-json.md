---
type: reference
title: "The diff JSON"
description: "The fields of the document `ascribe diff --format json` writes, where each block is written, and how blocks are matched."
---

`ascribe diff --format json` writes one JSON document to standard output. It follows the [JSON output](../checks/check.md#json-output)'s rules: `schema_version` changes only when a field is removed or changes meaning, so **ignore fields you don't know**. [`ascribe diff`](diff.md#cli-diff) says what the command compares, and the [JSON report contract](../contracts/json-reports/diff.md#ascribe-diff) has the document's schema.

## The report

| Field | Type | Meaning |
|---|---|---|
| `schema_version` | number | `1` |
| `ascribe_version` | string | The release of `ascribe` that wrote the report, such as {version} |
| `base` | object | `requested`: the revision asked for, or the default branch used. `commit`: the commit it names. `merge_base`: the merge base with `HEAD` that was compared with, or `null` with `--base-exact`. |
| `repository` | object | `root`: the repository's top-level folder. `project_prefix`: the project's folder in it, with a trailing `/`, or `""` at the root. |
| `working_tree_errors` | number | How many errors `ascribe check` finds in the working tree for the builds compared (with the same `--build` options). The comparison runs either way. |
| `blocks_omitted` | boolean | Only with `--pages-only`, and then `true`: each page's `changes` is empty, and its `counts` still count them. |
| `builds` | array | One entry per build compared: `build`, its name, and `pages`, the pages that changed, in path order. |

Each line of a versioned build is an entry of its own in `builds`, such as `site@3.4`, its pages' routes under the line's folder.

@snippet {phrases=true}: code:crates/ascribe-cli/tests/output/diff.json

## Each page

| Field | Type | Meaning |
|---|---|---|
| `path` | string | The page's path, relative to the content root |
| `moved_from` | string | For a page that moved, its path at the base. The page is listed once, at `path`, with `status` `"changed"`, compared with the page as it was at `moved_from`: its `counts` and `changes` are what differs besides the move, none when it only moved. Absent for a page that didn't move. |
| `route` | string | Its route; for a removed page, the route it had |
| `status` | string | `"added"` (the build publishes it now and didn't), `"removed"`, or `"changed"` |
| `own_file_changed` | boolean | Whether the page's own file changed, or exists on one side only |
| `because` | array of strings | The other changed files its change comes from, in the order listed below the table. A page that moved is named once, by its path now. |
| `page_changed` | array of strings | What changed about the page as a whole, besides its blocks: `"title"`, `"frontmatter"` (fields other than `title` and `available`), `"availability"` (the page-level availability, as shown), and `"route"`, in that order. Empty for an added or removed page. A moved page's route moves with it, so `"route"` isn't listed for one. |
| `moved_links` | array | The pages in `because` whose only change is that they moved, each `{from, to}`, its path at the base and now: a link on this page leads to its new address. Absent when there's none. |
| `counts` | object | `changed`, `added`, `removed`, and `moved`: how many changes of each kind |
| `changes` | array | The block changes, in the page's order, each removed block where it was. Empty for an added or removed page, and for a page whose only changes are in `page_changed`. |

A page's `because` lists, in this order:

1. The content files its change comes from, relative to the content root: fragments it includes, and pages its links take their text or a heading id from. A link to a page that changed otherwise isn't a cause.
2. The [snippets](../writing/directives/snippet.md) whose code changed, by address: `code:service/client.py#connect`.
3. The operations of a [declared API](../openapi/index.md) whose spec changed what the page writes for them: an [`@operation`](../openapi/operation.md)'s method, path, summary, or deprecation, or a link's address. Each is named by its spec's path from the project root, `#`, and the fragment the page names it by: `api/openapi.yaml#createWidget`. A spec change the page doesn't show, such as a schema or a description, isn't a cause.
4. `ascribe.toml`, when a change to the content model, such as a phrase's value, a label, or a build's settings, is a cause.

## Each change

| Field | Type | Meaning |
|---|---|---|
| `kind` | string | `"changed"`, `"added"`, `"removed"`, or `"moved"` |
| `now` | object | Where the block is written now (absent for a removed block): `source` and `via`, under [Block sources](diff-json.md#block-sources) |
| `was` | object | Where it was written at the base (absent for an added block) |
| `words` | object | For changed prose: `now` and `was`, the ranges of words that differ, with `now_text` and `was_text`, the block's text. Absent when that text is the same (only a link's target or an HTML comment changed, say) or the block is too long to compare word by word. |
| `after` | object | For a removed block, and for a moved block's old place: the block it came after, as it is now. Absent when it was first in its container. |
| `parent` | object | For a removed block, and for a moved block's old place: the block it was inside, as it is now. Absent at the top of the page. |
| `text` | string | For a removed block: its text, whitespace collapsed |

A range in `words` is `[start, end]`, in Unicode characters, with `end` exclusive. `now_text` and `was_text` are the block's text as a reader reads it, with inline HTML's tags and comments removed and whitespace collapsed.

A block is a heading, paragraph, code block, table, list, list item, block quote, directive, [container](../glossary.md#container), group, or a group's [arm](../glossary.md#arm). Changes inside a list, a container, or an arm are listed on the blocks inside it, so a one-word change in a step marks that step's paragraph. A line-form directive that renders as an element around the block after it (`@note`, `@steps`, `@details`, a widget) is one block with that block inside it, from the directive's line through the block's last, like the element.

### Block sources

A block's `source` is `<path>:<first>-<last>`: the file its text is written in, relative to the content root with each path segment percent-encoded (except ASCII letters, digits, `-`, `.`, `_`, and `~`), and its first and last lines, from 1. `via` lists the includes it came through, outermost first, each `<path>:<line>`; it's empty for a block written in the page itself. These are the same strings the site output's source anchors carry, so a tool can find a block in a rendered page.

### How blocks are matched

Blocks are compared by their content without positions, so moving a block down the file or rewrapping it is no change. Blocks that didn't stay are paired, in order, with a block of the same kind whose words overlap by at least half, or that keeps its words whole with words added or taken away at one end, as **changed**. A block that matches nothing is **added** or **removed**, and a removed block identical to an added one elsewhere on the page is **moved**.

Two limits keep a large change fast: a block over about 2,500 words gets no word ranges, and a list or container with over 1,000 blocks in it that changed is marked changed as a whole. [Changed, or removed and added](../review/how-it-works.md#changed-or-removed-and-added) explains the same rule with an example, as review shows it.
