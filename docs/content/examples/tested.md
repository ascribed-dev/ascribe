---
type: how-to
title: Show what an example was tested with
description: "Run a folder's tests with `ascribe observe`, commit what it records, and have each page say what its examples were tested with, show what a command printed, and warn when one changed after its last run."
---

A snippet keeps an [example](../glossary.md#example) on the page the same as the file, but the page can't say whether the file still works. With a test for the examples and `ascribe observe`, a code block says what it was tested with, "Tested with Node 24.9.0 on Linux", and `ascribe check` says when an example changed after its last test run.

Ascribe doesn't test the code. It runs the command you give it, and when that passes, writes down where it ran and what the examples were. Which examples the command really exercises is up to your test.

[`examples/tested`]({repo}/tree/v{version}/examples/tested) in this repository is a small project set up this way: a TypeScript example, the output it should print, and a test with Node's own test runner that compares the two.

These docs are set up this way too. The command output they show is a file a test compares with what the command prints, and [`ascribe.examples.toml`]({repo}/blob/main/ascribe.examples.toml) at the repository's root names those files and the tests, so each such block says which version of ascribe printed it, not which Rust built that ascribe. The source and configuration the docs quote aren't in it: nothing tests them, so they show no tested line. The docs raise `example-stale` to an error, so they can't publish a tested line that's no longer true.

## 1. Say which files are examples

In the source's folder, the one `[sources.<name>]` in `ascribe.toml` names with `path`, add `ascribe.examples.toml`:

@snippet {lang=toml}: code:examples/tested/code/ascribe.examples.toml

- **`include`** lists the files that are examples, and **`ignore`** takes some back.
- **`test`** is the line of shell that tests them, run in this folder.
- **`[environment]`** names what the page says the test ran with: `node --version` prints `v24.9.0`, shown as "Node 24.9.0".
- **`show-os = false`** leaves the operating system out of what the page says.

[The config's keys](../contracts/tested-examples.md#2-ascribeexamplestoml) has the rules for each.

An expected output is an example like any other: show it with a second `@snippet`, and have the test compare the program's output with it.

The config goes at the source's root, the folder `path` names, and only the one there is read. When the tests live in a subfolder, such as `examples/` in a source whose `path` is `.`, do one of these:

- Declare a source of their own, `[sources.examples]` with `path = "examples"`, and write their snippets with its name.
- Put the config at the source's root, with `include` and `test` written from there.

A config below a source's root is read by no source, and [`examples-config-unread`](../checks/diagnostics/output-checks.md#ASC285) says so, in `ascribe check`, in the editor, and after `ascribe observe` writes its observation.

## 2. Run the test and commit what it records

In the same folder, run [`ascribe observe`](../command/sources.md#cli-observe). It names the commands it will run, asks before running them, and when the test passes, writes `examples.observations/default.toml`: where the test ran, and a hash of every example.

```console
$ ascribe observe
The commands in ascribe.examples.toml:
  test         node --test test/greet.test.mjs
  environment  node --version
Run them? [y/N] y
node --test test/greet.test.mjs passed.
Wrote examples.observations/default.toml: 2 files, Node 24.9.0 on Linux.
```

Type `y` to run them. Where nobody is there to answer, as in CI or an agent's shell, pass `--yes` once you've read them. Commit the observation with the code, as you would a lockfile.

`ascribe observe` runs where the code is, so `ascribe` has to be installed there. [Its reference](../command/sources.md#cli-observe) says what it does when the test fails, when it replaces an observation, and without a terminal.

## 3. Show the example

Nothing changes in the page. A `@snippet` of an example the observation lists, as the file is now, gets a caption on the site, and a line under it in the plain Markdown output:

```markdown
@snippet: code:examples/greet.ts#greet
```

On the site, "Tested with" comes from the element library's stylesheet, so a site can translate it.

## Show what a command printed

A page that shows what a command prints usually has a pasted transcript, which is wrong from the next change to the tool. Name the command in `ascribe.examples.toml` instead, and `ascribe observe` saves what it prints, so a page can show the file with a `@snippet`:

```toml
[[output]]
command = "mytool --help"
to = "docs/output/mytool-help.txt"
from = ["src/cli/**"]

[[output]]
command = "mytool set width=-5 2>&1"
to = "docs/output/set-refused.txt"
status = 1
```

- **`command`** is the line of shell to run. Add `2>&1` to save what it prints to standard error too, as a tool refusing something usually does.
- **`to`** is the file it's saved to. It's an example, so a page that shows it says what it was tested with.
- **`status`** is the exit status it should end with: write `status = 1` for a command a page shows failing on purpose.
- **`from`** lists the files the output is made from, so a change to one makes it stale without anything being run.

A config that only saves outputs needs neither `include` nor `test`. [`[[output]]`](../contracts/tested-examples.md#2-ascribeexamplestoml) has the rules for each key.

`ascribe observe` runs the output commands after the test, and writes nothing unless each ends as expected. Then it says what it saved:

```console
$ ascribe observe --yes
Running the commands in ascribe.examples.toml:
  output       mytool --help
  output       mytool set width=-5 2>&1
Saved what mytool --help printed to docs/output/mytool-help.txt.
Saved what mytool set width=-5 2>&1 printed to docs/output/set-refused.txt.
Wrote examples.observations/default.toml: 2 files, Linux.
```

Commit the saved outputs with the observation. The page shows one as it shows any file of the source, so the source's `include` in `ascribe.toml` has to match it:

```markdown
@snippet {lang=text}: code:docs/output/mytool-help.txt
```

### Keep the output current

Output that changes from run to run, such as a time, a temporary path, or a number counting earlier runs, makes every run a change. Ascribe doesn't rewrite what a command prints: run the tool against a fresh copy of what it reads, or make `command` a script that sets one up and runs the tool. Avoid cleaning the output with a pipe, such as `mytool list | sed …`: `cmd` has no `sed`, and in `sh` a pipe ends with the last command's status, so a failure of `mytool` goes unseen.

A saved output goes stale two ways, and each is caught a different way:

- **A file it's made from changes.** `ascribe check` reports [`example-stale`](../checks/diagnostics/output-checks.md#ASC199) at each `@snippet` of the output, naming the file, and `ascribe observe --check` says so too. Neither runs anything, so a pre-commit hook can run them. Only the files `from` names are compared.
- **The tool prints something else,** from a change `from` doesn't name. Only running the command again sees that. Run `ascribe observe --yes` in CI and fail when it changes a file:

```yaml
- run: ascribe observe --yes
- run: git diff --exit-code
```

## Test under more than one environment

Run `ascribe observe --name node-22` in another environment, and commit each observation: a page names every environment whose observation is current, "Tested with Node 22.4.0 and 24.9.0 on Linux". [The tested line](../contracts/tested-examples.md#5-the-tested-line) says how they're merged. `ascribe model --section sources` says how many of each observation's files are as it found them.

## When an example changes

An edit to an example drops its tested line, though a change to a file it only calls, such as a library, doesn't, and `ascribe check` reports [`example-stale`](../checks/diagnostics/output-checks.md#ASC199) until you run `ascribe observe` again and commit. [An example's status](../contracts/tested-examples.md#4-an-examples-status) has each status and what reports it, and [CI](../checks/ci.md#keep-tested-examples-tested) has the checks to run.

In VS Code, the problem is on the `@snippet` line as you write, and [a hover](../editor/writing.md#hover) on the address says what the file was tested with. Its quick fix [**Copy the command**](../editor/problems.md) copies the line that runs `ascribe observe` in the example's folder.

## When the code is in another repository

The config and its observations stay in the code's repository, and `ascribe observe` runs there; the docs' copies bring them here. See [Tested examples in another repository](docs-repository.md#tested-examples).

## What it doesn't do yet

- **The run is the unit.** Every file `include` matches is recorded as passing when the test passes, whether or not the test touched it, and one failing example blocks the whole run.

## Start from a repository

Two repositories have all of this set up, to copy whole:

- Examples as plain programs, each with the output it prints beside it, and a test for each.
- The config, and an observation for each of two versions of the runtime.
- Docs that show every example and its output, with a tested line naming both.

Their CI runs the tests weekly and on every pull request, builds the docs, and fails a pull request that changes an example without observing it again, with `ascribe observe --check`.

- [**tested-examples-node**](https://github.com/ascribed-dev/tested-examples-node): Node with TypeScript, tested with Node's own test runner, with `ascribe` from npm.
- [**tested-examples-python**](https://github.com/ascribed-dev/tested-examples-python): Python, tested with pytest, with `ascribe` from the install script and no Node.

Copy one, replace its examples with yours, and run `ascribe observe --name` once under each version you test. Its README says how to add an example, and what changes when the docs live in another repository.

## See also

- [`ascribe observe`](../command/sources.md#cli-observe): its options, exit codes, and JSON.
- [Tested examples](../contracts/tested-examples.md): the two files' formats.
- [Sources](../content-model/sources.md#20-sourcesname): declaring the folder the examples are in.
- [The report's inventory](../checks/report.md#inventory): how many of a project's snippets show a tested example, and how many of those are current, stale, and unobserved.
