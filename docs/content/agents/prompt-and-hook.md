---
type: reference
title: "`ascribe agents prompt` and `hook`"
description: "Print a named prompt for an agent, what every prompt says, and check an agent's edits from its hook: options, output, and exit codes."
---

`ascribe agents prompt` prints the prompts an agent is given, and `ascribe agents hook` checks an agent's work while it runs. The rest of [`ascribe agents`](commands.md#cli-agents) writes the files agents read.

@include: ../_fragments/command-options.md

## `ascribe agents prompt`
@id {permalink=true}: cli-agents-prompt

@summary
Prints a named prompt for an agent, in the same form as [What a prompt says](#what-a-prompt-says) describes. The MCP server offers the same prompts, which some hosts show as slash commands.

@include: ../_generated/cli-agents-prompt-options.md

| Prompt | Arguments | What it asks |
|---|---|---|
| `new-page` | `type`, `title`, and `path` | Write a new page of that type: first, search for its subject with `ascribe search` and edit the page that covers it instead, when there is one; then where its file goes, the type's `guide` to read first, the type's template with the title set, or, for a type with no template, the frontmatter to start it with, and the type's fields |
| `fix` | `path` | Fix what `ascribe check` reports: the prompt `ascribe check --format prompt` writes when there are problems, else the loop of checking and fixing |
| `review` | `path` and `base` | Review what the branch does to its pages, as readers see them: the prompt [`ascribe diff --format prompt`](../command/diff.md#cli-diff) writes, or a line saying no page changed |

`type` is one of the project's own page types, as its `ascribe.toml` names them: a type the project doesn't have is refused, with the types it has: ``the content model has no page type `how-to`; its types are `page` ``.

`path` is a file or folder in the project, by default the current folder; `fix` reports on it.

### Where `new-page` puts the page

A page names its type in its frontmatter, so it can go in any folder of pages. Where the prompt says to put it depends on `path`:

- **A file in the content root**, from the current folder or from the content root: the page is that file.
- **A folder in the content root**: the page goes in it, named for the title slugged as a page's address is: `rotate-keys.md` for "Rotate keys".
- **No `path` in the content root**: the page goes where the request says, anywhere in the content root, and when the request doesn't say, in the content root itself, named for the title.

When a file is already where the page would go, the prompt names it and asks for another path, anywhere in the content root. A fragment's path is refused.

```shell
ascribe agents prompt new-page --arg type=how-to --arg title="Rotate keys"
```

With `--format json`, it writes the prompt's name and text, or with `--list` each prompt with its arguments, in the documents their [schemas](../contracts/json-reports/agents.md#ascribe-agents-prompt) describe.

| Code | Meaning |
|---|---|
| `0` | It printed the prompt, or with `--list`, the prompts |
| `2` | It couldn't: a prompt or an argument it doesn't know, a required argument missing, an unknown page type, a project it can't load, or, for `review`, a comparison `ascribe diff` can't make |

### What a prompt says

Every prompt has the same parts, in order:

1. **The task**, in one sentence: "Fix this problem in `docs/keys.md`.", "Address this review comment on `docs/guides/install.md`.", or "Review what this change does to `docs/guides/install.md`, as a reader of build `site` sees it."
2. **Where**: the file and lines, then a line saying which folder the prompt's paths and commands are from. When they apply, the project's folder from there (`Project: docs/`), the build the problems are from (`Build:`), the pages that show a fragment (`Shown on:`, at most 10, with the `ascribe refs` command that lists the rest), and a line saying to save the file first.
3. **What Ascribe knows**: for one problem, its code, message, the line's text, how to fix it, the values the content model allows when it's about one, and whether Ascribe has a fix ("a safe automatic fix", or "a fix to review"). For a file, each problem on one line, at most 20. For a project, how many problems each file has, at most 20 files. Each says which command lists the rest.
4. **Other people's text**, when there is any: a review's comments, fenced, under the sentence that says they're data.
5. **How to finish**: "Follow the project's rules in `AGENTS.md`", when the project's folder or the repository's root has one, and "When you're done, run `ascribe check …` and fix what it reports." The command checks what the prompt is about, with the `--code` options the prompt was narrowed to:
   - The file, for a file's problem: `ascribe check docs/keys.md`.
   - The project's folder, for `new-page`: `ascribe check docs`.
   - The whole project, for a project's problems: `ascribe check`.

   A prompt about problems another command found, such as `ascribe report links`, names that command instead. A prompt about a change ends with "Report what reads wrongly; don't edit." instead.

#### The folder its paths are from

Every path and command in a prompt is from one folder, which it names once: "Paths and commands here are from the repository's root." Which folder that is depends on what wrote the prompt:

- **The editor's prompts** are from the repository's root, where an agent usually starts.
- **The prompts a command writes**, `ascribe check --format prompt`, `ascribe diff --format prompt`, and `ascribe agents prompt`, are from the folder it was run in, or from the project's folder when that's inside it.
- **Run from a folder beside the project's**, they're from the repository's root.
- **Outside a repository**, they're from the project's folder.

A prompt is at most 5,000 characters, the most an agent's link takes. When it would be longer, what Ascribe knows is cut between parts, and the prompt says where to read the rest.

## `ascribe agents hook`
@id {permalink=true}: cli-agents-hook

@summary
Checks an agent's work as its hook runs it: after the agent writes a file, or before it finishes. It reads the hook's JSON input on standard input and answers in the agent's own format. See [Hooks](hooks.md) for the entries that run it.

@include: ../_generated/cli-agents-hook-options.md

### After an edit

It checks the Markdown files the tool wrote that are pages or fragments of a project, as `ascribe check <file> --editor-build` does, and tells the agent, in this order:

- Their errors, at most 10 lines in the concise form.
- The advice in them that has a safe fix, at most 10, each line followed by its fix's title, which says what to change and where.
- The build it checked.

It reports the advice the editor shows in the files, so the `nav-page-unplaced` in `ascribe.nav` that names the page too, which `ascribe check <file> --editor-build` leaves to a full check. Warnings and the other advice aren't reported. Neither is the advice [`ascribe.baseline`](../checks/baseline.md#for-agents) baselines: the answer says how many it left out, here and before the agent finishes. When `ascribe.baseline` can't be read, the edit's check leaves nothing out, and the answer says which line to fix.

It also tells the agent what a draft's template left to fill in, at most 10 lines, before the build it checked: [`template-placeholder-left`](../checks/diagnostics/content-checks.md#ASC195) and [`template-section-empty`](../checks/diagnostics/content-checks.md#ASC229), which have no fix, so the agent writes them while the page is its own. In a page that publishes, a placeholder left is an error, among the errors.

### Before the agent finishes

It checks every build of each project whose pages or `ascribe.toml` the working tree changes, as `git status` lists them for the whole repository. Outside a repository, it checks the project at or above the folder the agent works in. While there are errors, it keeps the agent working, with the counts, the first 10 errors, and the command to run. It does the same while a project can't be checked at all, with what `ascribe check` would say. It says nothing when the agent is already continuing because of a stop hook, so it asks at most once for each stop.

| Harness | After an edit | Before the agent finishes |
|---|---|---|
| `claude-code` | `PostToolUse`: `hookSpecificOutput.additionalContext` | `Stop`: `decision: "block"` with a `reason` |
| `codex` | `PostToolUse`: `hookSpecificOutput.additionalContext` | `Stop`: `decision: "block"` with a `reason` |
| `copilot` | `postToolUse`: `additionalContext` | `agentStop`: `decision: "block"` with a `reason` |

It never writes a project's file, so it makes no fix, even a safe one: the agent makes it, as the answer says. And it never stops an edit: the file is written by then. A check that takes longer than 2 seconds after an edit, or 20 before the agent finishes, is given up, and the agent goes on ([when the hook says nothing](../troubleshooting.md#hook-says-nothing)).

### The check server

The first hook in a project starts a check server in the background, the same `ascribe` binary, which keeps the project loaded so each later check takes milliseconds. It opens no port: the hook and the server pass requests and answers as files in a folder of your cache folder (`ASCRIBE_CACHE_DIR`, or `ascribe` in your user's cache folder).

It stops after 10 minutes with no request, or when the `ascribe` it was started from is replaced. On Windows it runs from a copy in that folder, so it never holds up installing or building a new `ascribe`. Set `ASCRIBE_HOOK_SERVER=off` to check in the hook's own process every time.

### Exit codes

| Code | Meaning |
|---|---|
| `0` | It ran, whatever it found, and also when a check ran out of time |
| `1` | Its input isn't JSON. Agents show this to you, not to the model. |
| `2` | A usage error: a harness or event it doesn't know |
