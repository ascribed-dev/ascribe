---
type: reference
title: "`ascribe build`"
description: "Check a project, then write each build's outputs: options, the outputs it writes, and exit codes."
---

`ascribe build` checks a project as [`ascribe check`](../checks/check.md) does, then writes each build's outputs. [`ascribe preview` and `export`](preview.md) render a build as HTML instead.

@include: ../_fragments/command-options.md

## `ascribe build`
@id {permalink=true}: cli-build

@summary
Checks the project, then writes each build's outputs. The checks run first, exactly as `ascribe check` runs them. **If any check finds an error, nothing is written, for any build.**

@include: ../_generated/cli-build-options.md

The Astro integration turns the source anchors that `--anchors` writes into attributes on every block's element ([site-render contract](../contracts/site-render.md#7-source-anchors)).

The build prints each error in full, since errors stop it. Warnings and advice are only counted, in the check's summary line, with the command that lists each: `checked 8 files in every build: 0 errors, 1 warning, 3 advice: ascribe check for each`, or `checked 8 files in every build: no problems`. The advice the project has [baselined](../checks/baseline.md) isn't counted with the rest, but after it, as `ascribe check` counts it: `no problems, 3412 in the baseline`. `--format json` prints exactly what `ascribe check --format json` does.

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
