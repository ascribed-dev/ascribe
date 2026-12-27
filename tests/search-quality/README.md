# Search quality

How often `ascribe search` puts the page a question is about first, on Ascribe's own docs. It measures and fails nothing; a change to how search orders or matches places runs it before and after, and records both in [project-docs/measures.md](../../project-docs/measures.md#search-the-right-page-first).

- `questions.toml`: 33 questions, each written as a reader or an agent would ask it, with the page or pages under `docs/content/` that answer it (#1464).
- `questions-2.toml`: 63 more, held out: written the way someone who hasn't read the docs would ask, and fixed before any ranking ran on them. Its SHA-256 when fixed was `46554959cf87c327e20c9ddf357ce0bec8c753a6a25c35315549e0669d0464d7`; it isn't tuned against.
- `questions-long.toml`: 35 questions on the repository's own long files, SPEC.md, ARCHITECTURE.md, CONTRIBUTING.md, RELEASING.md, AGENTS.md, and `project-docs/{decisions,checklists,outside,measures}.md`, each with the page and the headings of the sections that answer it (#1583). Held out: written from the files' headings before any run on them. Its SHA-256 when fixed was `0d40f1dea2f72989ae2f2119cea7c8a98d4e034238e4b3fb51ddfd8602c91448`; it isn't tuned against.
- `synonyms.toml`: a `[search] synonyms` list for Ascribe's docs, which the docs don't use, written from the glossary's terms for the comparison of search libraries by the person who wrote the questions (#1497). `measure.ts --synonyms` measures with it.
- [`scripts/search-quality/measure.ts`](../../scripts/search-quality/measure.ts): runs `ascribe search --config docs --format json` for each question of each set and prints, for the first right page, how many pages the answer lists, the right page's place among them, whether it's first, and whether it's in the first five; then each set's totals. A ranked answer's pages are its sections' pages, best first; `--order path` measures path order, the baseline.

## Run it

From the repository's root, after `pnpm install`:

```sh
node scripts/search-quality/measure.ts
```

It builds the debug binary first, and takes about five minutes with it. `--binary <path>` measures another binary instead, such as a release build or one from another branch, `--order path` measures path order, `--typos` each question with a typo, `--synonyms` the docs with `synonyms.toml`, and `--shown` the first 10 sections the text shows, leaving out those it folds after a page's third (#1559), with the number of different pages in them.

Paste the table and the totals into `project-docs/measures.md`, under a heading of their own with the commit measured, beside the baseline.

## Search on long pages

Ascribe's docs are mostly short pages of one subject each. Two more measures ask how search does on long pages that cover many subjects (#1583), and print a table of the same shape: each question's first right row, a row being a section the text shows (not one it folds after a page's third), and whether it's first, in the first three, and in the first 10.

```sh
node scripts/search-quality/measure.ts --long --held-out
```

- `--long` merges the docs' plain output into one long page a folder of `docs/content/`, in a project of its own outside the repository: the folder's name is the page's title, its description lists the merged pages' titles, and each merged page's title becomes an H2 over its sections, which move down a level. The merged pages' own descriptions are left out. It asks each question of `questions.toml` and `questions-2.toml` there, and a row is right when its section comes from a page that answers the question.
- `--held-out` copies the long files `questions-long.toml` is asked of into a project of their own, as they are, and asks each of its questions there. A row is right when it's one of the question's sections, its page and one of its headings. The part of `project-docs/measures.md` under "Search on long pages" is left out of the copy, since its tables quote the questions.

Either can run alone. They take about seven minutes together with the debug binary, and `--binary <path>` measures another binary. [`scripts/search-quality/long.ts`](../../scripts/search-quality/long.ts) builds both projects, and `long.test.ts` fails when a held-out question's heading is no longer a heading of its file: when a heading is renamed, change the question's heading to match, and say so in the pull request. Record both measures in `project-docs/measures.md`, under "Search on long pages". The long files change with the repository, so measure `main` and a branch one after the other, as the speed measure does.

## How fast it is

[`scripts/search-quality/speed.ts`](../../scripts/search-quality/speed.ts) times `ascribe search` on a project of about 5,000 pages: the docs, with their content copied 15 times into folders beside it (#1531). It runs a plain query and the same query misspelt, which reads the vocabulary for the nearest words, three times each, and prints each one's median, fastest, and slowest time, and its peak memory where `/proc` has it (Linux). It measures and fails nothing.

```sh
node scripts/search-quality/speed.ts
```

It builds the release binary first. `--binary <path>` measures another binary instead, such as `main`'s, `--copies <n>` makes the project larger or smaller, and `--runs <n>` runs each query more times. Times depend on the machine and its cores: measure `main` and the branch on the same machine, one after the other, and record both in `project-docs/measures.md`.

## Changing what it measures

- **A new order or command.** `command` and `order` in `measure.ts` are the command run and how its answer's pages are read in order, and nothing else reads the answer. Another order, or a command of its own, changes those two.
- **The questions.** A question added or changed, or a right page moved, changes the baseline: run it on `main` again and record the new baseline in the same pull request. `scripts/search-quality/measure.test.ts` fails when a right page isn't a page of the docs.
