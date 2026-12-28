---
type: how-to
title: Change a routing setting
description: "Change `base-path`, `permalink-path`, `agents`, or a build's name without losing the addresses the docs published: record the old value in `ascribe.addresses`, and the build forwards every address it moved."
---

A routing setting is one that every address is made with: `base-path`, `permalink-path`, or `agents` in `[consumer]`, or a build's name. Changing one moves every address at once. With [`ascribe.addresses`](addresses-file.md), the check says so once, as `address-lost`'s settings message, naming the setting, its old and new values, and how many addresses it moved, in place of a warning for each page.

To change a routing setting:

@steps
1. Change the setting in `ascribe.toml`.
2. Check against the base: `ascribe check --base main`.
3. Record the old value with `ascribe check --fix`, which writes it in `[former]`. It's safe, since changing the setting is the decision, so the fix is applied for you.
4. Build, and the build [forwards every address the change moved](#what-the-build-forwards).

```console
$ ascribe check --base main
[ASC255] Warning: base-path changed from "/docs/" to "/handbook/", so 14 addresses moved, 5 of them permalinks
   │ Help: Record the settings change: `ascribe check --fix`
$ ascribe check --fix && ascribe build
```

```toml
[former]
base-path = ["/docs/"]
```

## What the build forwards

The build forwards every address under each former value to the same source's address today, from `ascribe.addresses` alone, so it keeps doing so once the base has moved past the change:

- **`base-path`:** each page's address, its Markdown version's, each `llms.txt` file's, and each permalink's while `permalink-path` is its default, `go/` under the base path. A `[moved]` entry's old addresses are forwarded under each former base path too.
- **`permalink-path`:** each permalink's address.
- **`agents`,** turned off: `agents = [true]` forwards each Markdown version to its page, and each `llms.txt` file to the page at the base path.
- **`builds`:** the build of the new name is compared with the base's build of the old one. A build is taken for renamed when the base's build is gone and a new build publishes more than half of its pages.

A second change composes with the first: under `base-path = ["/docs/", "/guide/"]`, an address under either forwards straight to today's, in one step. `trailing-slash` isn't kept: a host matches an address with or without its final `/`.

Some addresses are still a warning of their own, since no setting moved them:

- A page lost in the same change, as one deleted with it.
- A page whose build became an older line, under the line's folder. Its address and its Markdown version's are lost together, even when `agents` was turned off in the same change.

## Before the first deploy
@id: before-the-first-deploy

The check takes what the base has as published, deployed or not. So a project that changes `base-path` after its pages' first commit, as [setting up an Astro site](../astro/index.md#from-getting-started) can, is told its addresses moved, though no site ever served them, and under `--deny-warnings` the check fails.

Set the routing settings in `[consumer]` before the pages' first commit, and there's nothing to report. When a commit already has them, record the change all the same, with `ascribe check --fix`: the `[former]` value it writes only forwards addresses no one has, so it does no harm, and the check passes. Once the change is on the default branch, the base has the new value, so you can take the old one out of `[former]`, in a commit of its own, and the check still passes.

## See also

- [Keep the addresses you've published](redirects.md): turning on `ascribe.addresses`, and recording a page's move.
- [`ascribe.addresses` and the address check](addresses-file.md): the `[former]` table, and what the build writes.
