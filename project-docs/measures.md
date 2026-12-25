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
