---
type: reference
title: "`ascribe mcp`"
description: "The MCP server's tools and the command each runs, its resources and prompts, and the protocol it speaks."
---

`ascribe mcp` serves a project's answers to an agent over the Model Context Protocol. [Set up the MCP server](mcp.md) is the task it's used in: adding it to your agent's host.

@include: ../_fragments/command-options.md

## `ascribe mcp`
@id {permalink=true}: cli-mcp
@summary: Runs an MCP server over standard input and output, for an agent that has no shell: the commands that answer questions as tools, the project's rules as resources, and the named prompts.

Runs an MCP server, speaking the [Model Context Protocol](https://modelcontextprotocol.io) over standard input and output, for an agent that has no shell, or a host that approves tools one by one. An agent's host starts it; you don't run it yourself. It offers the commands that answer questions as tools, each directive's syntax and each project's content model and rules as resources, and the named prompts of [`ascribe agents prompt`](prompt-and-hook.md#cli-agents-prompt).

### Tools

Each tool is named for its command, and runs it:

| Tool | The command it runs |
|---|---|
| `ascribe_check` | `ascribe check`, on `paths`, or on unsaved `text` as the file `path` names, narrowed to the diagnostics in `code` (`--code`) when it's given. It leaves out what [`ascribe.baseline`](../checks/baseline.md#for-agents) baselines, and counts it, as the command does. `response_format` is `concise` (the default, `--format concise`) or `detailed` (`--format json`). |
| `ascribe_explain` | `ascribe explain` |
| `ascribe_model` | `ascribe model` |
| `ascribe_outline` | `ascribe outline`, and with no `page` the whole project's outline, with `project` to find the project; a folder as `page` and `depth` cut it down |
| `ascribe_link` | `ascribe link`, which answers a link to an API's operation with the operation |
| `ascribe_refs` | `ascribe refs`, with `response_format` as for `ascribe_check` |
| `ascribe_search` | `ascribe search`, with `response_format` as for `ascribe_check`, and `project` to find the project when no `paths` are given |
| `ascribe_resolve` | `ascribe resolve`, and its `go:<name>`, with the arguments below |
| `ascribe_fmt` | `ascribe fmt --check --format json`: the edits, and nothing written |
| `ascribe_diff` | `ascribe diff --format json --pages-only`, or with `blocks` each changed block too |
| `ascribe_rename` | `ascribe rename --format json`, with `target` and `new`, and `project` to find the project for a target that isn't a path: each changed file's whole `text`, the page that `moved`, and the entries `recorded` in `ascribe.addresses`, with `written` false and nothing written or moved |
| `ascribe_addresses_move` | `ascribe addresses move --format json`, with `old` and `new`, or `from_git` with `base` and `base_exact`: the `edits` that record the move in `ascribe.addresses`, and nothing written |
| `ascribe_addresses_retire` | `ascribe addresses retire --format json`, with `old` and `reason`: the `edits` that retire it, and nothing written |

`ascribe_fmt` and `ascribe_diff` were once `ascribe_format` and `ascribe_changes`: the old names are listed after the tools and still call them, so a host or an agent's settings that name them keep working until you change them.

#### What a tool returns

A tool's result is what its command writes, as its text and as `structuredContent`, so an agent with a shell does as well with the commands:

- **The command's JSON**, for most tools.
- **The concise text**, for the tools that take `response_format`: `ascribe_check`, `ascribe_refs`, and `ascribe_search`. With the default, `concise`, the result is one line each, and `structuredContent` is that text as `{"concise": "…"}`. With `"detailed"`, it's the JSON.

No tool gives an output schema, which would make the tool list a host sends the model in every session about four times as long: each tool's description names the [JSON report contract](../contracts/json-reports.md), which has its command's schema.

#### `ascribe_resolve`

`ascribe_resolve` takes:

- **`page`**: a page's path, which finds its own project; with `project` as well, it's an error that gives the call to make without it. A page's path with `#<id>` after it reads that heading's section alone. Or a permalink, `go:<name>`, with `project` to find the project.
- **`emit`**: its `--emit`, `plain` (the default) or `site`, to read the page [as the site output gives it](../command/site-output.md). It isn't for `go:<name>`, and `site` isn't for a section.
- **`links`**: its `--links`, `site` (the default) or `path`, to write a link to a page as its path from the content root, which `page` takes back as it is.

#### Read-only

Every tool is read-only: `ascribe_rename` gives the files' text and the move for the agent to make, and `ascribe_addresses_move` and `ascribe_addresses_retire` the edit to apply, and none writes a file or starts a program the project names, and each is marked read-only, idempotent, and closed-world. So `ascribe_check`, and the `fix` prompt, never run Vale, even with `in-check = true` in `[checks.vale]`: they report one `prose-not-checked` advice instead, and `ascribe check --vale` in a shell, which your host asks you about, checks the prose.

### Resources and prompts

The resources are:

- `ascribe://directives`: each built-in directive's syntax (`ascribe agents skill references/directives.md`).
- `ascribe://model/<project>`: what a project's content model allows (`ascribe model <project>`).
- `ascribe://instructions/<project>`: its rules (`ascribe agents rules <project>`).

`<project>` is a file or folder in it, from the folder the server runs in.

The prompts are `new-page`, `fix`, and `review`, as [`ascribe agents prompt`](prompt-and-hook.md#cli-agents-prompt) prints them. Many hosts show them as slash commands.

### Projects and files

Paths are from the folder the server runs in, and each call finds the nearest `ascribe.toml` at or above its paths, so one server serves every project in a repository. A project is loaded once and kept, with each build's pages as `ascribe_search` reads them once a search asks for the build, so a second search only scans. Before each call, the server lists the project's files again, with their names, sizes, and modification times, and reads again only the files that changed, a new or deleted file included.

It loads the whole project again only when a project nested in its content root appears or goes, a local source's folder does, or `ascribe.toml` moves the content root. A call with bad arguments, or a path in no project, is a result marked as an error, with a sentence on what to call instead.

### Protocol

The server speaks the protocol's 2026-07-28 revision, which has no handshake, and answers `initialize` for a client on 2025-11-25 or 2025-06-18. It takes no options, and refuses `--config` (exit code `2`). Its logs go to standard error; it exits with `0` when standard input ends.
