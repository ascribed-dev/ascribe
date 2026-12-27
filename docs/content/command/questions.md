---
type: reference
title: "`ascribe explain`, `model`, `outline`, and `resolve`"
description: "Ask a project about its diagnostics, content model, and pages, and see a page as a build's readers see it."
---

`ascribe explain`, `model`, `outline`, and `resolve` answer questions about a project, for writers and for agents, without changing anything. [`ascribe search`](search.md) finds where its pages say something, and [Links, references, and renames](references.md) has `ascribe link`, `ascribe refs`, and `ascribe rename`.

@include: ../_fragments/command-options.md

## `ascribe explain`
@id {permalink=true}: cli-explain

@summary
Says what a diagnostic means: its severity, its messages, how to fix it, a link to its entry in [Diagnostics](../checks/diagnostics.md), and, for the diagnostics people meet most, a short page that has the problem and the same page without it. It needs no project.

@include: ../_generated/cli-explain-options.md

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/explain.txt

The first line ends by saying whether a project can set the diagnostic's level, or turn it off, in [`[checks]`](../content-model/checks.md#22-checks), and under what name. When it can't, as for every diagnostic about whether the project is valid, the next line says what to do instead: fix what it reports, or, for advice, put it off with [`ascribe baseline write`](../checks/baseline.md#cli-baseline-write).

The text output is for a terminal, so a link in the fix is written as its text, with the address after it when it leads off the docs; `--format json` keeps the Markdown, links and all. An example that needs something in `ascribe.toml` to go wrong shows that too: a few lines of the model it was checked against. Every example is checked, so each wrong page reports its diagnostic and nothing else, and each right page reports nothing.

| Code | Meaning |
|---|---|
| `0` | It explained the diagnostic, or listed them |
| `2` | No diagnostic has that code or name, and it names the closest; or a usage error |

With `--format json`, the document is as follows. Its [schema](../contracts/json-reports/questions.md#ascribe-explain) has every field, and so does the schema of what `--list` writes:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/explain.json

## `ascribe model`
@id {permalink=true}: cli-model

@summary
Shows the content model as `ascribe` reads it, with the defaults filled in: page types with their files and frontmatter fields, dimensions, phrases, features, glossary terms, project widgets, builds, and sources with their folders and the files they make readable.

A source with an `ascribe.examples.toml` also says how many of its files are [tested examples](../examples/tested.md), and names each observation with what it was tested with and how many of its files are as it found them. For a source in another repository, that's read from its copies, and an observation's files are counted only where there's a copy. It's what an agent, or a new writer, reads before writing frontmatter, a directive's attributes, or a phrase.

@include: ../_generated/cli-model-options.md

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/model.txt

The text is Markdown, at most about 4,000 characters: when the model has more than fits, each long list is cut, and the cut says which `--section` shows the rest. A section shown with `--section` is never cut. A section the model leaves empty isn't shown. When `ascribe.toml` has errors, it says to run `ascribe check`, and exits with `2`.

| Code | Meaning |
|---|---|
| `0` | It showed the model |
| `2` | No `ascribe.toml`, or one with errors |

With `--format json`, the document has a field for each section shown, and without `--section`, every section, empty or not, and the project's [navigation](../navigation/index.md) as the sidebar shows it: a label with a code span in it is plain text, without the backticks. Its [schema](../contracts/json-reports/model.md#ascribe-model) has each section's fields. `--section builds`:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/model-builds.json

A project with [release lines](../versions/lines.md) has a section for them, `releases` in JSON: each target's lines, with their status and the build that is each line. A versioned build says which target versions it and which line it is.

Every other table has a section too. `lifecycle` and `notes` have built-in entries, which the text without `--section` shows only when `ascribe.toml` writes them.

`--section navigation` shows the project's [navigation](../navigation/index.md), which the text without `--section` leaves out: a nested list in the sidebar's order, each section with its label and folder, then its pages, each with its label and its path from the content root. A section whose own page sits beside its folder is listed where that page is. In JSON, it's the `navigation` field alone.

The rest of `ascribe.toml` is there too, a section of settings for each of its tables: `project`, `versions`, `consumer`, `editor`, `checks`, `crawlers`, `search`, and `listing`. The text without `--section` names them at its end, and `--section` shows one, each key with the value in effect, and its default: `ascribe model --section consumer` shows `[consumer]`'s `site`, `base-path`, and the rest, the ones the file leaves out at their defaults. `[checks]` has the keys of `[checks.vale]` and `[checks.links]`, written `vale.preset` and `links.reuse-days`, and each check the file sets a level for. In JSON, each section is a list of keys, in the [schema](../contracts/json-reports/model.md#ascribe-model). The keys and defaults are the ones the loader reads, so `model` shows no key `ascribe check` would refuse.

## `ascribe outline`
@id {permalink=true}: cli-outline

@summary
Shows a page's title and type, and the headings a link to it can name, with the ids links write after `#`: the page's own headings and those that come from the fragments it includes. They're the headings the editor offers after `page.md#`. With a folder, it shows the outlines of the pages in it, and with no page, every page's, in the navigation's order. `--depth` cuts any of them down.

@include: ../_generated/cli-outline-options.md

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/outline.txt

A heading from a fragment says which fragment. With `--build`, it shows only the headings that build publishes: a heading in a variant the build leaves out, or in a block it filters out by availability, isn't listed. When the build doesn't publish the page at all, it says why, lists no headings, and exits with `1`. A fragment's outline lists its headings, and those of the fragments it includes.

Under the page, and under each heading, a line lists each [memo file](../writing/memo-files.md) about it, with its first line, and `(outdated)` when the words it quotes aren't there any more. A detached memo isn't listed.

| Code | Meaning |
|---|---|
| `0` | It showed the outline |
| `1` | With `--build`: the build doesn't publish the page |
| `2` | It couldn't run: no `ascribe.toml`, one with errors, a path that isn't a page, fragment, or folder of the project, an unknown build, or a `--depth` outside 1 to 6 |

With `--format json`, the document is:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/outline.json

`page` is the path from the content root, as links write it, and `file` is from the project's folder, as `ascribe check` reports it. `type` is null for a fragment. `explicit_id` is true when the heading has an `@id`, which stays when its text changes; prefer those in links. `fragment` is the fragment a heading comes from, or null.

`memos`, on the page and on each heading, lists the memo files about it, in path order: `file`, from the project's folder; `state`, `placed` or `outdated`; `quote`, or null; `first_line`, the first line of its text; and `personal`, which is false for the project's `memos/`.

### The whole project

With no page, `ascribe outline` shows every page of the project in the order its readers meet them, the [navigation](../navigation/index.md)'s order read from top to bottom, to plan where a new page goes. Each page has its title, its file, its type, and its headings, indented by level. Fragments aren't listed.

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/outline-project.txt

With `--build`, it lists only the pages that build publishes, each with the headings the build publishes, and exits with `0`. Run it from the project's folder, or name the project with `--config`.

With `--format json`, the document has `build` and `pages`, a list of the documents `ascribe outline <page>` writes, in the same order. The [schema](../contracts/json-reports/questions.md#ascribe-outline-with-no-page) has the fields. The text leaves out the memo files; the JSON has them.

### A folder, and a depth
@available: ascribe planned

A large project's outline is long. Two options cut it down, alone or together:

- **A folder** in place of the page, such as `ascribe outline guides/`, lists the pages in that folder and in the folders under it, in the navigation's order, as the whole project's outline does. The content root's folder is the whole project.
- **`--depth <n>`** lists the headings down to level `n`: `1` is each page's title alone, and `2` adds its `##` headings. It works with a page, a folder, or no page.

With `--format json`, a folder's document is the whole project's, and `--depth` leaves a page's document as it is, with fewer entries: nothing is added to either.

## `ascribe resolve`
@id {permalink=true}: cli-resolve
@summary: Writes a page as one build's readers see it, in the build's plain Markdown or its site output: its variants chosen, filtered blocks removed, and phrases and includes filled in. It writes nothing to disk.

Resolves a page for one build and writes it as the build's plain Markdown output by default, as `ascribe build --emit plain` writes it, or, with `--emit site`, as its site output. That's the page as a reader of that build sees it: its variants chosen, the blocks the build filters out removed, phrases and includes filled in, and links written as that output writes them. It writes nothing to disk.

@include: ../_generated/cli-resolve-options.md

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/resolve.txt

A variant group the build keeps more than one arm of, which the site shows as tabs, is written as the plain Markdown output writes it:

1. A line saying so: `A reader sees one of the next 3 sections at a time, chosen by operating system.`
2. Each arm, under a heading that names its dimension and value, such as `### Operating system: macOS`, or its title for labeled arms.

When the build doesn't publish the page, it writes nothing to standard output, says why on standard error, and exits with `1`. A fragment isn't resolved on its own; resolve a page that includes it.

A line of a [versioned build](../versions/index.md), such as `--build site@3.4`, resolves the page as that line publishes it, its route and links under the line's folder.

`--emit site` writes the page as the site output writes it, as `ascribe build --emit site` writes its file and `@ascribed/astro` receives it: Markdown with Ascribe's elements, such as `<ascribe-tabs>`, `<ascribe-note>`, and availability badges, from the code the build and the editor's preview use. It's what a site's integration is given, which the plain form can't show: what a switcher, a badge, or a glossary link becomes before a site draws it. `--emit plain`, the default, is the plain form above. `--emit` takes one output, not a list as `ascribe build --emit` does; a list is an error, exit `2`. From `examples/quill`, `ascribe resolve install-agent.md --build site --emit site` writes its Connect section as tabs, where the plain form writes a section for each arm:

@snippet {lang=markdown}: code:crates/ascribe-cli/tests/output/resolve-site-connect.txt

The site form's frontmatter, under `--frontmatter`, is the site output's, a line of a versioned build writes the line's links, and its elements read without their script as [a page in the site output](site-output.md) says.

`go:` and a permalink's name, in place of the page, shows the help a [product shows](../permalinks/in-your-product.md) for that permalink: its entry in the build's `_ascribe/help.json`, from the code that writes the file. The project is the current folder's, or `--config`'s. The text is the entry's title, its summary when the text doesn't start with it, its text, and "Read more" with its address, which needs [`[consumer] site`](../content-model/output.md#consumer):

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/resolve-permalink.txt

A name the build doesn't publish exits with `1`, and standard error names the closest it does publish; a retired permalink exits with `1`, and standard error gives its reason. An alias shows its target's entry.

`--emit`, either value, with `go:<name>` is an error, exit `2`: a permalink's help has one form, `help.json`'s.

| Code | Meaning |
|---|---|
| `0` | It wrote the page, or the permalink's help |
| `1` | The build doesn't publish the page, the section, or the permalink; the page has no heading with the id; or the permalink is retired |
| `2` | It couldn't run: no `ascribe.toml`, one with errors, a path that isn't a page, more than one build and no `--build`, an unknown build, an `--emit` that isn't one output or is given with `go:<name>`, `--emit site` with a section or with `--links path`, or a page that can't be written |

With `--format json`, the document is as follows, and its [schema](../contracts/json-reports/questions.md#ascribe-resolve) has every field:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/resolve.json

`emit` says which output `text` is written as: `plain`, or `site` under `--emit site`, where `text` is the site output's file, with its frontmatter under `--frontmatter`. For one section, `id` is the heading's id as asked for, and `text` is the section; `id` is absent for the whole page.

For `go:<name>`, the document is the entry as `help.json` writes it, with the file's `version`, `build`, and `line`, and the `name` asked for, after `schema_version` and `ascribe_version`. `version` is `help.json`'s format version, which a reader checks as it checks the file's. Its [schema](../contracts/json-reports/questions.md#ascribe-resolve-go) has every field:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/resolve-permalink.json

### One section

`#` and a heading's id after the page, as a link writes it, writes that heading's section alone: the heading and everything under it, to the next heading at its level or above, in the plain form. It's how to read part of a long page without reading all of it, with phrases, includes, and the build's variants filled in as they are in the page. `ascribe outline <page>` lists the ids, and a heading's anchor on the published page names it too, such as the `-1` id a heading an include brings in can have. The page's path ends at its first `#`, as a link's does.

```text
$ ascribe resolve guides/install.md#configure --build cloud
## Configure

Set the API key, then start Quill.
```

An id the page has no heading for writes nothing, names the closest ids the page has on standard error, and exits with `1`, as does a heading the page has but the build leaves out, such as one available only to another build, which standard error says. A section has one form: `--emit site` with it is an error, exit `2`, and `--frontmatter` adds nothing. Its JSON has `id`, the id asked for, and `text` is the section.

### Links as paths
@available: ascribe planned

`--links path` writes each link to a page of the project as the page's path from the content root, then `#` and the heading's id, where `--links site`, the default, writes the page's address on the site. It's for docs read as files: an agent that reads a section can give its link back to `ascribe resolve` as it is, without guessing a page from its address. A link written `../guides/setup.md#install` in a page comes out as `guides/setup.md#install`:

```text
$ ascribe resolve reference/limits.md#quotas --build cloud --links path
## Quotas

Each key has a quota. To raise it, [contact support](guides/support.md#quota-requests).
```

It applies to a whole page, to one section, and to a permalink's help with `go:<name>`, in the text and in the JSON's `text`. A link to a file, a link out of the project, and a link out of a line of a versioned build keep the addresses `--links site` gives them. The site form writes what a site is given, so `--links path` with `--emit site` is an error, exit `2`.
