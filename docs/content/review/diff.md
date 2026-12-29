---
type: reference
title: "`ascribe diff`"
description: "Compare a project's output with another revision, as readers will see it: options, output, the HTML preview, and the agent prompt."
---

`ascribe diff` compares a project with another revision of itself: what changed on each page, as readers see it. [The diff JSON](diff-json.md) has the document it writes with `--format json`, and [`ascribe drift`](../examples/drift-command.md), which lists the pages whose code examples changed while their words didn't, finds its base the same way.

@include: ../_fragments/command-options.md

## `ascribe diff`
@id {permalink=true}: cli-diff
@summary: Shows what changed between a git revision and the working tree, as readers will see it: which pages of each build changed, and which blocks on them were added, removed, changed, or moved.

Shows what changed between a git revision and the working tree, as readers will see it: which pages of each [build](../glossary.md#build) changed, and which blocks on them were added, removed, changed, or moved. It compares **resolved pages**, not files, so a page whose own file didn't change but whose included fragment, [phrase](../glossary.md#phrase), or build settings did is listed, with what its change comes from. A change that doesn't reach the page (`ascribe fmt`, rewrapped lines) isn't.

@include: ../_generated/cli-diff-options.md

The argument is a page, not a revision as in `git diff main`: the revision goes in `--base`. When the argument isn't a file of the project but is a revision git knows, the error says which `--base` compares with it: `ascribe diff main` names `--base main`. [`ascribe drift`](../examples/drift-command.md#cli-drift), which takes no argument, says the same of a revision given as one.

The other side is the working tree: the files on disk, committed or not, as `ascribe build` would read them now. Unsaved editor changes aren't included. The base is read from git, `ascribe.toml` included, so a change to the content model is compared too; if the project didn't exist at the base, every page is added.

The text output lists each build's changed pages with counts, and where a change comes from when it isn't only the page's own file. A page that changed the same way in every build that publishes it is said once, first, "in every build" (or "in every build that publishes it", when some don't), and each build lists its other pages:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/diff.txt

A page that moved is listed once, where it is now, when git sees its file renamed (as `git mv` makes it, or a move `git add` has staged) or when [`ascribe.addresses`](../publishing/redirects.md) records the move. It says what it moved from, and what changed on it besides the move, or that nothing did. A page whose link changed only because the page it leads to moved says so; when its own file changed too, the move isn't named again, since the moved page is listed itself:

```text
site: 2 pages changed
  guides/install.md: 1 changed (a link changed because guides/configure.md moved)
  guides/setup.md: moved from guides/configure.md, no change to the page
```

The [lines](../versions/lines.md) of a versioned build are listed together, under the build's name, and a page they share once, with the lines it changed in:

```text
site: 2 pages changed
  install.md: 1 changed, in every line
  upgrade.md: 1 changed, only in 3.4
```

`--build` names one line: the build's own name is its current line, so `--build site` compares only that line, and an older line is named with its number, `--build site@3.4`. Repeat it for several, `--build site --build site@3.4`, or leave it out to compare every line.

Name a page to see its changes: every changed block, as it was (`-`) and as it is (`+`), with where it's written. In changed prose, the words removed are marked `[-like this-]` and the words added `{+like this+}`, as `git diff --word-diff` marks them; a block that isn't prose, such as a code block, shows its lines on both sides, and a moved block shows its lines once. A list item's lines are shown without its marker, so the marker isn't read as a second `-` or `+`.

A build the page didn't change in says so. Name a fragment, or another file pages take text from, to see the pages that changed through it. `--format json` and `--format html` are narrowed the same way, with the same shape and fewer pages, and `--exit-code` exits with `1` only when what's shown changed. A PAGE that isn't a file of the project, at the base or now, is a usage error.

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/diff-page.txt

Pages with errors are compared as they are. When `ascribe check` would find errors for the builds compared, `ascribe diff` says so on standard error, as review does in every place ([When the project has errors](how-it-works.md#when-the-project-has-errors) says why):

```text
warning: the working tree has 3 errors; `ascribe check` lists them
```

### Exit codes
@id: diff-exit-codes

| Code | Meaning |
|---|---|
| `0` | Compared, whether or not anything changed, and whether or not the working tree has errors |
| `1` | With `--exit-code`: something changed |
| `2` | It couldn't run: a usage error, an unknown build, not a git repository, an unknown revision, no merge base (a shallow clone, or unrelated histories), `git` not found, or a project that doesn't load at the base or in the working tree. The reason goes to standard error ([no merge base](../troubleshooting.md#no-merge-base)). |

### The HTML preview
@id: the-html-report

`--format html` writes one HTML file to standard output, with everything in it: its styles and script, the element library, and every image a changed page uses, up to 1 MB each (a larger one shows as a placeholder naming its file). It makes no network requests, so it opens from a CI artifact, an email, or a disk with nothing else:

```sh
ascribe diff --format html > review.html
```

@intended {check=code-path-missing}: An example of a fragment in a reader's project, not one of these docs.
It lists the changed pages of each build. A page that changed only through something it uses is marked with it ("via `_fragments/prereqs.md`"), and a page that moved with where it moved from, its "As it was" rendered from there. With more than one build changed, a picker switches between them. Each page is rendered as it is now, the way the editor's page preview renders it, without the site's layout, with review's [marks](how-it-works.md#the-marks):

![The HTML preview in a browser, with the list of changed pages above a page whose changed, added, removed, and moved paragraphs are marked.](../images/html-report-light.png){scheme=light}
![The HTML preview in a browser, with the list of changed pages above a page whose changed, added, removed, and moved paragraphs are marked.](../images/html-report-dark.png){scheme=dark}

Above each page are its file and route, its count of changes, **Show**, which switches between **Changes**, **As it will be**, and **As it was**, and arrows to the previous and next change.

Hovering over a block shows the source file and line it came from (`guides/install.md:12`).

The lines of a versioned build are one build in the list: a changed page is listed once, with "in every line" or the lines it changed in, and a **Line** switch shows it as each line publishes it.

**Copy prompt** copies the page's [agent prompt](#the-agent-prompt), the one `ascribe diff --format prompt <page>` writes, to paste into your agent. The preview has no link that opens an agent: a file opened from a disk or a CI artifact can't tell which editor you use, so it only copies.

The preview renders at most 300 changed pages; the rest are listed by name, and the preview says so at the top. Each rendered page and image is stored once, however many builds or pages share it. [Attach the HTML preview to every pull request](ci-report.md) has a GitHub Actions job that uploads it.

### The agent prompt

`--format prompt` writes a prompt that asks your agent to review the change as readers will see it, in the [agent prompt format](../agents/prompt-and-hook.md#what-a-prompt-says), and writes nothing when nothing changed. Without a PAGE, it's about every changed page, grouped by build when more than one changed. With a PAGE, it's about that page in the first build it changed in, listing each change with its source lines. For a fragment, or any other file pages changed through, it's about the pages that show it, and asks the agent to check that the new text fits each. A PAGE that isn't a file of the project, at the base or now, is a usage error.

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/diff-prompt.txt

The prompt asks for a report, not edits: a review reads the change, and its writer decides what to do. Its paths and commands (`ascribe resolve`, `git diff`, `ascribe diff`) are written from the folder `ascribe diff` was run in, which it names once, with the base, the build, and `--config` as this run had them. The HTML preview's **Copy prompt** gives the same prompt, and the editor's **Prompt agent** gives it from the repository's root.

### JSON

`--format json` writes one JSON document to standard output, with the same pages and changes as the text. [The diff JSON](diff-json.md) has its fields, where each block is written, and how blocks are matched.

### What it runs

`ascribe diff` needs `git` on the path, and nothing else: no network and no GitHub account. It runs `git` so that the repository can't make it run a command of its own: with no file system monitor, and taking a bare repository only when one is named. A folder in the project shaped like one is never taken, and `git` says it can't use the repository. `ascribe drift` runs `git` the same way.
