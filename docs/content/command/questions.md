---
type: reference
title: "`ascribe explain`, `model`, `outline`, `resolve`, and `search`"
description: "Ask a project about its diagnostics, content model, and pages, see a page as a build's readers see it, and find where its pages say something."
---

`ascribe explain`, `model`, `outline`, `resolve`, and `search` answer questions about a project, for writers and for agents, without changing anything. [Links, references, and renames](references.md) has `ascribe link`, `ascribe refs`, and `ascribe rename`.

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

The rest of `ascribe.toml` is there too, a section of settings for each of its tables: `project`, `versions`, `consumer`, `editor`, `checks`, `crawlers`, and `listing`. The text without `--section` names them at its end, and `--section` shows one, each key with the value in effect, and its default: `ascribe model --section consumer` shows `[consumer]`'s `site`, `base-path`, and the rest, the ones the file leaves out at their defaults. `[checks]` has the keys of `[checks.vale]` and `[checks.links]`, written `vale.preset` and `links.reuse-days`, and each check the file sets a level for. In JSON, each section is a list of keys, in the [schema](../contracts/json-reports/model.md#ascribe-model). The keys and defaults are the ones the loader reads, so `model` shows no key `ascribe check` would refuse.

## `ascribe outline`
@id {permalink=true}: cli-outline

@summary
Shows a page's title and type, and the headings a link to it can name, with the ids links write after `#`: the page's own headings and those that come from the fragments it includes. They're the headings the editor offers after `page.md#`. With no page, it shows every page's outline, in the navigation's order.

@include: ../_generated/cli-outline-options.md

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/outline.txt

A heading from a fragment says which fragment. With `--build`, it shows only the headings that build publishes: a heading in a variant the build leaves out, or in a block it filters out by availability, isn't listed. When the build doesn't publish the page at all, it says why, lists no headings, and exits with `1`. A fragment's outline lists its headings, and those of the fragments it includes.

Under the page, and under each heading, a line lists each [memo file](../writing/memo-files.md) about it, with its first line, and `(outdated)` when the words it quotes aren't there any more. A detached memo isn't listed.

| Code | Meaning |
|---|---|
| `0` | It showed the outline |
| `1` | With `--build`: the build doesn't publish the page |
| `2` | It couldn't run: no `ascribe.toml`, one with errors, a path that isn't a page or fragment of the project, or an unknown build |

With `--format json`, the document is:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/outline.json

`page` is the path from the content root, as links write it, and `file` is from the project's folder, as `ascribe check` reports it. `type` is null for a fragment. `explicit_id` is true when the heading has an `@id`, which stays when its text changes; prefer those in links. `fragment` is the fragment a heading comes from, or null.

`memos`, on the page and on each heading, lists the memo files about it, in path order: `file`, from the project's folder; `state`, `placed` or `outdated`; `quote`, or null; `first_line`, the first line of its text; and `personal`, which is false for the project's `memos/`.

### The whole project

With no page, `ascribe outline` shows every page of the project in the order its readers meet them, the [navigation](../navigation/index.md)'s order read from top to bottom, to plan where a new page goes. Each page has its title, its file, its type, and its headings, indented by level. Fragments aren't listed.

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/outline-project.txt

With `--build`, it lists only the pages that build publishes, each with the headings the build publishes, and exits with `0`. Run it from the project's folder, or name the project with `--config`.

With `--format json`, the document has `build` and `pages`, a list of the documents `ascribe outline <page>` writes, in the same order. The [schema](../contracts/json-reports/questions.md#ascribe-outline-with-no-page) has the fields. The text leaves out the memo files; the JSON has them.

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
| `2` | It couldn't run: no `ascribe.toml`, one with errors, a path that isn't a page, more than one build and no `--build`, an unknown build, an `--emit` that isn't one output or is given with `go:<name>`, `--emit site` with a section, or a page that can't be written |

With `--format json`, the document is as follows, and its [schema](../contracts/json-reports/questions.md#ascribe-resolve) has every field:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/resolve.json

`emit` says which output `text` is written as: `plain`, or `site` under `--emit site`, where `text` is the site output's file, with its frontmatter under `--frontmatter`. For one section, `id` is the heading's id as asked for, and `text` is the section; `id` is absent for the whole page.

For `go:<name>`, the document is the entry as `help.json` writes it, with the file's `version`, `build`, and `line`, and the `name` asked for, after `schema_version` and `ascribe_version`. `version` is `help.json`'s format version, which a reader checks as it checks the file's. Its [schema](../contracts/json-reports/questions.md#ascribe-resolve-go) has every field:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/resolve-permalink.json

### One section
@available: ascribe planned

`#` and a heading's id after the page, as a link writes it, writes that heading's section alone: the heading and everything under it, to the next heading at its level or above, in the plain form. It's how to read part of a long page without reading all of it, with phrases, includes, and the build's variants filled in as they are in the page. `ascribe outline <page>` lists the ids, and a heading's anchor on the published page names it too, such as the `-1` id a heading an include brings in can have. The page's path ends at its first `#`, as a link's does.

```text
$ ascribe resolve guides/install.md#configure --build cloud
## Configure

Set the API key, then start Quill.
```

An id the page has no heading for writes nothing, names the closest ids the page has on standard error, and exits with `1`, as does a heading the page has but the build leaves out, such as one available only to another build, which standard error says. A section has one form: `--emit site` with it is an error, exit `2`, and `--frontmatter` adds nothing. Its JSON has `id`, the id asked for, and `text` is the section.

## `ascribe search`
@id {permalink=true}: cli-search

@summary
Finds the sections about a subject, best first, as their readers read them, and names the line to edit for each place.

A text search reads the source, where a page says `Sign in to {cloud}`; `ascribe search` reads each page as every build publishes it, where it says "Sign in to Quill Cloud", and says which line wrote that, and through which phrase.

@include: ../_generated/cli-search-options.md

### Sections, best first
@available: ascribe planned

By default, search lists sections, best first: a section is a page's text under one heading, or before its first heading, read with the page's title and description. Ask in plain words. A section that has any of them is listed, and those with more of them, and with them in the title, the description, or the heading, come first. `ascribe search "how do I sign webhooks" --config examples/quill`:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search.txt

Each section is `file:line:` where its heading is, then the page's title, the heading, and its id, and the builds that publish it when they aren't all of those searched. `file#id` is the section's address, which [`ascribe resolve`](#cli-resolve) reads. The first section of each page shown gives the page's description after `>`. Then come the places in its text that have a word the query needs, at most three, each as path order shows a place: the three with the most of the query's words, in the page's order, and a long block cut where most of them are together, not at its start. A section that matches through its title, description, or heading alone has none. The text lists 10 sections, and JSON 100, unless `--limit` says otherwise.

How a section is ranked:

- **Where the words are.** A word in the page's title, its description, or the section's heading counts three times as much as one in the text.
- **How many of the words.** A section's score is multiplied by how many of the query's words it has, so one with every word comes before one with a single word many times.
- **How rare a word is.** A word few sections have counts for more than one most have, and a word counts for less in a long section than in a short one. This is BM25, the measure most search engines start from.
- **Word endings.** A word scores for itself with a simple English ending, `-ing`, `-ed`, `-es`, or `-s`: `sign` for "signs", "signed", and "signing". The endings are taken off as written, so a word ending in `e` doesn't always score for its plural: `pages` is read as `pag`, apart from `page`. Words are scored whole, so `sync` doesn't score for "synchronize". Both are still listed, after the ranked sections, as the next paragraph says.
- **Typos.** A word of four or more letters that no section has is read as a typo: as the words the sections have that one edit makes it, an edit being a letter added, taken away, changed, or swapped with the next, or two edits from eight letters. It's read as at most three, those the most sections have first, and a section scores for one of them a little less than for the word itself. `ascribe search webhoks --config examples/quill` finds "webhooks", and the text ends with `No section has webhoks: searched for webhook in its place.`, which JSON gives as `corrected`. A word the sections have is never read as another, and neither is a word with a digit, such as `ASC999` or `2031`, since one digit off is another code or number; only single words are, not a word joined to another such as `llms.txt` or a phrase in quotes; with `--case`, a difference of case isn't an edit; and path order reads no typos.
- **Common words.** Common English words outside quotes, such as `how`, `why`, and `the`, help a section that has them rank higher, but a section doesn't match by them alone, unless they're all the query has.
- **Phrases.** A phrase in double quotes is matched as written, as in path order, so `"page type"` finds "page types" too.
- **Case.** Case is ignored unless `--case`.

Every section path order would find is listed too: after the ranked ones, in path order, are those where a block has every word only inside longer words, such as `rule` in "rules" (which the endings read as `rul`), with a score of 0. When neither finds anything, the answer is path order's, and says so.

### Every place, in path order
@available: ascribe planned

`--order path` lists every place that has all the words, in a fixed order: titles, then headings, then the rest. In each, the places written in pages come before those in fragments and code files, each in path order and in order within a file. It's how to find each place a wording is used, to change them all. `ascribe search '"sign in to quill cloud"' --config examples/quill --order path`:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-path.txt

Each place is `file:line:` and the block as a reader reads it, cut to about 80 characters around the match's first word, then where a reader meets it. That's the heading it's under and that heading's id, the arm of a variant group it's in, the phrases the match reads through, and, when it isn't in every build searched, the builds it's in. A line is listed once however many pages and builds show it. The text lists 50 places, and JSON 500, unless `--limit` says otherwise.

The query is one argument, and paths come after it. In path order, words must all be in one block, in any order, and a match never crosses from one block into another.

- **Phrases.** A phrase in double quotes is matched as written, a run of spaces matching any run of white space. Quote several words together, and a phrase inside them: `ascribe search "rate limit" --order path` finds both words in a block, and `ascribe search '"rate limit"' --order path` finds them together.
- **Common words.** Common English words outside quotes, such as `how`, `I`, and `the`, needn't be, unless they're all the query has: `how do I publish llms.txt` finds what `publish llms.txt` does.
- **Case.** Case is ignored, and nothing else is: `cafe` doesn't find "café". With `--case`, case is matched as written, so `ascribe search Vale --case --order path` doesn't find "vale".
- **Whole words.** A word matches inside a longer one, so `sync` finds "synchronize"; with `--word`, a word or a phrase matches only where the characters on either side of it aren't letters, digits, or `_`, so `ascribe search limit --word --order path` finds "the rate limit." and not "limits".

There are no regular expressions. To run a pattern over the text readers read, write the plain Markdown output with `ascribe build --emit plain` and use `grep` on it. That loses what `ascribe search` adds:

- `grep` names a line of the build's output, not the line of the source to edit.
- It can't say that a line came from a fragment, a phrase, or a snippet, or list a line many pages show once.
- It reads one build's output at a time.

Paths after the query, from the current folder, keep the search to the pages in those folders, or to those pages: `ascribe search sidebar docs/content/navigation/`. A fragment's text counts for the pages there that show it, and its place lists only them. `--type how-to` keeps to the pages of that page type. A path that has no page or fragment of the project is an error, and when every word after the query could be one of its words, the message says to quote them with it.

What's searched is each page's title and the field its type marks `role = "description"`, as each build publishes them. So is what each build's plain Markdown output says of the page: its headings, paragraphs, lists, block quotes, tables (a row at a time), code blocks, and the titles and text of notes and details. Each counts wherever it's written: in the page, in a fragment an include brings in (generated ones under `_generated/` included, since readers see them), or in the code file a `@snippet` shows. A match is a place in the source, listed once however many pages show it:

| The match is | The place is | Where a reader meets it says |
|---|---|---|
| Written in the page | The page's line | The heading and its id, the arm, the builds when not all |
| Written in a fragment | The fragment's line | `on 5 pages:` and the first three, each with its heading's id, then `ascribe refs` with the fragment for the rest |
| Partly a phrase's value, as "Sign in to Quill Cloud" where the page says `Sign in to {cloud}` | The line that uses the phrase | `through phrase cloud` |
| Wholly inside a phrase's value, as "Quill Cloud" | The phrase's line in `ascribe.toml` | How many places use it, and `ascribe refs phrase:cloud` |
| In a link with no text, which reads as its target's title | The link | `through upgrade.md's title` |
| In a snippet's code | The code file's line | `through code:examples/greet.ts#greet`, and the pages that show it, as for a fragment |
| In a page's title or description | The key's line in the page's frontmatter | The builds when not all |

A page that shows a place in fewer builds than the place is in names them after it, as `install.md #prerequisites (in build cloud)`. A code file outside the project's folder is named as the snippet's address names it, such as `code:greet.ts`. A snippet's code shown on more than three pages lists the first three and how many more. When the code a snippet shows can't be lined up with its file, as when a phrase's value has a line break, the place is the first line the snippet shows, and says `at the first line it shows`.

After a match wholly inside a phrase's value, the rest of the block is still searched: where `Sign in to {cloud}, then edit quill.yaml` is searched for `quill`, the phrase is one place and the line, at `quill.yaml`, is another.

`ascribe search "docs repository" --config examples/quill --order path` finds a line of the page and a line of the fragment it includes:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-fragment.txt

`ascribe search '"upgrade the agent"' --config examples/quill --order path` finds the page's title first, then the links that read as it:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-title.txt

What isn't searched:

- What no build publishes, and the source's own spelling of a phrase.
- Frontmatter fields other than the title and the description, and the navigation's labels.
- Text the content model writes: labels, availability lines, a widget's fallback.
- Text in images, raw HTML, and what a site adds around a page.

`ascribe search key examples/quill/docs/keys.md --word --order path`, from the repository's root, keeps to one page and to the whole word:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-scope.txt

With `--summary`, the sections and places aren't listed: the pages are, with how many places each shows, and the total. By default the pages come in the order of their best section, and a page's count is the places in its sections' text; with `--order path`, most places first, then in path order, and a place a fragment puts on several pages counts for each. It lists 20 pages, or as many as `--limit` says, then how many more and the command that lists them all. `ascribe search agent --config examples/quill --summary`:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-summary.txt

When nothing matches, search looks for the query, by the same rules, in the source as written: every page's and fragment's text, and `ascribe.toml`'s, leaving out memos, which nothing reads. With paths or `--type`, it reads only the pages they keep to, the fragments those pages include, and `ascribe.toml`, so words other pages publish don't count. The source's text is read in blocks between blank lines, with its markup as written, so `{cloud}` is the phrase's key, not its value. The last line says which it is:

| The last line | When |
|---|---|
| "The words aren't in any page." | The source doesn't have them either. A word only in a memo is in no page. |
| "No build searched publishes them. They're written at `docs/x.md:12` and 2 more places." | The source has them, where no build searched publishes them, or where a phrase's value hides them. |
| "Builds not searched publish them: `site`, `self-managed-3.3`." | With `--build`, when a build that wasn't named has a place. |

`ascribe search "zebra" --config examples/quill`:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-none.txt

`ascribe search '"point the agent at your server"' --build cloud --config examples/quill`, words only the self-managed arm says:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-other-builds.txt

`ascribe search '"{cloud}"' --config examples/quill --order path`, the source's spelling of a phrase:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-written.txt

In path order, when no block has every word, search lists the blocks that have the most of them, at most 10, as partial matches, each with the words it lacks. They replace "The words aren't in any page.", and the exit code is still `1`. A partial match is a pointer: read it before linking to it, and search again with other words, such as `sign` for "signature", since a word's other forms don't match in path order. `ascribe search "webhook signature" --config examples/quill --order path`:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-partial.txt

| Code | Meaning |
|---|---|
| `0` | Something matched |
| `1` | Nothing matched, partial matches aside |
| `2` | It couldn't run: no `ascribe.toml`, one with errors, an empty query, a quote that isn't closed, a path with no page or fragment of the project, or an unknown build or type |

With `--format json`, the document is a contract of its own, whose schema is in the [JSON report contract](../contracts/json-reports/questions.md#ascribe-search). `order` says which order it's in: `relevance`, with `sections`, or `path`, with `places`. `ascribe search "sign webhooks" --config examples/quill --format json --limit 2`:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/search-ranked.json

Each section has the page's `file`, from the project's folder, the `line` of its heading, or of the title before the first heading, the page's content path as `page`, the heading's `id`, null before the first heading, and its `address`, `file#id`. Then the page's `title` and `description`, the `heading`, and the `score`, which orders the sections of one search and means nothing beside another's. `has` is the query's words and phrases it has, its common words included, and `lacks` those a match needs that it doesn't. `places` is the places in its text that have a word, at most three, each as in path order's `places`, and `places_total` how many there are. `builds` is the builds that publish it. `total` is how many sections match, `pages_matched` how many pages they're on, and `shown` how many are listed.

In path order, `ascribe search '"sign in to quill cloud"' --config examples/quill --order path --format json`:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/search.json

Each place has its `file` from the project's folder, its `line`, and the `column` of the match's first character, in Unicode characters. A match of several words can span a whole code block, and `line` is the line its first word is on, within the block. The other fields:

- `in` is what it is: `title`, `description`, `heading`, `text`, `table`, `code`, or `phrase`, a phrase's value at its line in `ascribe.toml`.
- `text` is the block as a reader reads it, whole when it's at most 240 characters. A longer block is cut to about that many around the match's first character, at words, with `…` where it's cut, so a long code block or table row costs no more than a paragraph. `line` and `column` say where to read the rest.
- `match` is where the match is in `text`: its first character and the one after its last, in characters, ending where `text` is cut when the match runs past it.
- `through` lists what the match reads through that the line doesn't spell, in order:
  - `{"phrase": key}` for a phrase.
  - `{"title": page}` for a link with no text, which reads as the title of the page it links to, or as the text of the heading it names (`page.md#id`).
  - `{"code": address}` for a snippet's code.
- `arm` is the arm of a variant group the line is in, or null.

`pages` names the pages that show the place, at most three, each with its `title`, the `heading` the place is under there and its `id`, and the `builds` that show it there. `pages_total` is how many pages show it; for a phrase, how many places in the source use it. `refs_command` is the `ascribe refs` command that lists them: for a phrase, and for a fragment's line on more pages than `pages` names; otherwise it's null. A snippet's code that can't be lined up with its file is at the first line the snippet shows, and `end_line` is the last; every other place's `end_line` is null.

In path order, `total` is how many places match, `pages_matched` how many pages show one, and `shown` how many places are listed, 500 unless `--limit` says otherwise. When the list was cut, `truncated` is true and `next_command` is the command that lists them all. With `--summary`, `sections` and `places` are empty and `pages` lists each page, from the project's folder, with how many `places` it shows, and `shown` and `truncated` count pages; without it, `pages` is null.

When nothing matched, `source_places` is where the source writes the words, at most three places, each a `file` and `line`, when no build searched publishes them, and `not_searched_builds` is the builds that weren't searched that publish them; both are empty otherwise. `stop_words` is the common words a place needn't have. `partial_places` is the partial matches, each a place with how many words it `has` and those it `lacks`; `places` and `total` count only full matches.
