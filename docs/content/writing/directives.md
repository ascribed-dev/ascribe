---
type: reference
title: Directive reference
description: "Each built-in directive: what it does, its attributes, and its rules; and project widgets."
permalink: directives
---

This page has each built-in directive: what it does, its attributes, and its rules. How a directive is written, and what it applies to, is in [directive syntax](syntax.md), and [Write a page](write-a-page.md) builds a page with the ones most pages use.

## Most used

Most pages need only these six:

| Directive | Use it to | Example |
|---|---|---|
| [`@note`](#note) | Call something out: a tip, a warning, a caution | `@note {type=tip}: Run it in the browser first.` |
| [`@steps`](#steps) | Mark the numbered list below it as a procedure | `@steps` |
| [`@details`](#details) | Show content collapsed, under a title readers click to open | `@details:` … `@end` |
| [`@include`](#include) | Put a shared file, or one section of it, in the page | `@include: _prerequisites.md` |
| [`@variant`](#variant) | Give alternatives by platform or product, which the site shows as tabs | `@variant {pm=npm}:` … `@end` |
| [`@id`](#id) | Give a heading an id that stays when its text changes | `@id: config-setup` |

## Every directive

The rest of the page has each built-in directive in the order of the [Ascribe specification]({repo}/blob/main/SPEC.md#4-built-in-directives), and each section ends with a link to its part of it. Five have a page of their own, which the section here sums up and links: [`@available`](directives/available.md), [`@snippet`](directives/snippet.md), [`@intended`](directives/intended.md), [`@memo`](directives/memo.md), and [`@table`](directives/table.md).

@include: ../_generated/directives-builtins.md

## `@id`

Gives a heading an explicit, stable id, used for its anchor and by links and includes.

```markdown
## Configuration
@id: config-setup
```

- It goes directly under its heading.
- An id uses letters, digits, hyphens, underscores, and periods, so an existing anchor such as `ece_setup` or `v1.2` can be kept.
- Ids must be unique on a page, including ids that come from included fragments.

Without `@id`, a heading's id is the slug of its text ([heading ids](inline.md#heading-ids)).

Specification: [§4.1]({repo}/blob/main/SPEC.md#41-id).

### Permalinks

`{permalink=true}` makes the id a **permalink** as well: a name for the section that something outside the docs can link to, at an address of its own, `go/<id>` under the site's base path or [`permalink-path`](../content-model/output.md#consumer), which forwards to the section wherever it is. [Link to the docs from your product](../permalinks/index.md) says how a product links to one, how its CI checks those links, and what to do when a section moves or goes away.

```markdown
## `ascribe check`
@id {permalink=true}: cli-check
```

- **The id is still the heading's anchor,** and links inside the docs name it as they name any id: `checks/check.md#cli-check`. A permalink is for links from outside the docs; inside, link to the file.
- **A build publishes a permalink in one place only** (`permalink-duplicate`), and names that differ only in case, such as `Setup` and `setup`, are one name. So a marked heading belongs in a fragment only one page of each build includes. Two pages that no build publishes together may share a permalink.
- **A permalink that's lost is a warning** (`permalink-lost`) once the project commits [its list](../contracts/permalinks-list.md); restore the name, or [move or retire it](../permalinks/index.md#moving-aliasing-and-retiring). Moving the heading to another page isn't removing it.
- **A page has a permalink** in its frontmatter, from the same set of names: [a page's permalink](frontmatter.md#a-pages-permalink).

## `@include`

Includes another file, or one heading's section of it, in place.

```markdown
@include: _snippets/prerequisites.md
@include {heading=false}: guides/setup.md#install
```

- **Paths** are relative to the file they're written in, or to the content root when they start with `/`. Only source files (`.md` files under the content root) can be included. A symbolic link is followed only to another source file, so no other file on disk ends up in a page. When the file isn't there, `ascribe check` offers the source files with its name, then those with names close to it, each as the path to write from the including file.
- `#id` includes only the section of the heading with that id. `{heading=false}` leaves out that section's own heading; it has no effect without `#id`, and Ascribe warns.
- Included content becomes part of the page: phrases and [builds](../glossary.md#build) apply to it, and its ids must not collide with the page's.
- **Relative paths inside a fragment resolve from the fragment**, not the page including it, so a fragment's links and images work wherever it's included.
- Included headings keep the levels they're written with.
- An include cycle is an error.

A page's includes can expand it only so far, far beyond any real page. The include in the page's own file that takes it past the limit is an error, `include-limit`, whose message gives the limit. It and every include after it on the page are left out.

A link names the page that includes a fragment, never the fragment, and can name a heading the fragment brings in ([links](inline.md#links)).

Specification: [§4.2]({repo}/blob/main/SPEC.md#42-include).

## `@variant`

Marks alternatives: content that differs by a dimension declared in `ascribe.toml`, such as a package manager or a deployment. Each `@variant` line opens one alternative, an **arm**, and the arms in a row make a [group](syntax.md#groups).

**Dimensional arms** carry dimension values as attributes:

````markdown
@variant {pm=npm}:
```shell
npm install -g @quill/agent
```
@variant {pm=pnpm}:
```shell
pnpm add -g @quill/agent
```
@end
````

**Labeled arms** carry a title instead, for one-off alternatives that aren't a declared dimension:

```markdown
.Using Docker Hardened Images
@variant:
…

.Using other images
@variant:
…
@end
```

- `@variant` is container-only and grouped: every arm's opener ends in a colon, and one `@end` closes the group.
- Each arm has attributes or a title, never both and never neither, and a group's arms are all one kind.
- A value set (`{platform=cloud|on-prem}`) matches any of its values. Several keys on one arm (`{deployment=cloud, pm=npm}`) must all match.
- The arms of a group share at least one dimension.
- A dimension is declared before it's used. In a project that declares none, `ascribe check` gives the table to add to `ascribe.toml`, `[dimensions.<name>]` with the `values` the pages give it.
- `@variant` varies whole blocks. A [phrase](../content-model/content.md#phrases) is the same for every reader, so for a single term that differs by reader, put its sentence in an arm. For a version that differs by release line, use a phrase whose value is a target's `line`.

Each build decides what happens to a group: `switch` keeps every arm, for readers to switch between (the site shows tabs), and a selection such as `{ deployment = "cloud" }` keeps only the matching arms. See [builds](../glossary.md#build). A whole page that differs by dimension is a page for each, with [`variant`](frontmatter.md#whole-page-variants) in its frontmatter.

Specification: [§4.3]({repo}/blob/main/SPEC.md#43-variant).

## `@available`

Says where content applies and its lifecycle state, such as `cloud, self-managed preview 3.4`. Unlike `@variant`, it doesn't select content: every reader sees it, marked with its availability.

[`@available`](directives/available.md) has its specs, the planned line, and a table row's availability.

## `@note`

A callout. Its `type` is `note` (the default), `tip`, `important`, `warning`, `caution`, or a type the project declares in `[notes]`.

```markdown
@note {type=caution}: Back up your database first.

.Try it without installing
@note {type=tip}
You can run Quill in the browser with no local setup.

@note {type=warning}:
Several blocks,

- including lists.
@end
```

- With a [primary](syntax.md#directive-lines), text after the colon, that text is the note. It can continue onto the next lines, like a paragraph.
- Without a colon, the note is the next block.
- With a trailing colon, the note is a container.
- A note may have a title.

A page brought over from GitHub may write a callout as GitHub's alert, a block quote whose first line is `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]`, or `[!CAUTION]`. Ascribe shows that as a plain quote, so `ascribe check` warns about it (`github-alert`), and its fix, which `ascribe check --fix` applies, writes the `@note` of the same type, keeping the quote's content:

```markdown
> [!TIP]
> Quill runs in the browser too.
```

becomes `@note {type=tip}: Quill runs in the browser too.` A quote of several blocks becomes the container, `@note {type=tip}:` through `@end`.

Specification: [§4.5]({repo}/blob/main/SPEC.md#45-note).

## `@steps`

Marks an ordered list as a procedure. It goes directly above the list.

```markdown
@steps
1. Install the agent package.
2. Verify the install.
3. Create `quill.yaml`.
```

Directives inside the list's items are indented to the item's content ([lists](syntax.md#lists-and-block-quotes)).

Specification: [§4.6]({repo}/blob/main/SPEC.md#46-steps).

## `@details`

Content readers can expand or collapse. The title is required: it's what readers see while the content is collapsed.

```markdown
.Show the full configuration reference
@details:
…
@end
```

Without a colon, `@details` applies to the next block; with one, it's a container.

Specification: [§4.7]({repo}/blob/main/SPEC.md#47-details).

## `@snippet`

Takes a code example from a file outside the content, or one region of it, and puts it in the page as a fenced code block: `@snippet: code:examples/quill/ascribe.toml#dimensions`. Ascribe reads the file whenever it checks, builds, or diffs.

[`@snippet`](directives/snippet.md) has its address, its attributes, and what happens when the file isn't found.

## `@intended`

Says that a problem a review check reports is intended, with the check's name and why: `@intended {check=link-external-broken}: help.example.com refuses link checkers.`

[`@intended`](directives/intended.md) has which checks it takes, where it's written for each, and how it's reported.

## `@memo`

Keeps a note for the people and agents who maintain the page, beside what it's about, and is never published: `@memo: Kept to one sentence; the support macro quotes it.` [Leave a memo for whoever edits next](memos.md) says when to write one.

[`@memo`](directives/memo.md) has its two forms, what reads it, and a memo that says its page is generated.

## `@term`

Makes a heading of a glossary page a glossary term. The heading's text is the term, and the paragraph under it is its definition, which a built page shows where it links the term, and the editor on hover.

```markdown
## Rollout
@id: rollout
@term {aliases=rollouts}

A plan for turning a flag on for a growing share of users: by percentage, by segment, or on a schedule.
```

- It goes directly under the heading, with the heading's `@id` if it has one. It takes no [primary](syntax.md#directive-lines): nothing follows `@term` but its attributes.
- **Attributes:** `aliases`, other forms that count as the term, separated by `|` (`aliases="API keys|keys"`); `match`, which occurrences are linked, `first`, `every`, or `marked`; and `case-sensitive`, `true` or `false`. The last two default to `[glossary]`'s settings.
- A term is only a term on a page `[glossary] pages` lists, or in a fragment such a page includes. Anywhere else, `@term` is an error, `term-off-glossary-page`, whose fix lists the page in `pages`. See [Glossary terms](inline.md#glossary-terms).
- The paragraph under the heading must be the first thing in the section, after the heading's directives: a section that opens with anything else has no definition, which is an error, `glossary-definition-missing`. Keep it to a sentence or two, since it's shown where there's no room for more: one over 300 characters is reported as advice, `glossary-definition-long`.
- It renders nothing: the heading and its section are published as they would be without it.

To set up a glossary from the start, see [Set up a glossary](../content-model/glossary.md).

Specification: [§4.11]({repo}/blob/main/SPEC.md#411-term).

## `@summary`

Gives a section a summary: a sentence or two that says what the section is about, for a reader who sees it apart from the page, as a product's [embedded help](../permalinks/in-your-product.md) does. Any section may have one, with a permalink or without.

Give the summary its own text, which the page doesn't show, as a page's `description` isn't in its body:

```markdown
## ASC149 `page-size`
@id {permalink=true}: ASC149
@summary: A page's Markdown is as long as the limit or longer.
```

Or mark a paragraph the page already shows, which stays where it is, so nothing is written twice:

```markdown
## `ascribe versions release`
@id {permalink=true}: cli-versions-release

@summary
Releases a line.

It rewrites each mark's `planned` for its target to the line's version.
```

- **With text** (`@summary: text`), it goes at the top of its section, directly under the heading and its `@id`; anywhere else it's an error, `binding-not-section-top`. The text is inline content, as a note's: code spans, links, emphasis, and phrases. Use it when nothing on the page reads well alone, such as a lead-in that ends in a colon.
- **With no text** (`@summary`), it marks the paragraph directly below it, anywhere in the section. It marks a paragraph only, `summary-not-paragraph`: to use a first sentence, make it a paragraph of its own.
- **One per section,** `summary-repeated`. A subsection's summary is its own. A `@summary` with no text before a page's first heading is the summary of the page's opening.
- **In a fragment,** a summary is the summary of the section it lands in, on each page that includes it.
- **Not in a variant arm,** whether it's written there or an include brings it in: `summary-in-variant`, since a summary can't differ by arm. Write one at the top of the section that holds for every arm.
- **In the outputs,** the text form writes nothing in the site and plain Markdown outputs, and the paragraph of the other form is written as it would be without it. The JSON output gives the section's heading its `summary`. A summary's text isn't searched for [glossary terms](inline.md#glossary-terms).
- **Nothing is guessed.** A section without `@summary` has no summary, whatever its first paragraph says.

Specification: [§4.12]({repo}/blob/main/SPEC.md#412-summary).

## `@operation`

Puts an operation of an API that `ascribe.toml` declares in `[apis]` in the page: its method, its path, and its summary, as one line linked to the operation in the published reference.

```markdown
@operation: ../api/openapi.yaml#getUser
```

- **The primary,** the text after the colon, is a link to an operation, written as a link's destination is ([links to operations](inline.md#links)): the OpenAPI file's path from the page (or from the content root, starting with `/`), `#`, and the operation's `operationId`. An operation with no id is named by its method in lowercase and its path, `#delete/users/{id}`.
- It's checked as that link is: an operation the spec doesn't have is `link-operation-missing`, and one named by its method and path that has an id is advice, `link-operation-by-path`. Anything that isn't a link to an operation of a declared API, a page, another file, the spec with no `#`, or a URL, is an error, `operation-link-not-operation`.
- **What it shows:** `GET /users/{id}: Get a user`, with `(deprecated)` after it when the spec marks the operation deprecated. Never the operation's parameters, request, or responses.
- It's a block, so a following-block directive directly above it, such as `@note` or `@available`, applies to it.
- **In the outputs,** the site output writes an `<ascribe-operation>` element holding the link, the plain Markdown output the line, and the JSON output a block of type `operation`.

[Show an operation in a page](../openapi/operation.md) has the rest.

Specification: [§4.13]({repo}/blob/main/SPEC.md#413-operation).

## `@table`

Shows a table of rows from a JSON file outside the content: one row for each object of an array, and one column for each key you name, as `@table {columns="name: Option, help: What it does"}: code:data/options.json#/commands/build/options`.

[`@table`](directives/table.md) has its address, its attributes, what a cell shows, and what's an error.

## Project widgets

A project widget is a directive a project declares in `ascribe.toml`, for needs the built-in directives don't cover. Its name contains a hyphen, so it's easy to tell from a built-in:

```markdown
@quill-labspace {lab=first-sync}
```

A declared widget works like a built-in directive, with the [forms](syntax.md#forms-line-and-container), [primary](syntax.md#directive-lines), attributes, [binding](syntax.md#binding-what-a-directive-applies-to), title, and grouping its declaration sets. In the site output it becomes a custom element with its name; in the plain Markdown output, its declared fallback text. See [`[widgets.<name>]`](../content-model/content.md#10-widgetsname).

Specification: [§6]({repo}/blob/main/SPEC.md#6-project-widgets).
