---
type: reference
title: "`ascribe agents`"
description: "Write the files AI coding agents read, print a project's rules and the Ascribe skill, and index a build's docs for a product's agents."
---

`ascribe agents` writes the files AI coding agents read, and prints what's in them. Its other two commands have a page of their own: [`ascribe agents prompt` and `hook`](prompt-and-hook.md) print the prompts for an agent and check its edits from a hook, and [`ascribe mcp`](mcp-command.md) serves the same answers as tools.

@include: ../_fragments/command-options.md

## `ascribe agents`
@id {permalink=true}: cli-agents

@summary
Writes the files AI coding agents read on their own: your project's rules, from `ascribe.toml`, and the Ascribe skill; prints the [named prompts](prompt-and-hook.md#cli-agents-prompt); and checks an agent's edits from its [hook](prompt-and-hook.md#cli-agents-hook). See [Set up your agent](index.md).

### `ascribe agents sync`
@id {permalink=true}: cli-agents-sync

@summary
Writes your project's rules and the Ascribe skill where each `--target`'s agents read them. It finds the repository's root as `ascribe diff` does, with `git`; outside a repository, the project's folder is the root, and it says so.

Run where there's no `ascribe.toml` at or above, such as at the root of a repository with several projects, it syncs each project in the folders below, in path order, and says which. Each writes its own block in the root's `AGENTS.md`, and the list names each file once.

@include: ../_generated/cli-agents-sync-options.md

`--cloud` creates the setup steps workflow, or adds its steps between markers to the workflow's `copilot-setup-steps` job, and prints the MCP server's JSON after the list of files. When the repository's projects install Ascribe in different ways, the JSON is still one document, and it and the custom agent `--agent` writes carry a server for each way, named as [Copilot's cloud agent](copilot.md) says. The custom agent is kept up to date without `--agent`.

#### The files it writes

The rules files are `.claude/rules/ascribe.md` and `.github/instructions/ascribe.instructions.md`, or, for a project in a subfolder, named after its folder: `ascribe-docs.md` for a project in `docs/`. When one project is nested in another's content root, the outer project's rules say that the nested project's pages aren't theirs.

The rules in `.claude/rules/` and `.github/instructions/`, and the skill's folders, are wholly Ascribe's: `sync` rewrites them whole, and the rules files say so at the top.

With `--with-hook`, each target's file gets the edit hook and the stop hook, which run [`ascribe agents hook`](prompt-and-hook.md#cli-agents-hook); Claude Code's edit hook runs after `Write`, `Edit`, and `MultiEdit`, and Copilot's serve its CLI and its cloud agent alike. [Hooks](hooks.md) has the hook entries, and [Set up the MCP server](mcp.md) has the server's entry.

In a file it shares, it merges its entries. The entries it wrote before are updated in place, keeping what you set on them, such as a longer `timeout` or an `env` on the MCP server; every other entry and setting is left as it was. A file whose meaning wouldn't change is left alone, however it's formatted. `.github/hooks/ascribe.json` is wholly Ascribe's. `--check` covers them. `sync` adds the MCP server back to `.mcp.json` only with `--with-hook`, so one you removed stays removed.

#### What it prints

`sync` writes only between its markers in a file it shares with your team, and whole files where the file is its own. It lists each file, `wrote` or `unchanged`, with the agents that read it:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/agents-sync.txt

With `--check`, it prints each file that's out of date as a unified diff, then ``error: N files are out of date; run `ascribe agents sync` to update them``, and prints nothing when every file is current.

With `--format json`, it writes the same list in the document its [schema](../contracts/json-reports/agents.md#ascribe-agents-sync) describes. Each file has its path, whether it `changed` (with `--check`, whether it's out of date), and the agents that read it. After the files come the notes, what an agent doesn't read, and with `--cloud`, the MCP server's JSON. The exit codes are the same. With `--check`, after a sync:

.The JSON for this example
@details:
@snippet {lang=json}: code:crates/ascribe-cli/tests/output/agents-sync-check.json
@end

| Code | Meaning |
|---|---|
| `0` | The files are written, or with `--check`, up to date |
| `1` | With `--check`: a file is out of date. Run `ascribe agents sync`. |
| `2` | It couldn't run: no `ascribe.toml`, one with errors, a file whose markers are damaged, a file that would be under the content root (so one of the project's pages), `--target copilot` or `--cloud` outside a git repository, a settings file that isn't a JSON object, a setup steps workflow it can't add its steps to, or a file it can't read or write. Nothing is written. |

### `ascribe agents rules`
@id {permalink=true}: cli-agents-rules

@summary
Prints your project's rules: the block `sync` writes into the `AGENTS.md` beside `ascribe.toml`, as it would write it now. It writes no file. The MCP server's `ascribe://instructions/<project>` resource is the same text.

@include: ../_generated/cli-agents-rules-options.md

| Code | Meaning |
|---|---|
| `0` | It printed the rules |
| `2` | It couldn't run: a usage error, no `ascribe.toml`, one with errors, or `git` can't say where the repository is |

### `ascribe agents index`
@id {permalink=true}: cli-agents-index
@summary: Writes a compact index of one build's docs, for the `AGENTS.md` of the product they're about: one line a page, with its title, its address, and its description.

Writes a compact index of one build's docs, for the `AGENTS.md` of the product they're about: one line a page, with its title, its address, and its description, grouped in sections as the build's `llms.txt` is. It's for your product's agents, where `sync` is for the agents that write your docs; [Index your docs for your product's agents](product-index.md) says when it's worth it.

It lists the pages the build offers, the ones in `llms.txt`: a page that's `unlisted` isn't in it. A page's address is its Markdown version's, when the build publishes the outputs for agents (on by default with a `[consumer] site`), or else its own. Its heading and summary are the title and description of the page at the base path; without one, they're the site's host, or, when there's no `site`, the project's `[project] name` or "Documentation", and a sentence saying what the addresses lead to. The index holds to 8 KB: past that, it leaves out descriptions, from the last page back, then pages, from the last back, and ends with a sentence saying how many it left out and where every page is.

With `--paths`, a page's address is its source file instead, as a path from the folder the index is read in, such as `docs/guides/setup.md`: for the agents of the repository the docs are in, where nothing is published.

Of a [versioned build](../versions/lines.md#for-agents), `--build site@3.4` names an older line, and without `--build` it's the current line's. When the build has more than one live line, the index's heading names the line, as that line's `llms.txt` does: `## Loom (Self-managed 3.4)`.

#### Writing it into a file

`--into` writes between markers as `sync` writes its block, so a second run replaces the first, and says whether the file changed. With `--dry-run`, it says what it would write and writes nothing; and like [every command that writes](../command/index.md#commands-that-write), it won't change a file git couldn't put back unless given `--force`. `--pages` writes each page's Markdown version as the build's `plain` output writes it, and doesn't go with `--paths`. A file in the `--pages` folder that isn't one of the index's pages, such as a page from an earlier run that the build no longer offers, is named, and left there.

@include: ../_generated/cli-agents-index-options.md

```sh
ascribe agents index --build site --into packages/sdk/AGENTS.md --pages packages/sdk/docs
```

| Code | Meaning |
|---|---|
| `0` | It printed the index, or wrote it |
| `2` | It couldn't run: no `ascribe.toml`, one with errors, more than one build and no `--build`, an unknown build, a file whose markers are damaged, a file or folder under the content root (so one of the project's pages), or a file it can't read or write. Nothing is written. |

With `--format json`, the document is as follows, and its [schema](../contracts/json-reports/agents.md#ascribe-agents-index) has every field:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/agents-index.json

### `ascribe agents skill`
@id {permalink=true}: cli-agents-skill

@summary
Prints a file of the Ascribe skill, the same for every project: its `SKILL.md`, or its directive reference, `references/directives.md`. It needs no project.

@include: ../_generated/cli-agents-skill-options.md

| Code | Meaning |
|---|---|
| `0` | It printed the file |
| `2` | A usage error, such as a file that isn't the skill's |
