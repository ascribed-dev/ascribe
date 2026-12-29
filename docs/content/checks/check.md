---
type: reference
title: "`ascribe check`, `build`, `preview`, `export`, and `fmt`"
description: "Check a project's sources, build its outputs, preview its pages, export them, and format its Markdown: options, output, and exit codes."
---

`ascribe check`, `build`, `preview`, `export`, and `fmt` check a project, build its outputs, preview its pages, export them, and format its Markdown.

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

An `unsafe` fix, such as the nearest spelling of a misspelled name, is never applied by `--fix`: it stays in the report for you to decide. `ascribe fmt` is the other command that rewrites what it can.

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
| `2` | The project couldn't be checked: a usage error, a `--code` no diagnostic has, a `--type` no page type has, no `ascribe.toml`, a content model with errors (they're shown, and nothing else is checked), a path that doesn't exist or isn't in the project, an `ascribe.baseline` with a line that doesn't parse (the error names it; `--no-baseline` checks without the file), or, with `--fix`, a file it fixed that can't be written. A source file that can't be read, or isn't UTF-8, is a `source-unreadable` error in the list instead, and the rest of the project is still checked. |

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

Advice, a problem below a warning, is listed after the errors and warnings, in every format, and the summary counts it apart: `0 errors, 2 warnings, 5 advice`. It never fails the command, even with `--deny-warnings`. A project sets how loudly a check about its content's quality speaks in [`[checks]`](../content-model/checks.md#22-checks).

A problem [acknowledged as intended](../writing/directives/intended.md) isn't listed, and doesn't fail the command; the summary counts it when there is one: `0 errors, 2 warnings, 0 advice, 1 acknowledged`. `ascribe build` counts it the same way.

Advice the project has [baselined](baseline.md), in `ascribe.baseline`, isn't listed either, and the summary counts it: `0 errors, 0 warnings, 2 advice, 3412 in the baseline`, and the JSON's `summary` as `baselined`. An entry of the baseline that matches nothing is reported, as `baseline-entry-unmatched`, when the check covers the whole project and every build. `--no-baseline` lists everything, without reading the file.

### Quieting a problem

There are five ways to set a problem aside: acknowledge it, turn its check off, lower its check, skip its check in a few files, or baseline it. Each has its own rules:

| Way | What it covers | For how long | Reason | Read by |
|---|---|---|---|---|
| [`@intended`](../writing/directives/intended.md), the `intended` frontmatter key, or [`[[intended]]`](../content-model/checks.md#intended-acknowledgements) | One problem of a review check, at its place | For good | Required | Everything |
| [`[checks]`](../content-model/checks.md#22-checks) `<check> = "off"` | A content check, in the whole project | Until it's turned back on | None | Everything |
| `[checks]` `<check> = "advice"` or `"warning"` | Lowers a content check, in the whole project | Until it's set again | None | Everything |
| [`[checks.<check>] skip`](../content-model/checks.md#skipping-files) | A content check, in the files its patterns match | Until the pattern is removed | None | Everything |
| [`ascribe.baseline`](baseline.md) | Many advice-level problems, each by its problem | Until it's fixed and pruned | None | `ascribe check`, `ascribe build`, `ascribe report`, the editor, the hooks, and the MCP server |

- **An error about whether the project is valid is never set aside,** by any of the five: a broken link, an unclosed container, or an unknown attribute makes a page wrong, and is fixed instead. These are the specification's diagnostics ([SPEC §8.2]({repo}/blob/main/SPEC.md#82-diagnostics)), and none is configurable. The five are for the [content checks](diagnostics.md#setting-a-checks-level), Ascribe's own checks of the content's quality.
- **A content check raised to an error isn't the same.** `[checks]` can raise a content check, such as `page-orphan = "error"`: its problems then fail `ascribe check` and stop `ascribe build`, as an error does, but the page is still valid by the specification. A review check raised this way can still be acknowledged with `@intended`, at whatever level the project gives it.
- **The baseline holds advice only.** A check raised to a warning or an error is reported, whatever the baseline lists. To baseline a check's warnings, lower it to `"advice"`, then run `ascribe baseline write` again; to put off its warnings in a few files and keep them everywhere else, name the files in its `skip`. A warning whose check `[checks]` can't set, such as a repeated heading's, is fixed instead; `ascribe check --fix` fixes the ones with a safe fix.

Which to use: acknowledge a problem the team has looked at and means to keep, with why, beside it. Turn off or lower a check the project doesn't need, which a reviewer sees in `ascribe.toml`. Skip a check in a few files the team won't fix, such as a page it's about to remove, and keep the check everywhere else. Baseline a backlog of advice, to fix at the team's own pace, so `ascribe check` reports only what's new.

### JSON output

`--format json` writes one JSON document to standard output, whatever the outcome, so a tool can always parse it. Its [schema](../contracts/json-reports.md#ascribe-check-and-ascribe-build) has every field, under the rules the [JSON report contract](../contracts/json-reports.md) sets for every document, such as ignoring fields you don't know:

@snippet {phrases=true}: code:crates/ascribe-cli/tests/output/check.json

## `ascribe build`
@id {permalink=true}: cli-build

@summary
Checks the project, then writes each build's outputs. The checks run first, exactly as `ascribe check` runs them. **If any check finds an error, nothing is written, for any build.**

@include: ../_generated/cli-build-options.md

The Astro integration turns the source anchors that `--anchors` writes into attributes on every block's element ([site-render contract](../contracts/site-render.md#7-source-anchors)).

The build prints each error in full, since errors stop it. Warnings and advice are only counted, in the check's summary line, with the command that lists each: `checked 8 files in every build: 0 errors, 1 warning, 3 advice: ascribe check for each`, or `checked 8 files in every build: no problems`. The advice the project has [baselined](baseline.md) isn't counted with the rest, but after it, as `ascribe check` counts it: `no problems, 3412 in the baseline`. `--format json` prints exactly what `ascribe check --format json` does.

Then it prints one line for each build it wrote, with the outputs it wrote, on standard error, with its warnings:

```text
built site: 6 pages, 2 assets (site, plain, json)
built cloud: 3 pages, 2 assets (site, plain, json)
```

### Outputs

Each build writes each output to `<output-dir>/<build>/<output>/`, `.ascribe/build/` being the default output folder, with a manifest beside it (`<output>.manifest.json`) listing every file it wrote. Every output is self-contained: images and other files that pages use are copied into it.

| Output | What it is | For |
|---|---|---|
| `site` | Markdown with web components (`<ascribe-note>`, `<ascribe-tabs>`, and the rest), heading ids and image attributes as markers the Astro integration applies, and the generated Zod schema in `_ascribe/schema.ts` | An Astro site, through `@ascribed/astro` ([Publish a site with Astro](../astro/index.md)) |
| `plain` | Fully resolved CommonMark with no HTML: notes as quotes, [variants](../glossary.md#variant) as labeled sections, availability as text, and links as absolute URLs | Search indexes, LLMs, and export |
| `json` | The resolved tree of each page ([JSON output contract](../contracts/json-output.md)) | Your own tools |

Without `[consumer] site` in `ascribe.toml`, the plain Markdown output's links are root-relative instead of absolute, and the build says so.

A rebuild replaces its previous output. It removes only files its own manifest listed, and never overwrites a file it didn't write: a file in the way is an error. Two builds can't write to one output folder at once.

### Exit codes
@id: build-exit-codes

| Code | Meaning |
|---|---|
| `0` | Built |
| `1` | The checks found errors; nothing was written |
| `2` | The build couldn't run: a usage error, no `ascribe.toml`, a content model with errors, an `ascribe.baseline` with a line that doesn't parse (`--no-baseline` builds without the file), another build writing to the output folder, a file in the output folder that Ascribe didn't write and would have to overwrite, or two pages of the site output with the same route |

## `ascribe preview`
@id {permalink=true}: cli-preview

@summary
Shows a build's pages as readers see them, with nothing but the `ascribe` command: no Node, no editor, and no Astro. It renders them into `.ascribe/preview/`, serves the folder on this computer, and renders it again as you edit.

It checks the build as `ascribe check --build` does, and prints the problems as that prints them. Then it renders every page into `.ascribe/preview/` with the renderer [`ascribe versions export`](../versions/release.md#cli-versions-export) uses: each page is one HTML file with the element library's styles, a sidebar of the build's navigation, the page's contents (beside the text on a wide window, above it on a narrow one), the previous and next pages, and a search box. A page with errors is rendered as far as it goes: a link that leads nowhere is written as its text, and an image that isn't there as its description.

Then it serves the folder at `http://127.0.0.1:4880/`, and prints the address to open:

```text
checked 1 file for every build, 0 with problems: 0 errors, 0 warnings, 0 advice
rendered build `site`: 1 page, 0 assets, in .ascribe/preview
previewing build `site` at http://127.0.0.1:4880/
it renders again as the project's files change; Ctrl-C stops it
```

With `--open`, it opens that address in your default browser once it's serving.

Each page starts with a line saying it's a preview of the build and that the published site has its own look. Each page's title ends with the project's name, and the search box is labeled with it, when `ascribe.toml` names the project; without a name, they name the build. For a project read only through the preview, with no published site, name it and turn the line off:

```toml
[project]
name = "Field handbook"
preview-banner = false
```

[The content model reference](../content-model/index.md#3-project) has both keys.

When a page, a fragment, `ascribe.toml`, or a file a snippet takes code from changes, it checks and renders the build again, and prints what it found. A page open in the browser reloads within a second of the render, at the place you were reading, and a render with errors reloads it too, to show them. It runs until you stop it.

@include: ../_generated/cli-preview-options.md

### A page's addresses

Each page is the file of its path with `.html`, and the preview serves it at that address and at the address without `.html`, so a script that fetches each page by its route needs no extension:

| Address | What it serves |
|---|---|
| `/guide/setup.html` | The page `guide/setup.html` |
| `/guide/setup` | The same page, when there's no folder `guide/setup/` |
| `/guide/setup/` | A redirect to `/guide/setup.html`, so the page's relative links lead where they should |
| `/guide/` | The folder's `index.html`; `/guide` redirects to it |

A folder comes first: when `guide/` and `guide.html` are both there, `/guide` is the folder. An address has the case of the file's name, as on a published site: `/Change.html` finds nothing when the page is `change.html`, even on Windows and macOS, whose file systems would open it. An address with nothing there answers `404 Not Found` with a page that links to the closest page the preview has, by its path or its file name, when one is close.

### One preview of a project at a time

A project is previewed by one `ascribe preview` at a time. Run it again while one is running, from any folder of the project, and it renders and serves nothing: it says where the running preview is, and exits with `0`. With `--open`, it opens that preview in the browser. So a script or a shortcut that runs `ascribe preview --open` opens the docs whether or not they're already being previewed:

```text
build `site` of this project is already being previewed at http://127.0.0.1:4880/
```

With `--build` naming another build than the running preview's, it stops with an error instead, since both would render into `.ascribe/preview/`.

Once it's serving, it records where in `.ascribe/preview.json`, for a script to read, and removes the file when you stop it:

```json
{
  "url": "http://127.0.0.1:4880/",
  "build": "site",
  "pid": 4120
}
```

| Field | What it is |
|---|---|
| `url` | The address it serves at, which can be another port than 4880 when that one's taken |
| `build` | The build it shows |
| `pid` | Its process |

The file is written whole once it's serving, never half of it. A preview that's killed, rather than stopped with Ctrl-C, by closing its terminal, or by a request to end, leaves it behind; the next `ascribe preview` knows it's left over and replaces it. While it runs, the preview also holds a lock on `.ascribe/preview.lock`, which is how the next one knows.

Some network drives and mounted folders don't support file locks. There, the preview warns once that it can't tell whether another preview of the project is running, and goes on: it renders, serves, and writes `.ascribe/preview.json` as it does elsewhere. A second preview of the project then serves too, at another port, and both render into `.ascribe/preview/`. Any other reason the lock can't be taken, such as a folder you can't write in, stops it with the error `preview_lock_unavailable`.

```text
warning: this file system doesn't support file locks (.ascribe/preview.lock: Operation not supported (os error 95)), so `ascribe preview` can't tell whether another preview of this project is running; it goes on without the lock
```

The preview isn't the published site, which looks the way its Astro project styles it ([Publish a site with Astro](../astro/index.md)), and isn't the editor's page preview or site preview, two of the four [previews](../glossary.md#preview). Only this computer can open its address: it listens at `127.0.0.1` alone, answers only a request addressed to `127.0.0.1` or `localhost` with its port, so a web page elsewhere can't read it, and connects to nothing; `--open` starts the program your system opens addresses with, `xdg-open`, `open`, or `start`. It writes the preview in `.ascribe/`, which belongs in `.gitignore` ([Files Ascribe writes](../command/project-files.md)).

| Code | Meaning |
|---|---|
| `0` | The project was already being previewed, and it said where |
| `2` | It couldn't start: no `ascribe.toml`, a content model with errors, a build that isn't the model's, several builds and no `--build`, another build of the project being previewed, a preview that can't be written, or a port that can't be listened on |
| `130` | You stopped it |

Once it's serving, problems in the pages never stop it, and a content model that stops loading leaves the last preview served until it loads again.

## `ascribe export`
@id {permalink=true}: cli-export

@summary
Renders a build once into a folder of HTML that needs nothing else, for documentation that's read from a disk or a file share and never published. Open its `index.html` in a browser.

It checks the build as `ascribe build --build` does, and prints each error in full; with an error, it writes nothing. Then it renders every page into the folder `--to` names, with the renderer [`ascribe preview`](#cli-preview) uses: each page is one HTML file with the element library's styles, a sidebar of the build's navigation with a search box, the page's contents, and the previous and next pages. Beside them are a contents page and `all.html`, every page in one document for printing. Every link between them is relative, so the folder works opened from a disk, copied anywhere, or served at any address.

In a copy of `examples/quill`, `ascribe export --build cloud --to handbook` writes the `cloud` build:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/export.txt

`--build` is needed only when `ascribe.toml` has more than one build; of a versioned build, it's the current line, and [`ascribe versions export`](../versions/release.md#cli-versions-export) exports another. The pages carry no statement of what they are, as an archive's and a preview's do. Each page's title ends with the documentation's name, the title of the root page, or the build's name when there's no root page. Every page asks search engines not to list it, and the folder has a `robots.txt` that keeps crawlers out, since a folder like this is rarely meant for them. The [archive and export contract](../contracts/archive.md) has the folder's layout.

Run it again with the same `--to`, and it replaces what it wrote there before, removing the files of pages that are gone and nothing else. A folder that has other files in it is refused, and so is one `ascribe versions export` wrote, so an export never replaces an archive.

@include: ../_generated/cli-export-options.md

With `--format json`, it writes the document its [schema](../contracts/json-reports.md#ascribe-export) describes:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/export.json

| Code | Meaning |
|---|---|
| `0` | The folder is written |
| `1` | The checks found errors in the build; nothing was written |
| `2` | It couldn't run: no `ascribe.toml`, a content model with errors, a build that isn't the model's, several builds and no `--build`, or a folder that has other files in it or holds an archive |

## `ascribe fmt`
@id {permalink=true}: cli-fmt
@summary: Rewrites Ascribe constructs into canonical form: the spacing of directive lines and attribute blocks, attribute order, quoting, and blank lines. It never changes how a page renders.

Rewrites Ascribe constructs into canonical form: the spacing of directive lines and attribute blocks, attribute order, quoting, and blank lines between directives and their blocks. It changes nothing else, never how a page renders, and leaves alone a construct that has an error. See [Canonical form](../writing/syntax.md#canonical-form).

It lists each file it changed. It changes only files git could put back, as every [command that writes](../command/index.md#commands-that-write) does: a page with changes not committed is refused, and named, unless you pass `--force`.

With `--dry-run`, it changes nothing and lists each change it would make: the file and line, then the lines as they are, marked `-`, and as they'd be, marked `+`:

```text
docs/install.md:5
- @note{ type = tip }:Run it from the project root.
+ @note {type=tip}: Run it from the project root.
```

`--check` changes nothing too, writes the changes as a unified diff, which `git apply` applies, and exits with `1` when a file would change: for CI. `--diff` is its old spelling, which still works.

@include: ../_generated/cli-fmt-options.md

With `--format json` and `--check`, it writes the edits it would make and no file: what a tool that applies edits itself needs, such as the MCP server's `ascribe_fmt`. An edit has the shape of a fix's edit in [`ascribe check`'s JSON](check.md#json-output), and the [schema](../contracts/json-reports.md#ascribe-fmt) has every field.

With `--format github` and `--check`, it writes a GitHub Actions workflow command for each file that would change, at the line of its first change, with the path from the repository's root, as [`ascribe check`'s](#output-for-github-actions) are. `--format github` without `--check` is a usage error.

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/fmt-check-github.txt

A symbolic link it leaves alone is reported on standard error, as `check` reports it ([`source-unreadable`](diagnostics/sources.md#ASC123)), and the other files are still formatted.

| Code | Meaning |
|---|---|
| `0` | Every file was formatted, or, with `--check`, none needed it; with `--dry-run`, whatever would change |
| `1` | With `--check`: a file would change |
| `2` | A problem: no `ascribe.toml`, a content model with errors, a path or file that can't be read, a symbolic link that leads out of the content root, or a file git couldn't put back, without `--force` |
