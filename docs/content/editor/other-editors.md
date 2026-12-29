---
type: how-to
title: Set up another editor
description: "Run the language server, `ascribe lsp`, in an editor other than VS Code: setups for Neovim and Helix, the project a server serves, and what it asks of the editor."
---

Every feature of the [VS Code extension](index.md) that isn't drawn on the screen comes from the language server, `ascribe lsp`, which runs the same checks as `ascribe check` for the editor's build; [The Problems panel](problems.md#the-problems-panel) says what only `ascribe check` reports. Any editor with a Language Server Protocol client can run it from a project installed with `@ascribed/cli`, and gets the problems, completion, hover, navigation, renaming, formatting, and fixes the extension has. The preview, the sidebar, and review are drawn by the extension, from requests of the server's own, which [The language server's protocol](lsp-protocol.md) lists for a client to send.

## `ascribe lsp`
@id {permalink=true}: cli-lsp
@summary: Runs the language server, speaking the Language Server Protocol over standard input and output. An editor starts it; you don't run it yourself.

Runs the language server, speaking the Language Server Protocol over standard input and output. An editor starts it; you don't run it yourself. It takes no options of its own, and refuses `--config` (exit code `2`): its project is the nearest `ascribe.toml` at or above the workspace folder the editor gives it, never one below, and `ascribe.toml`'s `[editor] build` says which build's page-level problems to report. Its logs go to standard error; the project it uses is sent to the editor as a log message when it starts. The options every command accepts are in the [command reference](../command/index.md#options-every-command-accepts).

## Set up your editor

An editor needs three things to run the server: the command, `npx ascribe lsp`; the files to send it, Markdown pages and `ascribe.toml`; and the project's root, the folder that holds `ascribe.toml`. `npx` runs the `@ascribed/cli` a project installs ([In a project, with npm](../install.md#npm)), looking for it from the folder the editor starts the server in and then in each parent. When the editor starts it somewhere else, or you put `ascribe` on your path instead ([On your path, without Node](../install.md#without-node)), write the binary's path, or `ascribe`, in place of `npx` and `ascribe`.

@steps
1. Install `@ascribed/cli` in the project, or put `ascribe` on your path ([Install Ascribe](../install.md)).
2. Add the server to your editor's configuration, as the setup for [Neovim](#neovim) or [Helix](#helix) below does.
3. Open a page of the project. The server's first log message names the project it uses ([The project a server serves](#the-project-a-server-serves)), and the page's problems appear as you type.

The server reads no settings of the editor's: it ignores `initializationOptions`, never asks for `workspace/configuration`, and doesn't follow `workspace/didChangeConfiguration`. What it checks and which build it reports come from `ascribe.toml`, its `[editor] build` above all, so every editor gets the same problems. The VS Code extension's [settings](settings.md) are the extension's own, and none of them reaches the server.

### Neovim

Neovim 0.11 and later configure a server with `vim.lsp.config`. In your `init.lua`:

```lua
vim.lsp.config("ascribe", {
  cmd = { "npx", "ascribe", "lsp" },
  filetypes = { "markdown", "toml" },
  root_markers = { "ascribe.toml" },
  workspace_required = true,
})
vim.lsp.enable("ascribe")
```

`root_markers` starts one server for each project, at the nearest `ascribe.toml` above the file. `workspace_required`, which Neovim reads from 0.11.1, starts none for a file outside every project. Without it, or in 0.11.0, such a file gets a server of its own with no project, which reports nothing.

### Helix

Helix configures servers in `languages.toml`, in its configuration folder or in a project's `.helix/` folder:

```toml
[language-server.ascribe]
command = "npx"
args = ["ascribe", "lsp"]

[[language]]
name = "markdown"
roots = ["ascribe.toml"]
language-servers = ["marksman", "ascribe"]

[[language]]
name = "toml"
roots = ["ascribe.toml"]
language-servers = ["taplo", "ascribe"]
```

A language's `language-servers` replaces the list Helix has for it, so name the other servers you use beside `ascribe`, as these keep `marksman` and `taplo`. `roots` makes the nearest `ascribe.toml` above the file the server's root. `hx --health markdown` says whether Helix finds the command.

### Zed

Zed runs a language server only from an extension: its settings can change how an extension's server starts, but can't add a server. Ascribe has no Zed extension, so there's no setup to copy for Zed yet.

## The project a server serves

A server serves one project, the one `ascribe lsp` finds, so a server started at the root of a repository whose projects are all in subfolders has no project. For a workspace with several projects, start one `ascribe lsp` per project, rooted at the folder that holds its `ascribe.toml`, and give each file to the server of the nearest `ascribe.toml` above it. Marking a project's root by its `ascribe.toml` does both, as each [setup above](other-editors.md#set-up-your-editor) does. The VS Code extension does the same, one server for each project in the workspace: see [Workspaces with several projects](settings.md#workspaces-with-several-projects).

When it starts, the server sends a `window/logMessage` at Info with its version and the project it uses: `ascribe-lsp <version>: using the project at <path>`, or, when it finds none, `ascribe-lsp <version>: no ascribe.toml at or above <folder>`. A server with no project reports nothing. If an `ascribe.toml` is then created in the workspace folder itself, the server loads it, when the editor supports watching files for the server.

When one project is nested in another's content root, the outer project's server leaves the nested project's files alone, open or not, so each file gets its problems from one server only. A nested project's `ascribe.toml` created or deleted while the server runs changes which files it checks, when the editor supports watching files for the server.

## What it asks of the editor

The code lens in a code file a page shows and the action that applies a page's safe fixes come from the server, so any editor that asks gets them. The server asks for lenses in its sources' files by registering them for those files (`client/registerCapability` for `textDocument/codeLens`), when the editor supports registering lenses; one that doesn't gets the lenses on `@include` in the pages it sends.

The lens on an `@include`, and on one memo, runs `ascribe.openFile`, the server's own command, which needs nothing of the editor: the server answers it by asking the editor to show the file (`window/showDocument`). Four commands are the editor's to run:

| Command | Carried by | Its arguments |
|---|---|---|
| `ascribe.showReferences` | The code lens in a code file a page shows | A file, a position in it, and the places, as VS Code's `editor.action.showReferences` takes them |
| `ascribe.showMemos` | A lens that counts several memos | The memos, to pick one from |
| `ascribe.selectRange` | The quick fix that writes a term's definition | A file, and the range to select in it after the edit; an editor that doesn't run it still gets the edit |
| `ascribe.copyCommand` | The quick fix **Copy the command** on `example-stale` and `example-unobserved` | The line of shell that observes the example's source again, to put on the clipboard; an editor that doesn't register it gets a quick fix that does nothing |

The action that applies a page's safe fixes has the kind `source.fixAll.ascribe`, which `editor.codeActionsOnSave` can name ([Apply the safe fixes](problems.md#apply-the-safe-fixes)).
