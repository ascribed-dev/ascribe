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

The rest of the page has each built-in directive in the order of the [Ascribe specification]({repo}/blob/main/SPEC.md#4-built-in-directives), and each section ends with a link to its part of it.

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

Says where content applies and its lifecycle state. Unlike `@variant`, it doesn't select content: every reader sees it, marked with its availability.

```markdown
@available: cloud, self-managed preview 3.4
```

- At the top of a section, it applies to the section, and anywhere else to the block it touches ([binding](syntax.md#binding-what-a-directive-applies-to)).
- For a whole page, use the frontmatter key [`available`](frontmatter.md#reserved-keys), with the same spec.
- Several `@available` lines on one heading or block all apply: the content is available only where all of them allow it.

Specification: [§4.4]({repo}/blob/main/SPEC.md#44-available).

### Availability specs
@id {permalink=true}: availability-specs

A spec is a comma-separated list of [targets](../glossary.md#target), each with an optional lifecycle:

| Spec | Meaning |
|---|---|
| `cloud` | Generally available on `cloud` |
| `self-managed 3.3` | Generally available on `self-managed` since version 3.3 |
| `self-managed preview 3.4` | In preview on `self-managed` since version 3.4 |
| `self-managed (preview 3.3, ga 3.5, deprecated 4.0)` | A history: each state lasts until the next begins |
| `cloud, self-managed preview 3.3` | Two targets |
| `self-managed preview planned` | In preview on `self-managed` from its planned line |

- A target is a dimension value, or a dimension's name, which stands for all its values. A dimension name takes a state but no version: `deployment beta`.
- A state is a lifecycle state: `preview`, `beta`, `ga`, `deprecated`, `removed`, or one the project declares. No state means `ga`.
- A history is in chronological order. A versionless target (declared in `ascribe.toml`) takes one state and no version.
- There are no ranges, alternatives, or negation. Commas separate targets; `|` belongs to `@variant`.

**Scope.** A section or block's spec can't go beyond the page or section around it: it can't add a target the enclosing scope doesn't list, or name an earlier version. Content with no spec inherits its enclosing scope's availability.

**Feature keys.** A spec that is a single word matching a key in `[features]` stands for that feature's declared spec, so a feature going GA takes one edit in `ascribe.toml`:

```markdown
@available: streaming-sync
```

Each build decides what happens to availability: `badge` keeps everything and marks it, and a filter such as `{ filter = "self-managed 3.3" }` removes what isn't available there.

### The planned line

Where a version goes, `planned` means the target's planned line in [`[releases]`](../content-model/variation.md#121-releasestarget), so content for a release that hasn't shipped is marked without its number:

```markdown
@available: self-managed planned
```

- It reads as the line's version does, in a filter, a badge, and the checks: with 3.6 planned, `self-managed preview planned` is `self-managed preview 3.6`. Each target says its own, as `self-managed planned, edge beta planned`, and a history can end in one, `self-managed (preview 3.5, ga planned)`.
- The target needs exactly one planned line. With none, or with two, `planned` names no version, and it's an error at the word, [`available-planned-line`](../checks/diagnostics/directives.md#ASC245): write the version, or declare the line. A versionless target or a dimension name takes no version, `planned` included.
- [`ascribe versions release`](../versions/release.md#cli-versions-release) rewrites each `planned` for the target to the released line's version, so the availability marks say which release the content came in.
- It's a word, not a feature key: a feature's spec names its versions, and no state, dimension, value, or feature can be named `planned`.
- The editor offers `planned` after a target or a state when the target has one planned line, and its hover on a spec names the line.

### Table rows

A table row takes a spec from an attribute block at the end of its first cell, with the key `available`. Quote a spec that has spaces or commas:

```markdown
| Option | Meaning |
|---|---|
| `timeout` | Seconds to wait for the agent. |
| `stream` {available="self-managed preview 3.4"} | Streams results as they arrive. |
| `sync` {available=streaming-sync} | Keeps the local copy in sync. |
```

- The block goes last in the row's first cell, after a space, and isn't part of the cell's text. The header row can't have one.
- `available` is the only key a row takes. Its spec is checked like an `@available` line's, and can't go beyond the table's own availability.
- A `badge` build marks the row at the end of its first cell, and a filter build removes the row where it isn't available.

@intended {check=phrase-text-written}: An example of prose that says each release's value, which stays as written.
There's no form for part of a sentence: a filter would break the sentence, and a badge in the middle of one gets in the way. Write a value that differs by release as prose, such as "glibc 2.28 or later (2.39 for 0.1.1 and earlier)".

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

Takes a code example from a file outside the content, and puts it in the page as a fenced code block. There's no copy: Ascribe reads the file whenever it checks, builds, or diffs, so changing the file changes every page that uses it.

```markdown
@snippet: code:examples/quill/ascribe.toml#dimensions
@snippet {lang=shell, title="Install"}: code:scripts/install.sh
```

- **The address** is `<source>:<path>`, optionally followed by `#<region>`. `<source>` is a [source](../glossary.md#source) declared in `ascribe.toml` ([`[sources.<name>]`](../content-model/sources.md#20-sourcesname)), and `<path>` is the file's path relative to the source's folder (for a [source in another repository](../content-model/sources.md#a-source-in-another-repository), its path in that repository), with `/` on every platform. There's no relative form: an address doesn't depend on where the page is.
- The file must exist with exactly that name, the source's `include` and `ignore` must take it in, and it must be text. A symbolic link is followed, but only to a file in the source's folder that `include` and `ignore` take in.
- **When the file isn't found,** the message says why, and when `ascribe check` can tell which file was meant, it offers that address:
  - The path is relative to the source's folder, so it doesn't repeat it: with `path = "src"`, `src/config.js` is `code:config.js`.
  - A file the source's patterns leave out needs a pattern in `include` that matches it, or to come out of `ignore`.
  - A symbolic link that leads out of the source is named by the file it leads to, through a source that includes it.
  - A file of a source in another repository is copied by `ascribe sources fetch`. When it isn't in the repository at the pinned commit, because it was moved or deleted there, name it where it is now, or change the code and move the pin with `ascribe sources update`.
- Without `#<region>`, the snippet is the whole file.
- **Attributes:**
  - `lang` sets the code block's language. Without it, the language is the file's extension (`toml` for `ascribe.toml`), or, for a file known by its name, the language of its name (`dockerfile` for `Dockerfile`, `makefile` for `Makefile`).
  - `title` gives the code block a title.
  - `phrases=true` substitutes phrases in the code, as in a fence that opts in ([phrases](inline.md#phrases)).
- It's a block, allowed wherever a code block is: in a list item, a note, or a variant's arm. A following-block directive directly above it applies to it: `@note`, `@details`, `@available`, `@intended`, `@memo`, or a widget.

A region is marked in the code with [Bluehawk](https://github.com/mongodb-university/Bluehawk)'s tags in comments, `:snippet-start: <name>` and `:snippet-end:`: [mark a region in the code](../examples/snippets.md#2-mark-a-region-in-the-code) has the tags and the comments they're read in.

Every problem is reported at the `@snippet` line ([source files](../checks/diagnostics/directives.md), in the diagnostics reference).

In VS Code, a code file says which pages show it: see [code files a page shows](../editor/writing.md#code-files-a-page-shows).

Specification: [§4.8]({repo}/blob/main/SPEC.md#48-snippet).

## `@intended`
@id {permalink=true}: intended

Says that a problem a check reports is intended: you've looked at it and are keeping it. Write the check's name and why.

```markdown
@intended {check=link-external-broken}: help.example.com refuses link checkers; checked by hand.
Read the [vendor's deployment notes](https://help.example.com/deploy) first.
```

- **Only review checks,** whose next step is *review*, since what they report may be fine as it is, such as a page nothing links to. A problem that's always wrong is fixed instead. A review check the project raises to an error in [`[checks]`](../content-model/checks.md#22-checks) can still be acknowledged. The [diagnostics reference](../checks/diagnostics.md) says where each review check is acknowledged, and [Quieting a problem](../checks/check.md#quieting-a-problem) compares `@intended` with the other ways to set one aside.
- **The names are Ascribe's.** A check is named as the diagnostics reference names it. The specification names no checks, so another tool that reads Ascribe may name its checks differently, and reports a name it doesn't know as an error, as Ascribe does ([`intended-check`](../checks/diagnostics/sources.md#ASC143)).
- **Where it's written** depends on the check, which reports its problems at one kind of place:
  - **A block:** `@intended` directly above it, as above. It covers the check's problems anywhere in the block, including inside a container. Above a block of a fragment, it covers that block in every page that includes it.
  - **A heading:** `@intended` at the top of its section, among the directives under the heading. It covers the check's problems at the heading, and, when no blank line comes between, in the block directly under the `@intended` line, so a section's first block is acknowledged as any other block is. It covers nothing else in the section. An unused glossary term is acknowledged this way:

    ```markdown
    ## Workspace
    @term
    @intended {check=glossary-term-unused}: Linked from the product's own screens.

    The space a team's projects are in.
    ```
  - **A page or a fragment:** the [`intended`](frontmatter.md#reserved-keys) frontmatter key, a list of entries with a `check` and a `reason`:

    ```yaml
    intended:
      - check: page-orphan
        reason: Linked from the site's sidebar, which Ascribe can't see.
    ```

  - **A content model entry or an image:** an [`[[intended]]` table](../content-model/checks.md#intended-acknowledgements) in `ascribe.toml`.
- **The reason is required,** and is the rest of the line: `ascribe check` lists it with the problem it covers.
- **It changes no output.** Nothing renders for `@intended`, and the `intended` key isn't in any output's frontmatter.

An acknowledged problem isn't reported, but `ascribe check` and `ascribe build` count it in their summary (`1 acknowledged`), and list it, with its reason, in their [JSON report](../command/index.md). When an acknowledgement covers nothing in any build, because the problem was fixed or the check changed, `ascribe check` reports it as advice, `intended-unused`, with a fix that removes it. That's reported only when every build is checked: not with `--build` or `--editor-build`, and not in the editor.

In the editor, a review check's problem has a quick fix, **Mark as intended, and write why**, that writes the acknowledgement in the right place for you to fill in the reason. Its placeholder reason is reported as an error until you replace it, so the fix alone silences nothing.

Specification: [§4.9]({repo}/blob/main/SPEC.md#49-intended).

## `@memo`

Keeps a note for the people and agents who maintain the page, such as why a section comes first, beside what it's about. It's never published. [Leave a memo for whoever edits next](memos.md) says when to write one, when a [memo file](memo-files.md) is better, and when a pull request comment is.

```markdown
## Rotate a key
@memo:
Rotation comes before revocation: support found that people who revoke
first lock out their own agents. See [the incident](notes/2026-08.md).
@end

Generate a new key, then restart the agent.

@memo: Kept to one sentence; the support macro quotes it.
Revoke the old key once every agent uses the new one.
```

- **What it's about** is decided as for `@available` ([binding](syntax.md#binding-what-a-directive-applies-to)). A container memo touches the block that starts on the line after its `@end`. Several memos stack, in either form, and `ascribe fmt` removes a blank line between a memo and its block.
- **A line memo** is the rest of its line, and needs some text. **A container memo** is every line up to a line that's only `@end` at the memo's own indent, as written. It takes no attributes. A container memo with nothing in it, or only blank lines, is almost always a slip: `ascribe check` reports it as advice, [`memo-empty`](../checks/diagnostics/content-checks.md#ASC224), whose fix removes it.
- **Nothing resolves or publishes a memo,** nor a [memo file](memo-files.md)'s text. Ascribe reads only the words that say a page is generated (below), and a memo file's `quote`, which places it. A link in one isn't checked and isn't a use of the page it names, a `{key}` isn't a phrase, an `@include` isn't followed, a `#` line isn't a heading, and Vale isn't given the text. A code fence that doesn't close, or a line such as `@note:`, doesn't change the page around it. The one line a container memo can't hold is the `@end` that closes it.
- **A memo can say its page is generated.** A memo among the page's top-level blocks whose text begins `Generated from` or `Generated by` says another program writes the file. Its text says what to change instead, and the command that writes it again, as in `` @memo: Generated from options.toml by scripts/options.ts; edit the options, then run `node scripts/options.ts` to rewrite it. `` For such a page:
  - Each problem `ascribe check` and the editor report in the file names the memo as a related place.
  - The [agent prompt](../agents/prompts.md) says to change what the file is generated from rather than the file.
  - No quick fix or `ascribe check --fix` edits it.

  Nothing else reads the memo's text.
- **It changes no output.** No build, preview, or report shows a memo, in a page, a fragment, or a memo file, and a change to one alone isn't a change to [`ascribe diff`](../review/diff.md) or to review.
- **An HTML comment isn't a memo:** [`html-comment`](../checks/diagnostics/content-checks.md#ASC223) says why, and how to rewrite one as a memo.

Specification: [§4.10]({repo}/blob/main/SPEC.md#410-memo).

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

Shows a table of rows from a JSON file outside the content: one row for each object of an array, and one column for each key you name. As with [`@snippet`](#snippet), there's no copy: Ascribe reads the file whenever it checks, builds, or diffs, so a reference table made from data, such as a command's options or a list of error codes, changes when the data does.

```markdown
@table {columns="name: Option, default: Default, help: What it does", code=name|default, markdown=help}: code:data/options.json#/commands/build/options
```

- **The address** is a [snippet's](#snippet), `<source>:<path>`, then `#` and a [JSON Pointer](https://www.rfc-editor.org/info/rfc6901/) to the array of rows: `#/commands/build/options` is the `options` of `build` in `commands`. Without a pointer, the whole file is the array. In a key, write `~1` for `/` and `~0` for `~`.
- The file must be JSON, with a name that ends in `.json`, and the source's `include` must take it in. Data a command prints has to be saved to a file first.
- **Point at names, not positions.** A step such as `#/commands/3/options` takes the fourth command, so a command added above it makes the page show another command's options, and every check still passes. `ascribe check` reports a step by position as advice. Key the data by name, as `"commands": {"build": {...}}`, and name it in the pointer.
- **Attributes:**
  - `columns`, required, lists the keys to show, in order, separated by commas. A key followed by a colon and a header shows that header, and a key alone is its own header: `columns="name: Option, default"`. A header can't hold a comma.
  - `markdown` names the columns whose cells are read as inline Markdown, with [phrases](inline.md#phrases): `markdown=help`, or `markdown=help|summary` for two. A cell read this way can hold HTML, as any Markdown can: `<id>` in it is a tag, so write `\<id>` or put it in a code span.
  - `code` names the columns whose cells are written as code: `code=name|default`.
- **What a cell shows.** Every other cell is literal text: `<id>`, `*`, and `|` in the data show as they are. A number shows as the file writes it, so `995.0` stays `995.0`, and a list of plain values is joined with commas; in a `code` column, each item is its own code span. A key a row doesn't have, or `null`, is an empty cell.
- **A link in a Markdown cell** is checked and resolved as a link in the page is: write a path relative to the page with the `@table`, not to the data file, such as `[Rotate keys](guide/keys.md#rotate-keys)`, or `#id` for a heading of the page itself. A broken one is reported at the `@table` line. An image in a Markdown cell is written as it is, not checked or resolved, so give it a full URL. Glossary terms aren't linked in a table's cells.
- **Data from another repository.** When the data file comes through a [source in another repository](../content-model/sources.md#a-source-in-another-repository), someone else wrote it, so a Markdown cell can't put HTML or a script on your page. In those cells, HTML shows as its text, and a link or an image whose address starts with anything but `http:`, `https:`, or `mailto:`, such as `javascript:` or `data:`, shows as its text or alt text. Links to pages, headings, and files through a source work as usual. `ascribe check` warns at the `@table` line for each cell this changes, naming the row and column. Data in your own repository is read as the page is.
- **What's an error:** the file missing or not JSON, a pointer that names nothing or something other than an array of objects, a key in `columns` that no row has, a key named twice, `markdown` or `code` naming a column `columns` doesn't list, and a cell whose value is an object, or a list holding one; the message says which pointer shows that value in a table of its own. A table with an error shows nothing.
- It's a block, so a following-block directive directly above it, such as `@note` or `@available`, applies to it.
- **In the outputs,** it's an ordinary table: a Markdown table in the site and plain Markdown outputs, with `|` escaped in a cell, and a block of type `table` in the JSON output.

In VS Code, Go to Definition on the address opens the data file at the rows, and a hover says how many rows and columns the table has.

Specification: [§4.14]({repo}/blob/main/SPEC.md#414-table).

## Project widgets

A project widget is a directive a project declares in `ascribe.toml`, for needs the built-in directives don't cover. Its name contains a hyphen, so it's easy to tell from a built-in:

```markdown
@quill-labspace {lab=first-sync}
```

A declared widget works like a built-in directive, with the [forms](syntax.md#forms-line-and-container), [primary](syntax.md#directive-lines), attributes, [binding](syntax.md#binding-what-a-directive-applies-to), title, and grouping its declaration sets. In the site output it becomes a custom element with its name; in the plain Markdown output, its declared fallback text. See [`[widgets.<name>]`](../content-model/content.md#10-widgetsname).

Specification: [§6]({repo}/blob/main/SPEC.md#6-project-widgets).
