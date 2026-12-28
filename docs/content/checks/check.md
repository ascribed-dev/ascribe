---
type: reference
title: "`ascribe check`"
description: "Check a project's sources for problems, without building anything: options, output formats, fixes, and exit codes."
---

`ascribe check` checks a project's sources for problems and reports them, without building anything. [`ascribe build`](../command/build.md), [`ascribe preview` and `export`](../command/preview.md), and [`ascribe fmt`](../command/fmt.md) have pages of their own, and [Set a problem aside](set-aside.md) compares the ways to quiet a problem it reports.

@include: ../_fragments/command-options.md

## `ascribe check`
@id {permalink=true}: cli-check

@summary
Checks every source file for problems, without building anything: every file-level problem, then the page-level ones for **every build** in `ascribe.toml`. The editor and `ascribe build` run the same checks, so they report the same problems.

@include: ../_generated/cli-check-options.md

How problems are reported:

- **Each problem is reported once**, however many builds it appears in. One that isn't in every build names the builds it's in, at the end of its message (`only in build cloud`).
- **A problem in included content is reported at the include**, with its place in the fragment as related information.
- **Content that no build publishes is checked too**, so a problem in an arm no build selects isn't missed. Its problems say "in content that no build publishes". Not with `--build`, which is about one build.

Every diagnostic, with its fix, is in the [diagnostics reference](diagnostics.md).

### Checking as of another day

Two checks depend on the day they run: `recheck-overdue` reports a page whose recheck date has passed, and `release-line-ended` a live release line whose `ends` date has passed, each as of today's date in UTC. Set `ASCRIBE_TODAY=YYYY-MM-DD` to check as of another day, such as in a test that mustn't change with the calendar. Every command that checks, the editor and the hook's check server included, reads it.

### Checking some files

`ascribe check docs/guides/install.md` reports on that file alone, from a repository's root as well as from inside the project. A fragment's problem is reported at every page that includes it, so checking the fragment shows it once, and its `repeats` says at how many other includes it appears too. The problems shown are the whole check's, in the same order.

### Checking text before it's saved

`--stdin` checks text that isn't on disk yet, such as an editor's unsaved buffer or an agent's draft. The file `--path` names has to be where a source file could be: a `.md` file in the content root. A link from another page that the new text breaks isn't shown, since it doesn't count for that file.

```sh
ascribe check --stdin --path docs/guides/new.md < draft.md
```

### Checking the prose

`--vale` reports Vale's `suggestion`, `warning`, and `error` alerts as advice, warnings, and errors, up to [`[checks.vale] max-level`](../content-model/checks.md#checksvale). Vale is given the prose alone, and a Vale that takes more than ten minutes is given up, as `prose-not-checked`. See [Check prose with Vale](vale.md).

### A quick check after each edit

`--editor-build` leaves out what the editor doesn't report: the pass over content no build publishes, the image checks (`image-unused` and `image-large`), and, with paths that name files, the [content checks](diagnostics/content-checks.md) across the project. It's quick enough to run after every edit; the timings are in [`tests/corpora/RESULTS.md`]({repo}/blob/main/tests/corpora/RESULTS.md#one-file). It can't be combined with `--build`. The summary line, and `builds_checked` in the JSON, name the build, so a clean result says what it covers.

### Output for agents

`--format concise` writes a line for each problem, grouped by file in file order, and by line within a file, with advice after the errors and warnings of its file, and ends with the summary line. A problem with a fix ends its line with `→` and what the fix does, the help the full output gives:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/check-concise.txt

It lists at most 50 problems. When there are more, the line before the summary says how many it left out, and the command that lists them all: the same check with `--limit all` (`and 11 more: ascribe check docs --code ASC212 --format concise --limit all`). `--limit <n>` sets how many it lists, and `--limit all` lists every one. `--limit` is only for `--format concise`; with another format, or with `--summary`, it's a usage error.

`--format prompt` writes the prompt [Prompt your agent](../agents/prompts.md) describes. It lists at most 20 problems, or 20 files, then names the command that lists the rest. With `--stdin`, it says the file has unsaved changes.

`--summary` works in any format. The text lists at most 20 files, then the command whose JSON lists them all. On a project with hundreds of warnings, it shows which rule or file to work through first.

### Output for GitHub Actions

`--format github` writes a GitHub Actions [workflow command](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-commands) for each problem, in the same order as `--format concise`, and ends with the summary line. The workflow run shows each one on the pull request's line: an error as an error, a warning as a warning, and advice as a notice. The path is from the repository's root, where GitHub looks for it, even when the project is in a folder of the repository, and the title is the diagnostic's name and code. The message is one line, without the help or the source snippet:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/check-github.txt

A problem that spans lines has its first and last line, and no columns, which GitHub takes only on one line. It needs no permissions and no upload step, and [Check pull requests in CI](ci.md) uses it. Without `--format`, the output is the text one, in GitHub Actions too.

### Checking one rule at a time

`--code` lets an agent, or a person, fix one rule across the project instead of working file by file. The summary line names the codes (``3 with problems for code `ASC037` ``), and the commands a report names keep them: the concise list's `and N more:`, and the JSON's `next_command`.

```sh
ascribe check --code link-id-missing --format concise
```

### Applying the safe fixes

An `unsafe` fix, such as the nearest spelling of a misspelled name, is never applied by `--fix`: it stays in the report for you to decide. [`ascribe fmt`](../command/fmt.md) is the other command that rewrites what it can.

```sh
ascribe check --fix
```

The output starts with a line for each file changed (`fixed 2 problems in docs/guides/install.md`). It changes only files git could put back, as every [command that writes](../command/index.md#commands-that-write) does: a page with changes not committed is refused, and named, unless you pass `--force`. With `--dry-run`, it says what it would fix (`would fix 2 problems in docs/guides/install.md`), changes nothing, and reports the check of the files as they are. When two fixes would edit the same text, it applies the first and leaves the other's problem for the next run. `--fix` can't be combined with `--stdin`, whose text isn't on disk.

#### Giving every page a type

A page's type is yours to choose, so `--fix` doesn't add `type:` to a page that names none: `content-type-missing`'s fixes are `unsafe`. `--type` chooses one for every such page the check reports on, under the paths named or in the whole project, and the safe fixes are applied beside it:

```sh
ascribe check --fix --type reference
```

Each page that names no type gets `type: reference` as its frontmatter's first line, and a page with no frontmatter gets some. A page that names a type keeps it. A name `ascribe.toml` doesn't declare as a type is an error, which lists the types, and `--type` without `--fix` is a usage error.

In VS Code, **Source Action… → Apply the safe fixes in this page** applies a page's safe fixes the same way, to the text in the editor, saved or not, for the problems the editor shows, and can run each time you save. See [Apply the safe fixes](../editor/problems.md#apply-the-safe-fixes).

### Failing on warnings

`--exit-code=<level>` says the least problem that fails the command: `error`, which `--exit-code` alone means and the command does without it, or `warning`, for CI. `--deny-warnings` is the same as `--exit-code=warning`, and when both are given, the last one counts. The level follows `=`, so `ascribe check --exit-code docs/guides` checks the folder. Advice never fails the command, so `advice` isn't a level.

```console
$ ascribe check --exit-code=warning
```

### Exit codes

| Code | Meaning |
|---|---|
| `0` | No errors. Warnings don't fail the command unless you pass `--exit-code=warning` or `--deny-warnings`, and advice never does. |
| `1` | There are errors, or warnings with `--exit-code=warning` or `--deny-warnings`. |
| `2` | The project couldn't be checked, for one of the reasons below. |

It exits with `2` for:

- A usage error.
- A `--code` no diagnostic has, or a `--type` no page type has.
- No `ascribe.toml`.
- A content model with errors. They're shown, and nothing else is checked.
- A path that doesn't exist or isn't in the project.
- An `ascribe.baseline` with a line that doesn't parse. The error names it; `--no-baseline` checks without the file.
- With `--fix`, a file it fixed that can't be written.

A source file that can't be read, or isn't UTF-8, is a `source-unreadable` error in the list instead, and the rest of the project is still checked.

### Text output

Each problem shows its code, message, and source, and its next step as `Help:`: the title of its first fix, or, with none, the fix advice the JSON gives as `help`. Help that's the same for every problem with a code is printed in full once; later problems with that code point back to it, as `Help: as for ASC252 above (ascribe explain ASC252)`. The output ends with a summary line (`checked 12 files for every build, 1 with problems: 1 error, 0 warnings, 0 advice`), in one form:

- The files checked.
- The builds: `for every build`, or with `--build`, `` for build `cloud` ``.
- With paths, how many files they name: `reported on 2 files in the paths`.
- How many files have a problem reported.
- The counts of errors, warnings, and advice.

A problem shows each of its related places in its own file, and up to five in other files; a note counts the rest, as `3 more related places, which --format json lists`, and the JSON lists them all. A folder of unused images is one problem, with a related place for each of its other images.

The JSON's `files_reported` counts the files reported on, all of them when no paths are given:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/check.txt

A project with no pages yet, and nothing to report, says so in place of the summary, with the content root: `No pages in docs/ yet.` It exits with 0. The JSON is the same as for any check, with `files_checked` 0.

Problems go to standard output. A failure that stops the command (exit code 2) goes to standard error.

#### Advice

Advice, a problem below a warning, is listed after the errors and warnings, in every format, and the summary counts it apart: `0 errors, 2 warnings, 5 advice`. It never fails the command, even with `--deny-warnings`. A project sets how loudly a check about its content's quality speaks in [`[checks]`](../content-model/checks.md#22-checks).

#### Acknowledged

A problem [acknowledged as intended](../writing/directives.md#intended) isn't listed, and doesn't fail the command; the summary counts it when there is one: `0 errors, 2 warnings, 0 advice, 1 acknowledged`. `ascribe build` counts it the same way.

#### Baselined

Advice the project has [baselined](baseline.md), in `ascribe.baseline`, isn't listed either, and the summary counts it: `0 errors, 0 warnings, 2 advice, 3412 in the baseline`, and the JSON's `summary` as `baselined`. An entry of the baseline that matches nothing is reported, as `baseline-entry-unmatched`, when the check covers the whole project and every build. `--no-baseline` lists everything, without reading the file.

Acknowledging a problem, changing its check's level, skipping its check in some files, and the baseline are compared in [Set a problem aside](set-aside.md).

### JSON output

`--format json` writes one JSON document to standard output, whatever the outcome, so a tool can always parse it. Its [schema](../contracts/json-reports.md#ascribe-check-and-ascribe-build) has every field, under the rules the [JSON report contract](../contracts/json-reports.md) sets for every document, such as ignoring fields you don't know:

@snippet {phrases=true}: code:crates/ascribe-cli/tests/output/check.json
