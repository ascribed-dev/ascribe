---
type: concept
title: When the OpenAPI spec changes
description: "How `ascribe check` offers the operation a renamed `operationId` became, from the spec at the base, and how `ascribe diff` lists the pages a spec edit changed."
---

A spec generated from code changes whenever the code does, and the guides that link to it don't change with it. So Ascribe reads the spec as it was at the base `ascribe diff` compares with, as well as the spec as it is now, for two things: to say what a renamed id became, and to list the pages a spec edit changed.

## A renamed id

A generator or a change to the code can rename an `operationId`, which breaks every link to it. Spelling alone would offer the wrong operation: when `createWidget` becomes `widgets_create`, the closest id by spelling can be `getWidget`. So `ascribe check` reads the spec as it was at the base `ascribe diff` compares with, the merge base of `HEAD` and the default branch, or `--base`. When the missing id named an operation there, the operation the spec now has at that method and path is offered first, as a safe fix:

```text
`api/openapi.yaml` has no operation `createWidget`; `createWidget` is now `widgets_create` (POST /widgets)
```

`ascribe check --fix` applies it, and `ascribe link`, and the MCP server's `ascribe_link`, answer with it first. The base is only read when a link names an operation the spec doesn't have.

It's safe only when exactly one operation is at that method and path, with an id that's new there. When the path moved too, nothing is there, or there's no history to read, as in a shallow clone, the closest ids are offered as for any missing one, and nothing more is reported. The editor does the same: see [Fix a link to a renamed operation](editor.md#fix-a-link-to-a-renamed-operation).

## The pages a spec edit changes

A spec edit can change published pages: an [`@operation`](operation.md) shows the operation's method, path, summary, and deprecation, and a link writes its address. [`ascribe diff`](../command/diff.md#cli-diff) reads the spec at the base too, and lists each page whose output changed through it, naming the operation as the page names it: `guides/api.md: 1 changed (through api/openapi.yaml#createWidget)`. Its JSON, its agent prompt, and review in the editor and the site name it the same way. A change no page shows, such as to a schema or a description, lists nothing.
