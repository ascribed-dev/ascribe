# Measures

Numbers taken by running Ascribe, recorded as each is taken. The earlier ones (time to a working site, the host's build time, examples in the docs, and the update pull request's passes) are in [git history](https://github.com/ascribed-dev/ascribe/blob/7355bb43^/project-docs/docs/measures.md).

## The update pull request

The update workflow (`examples/docs-repository/.github/workflows/update-sources.yml`) on the sources fixture, `ascribed-dev/sources-fixture-docs` and `ascribed-dev/sources-fixture-code`, built by `scripts/sources-fixture/setup.ts`.

### Phase 10: two weeks on a schedule, 2026-10-06 to 2026-10-20

The update workflow ran each weekday at 06:17 UTC, with `@ascribed/cli@next`. The code repository made a scripted change each Monday, Wednesday, and Friday at 05:00 UTC (`change.yml`, in `changes.ts`'s order). Kyle rebuilt both repositories on 10-14 at 18:37 UTC, which closed the open pull request and started the changes' order again.

| Day | Scripted change | Run | Took | Pull request |
|---|---|---|---|---|
| 10-06 | | Passed | 20 s | None |
| 10-07 | A change no page shows | Passed | 21 s | None |
| 10-08 | | Passed | 20 s | None |
| 10-09 | A region renamed | Passed | 27 s | #8 opened. Description right; checks failed on `connect.md`, as they should |
| 10-12 | The code put back | Failed | 14 s | #8 should have closed. The run failed at `ascribe sources update --format summary`: `@next` had renamed the format to `markdown`, and the fixture's copy of the workflow hadn't changed |
| 10-13 | | Failed | 26 s | The same failure |
| 10-14 | A file moved | Failed | 16 s | The same failure. The rebuild that evening closed #8 |
| 10-15 | | Passed | 18 s | None |
| 10-16 | An example changed | Passed | 19 s | #9 opened. Description right: `login.md` to reread; checks passed |
| 10-19 | A change no page shows | Passed | 28 s | #9 updated: "Update sources: api to 1290c4c, examples to 1290c4c". Description right; checks passed |
| 10-20 | | Passed | 24 s | #9 left as it was |

**Every run that got to the pull request did the right thing.** In two weeks, the workflow opened two pull requests and updated one. Each description matched the day's change, and each pull request's checks started without anyone approving them. It closed none: the one close it should have made, on 10-12, was in the failed runs.

- **A run takes 18 to 28 seconds** when it passes, from the job's start to its end, including the tokens and installing Ascribe from npm.
- **GitHub starts scheduled runs late.** Every run started 5 to 9 hours after 06:17 UTC (between 11:27 and 15:29 UTC). A team whose update pull request should be there in the morning can't count on the time in the cron.
- **The three failures were the fixture, not the recipe.** The fixture installs `@ascribed/cli@next`, but its workflow is a copy from when it was built, so a renamed option broke it until it was rebuilt from the current recipe. A docs repository that installs a pinned version wouldn't see this; one that follows `@next` would, and should take the recipe again when `--format` changes.

Both schedules were turned off on 10-20, and #9 closed. Rebuilding the fixture with `setup.ts` turns them on again.

## Search: the right page first

How often `ascribe search` puts the page a question is about first, on Ascribe's own docs: the 33 questions in `tests/search-quality/questions.toml`, each with the page or pages that answer it, run by `node scripts/search-quality/measure.ts` ([tests/search-quality/README.md](../tests/search-quality/README.md)). The questions and their pages were chosen before any of them was run. A page's place is its place among the pages the answer lists, in the order their places come. #1465, ranking by relevance, is measured against this.

### The baseline, `main` at 4795799, 2026-12-25

Right page listed: 14 of 33. First: 5 of 33. In the first five: 9 of 33.

**Most questions find nothing to rank.** 19 of the 33 don't list the right page, and 10 of those list no page at all, because a place needs every word in one block: `reuse a paragraph`, `collapsible section`, and `editor autocomplete` find nothing, though each has a page about it. **Where the right page is listed, it often comes late,** since places come in path order: 6th for `which pages link here`, 7th for `rename a page`, and 10th for `docs for each version`.

| Question | Right page | Pages listed | Its place | First | In the first five |
|---|---|---|---|---|---|
| `rename a page` | `command/references.md` | 31 | 7 |  |  |
| `install windows` | `install.md` | 4 | not listed |  |  |
| `what an error code means` | `command/questions.md`, `checks/diagnostics.md` | 3 | not listed |  |  |
| `format markdown files` | `checks/check.md` | 4 | not listed |  |  |
| `find broken external links` | `checks/external-links.md` | 1 | not listed |  |  |
| `start a new project` | `command/init.md`, `getting-started.md` | 10 | not listed |  |  |
| `compare output with main` | `review/diff.md` | 0 | not listed |  |  |
| `ignore existing warnings` | `checks/baseline.md` | 0 | not listed |  |  |
| `which pages link here` | `command/references.md` | 30 | 6 |  |  |
| `run checks in github actions` | `checks/ci.md` | 3 | not listed |  |  |
| `require a frontmatter field` | `content-model/page-types.md` | 9 | 2 |  | yes |
| `reuse a paragraph` | `writing/write-it-once.md` | 0 | not listed |  |  |
| `product name variable` | `writing/write-it-once.md`, `writing/inline.md` | 0 | not listed |  |  |
| `different content per platform` | `writing/variants.md` | 0 | not listed |  |  |
| `turn off a check` | `checks/diagnostics/content-checks.md` | 14 | 4 |  | yes |
| `define a term` | `content-model/glossary.md` | 2 | 1 | yes | yes |
| `page owner review date` | `content-model/keep-current.md` | 2 | not listed |  |  |
| `collapsible section` | `writing/directives.md`, `writing/write-a-page.md` | 0 | not listed |  |  |
| `code sample from source file` | `examples/snippets.md` | 0 | not listed |  |  |
| `deploy to github pages` | `astro/deploy.md` | 3 | 1 | yes | yes |
| `redirect a moved page` | `publishing/redirects.md` | 12 | 7 |  |  |
| `generate llms.txt` | `astro/agents.md` | 1 | not listed |  |  |
| `docs for each version` | `versions/index.md` | 19 | 10 |  |  |
| `sitemap and robots` | `publishing/site.md` | 8 | 1 | yes | yes |
| `docs under a subpath` | `astro/more-than-docs.md` | 0 | not listed |  |  |
| `change sidebar order` | `navigation/order.md` | 2 | not listed |  |  |
| `link from my app to the docs` | `permalinks/index.md` | 4 | 2 |  | yes |
| `preview a page in vscode` | `editor/preview.md` | 0 | not listed |  |  |
| `neovim setup` | `editor/language-server.md` | 1 | 1 | yes | yes |
| `quick fix a problem` | `editor/problems.md` | 10 | 7 |  |  |
| `editor autocomplete` | `editor/writing.md` | 0 | not listed |  |  |
| `review a pull request` | `review/index.md` | 19 | 2 |  | yes |
| `use with claude` | `agents/claude-code.md` | 9 | 1 | yes | yes |

### Ranked by relevance, #1465, 2026-12-25

`ascribe search` ranks sections by default (decision [#1465](decisions/1465-search-ranked.md)). Measured on the branch, merged with `main` at 7e97300, and `questions-2.toml`'s 63 held-out questions added. Their baseline, path order on the same commit with `--order path`: Right page listed: 20 of 63. First: 9 of 63. In the first five: 18 of 63.

| Set | Path order: first | Ranked: first | Path order: first five | Ranked: first five |
|---|---|---|---|---|
| 33 questions | 5 | 22 | 9 | 27 |
| 63 held out | 9 | 37 | 18 | 47 |

**Every one of the 33 lists its right page now, and 61 of the 63.** A search also lists, after the ranked sections, every section path order would find, such as those where `rule` is only in "rules", so it never lists fewer pages than path order; that moves no right page, since they come after every section that scores. The comparison of search libraries measured this scorer, with stop words scored, at 22 and 27, and 39 and 48. The two held out it puts first and this doesn't are the comparison's, not the scorer's: its corpus read a code block's language (`yaml`) as text, which put `content-model/page-types.md` first for `yaml header fields`; and it took a word's ending off before asking whether it was a stop word, so `does` counted as a word a section has, which put `command/questions.md` before `glossary.md` for `what does ASC036 mean`. With both put right, the comparison's script gives 22 and 27, and 37 and 47, as here.

#### The 33 questions, `questions.toml`

| Question | Right page | Pages listed | Its place | First | In the first five |
|---|---|---|---|---|---|
| `rename a page` | `command/references.md` | 136 | 1 | yes | yes |
| `install windows` | `install.md` | 87 | 1 | yes | yes |
| `what an error code means` | `checks/diagnostics.md` | 128 | 13 |  |  |
| `format markdown files` | `checks/check.md` | 131 | 1 | yes | yes |
| `find broken external links` | `checks/external-links.md` | 123 | 1 | yes | yes |
| `start a new project` | `command/init.md` | 133 | 7 |  |  |
| `compare output with main` | `review/diff.md` | 115 | 1 | yes | yes |
| `ignore existing warnings` | `checks/baseline.md` | 80 | 2 |  | yes |
| `which pages link here` | `command/references.md` | 132 | 11 |  |  |
| `run checks in github actions` | `checks/ci.md` | 136 | 1 | yes | yes |
| `require a frontmatter field` | `content-model/page-types.md` | 86 | 2 |  | yes |
| `reuse a paragraph` | `writing/write-it-once.md` | 44 | 22 |  |  |
| `product name variable` | `writing/write-it-once.md` | 121 | 7 |  |  |
| `different content per platform` | `writing/variants.md` | 120 | 1 | yes | yes |
| `turn off a check` | `checks/diagnostics/content-checks.md` | 133 | 1 | yes | yes |
| `define a term` | `content-model/glossary.md` | 44 | 3 |  | yes |
| `page owner review date` | `content-model/keep-current.md` | 137 | 1 | yes | yes |
| `collapsible section` | `writing/write-a-page.md` | 89 | 1 | yes | yes |
| `code sample from source file` | `examples/snippets.md` | 134 | 1 | yes | yes |
| `deploy to github pages` | `astro/deploy.md` | 120 | 1 | yes | yes |
| `redirect a moved page` | `publishing/redirects.md` | 137 | 1 | yes | yes |
| `generate llms.txt` | `astro/agents.md` | 45 | 2 |  | yes |
| `docs for each version` | `versions/index.md` | 138 | 1 | yes | yes |
| `sitemap and robots` | `publishing/site.md` | 17 | 1 | yes | yes |
| `docs under a subpath` | `astro/more-than-docs.md` | 123 | 1 | yes | yes |
| `change sidebar order` | `navigation/order.md` | 123 | 1 | yes | yes |
| `link from my app to the docs` | `permalinks/index.md` | 128 | 3 |  | yes |
| `preview a page in vscode` | `editor/preview.md` | 137 | 1 | yes | yes |
| `neovim setup` | `editor/language-server.md` | 33 | 1 | yes | yes |
| `quick fix a problem` | `editor/problems.md` | 110 | 1 | yes | yes |
| `editor autocomplete` | `editor/writing.md` | 93 | 11 |  |  |
| `review a pull request` | `review/index.md` | 80 | 1 | yes | yes |
| `use with claude` | `agents/claude-code.md` | 97 | 1 | yes | yes |

Right page listed: 33 of 33. First: 22 of 33. In the first five: 27 of 33.

#### The 63 held-out questions, `questions-2.toml`

| Question | Right page | Pages listed | Its place | First | In the first five |
|---|---|---|---|---|---|
| `set up on a mac` | `install.md` | 114 | 25 |  |  |
| `brew` | `install.md` | 7 | 1 | yes | yes |
| `command not found after installing` | `install.md` | 134 | 1 | yes | yes |
| `glibc error on linux` | `troubleshooting.md` | 99 | 1 | yes | yes |
| `my first doc page` | `getting-started.md` | 137 | 1 | yes | yes |
| `migrate markdown folder` | `existing-docs.md` | 125 | 1 | yes | yes |
| `too many old warnings` | `checks/baseline.md` | 112 | 6 |  |  |
| `dead links to other websites` | `checks/external-links.md` | 130 | 1 | yes | yes |
| `lint the writing style` | `checks/vale.md` | 124 | 1 | yes | yes |
| `fail the build on warnings` | `checks/check.md` | 126 | 1 | yes | yes |
| `what does ASC036 mean` | `command/questions.md` | 81 | 2 |  | yes |
| `turn off a check` | `checks/diagnostics/content-checks.md` | 133 | 1 | yes | yes |
| `pages nobody links to` | `checks/diagnostics/project-checks.md` | 130 | 38 |  |  |
| `health of the docs` | `checks/report-command.md` | 102 | 1 | yes | yes |
| `reusable snippet of text across pages` | `writing/write-it-once.md` | 133 | 40 |  |  |
| `variable for the product name` | `writing/write-it-once.md` | 121 | 11 |  |  |
| `warning callout box` | `writing/directives.md` | 71 | 2 |  | yes |
| `tabs for npm and yarn` | `writing/directives.md` | 57 | 9 |  |  |
| `show different text per operating system` | `writing/variants.md` | 130 | 6 |  |  |
| `collapsible section` | `writing/write-a-page.md` | 89 | 1 | yes | yes |
| `numbered steps` | `writing/write-a-page.md` | 91 | 2 |  | yes |
| `custom anchor for a heading` | `writing/inline.md` | 96 | 10 |  |  |
| `yaml header fields` | `content-model/page-types.md` | 90 | 12 |  |  |
| `mandatory metadata` | `content-model/page-types.md` | 0 | not listed |  |  |
| `comment for the next editor` | `writing/memos.md` | 118 | 14 |  |  |
| `define terms` | `glossary.md` | 44 | 1 | yes | yes |
| `stale pages review date` | `content-model/keep-current.md` | 127 | 1 | yes | yes |
| `sidebar order` | `navigation/index.md` | 89 | 2 |  | yes |
| `page template for a tutorial` | `templates/index.md` | 136 | 1 | yes | yes |
| `code sample from the repo` | `examples/snippets.md` | 114 | 2 |  | yes |
| `examples out of date with code` | `examples/index.md` | 135 | 1 | yes | yes |
| `code lives in a separate repo` | `examples/docs-repository.md` | 113 | 11 |  |  |
| `deploy to netlify` | `astro/deploy.md` | 26 | 1 | yes | yes |
| `github pages hosting` | `astro/deploy.md` | 124 | 1 | yes | yes |
| `docs under /docs path of marketing site` | `astro/more-than-docs.md` | 138 | 1 | yes | yes |
| `llms.txt` | `publishing/index.md` | 41 | 1 | yes | yes |
| `theme colors css variables` | `astro/elements.md` | 19 | 1 | yes | yes |
| `sitemap and robots` | `publishing/site.md` | 17 | 1 | yes | yes |
| `page moved old url 404` | `publishing/redirects.md` | 137 | 1 | yes | yes |
| `docs for v2 and v3 side by side` | `versions/index.md` | 110 | 11 |  |  |
| `freeze docs for an old release` | `versions/archive.md` | 120 | 10 |  |  |
| `cut a release` | `versions/release.md` | 81 | 2 |  | yes |
| `stable links from error messages in the app` | `permalinks/index.md` | 126 | 1 | yes | yes |
| `tooltip help in the ui` | `permalinks/in-your-product.md` | 34 | 1 | yes | yes |
| `swagger` | `openapi/index.md` | 4 | 2 |  | yes |
| `endpoints without docs` | `openapi/coverage.md` | 129 | 3 |  | yes |
| `validate request body example` | `openapi/examples.md` | 100 | 1 | yes | yes |
| `vscode plugin` | `editor/index.md` | 13 | 2 |  | yes |
| `neovim` | `editor/language-server.md` | 1 | 1 | yes | yes |
| `autocomplete` | `editor/writing.md` | 0 | not listed |  |  |
| `live preview while typing` | `editor/preview.md` | 101 | 1 | yes | yes |
| `see what a reviewer sees in a PR` | `review/index.md` | 105 | 1 | yes | yes |
| `html preview artifact in ci` | `review/ci-report.md` | 98 | 1 | yes | yes |
| `what changed since last tag` | `review/diff.md` | 131 | 17 |  |  |
| `claude code setup` | `agents/claude-code.md` | 119 | 1 | yes | yes |
| `copilot` | `agents/copilot.md` | 12 | 1 | yes | yes |
| `cursor ai` | `agents/index.md` | 34 | 1 | yes | yes |
| `mcp tools` | `agents/commands.md` | 68 | 1 | yes | yes |
| `AGENTS.md file` | `agents/product-index.md` | 134 | 1 | yes | yes |
| `privacy does it send my data` | `agents/whats-sent.md` | 54 | 1 | yes | yes |
| `json schema of command output` | `contracts/json-reports.md` | 129 | 1 | yes | yes |
| `what files to gitignore` | `command/project-files.md` | 104 | 1 | yes | yes |
| `change a phrase name everywhere` | `command/references.md` | 129 | 2 |  | yes |

Right page listed: 61 of 63. First: 37 of 63. In the first five: 47 of 63.

### Typos and the best places, #1479, 2026-12-26

A word no section has is read as the words the sections have that are nearest it (decision [#1479](decisions/1479-search-typos.md)). Measured on the branch, from `main` at c885383, against `main` itself, with `node scripts/search-quality/measure.ts` and, for the typo sets, `--typos`, which swaps two letters in the middle of each question's longest word, as the comparison of search libraries did (`berw` for `brew`).

| Set | `main`: first | Branch: first | `main`: first five | Branch: first five | `main`: listed | Branch: listed |
|---|---|---|---|---|---|---|
| 33 questions | 22 | 22 | 27 | 27 | 33 | 33 |
| 63 held out | 37 | 37 | 47 | 47 | 61 | 61 |
| 33, with a typo | 14 | **23** | 23 | **27** | 32 | 33 |
| 63 held out, with a typo | 18 | **35** | 34 | **47** | 53 | 60 |

**A question without a typo keeps its right page's place, question by question.** Two have a word no section has, and so list more pages: `require a frontmatter field`, since the docs write "required" and "requires", whose endings come off to `requir`, lists 94 pages, not 86, and `lint the writing style`, since no page says "lint", lists 139, not 124; each right page's place is the same. **With a typo, the right page is first about as often as without one:** 23 of 33 against 22, and 35 of 63 against 37. `berw` listed no page on `main` and lists `install.md` first, and `prveiew a page in vscode` moves from 31st to first. A word with a digit is never read as a typo, so `what does AS0C36 mean` stays where `main` puts it.

#### `tests/search-quality/questions.toml`, with a typo

| Question | Right page | Pages listed | Its place | First | In the first five |
|---|---|---|---|---|---|
| `reanme a page` | `command/references.md` | 136 | 1 | yes | yes |
| `intsall windows` | `install.md` | 87 | 1 | yes | yes |
| `what an erorr code means` | `checks/diagnostics.md` | 128 | 10 |  |  |
| `format mardkown files` | `checks/check.md` | 131 | 1 | yes | yes |
| `find broken extrenal links` | `checks/external-links.md` | 124 | 1 | yes | yes |
| `start a new prjoect` | `command/init.md` | 133 | 8 |  |  |
| `copmare output with main` | `review/diff.md` | 115 | 1 | yes | yes |
| `ignore exitsing warnings` | `checks/baseline.md` | 91 | 5 |  | yes |
| `wihch pages link here` | `command/references.md` | 138 | 7 |  |  |
| `run checks in github acitons` | `checks/ci.md` | 136 | 1 | yes | yes |
| `require a fronmtatter field` | `content-model/page-types.md` | 94 | 1 | yes | yes |
| `reuse a pargaraph` | `writing/write-it-once.md` | 44 | 22 |  |  |
| `product name varaible` | `writing/write-it-once.md` | 121 | 7 |  |  |
| `difefrent content per platform` | `writing/variants.md` | 120 | 1 | yes | yes |
| `turn off a cehck` | `checks/diagnostics/content-checks.md` | 133 | 1 | yes | yes |
| `deifne a term` | `content-model/glossary.md` | 44 | 3 |  | yes |
| `page owner reivew date` | `content-model/keep-current.md` | 137 | 1 | yes | yes |
| `collpasible section` | `writing/write-a-page.md` | 89 | 1 | yes | yes |
| `code sapmle from source file` | `examples/snippets.md` | 134 | 1 | yes | yes |
| `delpoy to github pages` | `astro/deploy.md` | 120 | 1 | yes | yes |
| `redriect a moved page` | `publishing/redirects.md` | 137 | 1 | yes | yes |
| `genreate llms.txt` | `astro/agents.md` | 57 | 2 |  | yes |
| `docs for each vesrion` | `versions/index.md` | 138 | 1 | yes | yes |
| `sietmap and robots` | `publishing/site.md` | 17 | 1 | yes | yes |
| `docs under a supbath` | `astro/more-than-docs.md` | 123 | 1 | yes | yes |
| `change siedbar order` | `navigation/order.md` | 123 | 1 | yes | yes |
| `lnik from my app to the docs` | `permalinks/index.md` | 128 | 3 |  | yes |
| `prveiew a page in vscode` | `editor/preview.md` | 137 | 1 | yes | yes |
| `nevoim setup` | `editor/language-server.md` | 33 | 1 | yes | yes |
| `quick fix a prbolem` | `editor/problems.md` | 110 | 1 | yes | yes |
| `editor autocmoplete` | `editor/writing.md` | 93 | 11 |  |  |
| `review a pull reuqest` | `review/index.md` | 80 | 1 | yes | yes |
| `use with cluade` | `agents/claude-code.md` | 97 | 1 | yes | yes |

Right page listed: 33 of 33. First: 23 of 33. In the first five: 27 of 33.

#### `tests/search-quality/questions-2.toml`, with a typo

| Question | Right page | Pages listed | Its place | First | In the first five |
|---|---|---|---|---|---|
| `set up on a mac` | `install.md` | 114 | 25 |  |  |
| `berw` | `install.md` | 3 | 1 | yes | yes |
| `command not found after instlaling` | `install.md` | 135 | 1 | yes | yes |
| `gilbc error on linux` | `troubleshooting.md` | 99 | 1 | yes | yes |
| `my frist doc page` | `getting-started.md` | 137 | 3 |  | yes |
| `migrate mardkown folder` | `existing-docs.md` | 126 | 1 | yes | yes |
| `too many old warinngs` | `checks/baseline.md` | 112 | 6 |  |  |
| `dead links to other webistes` | `checks/external-links.md` | 130 | 1 | yes | yes |
| `lint the wrtiing style` | `checks/vale.md` | 139 | 1 | yes | yes |
| `fail the build on warinngs` | `checks/check.md` | 126 | 1 | yes | yes |
| `what does AS0C36 mean` | `checks/diagnostics.md` | 77 | 21 |  |  |
| `turn off a cehck` | `checks/diagnostics/content-checks.md` | 133 | 1 | yes | yes |
| `pages noobdy links to` | `checks/diagnostics/project-checks.md` | 130 | 38 |  |  |
| `helath of the docs` | `checks/report-command.md` | 102 | 1 | yes | yes |
| `reuasble snippet of text across pages` | `writing/write-it-once.md` | 133 | 40 |  |  |
| `varaible for the product name` | `writing/write-it-once.md` | 121 | 11 |  |  |
| `wanring callout box` | `writing/directives.md` | 86 | 3 |  | yes |
| `tbas for npm and yarn` | `writing/directives.md` | 38 | 15 |  |  |
| `show difefrent text per operating system` | `writing/variants.md` | 130 | 7 |  |  |
| `collpasible section` | `writing/write-a-page.md` | 89 | 1 | yes | yes |
| `numebred steps` | `writing/write-a-page.md` | 91 | 2 |  | yes |
| `custom anchor for a hedaing` | `writing/inline.md` | 96 | 14 |  |  |
| `yaml hedaer fields` | `content-model/page-types.md` | 90 | 12 |  |  |
| `manadtory metadata` | `content-model/page-types.md` | 0 | not listed |  |  |
| `comemnt for the next editor` | `writing/memos.md` | 118 | 13 |  |  |
| `deifne terms` | `glossary.md` | 44 | 1 | yes | yes |
| `stale pages reivew date` | `content-model/keep-current.md` | 127 | 1 | yes | yes |
| `siedbar order` | `navigation/index.md` | 89 | 2 |  | yes |
| `page temlpate for a tutorial` | `templates/command.md` | 136 | 1 | yes | yes |
| `code sapmle from the repo` | `examples/snippets.md` | 114 | 3 |  | yes |
| `exapmles out of date with code` | `examples/index.md` | 135 | 2 |  | yes |
| `code lives in a sepraate repo` | `examples/docs-repository.md` | 116 | 2 |  | yes |
| `deploy to neltify` | `astro/deploy.md` | 26 | 1 | yes | yes |
| `github pages hotsing` | `astro/deploy.md` | 124 | 1 | yes | yes |
| `docs under /docs path of marekting site` | `astro/more-than-docs.md` | 138 | 1 | yes | yes |
| `llm.stxt` | `publishing/index.md` | 53 | 1 | yes | yes |
| `theme colors css varaibles` | `astro/elements.md` | 20 | 1 | yes | yes |
| `sietmap and robots` | `publishing/site.md` | 17 | 1 | yes | yes |
| `page mvoed old url 404` | `publishing/redirects.md` | 137 | 1 | yes | yes |
| `dcos for v2 and v3 side by side` | `versions/index.md`, `versions/lines.md` | 20 | not listed |  |  |
| `freeze docs for an old reelase` | `versions/archive.md` | 120 | 10 |  |  |
| `cut a reelase` | `versions/release.md` | 81 | 3 |  | yes |
| `stable links from error mesasges in the app` | `permalinks/index.md` | 126 | 1 | yes | yes |
| `tolotip help in the ui` | `permalinks/in-your-product.md` | 34 | 1 | yes | yes |
| `swgager` | `openapi/index.md` | 4 | 2 |  | yes |
| `endopints without docs` | `openapi/coverage.md` | 129 | 4 |  | yes |
| `valdiate request body example` | `openapi/examples.md` | 102 | 1 | yes | yes |
| `vsocde plugin` | `editor/index.md` | 14 | 2 |  | yes |
| `nevoim` | `editor/language-server.md` | 1 | 1 | yes | yes |
| `autocmoplete` | `editor/writing.md` | 0 | not listed |  |  |
| `live prveiew while typing` | `editor/preview.md` | 101 | 1 | yes | yes |
| `see what a reveiwer sees in a PR` | `review/index.md` | 106 | 1 | yes | yes |
| `html preview artfiact in ci` | `review/ci-report.md` | 98 | 1 | yes | yes |
| `what chnaged since last tag` | `review/diff.md` | 131 | 16 |  |  |
| `cluade code setup` | `agents/claude-code.md` | 119 | 1 | yes | yes |
| `coiplot` | `agents/copilot.md` | 12 | 1 | yes | yes |
| `cusror ai` | `agents/index.md` | 34 | 1 | yes | yes |
| `mcp tolos` | `agents/commands.md` | 116 | 1 | yes | yes |
| `AGETNS.md file` | `agents/product-index.md` | 134 | 1 | yes | yes |
| `prviacy does it send my data` | `agents/whats-sent.md` | 56 | 1 | yes | yes |
| `json schema of comamnd output` | `contracts/json-reports.md` | 129 | 1 | yes | yes |
| `what files to gitginore` | `command/project-files.md` | 104 | 1 | yes | yes |
| `change a phrase name everwyhere` | `command/references.md` | 129 | 2 |  | yes |

Right page listed: 60 of 63. First: 35 of 63. In the first five: 47 of 63.

### Synonyms, #1497, 2026-12-26

A word a project lists in `[search] synonyms` also searches for the words it lists, each weighing 0.7 (decision [#1497](decisions/1497-search-synonyms.md)). Ascribe's docs have no list, so it's measured with one: `tests/search-quality/synonyms.toml`, the list the comparison of search libraries tested, written from the glossary's terms by the person who wrote both question sets, with `node scripts/search-quality/measure.ts --synonyms`, which adds it to a copy of `docs/ascribe.toml`. Without it, the branch answers each question of both sets, with and without a typo, 185 searches, with JSON byte for byte the same as `main` at a46afb4, so `main` is measured on the same commit.

| Set | `main`: first | Synonyms: first | `main`: first five | Synonyms: first five | `main`: listed | Synonyms: listed |
|---|---|---|---|---|---|---|
| 33 questions | 22 | **26** | 27 | **30** | 33 | 33 |
| 63 held out | 37 | **41** | 47 | **57** | 61 | **63** |
| 33, with a typo | 23 | **24** | 27 | **29** | 33 | 33 |
| 63 held out, with a typo | 35 | 33 | 47 | **55** | 60 | **62** |

**The list helps most where a reader's word isn't the docs':** `reuse a paragraph` and `pages nobody links to` go from 22nd and 38th to first, and `autocomplete`, which listed nothing, lists `editor/writing.md` first. **It costs a place where a loose synonym brings in another page:** `ai` for `agent` and `stable` and `link` for `permalink` put a page about the synonym before the one about the question. Without a typo, 19 questions move up and 9 down: `which pages link here` (13 to 17), `generate llms.txt` (2 to 3), `warning callout box` (2 to 5), `stale pages review date` (1 to 2), `llms.txt` (1 to 2), `stable links from error messages in the app` (1 to 2), `vscode plugin` (2 to 7), `cursor ai` (1 to 2), `change a phrase name everywhere` (2 to 3). With a typo, 12 move up and 10 down: `wihch pages link here` (8 to 11), `require a fronmtatter field` (1 to 2), `genreate llms.txt` (2 to 3), `pages noobdy links to` (38 to 51), `wanring callout box` (3 to 4), `stale pages reivew date` (1 to 2), `code lives in a sepraate repo` (2 to 4), `llm.stxt` (1 to 2), `stable links from error mesasges in the app` (1 to 2), `cusror ai` (1 to 2); so the held-out set with a typo has two fewer right pages first, and eight more in the first five. The held-out questions weren't written for the list, but the list and the questions have one author, which favors them, as the comparison found; a project's list is worth what its words are, and a short list of the words readers are known to use is safer than a long one of loose synonyms.

#### `tests/search-quality/questions.toml`

| Question | Right page | Pages listed | Its place | First | In the first five |
|---|---|---|---|---|---|
| `rename a page` | `command/references.md` | 136 | 1 | yes | yes |
| `install windows` | `install.md` | 91 | 1 | yes | yes |
| `what an error code means` | `checks/diagnostics.md` | 132 | 9 |  |  |
| `format markdown files` | `checks/check.md` | 131 | 1 | yes | yes |
| `find broken external links` | `checks/external-links.md` | 133 | 1 | yes | yes |
| `start a new project` | `command/init.md` | 133 | 7 |  |  |
| `compare output with main` | `review/diff.md` | 133 | 1 | yes | yes |
| `ignore existing warnings` | `checks/baseline.md` | 83 | 1 | yes | yes |
| `which pages link here` | `command/references.md` | 135 | 17 |  |  |
| `run checks in github actions` | `checks/ci.md` | 136 | 1 | yes | yes |
| `require a frontmatter field` | `content-model/page-types.md` | 94 | 2 |  | yes |
| `reuse a paragraph` | `writing/write-it-once.md` | 87 | 1 | yes | yes |
| `product name variable` | `writing/write-it-once.md` | 123 | 1 | yes | yes |
| `different content per platform` | `writing/variants.md` | 121 | 1 | yes | yes |
| `turn off a check` | `checks/diagnostics/content-checks.md` | 133 | 1 | yes | yes |
| `define a term` | `content-model/glossary.md` | 44 | 3 |  | yes |
| `page owner review date` | `content-model/keep-current.md` | 137 | 1 | yes | yes |
| `collapsible section` | `writing/write-a-page.md` | 89 | 1 | yes | yes |
| `code sample from source file` | `examples/snippets.md` | 134 | 1 | yes | yes |
| `deploy to github pages` | `astro/deploy.md` | 120 | 1 | yes | yes |
| `redirect a moved page` | `publishing/redirects.md` | 137 | 1 | yes | yes |
| `generate llms.txt` | `astro/agents.md` | 105 | 3 |  | yes |
| `docs for each version` | `versions/index.md` | 138 | 1 | yes | yes |
| `sitemap and robots` | `publishing/site.md` | 17 | 1 | yes | yes |
| `docs under a subpath` | `astro/more-than-docs.md` | 123 | 1 | yes | yes |
| `change sidebar order` | `navigation/order.md` | 123 | 1 | yes | yes |
| `link from my app to the docs` | `permalinks/index.md` | 130 | 3 |  | yes |
| `preview a page in vscode` | `editor/preview.md` | 137 | 1 | yes | yes |
| `neovim setup` | `editor/language-server.md` | 33 | 1 | yes | yes |
| `quick fix a problem` | `editor/problems.md` | 112 | 1 | yes | yes |
| `editor autocomplete` | `editor/writing.md` | 93 | 1 | yes | yes |
| `review a pull request` | `review/index.md` | 82 | 1 | yes | yes |
| `use with claude` | `agents/claude-code.md` | 97 | 1 | yes | yes |

Right page listed: 33 of 33. First: 26 of 33. In the first five: 30 of 33.

#### `tests/search-quality/questions-2.toml`

| Question | Right page | Pages listed | Its place | First | In the first five |
|---|---|---|---|---|---|
| `set up on a mac` | `install.md` | 118 | 25 |  |  |
| `brew` | `install.md` | 7 | 1 | yes | yes |
| `command not found after installing` | `install.md` | 135 | 1 | yes | yes |
| `glibc error on linux` | `troubleshooting.md` | 105 | 1 | yes | yes |
| `my first doc page` | `getting-started.md` | 137 | 1 | yes | yes |
| `migrate markdown folder` | `existing-docs.md` | 126 | 1 | yes | yes |
| `too many old warnings` | `checks/baseline.md` | 118 | 1 | yes | yes |
| `dead links to other websites` | `checks/external-links.md` | 134 | 1 | yes | yes |
| `lint the writing style` | `checks/vale.md` | 126 | 1 | yes | yes |
| `fail the build on warnings` | `checks/check.md` | 126 | 1 | yes | yes |
| `what does ASC036 mean` | `command/questions.md` | 81 | 2 |  | yes |
| `turn off a check` | `checks/diagnostics/content-checks.md` | 133 | 1 | yes | yes |
| `pages nobody links to` | `checks/diagnostics/project-checks.md` | 135 | 1 | yes | yes |
| `health of the docs` | `checks/report-command.md` | 127 | 1 | yes | yes |
| `reusable snippet of text across pages` | `writing/write-it-once.md` | 135 | 1 | yes | yes |
| `variable for the product name` | `writing/write-it-once.md` | 123 | 1 | yes | yes |
| `warning callout box` | `writing/directives.md` | 92 | 5 |  | yes |
| `tabs for npm and yarn` | `writing/directives.md` | 85 | 8 |  |  |
| `show different text per operating system` | `writing/variants.md` | 130 | 6 |  |  |
| `collapsible section` | `writing/write-a-page.md` | 89 | 1 | yes | yes |
| `numbered steps` | `writing/write-a-page.md` | 91 | 2 |  | yes |
| `custom anchor for a heading` | `writing/inline.md` | 96 | 10 |  |  |
| `yaml header fields` | `writing/frontmatter.md` | 107 | 1 | yes | yes |
| `mandatory metadata` | `content-model/page-types.md` | 87 | 2 |  | yes |
| `comment for the next editor` | `writing/memos.md` | 120 | 2 |  | yes |
| `define terms` | `glossary.md` | 44 | 1 | yes | yes |
| `stale pages review date` | `content-model/keep-current.md` | 127 | 2 |  | yes |
| `sidebar order` | `navigation/index.md` | 89 | 2 |  | yes |
| `page template for a tutorial` | `templates/index.md` | 136 | 1 | yes | yes |
| `code sample from the repo` | `examples/snippets.md` | 126 | 1 | yes | yes |
| `examples out of date with code` | `examples/index.md` | 137 | 1 | yes | yes |
| `code lives in a separate repo` | `examples/docs-repository.md` | 126 | 10 |  |  |
| `deploy to netlify` | `astro/deploy.md` | 26 | 1 | yes | yes |
| `github pages hosting` | `astro/deploy.md` | 124 | 1 | yes | yes |
| `docs under /docs path of marketing site` | `astro/more-than-docs.md` | 138 | 1 | yes | yes |
| `llms.txt` | `publishing/index.md` | 105 | 2 |  | yes |
| `theme colors css variables` | `astro/elements.md` | 20 | 1 | yes | yes |
| `sitemap and robots` | `publishing/site.md` | 17 | 1 | yes | yes |
| `page moved old url 404` | `publishing/redirects.md` | 138 | 1 | yes | yes |
| `docs for v2 and v3 side by side` | `versions/index.md` | 112 | 2 |  | yes |
| `freeze docs for an old release` | `versions/archive.md` | 124 | 4 |  | yes |
| `cut a release` | `versions/release.md` | 81 | 2 |  | yes |
| `stable links from error messages in the app` | `permalinks/index.md` | 131 | 2 |  | yes |
| `tooltip help in the ui` | `permalinks/in-your-product.md` | 34 | 1 | yes | yes |
| `swagger` | `openapi/index.md` | 4 | 2 |  | yes |
| `endpoints without docs` | `openapi/coverage.md` | 129 | 3 |  | yes |
| `validate request body example` | `openapi/examples.md` | 101 | 1 | yes | yes |
| `vscode plugin` | `editor/index.md` | 49 | 7 |  |  |
| `neovim` | `editor/language-server.md` | 1 | 1 | yes | yes |
| `autocomplete` | `editor/writing.md` | 10 | 1 | yes | yes |
| `live preview while typing` | `editor/preview.md` | 108 | 1 | yes | yes |
| `see what a reviewer sees in a PR` | `review/index.md` | 118 | 1 | yes | yes |
| `html preview artifact in ci` | `review/ci-report.md` | 104 | 1 | yes | yes |
| `what changed since last tag` | `review/diff.md` | 132 | 1 | yes | yes |
| `claude code setup` | `agents/claude-code.md` | 129 | 1 | yes | yes |
| `copilot` | `agents/copilot.md` | 12 | 1 | yes | yes |
| `cursor ai` | `agents/index.md` | 101 | 2 |  | yes |
| `mcp tools` | `agents/commands.md` | 68 | 1 | yes | yes |
| `AGENTS.md file` | `agents/product-index.md` | 134 | 1 | yes | yes |
| `privacy does it send my data` | `agents/whats-sent.md` | 58 | 1 | yes | yes |
| `json schema of command output` | `contracts/json-reports.md` | 137 | 1 | yes | yes |
| `what files to gitignore` | `command/project-files.md` | 104 | 1 | yes | yes |
| `change a phrase name everywhere` | `command/references.md` | 129 | 3 |  | yes |

Right page listed: 63 of 63. First: 41 of 63. In the first five: 57 of 63.

### Three sections a page, #1559, 2026-12-26

The text lists at most three sections of a page, and after the third, how many more it has; the sections it leaves out don't count toward the 10 it shows (decision [#1559](decisions/1559-search-three-sections-a-page.md)). JSON's order is unchanged, so this measures what the text shows: `node scripts/search-quality/measure.ts --shown` reads the first 10 sections JSON doesn't mark `folded`, and `main`, which marks none, through the same script with `--binary`. Both were built from `main` at 9aa551b and the branch, on the same machine. A right page's place is its place among the pages of those 10 sections; "listed" is in them at all.

| Set | `main`: first | Three: first | `main`: first five | Three: first five | `main`: listed | Three: listed | `main`: pages in the first 10 | Three: pages in the first 10 |
|---|---|---|---|---|---|---|---|---|
| 33 questions | 22 | 22 | 27 | 27 | 27 | 27 | 109, 3.3 a question | **194, 5.9 a question** |
| 63 held out | 36 | 36 | 47 | 47 | 49 | 49 | 308, 4.9 a question | **383, 6.1 a question** |

**The right page is found as often, and the text shows more pages around it.** No right page moves: folding keeps each page's place among the pages, so first and first five can't change, and every question's right page has the same place as on `main`. The 10 sections show almost twice as many pages for the first set, where a page's many headings filled them most: `compare output with main` goes from 1 page to 8, `format markdown files` from 1 to 7.

**One section a page** was measured too, by reading the same JSON with a page's sections after its first left out: right page first 22 and 36, first five 27 and 47, as with three, listed 29 of 33 and 51 of 63, two more in each set, and 10.0 and 9.5 pages a question. One a page shows more pages, and puts two more right pages in the 10, but shows each page's best section alone, where three show more of the page that ranks first. Three is the maintainer's choice on the issue; the two differ by two questions in 96.

#### `tests/search-quality/questions.toml`

| Question | Right page | Its place | `main`: pages in the first 10 | Three a page: pages in the first 10 |
|---|---|---|---|---|
| `rename a page` | `command/references.md` | 1 | 2 | 6 |
| `install windows` | `install.md` | 1 | 3 | 5 |
| `what an error code means` | `command/questions.md`, `checks/diagnostics.md` | not listed | 4 | 6 |
| `format markdown files` | `checks/check.md` | 1 | 1 | 7 |
| `find broken external links` | `checks/external-links.md` | 1 | 3 | 4 |
| `start a new project` | `command/init.md`, `getting-started.md` | not listed | 3 | 5 |
| `compare output with main` | `review/diff.md` | 1 | 1 | 8 |
| `ignore existing warnings` | `checks/baseline.md` | 2 | 6 | 6 |
| `which pages link here` | `command/references.md` | not listed | 6 | 7 |
| `run checks in github actions` | `checks/ci.md` | 1 | 3 | 8 |
| `require a frontmatter field` | `content-model/page-types.md` | 2 | 6 | 6 |
| `reuse a paragraph` | `writing/write-it-once.md` | not listed | 8 | 8 |
| `product name variable` | `writing/write-it-once.md`, `writing/inline.md` | not listed | 2 | 4 |
| `different content per platform` | `writing/variants.md` | 1 | 2 | 7 |
| `turn off a check` | `checks/diagnostics/content-checks.md` | 1 | 3 | 4 |
| `define a term` | `content-model/glossary.md` | 3 | 3 | 6 |
| `page owner review date` | `content-model/keep-current.md` | 1 | 3 | 6 |
| `collapsible section` | `writing/write-a-page.md` | 1 | 4 | 7 |
| `code sample from source file` | `examples/snippets.md` | 1 | 5 | 7 |
| `deploy to github pages` | `astro/deploy.md` | 1 | 1 | 7 |
| `redirect a moved page` | `publishing/redirects.md` | 1 | 1 | 7 |
| `generate llms.txt` | `astro/agents.md` | 2 | 4 | 5 |
| `docs for each version` | `versions/index.md` | 1 | 2 | 5 |
| `sitemap and robots` | `publishing/site.md` | 1 | 3 | 6 |
| `docs under a subpath` | `astro/more-than-docs.md` | 1 | 1 | 5 |
| `change sidebar order` | `navigation/order.md` | 1 | 5 | 5 |
| `link from my app to the docs` | `permalinks/index.md` | 3 | 3 | 5 |
| `preview a page in vscode` | `editor/preview.md` | 1 | 5 | 5 |
| `neovim setup` | `editor/language-server.md` | 1 | 1 | 6 |
| `quick fix a problem` | `editor/problems.md` | 1 | 5 | 7 |
| `editor autocomplete` | `editor/writing.md` | not listed | 4 | 4 |
| `review a pull request` | `review/index.md` | 1 | 2 | 4 |
| `use with claude` | `agents/claude-code.md` | 1 | 4 | 6 |

#### `tests/search-quality/questions-2.toml`

| Question | Right page | Its place | `main`: pages in the first 10 | Three a page: pages in the first 10 |
|---|---|---|---|---|
| `set up on a mac` | `install.md` | not listed | 5 | 5 |
| `brew` | `install.md` | 1 | 7 | 7 |
| `command not found after installing` | `install.md` | 1 | 5 | 6 |
| `glibc error on linux` | `troubleshooting.md` | 1 | 6 | 6 |
| `my first doc page` | `getting-started.md` | 2 | 5 | 6 |
| `migrate markdown folder` | `existing-docs.md` | 1 | 3 | 5 |
| `too many old warnings` | `checks/baseline.md` | 6 | 7 | 7 |
| `dead links to other websites` | `checks/external-links.md` | 1 | 3 | 6 |
| `lint the writing style` | `checks/vale.md` | 1 | 7 | 7 |
| `fail the build on warnings` | `checks/check.md` | 1 | 6 | 6 |
| `what does ASC036 mean` | `command/questions.md` | 2 | 9 | 9 |
| `turn off a check` | `checks/diagnostics/content-checks.md` | 1 | 3 | 4 |
| `pages nobody links to` | `checks/diagnostics/project-checks.md` | not listed | 1 | 8 |
| `health of the docs` | `checks/report-command.md` | 1 | 5 | 5 |
| `reusable snippet of text across pages` | `writing/write-it-once.md` | not listed | 5 | 6 |
| `variable for the product name` | `writing/write-it-once.md`, `writing/inline.md`, `content-model/content.md` | not listed | 2 | 4 |
| `warning callout box` | `writing/directives.md` | 2 | 9 | 9 |
| `tabs for npm and yarn` | `writing/variants.md`, `writing/directives.md` | not listed | 8 | 8 |
| `show different text per operating system` | `writing/variants.md` | 6 | 6 | 6 |
| `collapsible section` | `writing/write-a-page.md` | 1 | 4 | 7 |
| `numbered steps` | `writing/write-a-page.md` | 2 | 7 | 7 |
| `custom anchor for a heading` | `writing/inline.md` | not listed | 6 | 6 |
| `yaml header fields` | `writing/frontmatter.md`, `content-model/page-types.md` | not listed | 8 | 8 |
| `mandatory metadata` | `content-model/page-types.md` | not listed | 0 | 0 |
| `comment for the next editor` | `writing/memos.md`, `writing/memo-files.md` | not listed | 8 | 8 |
| `define terms` | `glossary.md` | 1 | 3 | 6 |
| `stale pages review date` | `content-model/keep-current.md` | 1 | 6 | 6 |
| `sidebar order` | `navigation/index.md` | 2 | 4 | 4 |
| `page template for a tutorial` | `templates/index.md` | 1 | 5 | 6 |
| `code sample from the repo` | `examples/snippets.md` | 3 | 7 | 8 |
| `examples out of date with code` | `examples/index.md` | 1 | 5 | 5 |
| `code lives in a separate repo` | `examples/docs-repository.md` | not listed | 8 | 8 |
| `deploy to netlify` | `astro/deploy.md` | 1 | 1 | 7 |
| `github pages hosting` | `astro/deploy.md` | 1 | 1 | 6 |
| `docs under /docs path of marketing site` | `astro/more-than-docs.md` | 1 | 1 | 4 |
| `llms.txt` | `publishing/index.md` | 1 | 4 | 5 |
| `theme colors css variables` | `astro/elements.md` | 1 | 2 | 8 |
| `sitemap and robots` | `publishing/site.md` | 1 | 3 | 6 |
| `page moved old url 404` | `publishing/redirects.md` | 1 | 4 | 6 |
| `docs for v2 and v3 side by side` | `versions/index.md`, `versions/lines.md` | not listed | 3 | 5 |
| `freeze docs for an old release` | `versions/archive.md` | not listed | 6 | 6 |
| `cut a release` | `versions/release.md` | 2 | 6 | 7 |
| `stable links from error messages in the app` | `permalinks/index.md` | 1 | 8 | 8 |
| `tooltip help in the ui` | `permalinks/in-your-product.md` | 1 | 4 | 7 |
| `swagger` | `openapi/index.md` | 5 | 8 | 8 |
| `endpoints without docs` | `openapi/coverage.md` | 3 | 5 | 6 |
| `validate request body example` | `openapi/examples.md` | 1 | 6 | 6 |
| `vscode plugin` | `editor/index.md` | 2 | 6 | 8 |
| `neovim` | `editor/language-server.md` | 1 | 1 | 1 |
| `autocomplete` | `editor/writing.md` | not listed | 2 | 2 |
| `live preview while typing` | `editor/preview.md` | 1 | 4 | 5 |
| `see what a reviewer sees in a PR` | `review/index.md` | 1 | 7 | 7 |
| `html preview artifact in ci` | `review/ci-report.md` | 1 | 4 | 6 |
| `what changed since last tag` | `review/diff.md` | not listed | 5 | 5 |
| `claude code setup` | `agents/claude-code.md` | 1 | 4 | 5 |
| `copilot` | `agents/copilot.md` | 1 | 4 | 6 |
| `cursor ai` | `agents/index.md` | 1 | 5 | 5 |
| `mcp tools` | `agents/commands.md` | 1 | 2 | 6 |
| `AGENTS.md file` | `agents/product-index.md` | 1 | 3 | 5 |
| `privacy does it send my data` | `agents/whats-sent.md` | 1 | 8 | 8 |
| `json schema of command output` | `contracts/json-reports.md` | 1 | 5 | 6 |
| `what files to gitignore` | `command/project-files.md` | 1 | 6 | 7 |
| `change a phrase name everywhere` | `command/references.md` | 2 | 7 | 7 |


### A heading that is the whole query, #1608, 2026-12-27

A section whose own heading is the whole query, or a page's first section when its title is, comes before every other (decision [#1608](decisions/1608-search-whole-heading-first.md)). Measured with the debug binary of the branch against `main` at 9a610e2's, one after the other.

| Set | `main`: first | Branch: first | `main`: in the first three or five | Branch | `main`: in the first 10 | Branch |
|---|---|---|---|---|---|---|
| 33 questions, the docs as they are | 22 | 22 | 27 | 27 | | |
| 63 held out, the docs as they are | 35 | 35 | 47 | 47 | | |
| 33 questions, on long pages | 15 | 15 | 21 | 21 | 28 | 28 |
| 63 held out, on long pages | 24 | 24 | 31 | 31 | 47 | 47 |
| 35 on the repository's long files | 27 | 27 | 33 | 33 | 34 | 34 |
| 87 of the docs' own headings | 63 | **81** | 71 | **84** | | |

**No question moves, and the docs' headings come first more often.** Every question of every set has the same place on both, row for row: none of them is a heading, word for word, so none is lifted. The last row asks what the question sets don't: every 15th `##` or `###` heading under `docs/content/`, 87 of them, each searched as written, without its Markdown, and a heading's place is the place of the first section the answer lists with that heading. On `main`, 63 were first; on the branch, 81. Of the six still not first, three are headings inside a Markdown example in a code block, `Configuration`, `Rotate a key`, and `Region`, which no section has; and three are the query of another section too, as ranking reads words, which scores higher: the glossary's `HTML preview` for `The HTML preview` and `In review` for `Review`, without their common words, and `Variants` for `Variant`, without its ending. The headings whose place changed:

| Heading | `main` | Branch |
|---|---|---|
| `install` | 9 | 1 |
| `the file` | 9 | 1 |
| `your checkout and the pull request` | 2 | 1 |
| `the html preview` | not in the 10 | 2 |
| `check the names in the product's ci` | 2 | 1 |
| `keep the output current` | 2 | 1 |
| `what the check reports` | not in the 10 | 1 |
| `the host's files` | 4 | 1 |
| `permalinks` | not in the 10 | 1 |
| `check it` | not in the 10 | 1 |
| `review` | not in the 10 | 2 |
| `6. in the json output` | 5 | 1 |
| `binding` | 2 | 1 |
| `page type` | 3 | 1 |
| `variant` | 9 | 3 |
| `a file outside the content` | 4 | 1 |
| `the whole page` | 3 | 1 |
| `next steps` | 3 | 1 |
| `@variant` | 4 | 1 |
| `in the editor, in review, and in the tools` | 2 | 1 |
| `25. validation` | not in the 10 | 1 |

### A word as written, #1619, 2026-12-28

A query word written with a character ranking drops, joined to it, as `depth=` or `llms.txt`, or in backticks, is also looked for as written, and a section that has it that way comes before every section that has only its words (decision [#1619](decisions/1619-search-as-written-first.md)). Measured with the debug binary of the branch against `main` at 011e075's, every set `measure.ts` runs: none, `--long`, `--held-out`, `--long --held-out`, `--shown`, `--synonyms`, and `--typos`.

| Set | `main`: first | Branch: first | `main`: in the first three or five | Branch | `main`: in the first 10 | Branch |
|---|---|---|---|---|---|---|
| 33 questions, the docs as they are | 22 | 22 | 27 | 27 | | |
| 63 held out, the docs as they are | 35 | 35 | 47 | 47 | | |
| 33 questions, on long pages | 15 | 15 | 21 | 21 | 28 | 28 |
| 63 held out, on long pages | 24 | 24 | 31 | 31 | 47 | 47 |
| 35 on the repository's long files | 27 | 27 | 33 | 33 | 34 | 34 |
| 33 questions, the first 10 shown | 22 | 22 | 27 | 27 | | |
| 63 held out, the first 10 shown | 35 | 35 | 47 | 47 | | |
| 33 questions, with synonyms | 25 | 25 | 30 | 30 | | |
| 63 held out, with synonyms | 39 | **40** | 57 | 57 | | |
| 33 questions, with a typo | 23 | 23 | 27 | 27 | | |
| 63 held out, with a typo | 34 | 34 | 47 | 47 | | |

**No set gets worse.** Four questions of the 129 write a word with punctuation: `llms.txt`, `generate llms.txt`, `AGENTS.md file`, and `docs under /docs path of marketing site`. The rest have the same place on both, row for row. Those that moved:

| Set | Question | `main` | Branch |
|---|---|---|---|
| Long pages, and `--long --held-out` | `llms.txt` | 6 | 4 |
| Long pages, and `--long --held-out` | `generate llms.txt` | 6 | 4 |
| With synonyms | `llms.txt` | 2 | 1 |
| With synonyms | `generate llms.txt` | 3 | 2 |

With the first 10 shown, no place moves, and the sections shown name more pages: 7 for `docs under /docs path of marketing site`, from 4, and 4 for `AGENTS.md file`, from 5; 385 pages in all, from 383. The shape the issue reports, one 760-word section naming `depth=` once beside 15 short sections that say "the depth", is held by `as_written` in `crates/ascribe-query/src/search.rs`: the long section is listed last for `depth` and first for `depth=` and `` `depth=` ``.

## Search: time and memory on a large project

How long `ascribe search` takes, and its peak memory, on a project of about 5,000 pages: Ascribe's docs, with their content copied 15 times into folders beside it (5,024 pages), run by `node scripts/search-quality/speed.ts` ([tests/search-quality/README.md](../tests/search-quality/README.md#how-fast-it-is)). Each query is a plain one, `sidebar configuration`, and the same misspelt, `configuraiton of the sidebar`, which reads the vocabulary for the nearest words (#1479).

### Loading, reading, and ranking on every core, #1531, 2026-12-26

`main` at 17601a1 and the branch, each a release build, measured one after the other on the same machine: a cloud container with 4 cores. The machine's speed varied by 10 to 30 percent over the day, so both were measured twice, alternately, 3 or 5 runs each; these are the medians of the last pair.

| Query | `main` | Branch | `main`'s peak memory | Branch's peak memory |
|---|---|---|---|---|
| `sidebar configuration` | 6.76 s | 1.62 s | 2.81 GB | 1.11 GB |
| `configuraiton of the sidebar` | 9.01 s | 1.72 s | 2.81 GB | 1.11 GB |

In the first pair, `main` took 6.08 s and 8.47 s, and the branch 1.58 s and 1.61 s. The review of #1479 measured `main` at 5.6 to 6.2 s on its machine.

**A search is about four times as fast, and takes 40 percent of the memory.** The bar was under 1.5 s for the plain query: on this machine the branch's median is 1.6 s, its fastest run 1.46 s. A misspelling adds 0.03 to 0.1 s, under the bar of 0.5 s, since the vocabulary is counted only when a word is in no section, and its words are numbers, not strings. Memory is 1.11 GB, below half of 2.81 GB.

Where the time goes, from timings printed at each step in a build made for it and taken out before merging. `main`'s are a release build's; the branch's a build without link-time optimization, which is a little slower than the release, so its steps add up to more than the release's total:

| Step | `main` | Branch |
|---|---|---|
| Load: read, parse, and index every file | 1.37 s | 0.46 to 0.82 s, the files parsed on every core |
| Read every page as the build publishes it | 3.16 s | 0.68 to 0.87 s, on every core, a few pages at a time, sharing what links need of the pages they lead to |
| Read each section's words | 0.65 s | 0.19 s, on every core, each word once |
| Count the vocabulary, for a misspelt word | 0.45 s | none for a plain query; 0.06 s misspelt |
| Score the sections | 0.12 s | 0.01 s |
| Find the sections only path order matches | 0.23 s | 0.05 s, on every core |
| List the places, and write the JSON | about 0.4 s | 0.08 s |
| Free the project's memory at the end | about 0.5 s | none: the command exits with it |

Half the time on `main` was reading the pages on one core, with the glossary's terms tried one by one at each word of each page. The memory was mostly every page resolved and kept at once, beside its reading, a piece of each reading for every word and every space (12.1 million pieces, now 1.9 million, the same bytes), and the parser's lists of inlines, which kept the room a vector doubles to (load took 776 MB, now 481 MB).

Every answer is the same: each question of both sets, with and without a typo, in text, JSON, `--summary`, `--order path`, and `--word --case`, 1,194 searches of Ascribe's docs, and 28 of the large project, give the same output, errors, and exit code as `main`, byte for byte, so both sets' numbers above are `main`'s.

## Search on long pages

How often `ascribe search` finds the right subject on long pages that cover many subjects, where Ascribe's own docs are mostly short pages of one subject each (#1583). It's measured two ways, by `node scripts/search-quality/measure.ts --long --held-out` ([tests/search-quality/README.md](../tests/search-quality/README.md#search-on-long-pages)):

- **The docs as long pages.** The docs are merged into one page a folder of `docs/content/`, 21 pages, 20 of them over 20,000 characters: the folder's name is its title, its description lists the merged pages' titles, and each merged page's title is an H2 over its sections. Each question of both sets counts where the first row whose section comes from a page that answers it is, a row being a section the text shows.
- **Held-out questions on the repository's long files.** `tests/search-quality/questions-long.toml`'s 35 questions, each answered by named sections of SPEC.md, ARCHITECTURE.md, CONTRIBUTING.md, RELEASING.md, AGENTS.md, or `project-docs/{decisions,checklists,outside,measures}.md`, fixed before any run on them. A row counts when it is one of those sections. This part of `measures.md` is left out of what's searched, since its tables quote the questions.

### The baseline, `main` at 0cf4d0e, 2026-12-27

| Set | First | In the first three | In the first 10 | On the short pages: first |
|---|---|---|---|---|
| 33 questions, on long pages | 10 | 18 | 30 | 22 |
| 63 held out, on long pages | 21 | 29 | 44 | 36 |
| 35 on the repository's long files | 25 | 32 | 34 | |

**On long pages, the right subject comes first for 31 of 96 questions, against 58 of 96 on the same docs as short pages.** It's usually near: in the first 10 rows for 74 of 96. The first row is often a section of another long page that holds every word of the question under a heading of its own: for `install windows`, a step of the tutorial, `4. Build it`, ranks first and the install page's `On your path, with npm` third. A short page's title and description are the words of its subject, and on a long page every section shares one title and one description, so those count for nothing.

**On the repository's long files, the right section comes first for 25 of 35,** and in the first three for 32. Most misses are another section of the right page ranked just above it, such as `3.10 Nesting` above `3.9 Directives inside lists and blockquotes` for `how do I nest a directive inside a list item`. The one never shown is `which secrets does the npm account need`: `outside.md`'s `npm` section has none of `secrets`, `account`, and `need`, so three other sections of the page rank above it and the text folds it.

The experiments for the plan modelled the scorer in Python, and measured 40 more questions on Ascribe's docs and 35 on pnpm's that aren't in the repository, so their 72 of 171 doesn't compare with these. On the two sets here, the model put the right subject first for 35 of 96, where the binary does for 31. On the held-out set both give 25 of 35.

#### `tests/search-quality/questions.toml`, on long pages

| Question | Right | Its row | First | In the first three | In the first 10 |
|---|---|---|---|---|---|
| `rename a page` | `command/references.md` | 2 |  | yes | yes |
| `install windows` | `install.md` | 3 |  | yes | yes |
| `what an error code means` | `command/questions.md` | 9 |  |  | yes |
| `format markdown files` | `checks/check.md` | 4 |  |  | yes |
| `find broken external links` | `checks/external-links.md` | 5 |  |  | yes |
| `start a new project` | `getting-started.md` | 4 |  |  | yes |
| `compare output with main` | `review/diff.md` | 2 |  | yes | yes |
| `ignore existing warnings` | `checks/baseline.md` | not listed |  |  |  |
| `which pages link here` | `command/references.md` | 13 |  |  |  |
| `run checks in github actions` | `checks/ci.md` | 2 |  | yes | yes |
| `require a frontmatter field` | `content-model/page-types.md` | 2 |  | yes | yes |
| `reuse a paragraph` | `writing/write-it-once.md` | not listed |  |  |  |
| `product name variable` | `writing/write-it-once.md` | 8 |  |  | yes |
| `different content per platform` | `writing/variants.md` | 4 |  |  | yes |
| `turn off a check` | `content-model/checks.md` | 9 |  |  | yes |
| `define a term` | `content-model/glossary.md` | 9 |  |  | yes |
| `page owner review date` | `content-model/keep-current.md` | 1 | yes | yes | yes |
| `collapsible section` | `writing/directives.md` | 1 | yes | yes | yes |
| `code sample from source file` | `examples/snippets.md` | 4 |  |  | yes |
| `deploy to github pages` | `astro/deploy.md` | 1 | yes | yes | yes |
| `redirect a moved page` | `publishing/redirects.md` | 4 |  |  | yes |
| `generate llms.txt` | `astro/agents.md` | 4 |  |  | yes |
| `docs for each version` | `versions/index.md` | 1 | yes | yes | yes |
| `sitemap and robots` | `publishing/site.md` | 1 | yes | yes | yes |
| `docs under a subpath` | `astro/more-than-docs.md` | 1 | yes | yes | yes |
| `change sidebar order` | `navigation/order.md` | 2 |  | yes | yes |
| `link from my app to the docs` | `permalinks/index.md` | 2 |  | yes | yes |
| `preview a page in vscode` | `editor/preview.md` | 5 |  |  | yes |
| `neovim setup` | `editor/language-server.md` | 1 | yes | yes | yes |
| `quick fix a problem` | `editor/problems.md` | 1 | yes | yes | yes |
| `editor autocomplete` | `editor/writing.md` | 3 |  | yes | yes |
| `review a pull request` | `review/index.md` | 1 | yes | yes | yes |
| `use with claude` | `agents/claude-code.md` | 1 | yes | yes | yes |

First: 10 of 33. In the first three: 18 of 33. In the first 10: 30 of 33.

#### `tests/search-quality/questions-2.toml`, on long pages

| Question | Right | Its row | First | In the first three | In the first 10 |
|---|---|---|---|---|---|
| `set up on a mac` | `install.md` | not listed |  |  |  |
| `brew` | `install.md` | 1 | yes | yes | yes |
| `command not found after installing` | `install.md` | 18 |  |  |  |
| `glibc error on linux` | `troubleshooting.md` | 1 | yes | yes | yes |
| `my first doc page` | `getting-started.md` | 13 |  |  |  |
| `migrate markdown folder` | `existing-docs.md` | not listed |  |  |  |
| `too many old warnings` | `checks/baseline.md` | not listed |  |  |  |
| `dead links to other websites` | `checks/external-links.md` | 1 | yes | yes | yes |
| `lint the writing style` | `checks/vale.md` | 1 | yes | yes | yes |
| `fail the build on warnings` | `checks/check.md` | 1 | yes | yes | yes |
| `what does ASC036 mean` | `command/questions.md` | 1 | yes | yes | yes |
| `turn off a check` | `content-model/checks.md` | 9 |  |  | yes |
| `pages nobody links to` | `checks/diagnostics/project-checks.md` | 33 |  |  |  |
| `health of the docs` | `checks/report.md` | 30 |  |  |  |
| `reusable snippet of text across pages` | `writing/write-it-once.md` | not listed |  |  |  |
| `variable for the product name` | `writing/write-it-once.md` | 16 |  |  |  |
| `warning callout box` | `writing/directives.md` | 2 |  | yes | yes |
| `tabs for npm and yarn` | `writing/directives.md` | 9 |  |  | yes |
| `show different text per operating system` | `writing/variants.md` | not listed |  |  |  |
| `collapsible section` | `writing/directives.md` | 1 | yes | yes | yes |
| `numbered steps` | `writing/write-a-page.md` | 3 |  | yes | yes |
| `custom anchor for a heading` | `writing/inline.md` | 23 |  |  |  |
| `yaml header fields` | `writing/frontmatter.md`, `content-model/page-types.md` | not listed |  |  |  |
| `mandatory metadata` | `content-model/page-types.md` | not listed |  |  |  |
| `comment for the next editor` | `writing/memos.md` | 13 |  |  |  |
| `define terms` | `content-model/glossary.md` | 9 |  |  | yes |
| `stale pages review date` | `content-model/keep-current.md` | 7 |  |  | yes |
| `sidebar order` | `navigation/order.md` | 5 |  |  | yes |
| `page template for a tutorial` | `templates/index.md` | 1 | yes | yes | yes |
| `code sample from the repo` | `examples/snippets.md` | 5 |  |  | yes |
| `examples out of date with code` | `examples/index.md` | 2 |  | yes | yes |
| `code lives in a separate repo` | `examples/docs-repository.md` | not listed |  |  |  |
| `deploy to netlify` | `astro/deploy.md` | 1 | yes | yes | yes |
| `github pages hosting` | `astro/deploy.md` | 1 | yes | yes | yes |
| `docs under /docs path of marketing site` | `astro/more-than-docs.md` | 1 | yes | yes | yes |
| `llms.txt` | `astro/agents.md` | 4 |  |  | yes |
| `theme colors css variables` | `astro/elements.md` | 4 |  |  | yes |
| `sitemap and robots` | `publishing/site.md` | 1 | yes | yes | yes |
| `page moved old url 404` | `publishing/redirects.md` | 4 |  |  | yes |
| `docs for v2 and v3 side by side` | `versions/index.md` | 32 |  |  |  |
| `freeze docs for an old release` | `versions/archive.md` | not listed |  |  |  |
| `cut a release` | `versions/release.md` | 7 |  |  | yes |
| `stable links from error messages in the app` | `permalinks/index.md` | 1 | yes | yes | yes |
| `tooltip help in the ui` | `permalinks/in-your-product.md` | 4 |  |  | yes |
| `swagger` | `openapi/index.md` | 5 |  |  | yes |
| `endpoints without docs` | `openapi/coverage.md` | 1 | yes | yes | yes |
| `validate request body example` | `openapi/examples.md` | 2 |  | yes | yes |
| `vscode plugin` | `editor/index.md` | 4 |  |  | yes |
| `neovim` | `editor/language-server.md` | 1 | yes | yes | yes |
| `autocomplete` | `editor/writing.md` | not listed |  |  |  |
| `live preview while typing` | `editor/preview.md` | 1 | yes | yes | yes |
| `see what a reviewer sees in a PR` | `review/index.md` | 1 | yes | yes | yes |
| `html preview artifact in ci` | `review/ci-report.md` | 2 |  | yes | yes |
| `what changed since last tag` | `review/diff.md` | 10 |  |  | yes |
| `claude code setup` | `agents/claude-code.md` | 1 | yes | yes | yes |
| `copilot` | `agents/copilot.md` | 1 | yes | yes | yes |
| `cursor ai` | `agents/index.md` | 3 |  | yes | yes |
| `mcp tools` | `agents/commands.md` | 2 |  | yes | yes |
| `AGENTS.md file` | `agents/instructions.md` | 3 |  | yes | yes |
| `privacy does it send my data` | `agents/whats-sent.md` | 1 | yes | yes | yes |
| `json schema of command output` | `contracts/json-reports.md` | 4 |  |  | yes |
| `what files to gitignore` | `command/project-files.md` | 1 | yes | yes | yes |
| `change a phrase name everywhere` | `command/references.md` | 12 |  |  |  |

First: 21 of 63. In the first three: 29 of 63. In the first 10: 44 of 63.

#### `tests/search-quality/questions-long.toml`

| Question | Right | Its row | First | In the first three | In the first 10 |
|---|---|---|---|---|---|
| `how do I nest a directive inside a list item` | `SPEC.md`: "3.9 Directives inside lists and blockquotes" | 2 |  | yes | yes |
| `what attributes can a directive take` | `SPEC.md`: "3.3 Attributes" | 1 | yes | yes | yes |
| `include another file in a page` | `SPEC.md`: "4.2 @include" | 2 |  | yes | yes |
| `mark a feature as available only in some versions` | `SPEC.md`: "4.4 @available" | 1 | yes | yes | yes |
| `show a region of a code file` | `SPEC.md`: "Regions" | 1 | yes | yes | yes |
| `how are heading ids made` | `SPEC.md`: "5.5 Heading ids" | 1 | yes | yes | yes |
| `glossary term inline` | `SPEC.md`: "5.4 Glossary terms" | 1 | yes | yes | yes |
| `escape an at sign at the start of a line` | `SPEC.md`: "2.3 Escapes" | 1 | yes | yes | yes |
| `what is the difference between a page and a fragment` | `SPEC.md`: "2.2 Pages and fragments" | 3 |  | yes | yes |
| `validation levels error warning advice` | `SPEC.md`: "8.1 Validation levels" | 2 |  | yes | yes |
| `canonical formatting of a document` | `SPEC.md`: "8.3 Canonical form" | 1 | yes | yes | yes |
| `how does compilation resolve phrases and includes` | `SPEC.md`: "9.2 Resolution" | 2 |  | yes | yes |
| `pull pages from another repository` | `SPEC.md`: "7.9 Taking from another project" | 3 |  | yes | yes |
| `retired permalinks` | `SPEC.md`: "7.6 Retired and moved permalinks" | 1 | yes | yes | yes |
| `why markdown and not a new syntax` | `SPEC.md`: "1.2 Design principles" | 1 | yes | yes | yes |
| `which crate depends on which` | `ARCHITECTURE.md`: "How the crates depend on each other" | 1 | yes | yes | yes |
| `why are there two html renderers` | `ARCHITECTURE.md`: "Two HTML renderers" | 1 | yes | yes | yes |
| `where does a command start in the code` | `ARCHITECTURE.md`: "Each command's entry" | 1 | yes | yes | yes |
| `rewrite generated test files` | `ARCHITECTURE.md`: "ASCRIBE_BLESS=1" | 2 |  | yes | yes |
| `fuzz testing` | `CONTRIBUTING.md`: "Fuzzing" | 1 | yes | yes | yes |
| `refactor must not change output` | `CONTRIBUTING.md`: "A clean-up that changes no output" | 9 |  |  | yes |
| `my checkout moved and the build broke` | `CONTRIBUTING.md`: "If you move a checkout" | 1 | yes | yes | yes |
| `naming conventions for command line flags` | `CONTRIBUTING.md`: "Command-line conventions" | 1 | yes | yes | yes |
| `homebrew tap update after release` | `RELEASING.md`: "9. Update the Homebrew tap" | 1 | yes | yes | yes |
| `npm trusted publishing setup` | `RELEASING.md`: "3. npm: trusted publishing" | 1 | yes | yes | yes |
| `nightly build is broken` | `RELEASING.md`: "The nightly canary" | 1 | yes | yes | yes |
| `vs code marketplace login fails` | `RELEASING.md`: "4. VS Code Marketplace: a managed identity" | 1 | yes | yes | yes |
| `dry run before tagging a release` | `RELEASING.md`: "5. Dry run" | 1 | yes | yes | yes |
| `who owns the domain` | `project-docs/outside.md`: "Netlify and the domain" | 1 | yes | yes | yes |
| `which secrets does the npm account need` | `project-docs/outside.md`: "npm" | not listed |  |  |  |
| `what must a new command touch` | `project-docs/checklists.md`: "A new command or option" | 6 |  |  | yes |
| `changing the site markup checklist` | `project-docs/checklists.md`: "A change to the site output's markup" | 1 | yes | yes | yes |
| `decisions about the npm packages` | `project-docs/decisions.md`: "The npm packages" | 1 | yes | yes | yes |
| `why was the look of the site decided` | `project-docs/decisions.md`: "The look" | 1 | yes | yes | yes |
| `how fast is search on a big project` | `project-docs/measures.md`: "Search: time and memory on a large project" | 1 | yes | yes | yes |

First: 25 of 35. In the first three: 32 of 35. In the first 10: 34 of 35.

### Parent headings and the subject's opening, #1584, 2026-12-27

On a page with more than 20,000 characters of text, each section also scores the headings it's under, weighing 1.5, and the first 40 words of its subject, weighing 1 (decision [#1584](decisions/1584-search-long-page-sections.md)). Measured with the debug binary of the branch against `main` at 3d0c5b3's, one after the other, by `node scripts/search-quality/measure.ts`, and the same with `--long --held-out`:

| Set | `main`: first | Branch: first | `main`: in the first three | Branch | `main`: in the first 10 | Branch |
|---|---|---|---|---|---|---|
| 33 questions, on long pages | 10 | 16 | 18 | 21 | 30 | 28 |
| 63 held out, on long pages | 21 | 24 | 29 | 31 | 44 | 47 |
| 35 on the repository's long files | 25 | 27 | 32 | 33 | 34 | 34 |
| 33 questions, the docs as they are | 22 | 22 | | | | |
| 63 held out, the docs as they are | 36 | 35 | | | | |

**On long pages, the right subject comes first for 40 of 96 questions, against 31 on `main`:** 10 come to first and one leaves it. Among them, `rename a page`, `format markdown files`, `compare output with main`, `different content per platform`, and `preview a page in vscode` go to first, each a merged page's section found by the merged page's title, which is now the H2 it's under. It costs places where another long page's opening or headings share the question's words: `stable links from error messages in the app` goes from first to second, `link from my app to the docs` from second to fifth, and `what an error code means` from ninth to 13th. Three questions leave the first 10 and four come into them.

**On the held-out questions on the repository's long files, the right section comes first for 27 of 35, against 25.** `how does compilation resolve phrases and includes` (`9.2 Resolution`, under `9. Compilation`) and `rewrite generated test files` go from second to first, and `refactor must not change output` from ninth to third. None moves down past the first three. These questions weren't used to choose anything here; the plan's model, which chose the weights, also gave 27.

**On the docs as they are, 57 of 96, against 58.** 37 of the docs' 140 pages have more than 20,000 characters of text. `AGENTS.md file` goes from first to second, and `what changed since last tag` from 17th to sixth. Of the questions whose first page is wrong, 16 have a page over 20,000 characters first, against 15 on `main`: `agents/commands.md` is first for one more. The gain is smaller than the plan's model of 13 of 171 on two projects' docs, which measured pnpm's docs too and modelled the scorer; on the 96 questions here, it's 9.

The two new fields are averaged over the sections that have them, where the model averaged over every section. On a project of mostly short pages, an average over every section is near nothing, so a long page's few parent headings would count for almost nothing.

#### `tests/search-quality/questions.toml`, on long pages

| Question | Right | Its row | First | In the first three | In the first 10 |
|---|---|---|---|---|---|
| `rename a page` | `command/references.md` | 1 | yes | yes | yes |
| `install windows` | `install.md` | 2 |  | yes | yes |
| `what an error code means` | `command/questions.md` | 13 |  |  |  |
| `format markdown files` | `checks/check.md` | 1 | yes | yes | yes |
| `find broken external links` | `checks/external-links.md` | 3 |  | yes | yes |
| `start a new project` | `getting-started.md` | 6 |  |  | yes |
| `compare output with main` | `review/diff.md` | 1 | yes | yes | yes |
| `ignore existing warnings` | `checks/baseline.md` | not listed |  |  |  |
| `which pages link here` | `command/references.md` | 13 |  |  |  |
| `run checks in github actions` | `checks/ci.md` | 2 |  | yes | yes |
| `require a frontmatter field` | `content-model/page-types.md` | 2 |  | yes | yes |
| `reuse a paragraph` | `writing/write-it-once.md` | not listed |  |  |  |
| `product name variable` | `writing/write-it-once.md` | 6 |  |  | yes |
| `different content per platform` | `writing/variants.md` | 1 | yes | yes | yes |
| `turn off a check` | `content-model/checks.md` | 7 |  |  | yes |
| `define a term` | `content-model/glossary.md` | 4 |  |  | yes |
| `page owner review date` | `content-model/keep-current.md` | 1 | yes | yes | yes |
| `collapsible section` | `writing/directives.md` | 1 | yes | yes | yes |
| `code sample from source file` | `examples/snippets.md` | 1 | yes | yes | yes |
| `deploy to github pages` | `astro/deploy.md` | 1 | yes | yes | yes |
| `redirect a moved page` | `publishing/redirects.md` | 4 |  |  | yes |
| `generate llms.txt` | `astro/agents.md` | 6 |  |  | yes |
| `docs for each version` | `versions/index.md` | 1 | yes | yes | yes |
| `sitemap and robots` | `publishing/site.md` | 1 | yes | yes | yes |
| `docs under a subpath` | `astro/more-than-docs.md` | 1 | yes | yes | yes |
| `change sidebar order` | `navigation/order.md` | 2 |  | yes | yes |
| `link from my app to the docs` | `permalinks/index.md` | 5 |  |  | yes |
| `preview a page in vscode` | `editor/preview.md` | 1 | yes | yes | yes |
| `neovim setup` | `editor/language-server.md` | 1 | yes | yes | yes |
| `quick fix a problem` | `editor/problems.md` | 1 | yes | yes | yes |
| `editor autocomplete` | `editor/writing.md` | not listed |  |  |  |
| `review a pull request` | `review/index.md` | 1 | yes | yes | yes |
| `use with claude` | `agents/claude-code.md` | 1 | yes | yes | yes |

First: 16 of 33. In the first three: 21 of 33. In the first 10: 28 of 33.

#### `tests/search-quality/questions-2.toml`, on long pages

| Question | Right | Its row | First | In the first three | In the first 10 |
|---|---|---|---|---|---|
| `set up on a mac` | `install.md` | not listed |  |  |  |
| `brew` | `install.md` | 1 | yes | yes | yes |
| `command not found after installing` | `troubleshooting.md` | 9 |  |  | yes |
| `glibc error on linux` | `troubleshooting.md` | 1 | yes | yes | yes |
| `my first doc page` | `writing/write-a-page.md` | 43 |  |  |  |
| `migrate markdown folder` | `existing-docs.md` | 2 |  | yes | yes |
| `too many old warnings` | `checks/baseline.md` | 6 |  |  | yes |
| `dead links to other websites` | `checks/external-links.md` | 1 | yes | yes | yes |
| `lint the writing style` | `checks/vale.md` | 1 | yes | yes | yes |
| `fail the build on warnings` | `checks/check.md` | 1 | yes | yes | yes |
| `what does ASC036 mean` | `command/questions.md` | 1 | yes | yes | yes |
| `turn off a check` | `content-model/checks.md` | 7 |  |  | yes |
| `pages nobody links to` | `checks/diagnostics/project-checks.md` | not listed |  |  |  |
| `health of the docs` | `checks/report.md` | 33 |  |  |  |
| `reusable snippet of text across pages` | `writing/write-it-once.md` | not listed |  |  |  |
| `variable for the product name` | `writing/write-it-once.md` | 8 |  |  | yes |
| `warning callout box` | `writing/write-a-page.md` | 1 | yes | yes | yes |
| `tabs for npm and yarn` | `writing/directives.md` | 10 |  |  | yes |
| `show different text per operating system` | `writing/variants.md` | not listed |  |  |  |
| `collapsible section` | `writing/directives.md` | 1 | yes | yes | yes |
| `numbered steps` | `writing/write-a-page.md` | 3 |  | yes | yes |
| `custom anchor for a heading` | `writing/inline.md` | 21 |  |  |  |
| `yaml header fields` | `content-model/page-types.md` | 13 |  |  |  |
| `mandatory metadata` | `content-model/page-types.md` | not listed |  |  |  |
| `comment for the next editor` | `writing/memos.md` | 14 |  |  |  |
| `define terms` | `glossary.md` | 1 | yes | yes | yes |
| `stale pages review date` | `content-model/keep-current.md` | 6 |  |  | yes |
| `sidebar order` | `navigation/order.md` | 4 |  |  | yes |
| `page template for a tutorial` | `templates/index.md` | 1 | yes | yes | yes |
| `code sample from the repo` | `examples/snippets.md` | 4 |  |  | yes |
| `examples out of date with code` | `examples/index.md` | 2 |  | yes | yes |
| `code lives in a separate repo` | `examples/docs-repository.md` | not listed |  |  |  |
| `deploy to netlify` | `astro/deploy.md` | 1 | yes | yes | yes |
| `github pages hosting` | `astro/deploy.md` | 1 | yes | yes | yes |
| `docs under /docs path of marketing site` | `astro/more-than-docs.md` | 1 | yes | yes | yes |
| `llms.txt` | `astro/agents.md` | 6 |  |  | yes |
| `theme colors css variables` | `astro/elements.md` | 4 |  |  | yes |
| `sitemap and robots` | `publishing/site.md` | 1 | yes | yes | yes |
| `page moved old url 404` | `publishing/redirects.md` | 4 |  |  | yes |
| `docs for v2 and v3 side by side` | `versions/lines.md` | 21 |  |  |  |
| `freeze docs for an old release` | `versions/archive.md` | not listed |  |  |  |
| `cut a release` | `versions/release.md` | 4 |  |  | yes |
| `stable links from error messages in the app` | `permalinks/index.md` | 2 |  | yes | yes |
| `tooltip help in the ui` | `permalinks/in-your-product.md` | 2 |  | yes | yes |
| `swagger` | `openapi/index.md` | 5 |  |  | yes |
| `endpoints without docs` | `openapi/coverage.md` | 1 | yes | yes | yes |
| `validate request body example` | `openapi/examples.md` | 2 |  | yes | yes |
| `vscode plugin` | `editor/index.md` | 4 |  |  | yes |
| `neovim` | `editor/language-server.md` | 1 | yes | yes | yes |
| `autocomplete` | `editor/writing.md` | not listed |  |  |  |
| `live preview while typing` | `editor/preview.md` | 1 | yes | yes | yes |
| `see what a reviewer sees in a PR` | `review/index.md` | 1 | yes | yes | yes |
| `html preview artifact in ci` | `review/ci-report.md` | 1 | yes | yes | yes |
| `what changed since last tag` | `review/diff.md` | 8 |  |  | yes |
| `claude code setup` | `agents/claude-code.md` | 1 | yes | yes | yes |
| `copilot` | `agents/copilot.md` | 1 | yes | yes | yes |
| `cursor ai` | `agents/index.md` | 4 |  |  | yes |
| `mcp tools` | `agents/commands.md` | 1 | yes | yes | yes |
| `AGENTS.md file` | `agents/instructions.md`, `agents/product-index.md` | not listed |  |  |  |
| `privacy does it send my data` | `agents/whats-sent.md` | 1 | yes | yes | yes |
| `json schema of command output` | `contracts/json-reports/questions.md` | 2 |  | yes | yes |
| `what files to gitignore` | `command/project-files.md` | 1 | yes | yes | yes |
| `change a phrase name everywhere` | `command/references.md` | 12 |  |  |  |

First: 24 of 63. In the first three: 31 of 63. In the first 10: 47 of 63.

#### `tests/search-quality/questions-long.toml`

| Question | Right | Its row | First | In the first three | In the first 10 |
|---|---|---|---|---|---|
| `how do I nest a directive inside a list item` | `SPEC.md`: "3.9 Directives inside lists and blockquotes" | 2 |  | yes | yes |
| `what attributes can a directive take` | `SPEC.md`: "3.3 Attributes" | 1 | yes | yes | yes |
| `include another file in a page` | `SPEC.md`: "4.2 @include" | 2 |  | yes | yes |
| `mark a feature as available only in some versions` | `SPEC.md`: "Feature keys" | 1 | yes | yes | yes |
| `show a region of a code file` | `SPEC.md`: "Regions" | 1 | yes | yes | yes |
| `how are heading ids made` | `SPEC.md`: "5.5 Heading ids" | 1 | yes | yes | yes |
| `glossary term inline` | `SPEC.md`: "5.4 Glossary terms" | 1 | yes | yes | yes |
| `escape an at sign at the start of a line` | `SPEC.md`: "2.3 Escapes" | 1 | yes | yes | yes |
| `what is the difference between a page and a fragment` | `SPEC.md`: "2.2 Pages and fragments" | 2 |  | yes | yes |
| `validation levels error warning advice` | `SPEC.md`: "8.1 Validation levels" | 2 |  | yes | yes |
| `canonical formatting of a document` | `SPEC.md`: "8.3 Canonical form" | 1 | yes | yes | yes |
| `how does compilation resolve phrases and includes` | `SPEC.md`: "9.2 Resolution" | 1 | yes | yes | yes |
| `pull pages from another repository` | `SPEC.md`: "7.9 Taking from another project" | 3 |  | yes | yes |
| `retired permalinks` | `SPEC.md`: "7.6 Retired and moved permalinks" | 1 | yes | yes | yes |
| `why markdown and not a new syntax` | `SPEC.md`: "1.2 Design principles" | 1 | yes | yes | yes |
| `which crate depends on which` | `ARCHITECTURE.md`: "How the crates depend on each other" | 1 | yes | yes | yes |
| `why are there two html renderers` | `ARCHITECTURE.md`: "Two HTML renderers" | 1 | yes | yes | yes |
| `where does a command start in the code` | `ARCHITECTURE.md`: "Each command's entry" | 1 | yes | yes | yes |
| `rewrite generated test files` | `ARCHITECTURE.md`: "ASCRIBE_BLESS=1" | 1 | yes | yes | yes |
| `fuzz testing` | `CONTRIBUTING.md`: "Fuzzing" | 1 | yes | yes | yes |
| `refactor must not change output` | `CONTRIBUTING.md`: "A clean-up that changes no output" | 3 |  | yes | yes |
| `my checkout moved and the build broke` | `CONTRIBUTING.md`: "If you move a checkout" | 1 | yes | yes | yes |
| `naming conventions for command line flags` | `CONTRIBUTING.md`: "Command-line conventions" | 1 | yes | yes | yes |
| `homebrew tap update after release` | `RELEASING.md`: "9. Update the Homebrew tap" | 1 | yes | yes | yes |
| `npm trusted publishing setup` | `RELEASING.md`: "3. npm: trusted publishing" | 1 | yes | yes | yes |
| `nightly build is broken` | `RELEASING.md`: "The nightly canary" | 1 | yes | yes | yes |
| `vs code marketplace login fails` | `RELEASING.md`: "4. VS Code Marketplace: a managed identity" | 1 | yes | yes | yes |
| `dry run before tagging a release` | `RELEASING.md`: "5. Dry run" | 1 | yes | yes | yes |
| `who owns the domain` | `project-docs/outside.md`: "Netlify and the domain" | 1 | yes | yes | yes |
| `which secrets does the npm account need` | `project-docs/outside.md`: "npm" | not listed |  |  |  |
| `what must a new command touch` | `project-docs/checklists.md`: "A new command or option" | 6 |  |  | yes |
| `changing the site markup checklist` | `project-docs/checklists.md`: "A change to the site output's markup" | 1 | yes | yes | yes |
| `decisions about the npm packages` | `project-docs/decisions.md`: "The npm packages" | 1 | yes | yes | yes |
| `why was the look of the site decided` | `project-docs/decisions.md`: "The look" | 1 | yes | yes | yes |
| `how fast is search on a big project` | `project-docs/measures.md`: "Loading, reading, and ranking on every core, #1531, 2026-12-26" | 1 | yes | yes | yes |

First: 27 of 35. In the first three: 33 of 35. In the first 10: 34 of 35.

### A doubled letter before `-ed` or `-ing`, #1587, 2026-12-27

After `-ed` or `-ing` comes off, a word that ends in a doubled consonant other than `l`, `s`, or `z`, and has more than three characters, loses the last letter: "dropped" is read as `drop` and "running" as `run`. Measured with the debug binary of the branch against `main` at 2eeea06's, one after the other, by `node scripts/search-quality/measure.ts`, and the same with `--long` and with `--held-out`:

| Set | `main`: first | Branch: first | `main`: in the first three or five | Branch | `main`: in the first 10 | Branch |
|---|---|---|---|---|---|---|
| 33 questions, the docs as they are | 22 | 22 | 27 | 27 | | |
| 63 held out, the docs as they are | 35 | 35 | 47 | 47 | | |
| 33 questions, on long pages | 16 | **15** | 21 | 21 | 28 | 28 |
| 63 held out, on long pages | 24 | 24 | 31 | 31 | 47 | 47 |
| 35 on the repository's long files | 27 | 27 | 33 | 33 | 34 | 34 |

**One question loses first place and two move up.** On long pages, `format markdown files` goes from first to second: "formatting" and "formatted" now count for `format`, so the editor page's "Other formatters" section comes before `checks.md`'s `ascribe build`. `what changed since last tag` goes from eighth to seventh on long pages, and `set up on a mac` from 24th to 22nd on the docs as they are, "setting" now counting for `set`. The plan's experiments had found no question changing; these runs are on `main` with #1584's parent headings.
