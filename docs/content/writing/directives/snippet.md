---
type: reference
title: "`@snippet`"
description: "Taking a code example from a file outside the content, or one region of it: its address, its attributes, and what happens when the file isn't found."
---

`@snippet` takes a code example from a file outside the content, and puts it in the page as a fenced code block. There's no copy: Ascribe reads the file whenever it checks, builds, or diffs, so changing the file changes every page that uses it.

```markdown
@snippet: code:examples/quill/ascribe.toml#dimensions
@snippet {lang=shell, title="Install"}: code:scripts/install.sh
```

- **The address** is `<source>:<path>`, optionally followed by `#<region>`. `<source>` is a [source](../../glossary.md#source) declared in `ascribe.toml` ([`[sources.<name>]`](../../content-model/sources.md#20-sourcesname)), and `<path>` is the file's path relative to the source's folder (for a [source in another repository](../../content-model/sources.md#a-source-in-another-repository), its path in that repository), with `/` on every platform. There's no relative form: an address doesn't depend on where the page is.
- The file must exist with exactly that name, the source's `include` and `ignore` must take it in, and it must be text. A symbolic link is followed, but only to a file in the source's folder that `include` and `ignore` take in.
- **When the file isn't found,** the message says why, and when `ascribe check` can tell which file was meant, it offers that address:
  - The path is relative to the source's folder, so it doesn't repeat it: with `path = "src"`, `src/config.js` is `code:config.js`.
  - A file the source's patterns leave out needs a pattern in `include` that matches it, or to come out of `ignore`.
  - A symbolic link that leads out of the source is named by the file it leads to, through a source that includes it.
  - A file of a source in another repository is copied by `ascribe sources fetch`. When it isn't in the repository at the pinned commit, because it was moved or deleted there, name it where it is now, or change the code and move the pin with `ascribe sources update`.
- Without `#<region>`, the snippet is the whole file.
- **Attributes:**
  - `lang` sets the code block's language. Without it, the language is the file's extension (`toml` for `ascribe.toml`), or, for a file known by its name, the language of its name (`dockerfile` for `Dockerfile`, `makefile` for `Makefile`).
  - `title` gives the code block a title.
  - `phrases=true` substitutes phrases in the code, as in a fence that opts in ([phrases](../inline.md#phrases)).
- It's a block, allowed wherever a code block is: in a list item, a note, or a variant's arm. A following-block directive directly above it applies to it: `@note`, `@details`, `@available`, `@intended`, `@memo`, or a widget.

A region is marked in the code with [Bluehawk](https://github.com/mongodb-university/Bluehawk)'s tags in comments, `:snippet-start: <name>` and `:snippet-end:`: [mark a region in the code](../../examples/snippets.md#2-mark-a-region-in-the-code) has the tags and the comments they're read in.

Every problem is reported at the `@snippet` line ([source files](../../checks/diagnostics/directives.md), in the diagnostics reference).

In VS Code, a code file says which pages show it: see [code files a page shows](../../editor/writing.md#code-files-a-page-shows).

Specification: [§4.8]({repo}/blob/main/SPEC.md#48-snippet).
