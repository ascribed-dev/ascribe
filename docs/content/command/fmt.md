---
type: reference
title: "`ascribe fmt`"
description: "Rewrite Ascribe constructs into canonical form: options, `--check` for CI, output, and exit codes."
---

`ascribe fmt` formats the Ascribe constructs in a project's Markdown. `ascribe check --fix` is the other command that rewrites what it can ([Applying the safe fixes](../checks/check.md#applying-the-safe-fixes)).

@include: ../_fragments/command-options.md

## `ascribe fmt`
@id {permalink=true}: cli-fmt
@summary: Rewrites Ascribe constructs into canonical form: the spacing of directive lines and attribute blocks, attribute order, quoting, and blank lines. It never changes how a page renders.

Rewrites Ascribe constructs into canonical form: the spacing of directive lines and attribute blocks, attribute order, quoting, and blank lines between directives and their blocks. It changes nothing else, never how a page renders, and leaves alone a construct that has an error. See [Canonical form](../writing/syntax.md#canonical-form).

It lists each file it changed. It changes only files git could put back, as every [command that writes](index.md#commands-that-write) does: a page with changes not committed is refused, and named, unless you pass `--force`.

With `--dry-run`, it changes nothing and lists each change it would make: the file and line, then the lines as they are, marked `-`, and as they'd be, marked `+`:

```text
docs/install.md:5
- @note{ type = tip }:Run it from the project root.
+ @note {type=tip}: Run it from the project root.
```

`--check` changes nothing too, writes the changes as a unified diff, which `git apply` applies, and exits with `1` when a file would change: for CI. `--diff` is its old spelling, which still works.

@include: ../_generated/cli-fmt-options.md

With `--format json` and `--check`, it writes the edits it would make and no file: what a tool that applies edits itself needs, such as the MCP server's `ascribe_fmt`. An edit has the shape of a fix's edit in [`ascribe check`'s JSON](../checks/check.md#json-output), and the [schema](../contracts/json-reports.md#ascribe-fmt) has every field.

With `--format github` and `--check`, it writes a GitHub Actions workflow command for each file that would change, at the line of its first change, with the path from the repository's root, as [`ascribe check`'s](../checks/check.md#output-for-github-actions) are. `--format github` without `--check` is a usage error.

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/fmt-check-github.txt

A symbolic link it leaves alone is reported on standard error, as `check` reports it ([`source-unreadable`](../checks/diagnostics/sources.md#ASC123)), and the other files are still formatted.

### Exit codes
@id: fmt-exit-codes

| Code | Meaning |
|---|---|
| `0` | Every file was formatted, or, with `--check`, none needed it; with `--dry-run`, whatever would change |
| `1` | With `--check`: a file would change |
| `2` | A problem: no `ascribe.toml`, a content model with errors, a path or file that can't be read, a symbolic link that leads out of the content root, or a file git couldn't put back, without `--force` |
