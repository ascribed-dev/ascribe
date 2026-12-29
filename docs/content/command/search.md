---
type: reference
title: "`ascribe search`"
description: "Find the sections about a subject, best first, as their readers read them, or every place a wording is used, with the line to edit: options, output, and exit codes."
---

`ascribe search` finds where a project's pages say something, as their readers read them, and names the line to edit. It changes nothing. The other commands that answer questions about a project, such as `ascribe outline` and `ascribe resolve`, are in [`ascribe explain`, `model`, `outline`, and `resolve`](questions.md).

@include: ../_fragments/command-options.md

## `ascribe search`
@id {permalink=true}: cli-search

@summary
Finds the sections about a subject, best first, as their readers read them, and names the line to edit for each place.

A text search reads the source, where a page says `Sign in to {cloud}`; `ascribe search` reads each page as every build publishes it, where it says "Sign in to Quill Cloud", and says which line wrote that, and through which phrase.

It reads the pages on every core of the computer at once, so a project of thousands of pages is searched in a second or two.

@include: ../_generated/cli-search-options.md

### Sections, best first

By default, search lists sections, best first: a section is a page's text under one heading, or before its first heading, read with the page's title and description. Ask in plain words. A section that has any of them is listed, and those with more of them, and with them in the title, the description, or the heading, come first. `ascribe search "how do I sign webhooks" --config examples/quill`:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search.txt

Each section is `file:line:` where its heading is, then the page's title, the headings it's under, the heading, and its id, and the builds that publish it when they aren't all of those searched. `file#id` is the section's address, which [`ascribe resolve`](questions.md#cli-resolve) reads. The first section of each page shown gives the page's description after `>`. Then come the places in its text that have a word the query needs, at most three, each as path order shows a place: the three with the most of the query's words, in the page's order, and a long block cut where most of them are together, not at its start. A section that matches through its title, description, or heading alone has none. The text lists 10 sections, and JSON 100, unless `--limit` says otherwise.

A section that lacks a word the query needs says which on the next line, such as `lacks: sign`; common words such as `how` aren't named, since a section needn't have them. When the first sections lack a rare word the query needs, they may be the wrong ones: search for that word alone.

### Three sections a page

The text lists at most three sections of one page, its best, so that one page doesn't fill the answer and hide the others that speak of the subject. After a page's third, a line says how many more of its sections match and gives the command that lists them: the same search with the page's path after the query. A search kept to one page lists all its sections. The sections left out don't count toward the 10, so the next pages' sections take their places; when the list is cut, its last line says how many sections the text lists, three a page, and the command that lists them. JSON lists them in their places, each marked `folded`. `ascribe search sync --config examples/quill`:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-folded.txt

### The headings a section is under

The headings a section is under come between the title and its own, outermost first, on any page; a heading that opens the page with every other heading under it, as a file's one `#` heading is, names the page as its title does and isn't one of them. On a long page a section can rank on those headings' words, as the next list says, and its line shows where they are. `ascribe search "rotate webhook keys"` on a long admin guide, where only `## Webhooks` says "webhook":

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-parents.txt

How the sections are ordered, from a word as written to the page types that come after, is in [How `ascribe search` ranks sections](search-ranking.md).

### Every place, in path order

`--order path` lists every place that has all the words, in a fixed order: titles, then headings, then the rest. In each, the places written in pages come before those in fragments and code files, each in path order and in order within a file. It's how to find each place a wording is used, to change them all. `ascribe search '"sign in to quill cloud"' --config examples/quill --order path`:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-path.txt

Each place is `file:line:` and the block as a reader reads it, cut to about 80 characters around the match's first word, then where a reader meets it. That's the heading it's under and that heading's id, the arm of a variant group it's in, the phrases the match reads through, and, when it isn't in every build searched, the builds it's in. A line is listed once however many pages and builds show it. The text lists 50 places, and JSON 500, unless `--limit` says otherwise.

The query is one argument, and paths come after it. In path order, words must all be in one block, in any order, and a match never crosses from one block into another.

### How path order matches words

- **Phrases.** A phrase in double quotes is matched as written, a run of spaces matching any run of white space. Quote several words together, and a phrase inside them: `ascribe search "rate limit" --order path` finds both words in a block, and `ascribe search '"rate limit"' --order path` finds them together.
- **Common words.** Common English words outside quotes, such as `how`, `I`, and `the`, needn't be, unless they're all the query has: `how do I publish llms.txt` finds what `publish llms.txt` does.
- **Case.** Case is ignored, and nothing else is: `cafe` doesn't find "café". With `--case`, case is matched as written, so `ascribe search Vale --case --order path` doesn't find "vale".
- **Whole words.** A word matches inside a longer one, so `sync` finds "synchronize"; with `--word`, a word or a phrase matches only where the characters on either side of it aren't letters, digits, or `_`, so `ascribe search limit --word --order path` finds "the rate limit." and not "limits".

There are no regular expressions. To run a pattern over the text readers read, write the plain Markdown output with `ascribe build --emit plain` and use `grep` on it. That loses what `ascribe search` adds:

- `grep` names a line of the build's output, not the line of the source to edit.
- It can't say that a line came from a fragment, a phrase, or a snippet, or list a line many pages show once.
- It reads one build's output at a time.

### Keeping to some pages

Paths after the query, from the current folder, keep the search to the pages in those folders, or to those pages: `ascribe search sidebar docs/content/navigation/`. A fragment's text counts for the pages there that show it, and its place lists only them. `--type how-to` keeps to the pages of that page type. A path that has no page or fragment of the project is an error, and when every word after the query could be one of its words, the message says to quote them with it.

`ascribe search key examples/quill/docs/keys.md --word --order path`, from the repository's root, keeps to one page and to the whole word:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-scope.txt

### What's searched

What's searched is each page's title and the field its type marks `role = "description"`, as each build publishes them. So is what each build's plain Markdown output says of the page: its headings, paragraphs, lists, block quotes, tables (a row at a time), code blocks, and the titles and text of notes and details. Each counts wherever it's written: in the page, in a fragment an include brings in (generated ones under `_generated/` included, since readers see them), or in the code file a `@snippet` shows.

#### Where a match's place is

A match is a place in the source, listed once however many pages show it:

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

#### What isn't searched

- What no build publishes, and the source's own spelling of a phrase.
- Frontmatter fields other than the title and the description, and the navigation's labels.
- Text the content model writes: labels, availability lines, a widget's fallback.
- Text in images, raw HTML, and what a site adds around a page.

### `--summary`

With `--summary`, the sections and places aren't listed: the pages are, with how many places each shows, and the total. By default the pages come in the order of their best section, and a page's count is the places in its sections' text; with `--order path`, most places first, then in path order, and a place a fragment puts on several pages counts for each. It lists 20 pages, or as many as `--limit` says, then how many more and the command that lists them all. `ascribe search agent --config examples/quill --summary`:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-summary.txt

### When nothing matches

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

#### Partial matches

In path order, when no block has every word, search lists the blocks that have the most of them, at most 10, as partial matches, each with the words it lacks. They replace "The words aren't in any page.", and the exit code is still `1`. A partial match is a pointer: read it before linking to it, and search again with other words, such as `sign` for "signature", since a word's other forms don't match in path order. `ascribe search "webhook signature" --config examples/quill --order path`:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/search-partial.txt

### Exit codes

| Code | Meaning |
|---|---|
| `0` | Something matched |
| `1` | Nothing matched, partial matches aside |
| `2` | It couldn't run: no `ascribe.toml`, one with errors, an empty query, a quote that isn't closed, a path with no page or fragment of the project, or an unknown build or type |

### JSON

With `--format json`, the document is a contract of its own, whose [schema](../contracts/json-reports/questions.md#ascribe-search) has every field. `order` says which order it's in: `relevance`, with `sections`, or `path`, with `places`. `ascribe search "sign webhooks" --config examples/quill --format json --limit 2`:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/search-ranked.json

In path order, `ascribe search '"sign in to quill cloud"' --config examples/quill --order path --format json`:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/search.json
