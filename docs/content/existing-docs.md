---
type: how-to
title: Bring existing docs to Ascribe
description: "Start a project in a folder of Markdown you already have, and take it from `ascribe init` to a clean `ascribe check`."
permalink: existing-docs
---

Ascribe reads plain CommonMark, so a folder of Markdown is most of a project already. This guide starts a project around one, fixes what the first check finds, and commits it. Pages written for another tool, such as Docusaurus, Starlight, MkDocs, or Hugo, also need their callouts, heading ids, and components rewritten: [Coming from Docusaurus, Starlight, MkDocs, or Hugo](from-another-tool.md) maps each one to Ascribe.

The pages here are [`examples/existing-docs`]({repo}/tree/main/examples/existing-docs): four pages in `docs/`, some with frontmatter and some without, and one link written to the `.html` file the old site published.

## Before you start

- Install the command, as [Getting started](getting-started.md#install-the-command) does.
- Commit the pages first, so that `git diff` shows each change Ascribe makes.

## Start the project

In the folder that holds `docs/`:

```sh
ascribe init
```

When the pages are in another folder, name it, from the folder you run `init` in: `ascribe init --content-root guides`. When they're `README.md` files beside the code, the content root is the project's own folder, `.`: see [Pages beside the code](#pages-beside-the-code).

`init` writes `ascribe.toml`, counts the pages it found, and checks them:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/init-existing.txt

The `ascribe.toml` it writes for a folder of pages declares no page types. Every page is then of the one implicit type, `page`, and none of them has to say `type:` in its frontmatter. Each needs a `title`, and can have a `description`. A picture can take a `width`, as `{width=600}`:

@snippet: code:crates/ascribe-cli/tests/output/init-existing-ascribe.toml

In an empty folder, `init` declares the type `page` instead, which each page names; [`ascribe init`](command/init.md#cli-init) has both. `--templates`, which declares six types, is refused in a folder of pages, since each page would have to name one. Take the templates once the pages check clean, with [`ascribe templates eject`](templates/command.md#cli-templates-eject), then give each page `type:`, since the project declares types from then on.

### Pages beside the code
@id: pages-beside-the-code

When the docs are mostly `README.md` files beside the code they describe, perhaps with a `docs/` folder too, make the repository's root the content root:

```sh
ascribe init --content-root .
```

```toml
[project]
content-root = "."
exclude = ["build/", "**/fixtures/"]
```

Every `.md` file in the repository is then a page, in the folders it's in: `packages/app/README.md` is in the section `packages/app`. The content root leaves some folders out by itself: a folder whose name starts with `.`, such as `.git` and `.github`, a folder named `node_modules`, at any depth, and a folder that holds an `ascribe.toml` of its own. Leave out any other folder of Markdown that isn't docs, such as a build's output or test fixtures, with [`[project] exclude`](content-model/index.md#leaving-files-out).

The build's output, `.ascribe/build`, is inside the content root, which is allowed because the content root never reads a folder whose name starts with `.`. An `output-dir` that's inside the content root and in no such folder is an error ([`model-output-overlaps-content`](content-model/index.md#3-project)).

Two folders must be outside the content root, so a project whose content root is its own folder can't have them: [`memos/`](writing/memos.md), and the copies of a [source in another repository](examples/docs-repository.md), `sources/<name>/`. Nor can `init` take `--templates` there, since `templates/` would be read as pages: run `init` without it, then `ascribe templates eject --to .templates`, or add `"templates/"` to `exclude` and run `ascribe templates eject`.

### Give many pages a type

To give many pages a type at once, name the type, and the folder its pages are in, to [`ascribe check --fix`](checks/check.md#giving-every-page-a-type):

```sh
ascribe check docs/reference --fix --type reference
```

Each page under the folder that names no type gets `type: reference`, and a page that names one keeps it. Without a folder, it's every page in the project that names no type. Add `--dry-run` first to list the pages it would change.

## Fix what the check finds

@steps
1. Apply the safe fixes:

   ```sh
   ascribe check --fix --format concise
   ```

   A page with no `title` that opens with a level-1 heading takes the heading as its title: the fix writes it in the frontmatter, and takes the heading out of the page, since the site shows the title in its place. Here that's `index.md` and `alerts.md`. What's left is listed, one line each, as `--format concise` prints it; without it, the check shows each problem with its line and its help:

   @snippet {lang=text}: code:crates/ascribe-cli/tests/output/init-existing-fix.txt

   `--fix` makes only the changes that can't alter what a page says. It leaves the title for you to write when:

   - Something links to the opening heading, as `#configure-alerts`, since the link would lose its target. The editor offers the fix, for you to apply and then fix the link.
   - The heading has emphasis or a link, which no title holds, or code marks the page type's `title` doesn't read ([`inline = "code"`](content-model/index.md#53-code-in-a-field)). The problem says why it has no fix.
2. Give the other pages a title. `troubleshooting.md` opens with a paragraph, so it gets frontmatter:

   ```markdown
   ---
   title: When a page doesn't load
   ---
   ```

3. Fix the links. A link in Ascribe names the file it goes to, and each output writes its address, so `[Install Lantern](../install.html)` becomes `[Install Lantern](../install.md)`. `ascribe check --code link-target-missing` lists every link that names no file. A link to a file elsewhere in the repository that isn't a page yet, which the check reports as outside the project, can name it through a source instead, `[the notes](repo:notes/guide.md)`, which is checked and shown as the file's path: see [A file outside the content](writing/inline.md#a-file-outside-the-content). What the check doesn't find, such as a wiki link, `[[Install]]`, another tool's callouts, and heading ids, is in [Coming from Docusaurus, Starlight, MkDocs, or Hugo](from-another-tool.md).
4. Record the remaining advice in a baseline. Advice never fails the check: here it's the pages with no `description`, and one about `ascribe.addresses`, which step 5 explains and the baseline leaves out. To deal with the rest later, and have the check report only what's new, record it in `ascribe.baseline`:

   ```sh
   ascribe baseline write
   ```

   @snippet {lang=text}: code:crates/ascribe-cli/tests/output/init-existing-baseline.txt

   See [The baseline](checks/baseline.md) for what it baselines, and how it shrinks as you fix each.
5. Check again:

   ```sh
   ascribe check --format concise
   ```

   @snippet {lang=text}: code:crates/ascribe-cli/tests/output/init-existing-check.txt

   No errors are left. The one advice, [`addresses-base-unreadable`](checks/diagnostics/project-checks.md#ASC257) (ASC257), says the check compared nothing with `ascribe.addresses`: the [base](publishing/addresses-file.md#addresses-base) it compares with has the pages and no project, so it published no address to keep. The base is where your branch left `main`, or, working on `main`, its last commit. Its help is about CI, where a base can't be read; here nothing is wrong.

   The baseline doesn't cover it: `baseline write` doesn't compare the addresses, so it never sees this advice, and doesn't record it. The advice goes once the base has the project, as the next step shows.
6. Commit `ascribe.toml`, `ascribe.addresses`, `ascribe.baseline`, and the pages, and add `.ascribe/` to `.gitignore`. Committed on `main`, the base then has the project, and the check is clean:

   ```sh
   ascribe check --format concise
   ```

   @snippet {lang=text}: code:crates/ascribe-cli/tests/output/init-existing-committed.txt

   On a branch, the base is still where the branch left `main`, so the advice stays until the branch is merged, as it does in the pull request that brings the project in.

To check every pull request, see [Check in CI](checks/ci.md).

## See also

- [`ascribe init`](command/init.md#cli-init): what it writes, and its options.
- [`ascribe check`](checks/check.md): the check, its formats, and `--fix`.
- [Coming from Docusaurus, Starlight, MkDocs, or Hugo](from-another-tool.md): what to rewrite in pages written for Docusaurus, Starlight, MkDocs, or Hugo.
- [Frontmatter](writing/frontmatter.md): the keys every page can have.
- [The `ascribe.toml` reference](content-model/index.md): types, and the fields they share.
