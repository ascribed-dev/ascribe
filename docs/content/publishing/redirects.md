---
type: how-to
title: Keep the addresses you've published
description: "Record where a page went when it moves or goes, so a link to its old address still leads somewhere: turn on `ascribe.addresses`, record each move, check pull requests, and fix a lost address."
permalink: redirects
---

A link to a page outlives the page's place in the docs: a bookmark, a search result, a product's help menu, an answer on a forum. Rename a folder or merge two pages, and every one of those links stops working unless someone decided where it should lead. `ascribe.addresses` is where that decision is written. With it, a move records itself, `ascribe check` reports an [address](../glossary.md#address) the docs published that nothing accounts for, and the build writes the redirects the host needs.

To keep the addresses you've published:

@steps
1. [Turn it on](#turn-it-on): commit `ascribe.addresses` beside `ascribe.toml`.
2. Move a page with `ascribe rename` or in the editor, which records the move ([What a move records](#what-a-move-records)). After a `git mv`, record it with [`ascribe addresses move`](addresses.md#cli-addresses-move).
3. Check each pull request against its base, in CI as [Check pull requests in CI](../checks/ci.md#keep-the-addresses-youve-published) does, and [fix each lost address](#fix-a-lost-address) the check reports.
4. Give your host the redirects each build writes ([What the build writes](addresses-file.md#what-the-build-writes)).

To change `base-path`, `permalink-path`, `agents`, or a build's name, which moves every address at once, see [Change a routing setting](routing-settings.md).

## Turn it on

A project [`ascribe init`](../command/init.md#cli-init) started has it already, unless it was started with `--local` for docs that are never published: init writes `ascribe.addresses` beside `ascribe.toml`, so commit it with the docs, and its addresses are kept from the first commit.

A project started before that, or without `init`, makes the file beside `ascribe.toml`, and commits it with the docs:

```console
$ ascribe addresses init
Wrote ascribe.addresses. Moves are recorded from now on.
```

A project without the file records nothing, and the check compares nothing, so deleting it is the decision to stop keeping the addresses. To stop on purpose, delete the file in a pull request of its own, whose check compares with its own head, `ascribe check --base HEAD`.

The editor offers it too. After you move a page of a project without the file, in the Explorer or in Pages, VS Code asks once for the project whether to **Keep the addresses you've published**. Choose it, and the extension runs `ascribe addresses init`, then `ascribe addresses move` for each page that moved, so the move that prompted it is recorded. Dismissed, it isn't asked again for the project.

## What a move records

`ascribe rename`, and moving a page in the editor, record the move in the same change as the links they update:

```console
$ ascribe rename content/guides/my-setup.md content/guides/setup.md
moved content/guides/my-setup.md to content/guides/setup.md
recorded the move in ascribe.addresses
```

```toml
[moved]
"guides/my-setup.md" = "guides/setup.md"
```

Moving a page back to where an entry says it was removes the entry. A page moved another way, as with `git mv`, is recorded with [`ascribe addresses move`](addresses.md#cli-addresses-move), and a page removed on purpose with [`ascribe addresses retire`](addresses.md#cli-addresses-retire).

## Fix a lost address

Each lost address has a fix, an edit to `ascribe.addresses`, offered by the check, by `ascribe check --fix` where it's safe, and as quick fixes on the problem in the editor:

- **Record git's renames,** when git sees the page renamed, as `git mv` leaves it: the move is recorded as `ascribe addresses move --from-git` records it. It's safe, since git's rename is the decision, so `ascribe check --fix` applies it.
- **Forward it to…** the page most like it, by its headings and words as the base had them, and the next two most like it: `ascribe addresses move <old> <new>`. For a heading's id, the same id on another page. It's a choice, so it's never applied for you.
- **Retire it, and write why:** the entry, with a placeholder for its reason, which is reported until you replace it.

```console
$ git mv content/guides/setup.md content/start/setup.md && git rm -q content/reference/options.md
$ ascribe check --base main
[ASC255] Warning: guides/setup.md was published at /docs/guides/setup and /docs/guides/setup.md, and nothing publishes them now
   │ Help: git sees it renamed to start/setup.md: record git's renames, as `ascribe addresses move --from-git` does
[ASC255] Warning: reference/options.md was published at /docs/reference/options and /docs/reference/options.md, and nothing publishes them now
   │ Help: Forward it to the page most like it, guides/configure.md: `ascribe addresses move reference/options.md guides/configure.md`
$ ascribe addresses move --from-git
Recorded 1 move git sees: guides/setup.md → start/setup.md.
```

`--format json` lists every fix of each problem, with its edits.

## In the editor

The language server compares the addresses with the base's between checks, not as you type in a page. It compares:

- When the project loads.
- After a save.
- After a change on disk, as a page deleted in the Explorer or a `git checkout` makes.
- As you edit `ascribe.addresses`.

Delete a page, and within seconds its lost addresses are in the Problems panel at `ascribe.addresses`, as [Check Every Build](../editor/problems.md#the-problems-panel) would put them, with their quick fixes, and the Project view's Health counts them under [Against the base](../editor/project-view.md#addresses-lost). Check Every Build replaces them with its own when it runs.

The server keeps the base's addresses for each base commit and version of Ascribe, so a comparison after the first doesn't read the base again.

Moving a page in the editor puts its entry in the same edit as the links it updates, unsaved in `ascribe.addresses` until you save: an entry you haven't saved counts, and **Undo** before you save takes back the move and its entry together. A page moved back after its entry is saved, as `git mv` would, leaves the entry, which [`addresses-entry-live`](../checks/diagnostics/project-files.md#ASC266) reports. On a page that old addresses lead to, This page's About lists each under [Also answers at](../editor/this-page.md#old-addresses).

## See also

- [`ascribe.addresses` and the address check](addresses-file.md): the file's format, what the check reports, the base, and what the build writes.
- [`ascribe addresses`](addresses.md): each command's options and output.
- [Change a routing setting](routing-settings.md): change `base-path`, `permalink-path`, `agents`, or a build's name and keep every address.
