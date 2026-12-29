---
type: reference
title: "`ascribe lsp`"
description: "Run the language server an editor uses: what it takes, which project it serves, and where its logs go."
---

`ascribe lsp` runs the language server, which an editor starts. [Set up another editor](../editor/other-editors.md) is the task it's used in, and [The language server's protocol](../editor/lsp-protocol.md) lists the requests of its own a client can send.

## `ascribe lsp`
@id {permalink=true}: cli-lsp
@summary: Runs the language server, speaking the Language Server Protocol over standard input and output. An editor starts it; you don't run it yourself.

Runs the language server, speaking the Language Server Protocol over standard input and output. An editor starts it; you don't run it yourself. It takes no options of its own, and refuses `--config` (exit code `2`): its project is the nearest `ascribe.toml` at or above the workspace folder the editor gives it, never one below, and `ascribe.toml`'s `[editor] build` says which build's page-level problems to report. Its logs go to standard error; the project it uses is sent to the editor as a log message when it starts. The options every command accepts are in the [command reference](index.md#options-every-command-accepts).
