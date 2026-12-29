---
type: reference
title: "`ascribe.addresses` and the address check"
description: "The format of `ascribe.addresses`, what `ascribe check` reports when it compares the addresses with the base, and the redirects and pages each build writes from the file."
---

`ascribe.addresses` records where each [address](../glossary.md#address) the docs published went. This page is its reference: the file's tables, what `ascribe check` reports when it compares the addresses with the base, and what each build writes from the file. [Keep the addresses you've published](redirects.md) is the task it's used in, and [`ascribe addresses`](addresses.md) has the commands that write it.

## `ascribe.addresses`

The file says where each address the docs published went. Ascribe writes it, each table sorted, one entry per line; you edit only a retired entry's reason:

```toml
# Where addresses the docs published went. Written by `ascribe rename`, the
# editor, `ascribe addresses`, and `ascribe check --fix`; edit only
# [retired]'s reasons.
version = 1

[moved]
"/docs/intro.html" = "getting-started.md"
"guides/install.md#install-with-npm" = "guides/install.md#install-npm"
"guides/keys.md" = "security/keys.md"
"go:agent-settings" = "go:settings"
"go:rotate-keys" = "security/keys.md#rotate-keys"

[retired]
"go:legacy-sync" = "The sync agent was removed in 4.0"
"reference/legacy-sync.md" = "The sync agent was removed in 4.0"
```

- **`[moved]`:** where each key's addresses lead now. A key is one of the [kinds of key](#kinds-of-key). A value is a page's path, and optionally `#` and a heading's id. For a `go:` key, it can instead be `go:` and another permalink's name, which makes the key an alias of it ([when a section moves or goes away](../permalinks/index.md#moving-aliasing-and-retiring)).
- **`[moved.<build>]`:** a build's own entries, as `[moved]`'s, apart from a permalink: only the builds declared with that name write them, each of a line's builds by its build's name. A build writes `[moved]`'s entries and its own table's, and no other build's. [`ascribe versions retire`](../versions/archive.md#retire-a-line) writes the addresses a retired line published there, `[moved.site]` for `site@3.4`, so a build that never published the line doesn't redirect them.
- **`[retired]`:** the addresses removed on purpose, each key as `[moved]`'s, with why. A reader who follows an old link gets [a page that says what was removed and why](#a-retired-addresss-page), answering 404; a retired permalink's address shows the reason.
- **`[former]`:** the routing settings the docs were published under before, each oldest first: `base-path`, `permalink-path`, and `agents`, each a list of values, and `builds`, a table from a build's old name to its new one. [`ascribe check --fix` writes it](routing-settings.md) when a setting changes.

Its format is in [SPEC §7.10]({repo}/blob/main/SPEC.md#710-the-addresses-file).

### Kinds of key

Each kind of key stands for the addresses a source was published at:

| Key | Example | Stands for |
|---|---|---|
| A page's path, from the content root | `"guides/keys.md"` | Every address the page was published at, its Markdown version's too |
| A file's path, `#`, and a heading's id | `"guides/install.md#install-with-npm"` | The heading, in the file its `@id` is written in: a fragment's heading once for every page that includes it |
| `go:` and a [permalink](../permalinks/index.md)'s name | `"go:rotate-keys"` | A permalink no heading or page declares any more |
| An address from the host's root, starting with `/` | `"/docs/intro.html"` | An address from before the project used Ascribe |

## What the check reports

With the file, `ascribe check` lists every address the base published, in each build, and every address the working tree publishes, and reports what the base had that nothing accounts for. A build's addresses are each page's, its Markdown version's, each heading's explicit `@id`, each [permalink](../permalinks/index.md)'s under the permalinks' path, and each `llms.txt` file's. An address is accounted for when:

- The working tree still publishes it.
- An entry of `[moved]`, or of the build's own table, leads it to a page a build publishes.
- `[retired]` has it.
- An availability mark takes its page out of one build while another build publishes it.

It reports:

- **[`address-lost`](../checks/diagnostics/project-files.md#ASC255)**, a warning: a page's address, or its Markdown version's, once for each page, listing its addresses and, when it isn't every build, the builds. Forward it with `ascribe addresses move`, or retire it with `ascribe addresses retire`.
- **[`anchor-lost`](../checks/diagnostics/project-files.md#ASC256)**, advice: a heading's explicit `@id` the base published on a page still published, which the page doesn't have now. A link to it lands at the top of the page, so it's advice for now. A generated id isn't kept: it changes with the heading's text.
- **[`addresses-build-gone`](../checks/diagnostics/project-files.md#ASC258)**, advice: a build the base has and `ascribe.toml` doesn't, whose addresses aren't compared. A line's build isn't reported once `[releases]` archives the line: it left on purpose, and [`ascribe versions retire`](../versions/archive.md#retire-a-line) records where its addresses go.

```console
$ git rm content/guides/teams/share-a-loom.md && ascribe check --base main --deny-warnings
[ASC255] Warning: guides/teams/share-a-loom.md was published at /docs/guides/teams/share-a-loom and /docs/guides/teams/share-a-loom.md, and nothing publishes them now
```

Each is reported at `ascribe.addresses`. The comparison runs when `ascribe check` checks the whole project, not for a page or a file named. The editor compares between checks, as [in the editor](redirects.md#in-the-editor) says. A change to `base-path`, `permalink-path`, `agents`, or a build's name is reported once, as [Change a routing setting](routing-settings.md) says.

## The file's checks

With the base read, `ascribe check` also checks that each entry of `ascribe.addresses` still does what it says. Each is reported at its entry:

| Diagnostic | Level | When |
|---|---|---|
| [`addresses-entry-not-a-page`](../checks/diagnostics/project-files.md#ASC265) | Error | A `[moved]` value isn't a page, or a heading on one, or a build that published the key doesn't publish it |
| [`addresses-entry-live`](../checks/diagnostics/project-files.md#ASC266) | Advice | The key's source is back, as after a page is restored; the fix removes the entry |
| [`addresses-entry-taken`](../checks/diagnostics/project-files.md#ASC267) | Error | Another page publishes an address the key had, so an old link lands on it |
| [`addresses-entry-unpublished`](../checks/diagnostics/project-files.md#ASC268) | Advice | The base never published the key, and its file doesn't have the entry, as moving a page made on the same branch leaves; the fix removes it |
| [`addresses-key-twice`](../checks/diagnostics/project-files.md#ASC269) | Error | A key is in the file twice, as a merge can leave, or in a build's table and in `[moved]` or `[retired]`; the file isn't used until one goes |
| [`addresses-chain`](../checks/diagnostics/project-files.md#ASC270) | Advice | A `[moved]` value is another entry's key; the build writes where the chain ends, and the fix forwards it there |
| [`addresses-anchor-collision`](../checks/diagnostics/project-files.md#ASC271) | Error | An id from a page that's gone is live on the page its page's addresses lead to, so a link to it lands there |
| [`addresses-file-deleted`](../checks/diagnostics/project-files.md#ASC272) | Error | `ascribe.addresses` is gone, and the base has it; read only when `--base` names the base, as CI does |
| [`addresses-soft-404`](../checks/diagnostics/project-files.md#ASC273) | Advice | Three addresses or more are forwarded to one index page or the home page |
| [`addresses-build-unknown`](../checks/diagnostics/project-files.md#ASC289) | Error | A build's table, `[moved.<build>]`, names a build `ascribe.toml` doesn't declare, so no build writes its redirects |

Retiring a page that entries lead to retires them with it, for the same reason, and moving a page takes the entries that lead to its headings with it. An entry of a build's table that led to the page keeps leading to it, so only that build shows its address as retired.

## The base
@id {permalink=true}: addresses-base

The base is what the docs published before: the merge base of the repository's default branch and `HEAD`, as a pull request shows its changes, or the revision `--base` names. `--base-exact` compares with that revision itself. It's read as [`ascribe diff`](../command/diff.md) reads it, so the checkout needs the history: in CI, `fetch-depth: 0`, as [Check pull requests in CI](../checks/ci.md#keep-the-addresses-youve-published) sets up.

The base can't be read when:

- The revision isn't there, as in a shallow clone.
- There's history but no default branch to compare with.
- `--base` names a base outside a repository.

Then the rest of the check runs, and [`addresses-base-unreadable`](../checks/diagnostics/project-checks.md#ASC257), a warning, says why, so a check that compared nothing never passes silently.

A base with no project, as a project's first pull request has, published nothing to keep, and that's advice. A project started on a branch of a repository that already has commits gets it too: the base is the default branch, which has no project yet, so the advice stays until the project reaches the default branch.

Before the first commit, with no `--base`, nothing can have been published. A project outside a git repository, or in one with no commit yet, compares nothing, and the check doesn't say so, so a project `ascribe init` just started there checks clean.

Docs that are read where they're written and never published have no addresses to keep: start them with [`ascribe init --local`](../command/init.md#cli-init), which writes no `ascribe.addresses`. With no file, the check compares nothing and has nothing to advise. A project that's published later runs `ascribe addresses init` then.

## What the build writes

Each build writes `_ascribe/redirects.json` in its site output, from `ascribe.addresses` alone:

- For each `[moved]` entry, and each of its own table's, a `301` from each address the key had, the page's and its Markdown version's, to where the value is now.
- For each `[former]` value, a `301` from each address under it to today's, as [Change a routing setting](routing-settings.md#what-the-build-forwards) says.
- For each `[retired]` entry, its addresses and the reason.

The base isn't read, so a redirect stays once the base has moved past the move. Its format is in the [output-layout contract](../contracts/output-layout/addresses.md#18-the-redirects).

```console
$ ascribe addresses list
site:
  /docs/guides/my-setup -> /docs/guides/setup (301, guides/my-setup.md)
  /docs/guides/my-setup.md -> /docs/guides/setup.md (301, guides/my-setup.md)
```

**On Netlify,** with `host = "netlify"` in `[consumer]`, each build writes Netlify's `_redirects` too, and `@ascribed/astro` places it at the root of the built site, ahead of a site's own `public/_redirects` ([the host's files](site.md#the-hosts-files)):

```text
/docs/guides/my-setup /docs/guides/setup 301
/docs/guides/my-setup.md /docs/guides/setup.md 301
```

The same file forwards each [permalink](../permalinks/index.md)'s address, as [below](#permalinks-on-netlify).

**On another host,** read `_ascribe/redirects.json` after the build and give each pair to the host's own configuration.

## A retired address's page

A reader who follows a link to a retired address gets a page that says what was there was removed, and why, with a link to the docs' home, answering 404, so search engines drop it. `@ascribed/astro` adds one for each address in `redirects.json`'s `gone`, marked `noindex`, in `_ascribe/gone/` under the build's base path, at the address from there, and the build's Netlify `_redirects` serves it at the old address:

```text
/docs/reference/legacy-sync /docs/_ascribe/gone/reference/legacy-sync 404
```

Another site generator reads `gone` from `_ascribe/redirects.json` and makes its own page for each.

## Permalinks on Netlify
@id: permalinks-on-netlify

With `host = "netlify"`, the `_redirects` the build writes forwards each permalink's address with a `301`, straight to its page and heading, so a fetcher that doesn't follow the forwarding page's refresh, as `curl` and most agents' tools don't, still lands there in one step. Netlify keeps the heading's anchor. The forwarding page stays, for a host without redirects:

```text
/docs/go/connect/ pm=:pm /docs/go/connect/ 200!
/docs/go/connect/ /docs/install-agent/#connect 301!
/docs/go/legacy-sync/ /docs/go/legacy-sync/ 410!
```

- **An address with a [dimension](../content-model/variation.md#dimensions)'s parameter,** such as `?pm=pnpm`, gets the forwarding page instead, whose script sets the reader's choice before it forwards: a line for each dimension, ahead of the `301`, since Netlify uses the first rule that matches.
- **A retired permalink's address** serves its page, which says why it was removed, with a `410`, which tells a fetcher it's gone on purpose.
- **`!`** forces each rule past the forwarding page at the address, which Netlify would serve otherwise.

The lines come after the moves and the retired addresses, and the [output-layout contract](../contracts/output-layout/host.md#19-the-hosts-files) has their format. On another host, read `_ascribe/permalinks.json` and write the same rules for it.

## See also

- [Keep the addresses you've published](redirects.md): turning it on, recording a move, and fixing a lost address.
- [`ascribe addresses`](addresses.md): each command's options and output.
- [The redirects](../contracts/output-layout/addresses.md#18-the-redirects), in the output-layout contract: the format of `_ascribe/redirects.json`.
