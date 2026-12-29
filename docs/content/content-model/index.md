---
type: reference
title: "`ascribe.toml` reference"
description: "The content model: what pages are and hold, how content varies, where pages are published, what they draw from, and the checks."
permalink: content-model
---

`ascribe.toml` is a project's content model: its schema (SPEC §7). It sits at the project root and declares the page types and their frontmatter, the dimensions content varies along, phrases, the glossary, project widgets, how the site output fits Astro, and the builds. The editor, `ascribe check`, and `ascribe build` all read it, so they can't disagree about what's valid.

A file containing only `spec = "0.1"` is valid; every section has a default ([§24](checks.md#24-defaults-what-an-absent-section-means)). Example files:

- [`examples/content-models/minimal.toml`]({repo}/blob/main/examples/content-models/minimal.toml): the smallest valid model.
- [`examples/quill/ascribe.toml`]({repo}/blob/main/examples/quill/ascribe.toml): a small, complete project.
- [`examples/content-models/full.toml`]({repo}/blob/main/examples/content-models/full.toml): every section and key.

Every problem Ascribe finds in `ascribe.toml` is in the diagnostics reference, on [Diagnostics: the content model](../checks/diagnostics/content-model.md) and [Diagnostics: the content model's builds and site](../checks/diagnostics/content-model-builds.md), with its fix. References to "SPEC" are to the [Ascribe specification]({repo}/blob/main/SPEC.md). The exact rules, stated for someone building a tool that reads the file, are in the [`ascribe.toml` format contract](../contracts/content-model.md), with the same section numbers and key tables.

In VS Code, [Project Settings](../editor/settings.md#project-settings) shows a project's settings beside its `ascribe.toml`, each with its value, its default, and its line, and changes a value the file sets in place.

## Contents

The sections are grouped by what they're for, a page each.

The project, on this page:

1. [Conventions](index.md#1-conventions)
2. [Top level: `spec`](index.md#2-top-level-spec), and [taking from another project](index.md#21-taking-from-another-project)
3. [`[project]`](index.md#3-project)

[What pages are](types.md):

4. [`[types.<name>]` and `[fragments]`](types.md#4-typesname-and-fragments)
5. [Field and attribute types](types.md#5-field-and-attribute-types)

[What pages hold](content.md):

6. [`[notes.<type>]`](content.md#6-notestype)
7. [`[phrases]`](content.md#phrases)
8. [`[glossary]`](content.md#8-glossary)
9. [`[images]`](content.md#images)
10. [`[widgets.<name>]`](content.md#10-widgetsname)

[How content varies](variation.md):

11. [`[dimensions.<name>]`](variation.md#dimensions)
12. [`[versions]`](variation.md#12-versions), and [`[releases.<target>]`](variation.md#121-releasestarget)
13. [`[lifecycle.<state>]`](variation.md#13-lifecyclestate)
14. [`[features.<key>]`](variation.md#14-featureskey)

[Where pages are published](output.md):

15. [`[consumer]`](output.md#consumer)
16. [`[builds.<name>]`](output.md#16-buildsname)
17. [`[listing]`](output.md#17-listing)
18. [`[crawlers]`](output.md#18-crawlers), and [`[search]`](output.md#181-search)
19. [`[permalinks]`](output.md#19-permalinks)

[What pages draw from](sources.md):

20. [`[sources.<name>]`](sources.md#20-sourcesname)
21. [`[apis.<name>]`](sources.md#21-apisname)

[Checks and the editor](checks.md):

22. [`[checks]`](checks.md#22-checks)
23. [`[editor]`](checks.md#23-editor)
24. [Defaults: what an absent section means](checks.md#24-defaults-what-an-absent-section-means)
25. [Validation](checks.md#25-validation)

---

## 1. Conventions

@include: ../_fragments/content-model/conventions.md

---

## 2. Top level: `spec`

@include: ../_fragments/content-model/spec.md

### 2.1 Taking from another project

Two projects beside each other, such as a product's docs and its landing site, often share facts: the releases, the site's address, a phrase or two. One of them writes each, and the other takes it with `[from]`, so it's written once, and a change to it reaches both. Ascribe's own landing site takes its releases, its address, and the source of its examples from the docs' `ascribe.toml`.

@include: ../_fragments/content-model/from.md

`spec`, `[project]`, and `[from]` itself can't be taken (`model-from-take`): they're what makes a project its own. Name each table or key once, and not a table and a key in it. Nothing taken can also be written here (`model-from-written`): to change a taken value for this project, remove it from `take` and write it here.

**Rules.** The file must be there and be TOML (`model-from-file`), inside the git repository the project is in, as a source's folder must, and what `take` names must be in it (`model-from-take`). With no repository, the editor and `ascribe mcp` read it only inside the folder they were opened on.

**Editing.** A taken key is changed in the file that writes it, wherever the edit starts:

- The editor's actions, Project Settings, and a rename write a taken key in the other file, at the same path, and say which file they changed; renaming a key `take` names, such as a phrase, renames it in `take` too. A rename of a phrase or a value the other file writes is made in that project's pages as well, so both projects stay as they were with the new name. When it can't be made there, as when that project has the new name already, the rename is refused, naming the file.
- `ascribe versions release` and `ascribe versions retire` run in a project that takes the releases are made in the project that writes them: its `ascribe.toml` and its pages' marks change, and the text says so. One release moves the lines of every project that takes them.
- `ascribe templates eject` and `ascribe vale eject` refuse a taken table, naming its file, since the files they write beside this `ascribe.toml` couldn't be named from there; run them in the other project, or stop taking the table and eject then.
- In the editor, the hover on a name in `take` says where it's written, Go to Definition opens it there, and a change to the file reaches the project at once.

---

## 3. `[project]`

@include: ../_fragments/content-model/project.md

@include: ../_generated/content-model-project.md

**Rules.** Both paths are relative to the project root (`model-path-absolute`). Neither folder can be inside the other, and they can't be one folder (`model-output-overlaps-content`): a build would read its own output as source, or delete source as stale output. The exception is an output folder below a folder whose name starts with `.`, which the content root never reads, so the default `.ascribe/build` works with any content root, `.` included, for [pages beside the code](../existing-docs.md#pages-beside-the-code). Ascribe tells them apart after resolving `.`, `..`, and, for folders that are there, symbolic links, so a link can't hide one inside the other.

@include: ../_fragments/content-model/project-defaults.md

### Leaving files out

`exclude` keeps files in the content root that aren't part of the project yet, such as pages moved in from old docs that nobody has decided on. Each pattern is written from the content root, as `[fragments] patterns` are ([SPEC §2.1]({repo}/blob/main/SPEC.md#21-files)):

```toml
[project]
content-root = "docs"
exclude = ["archive/", "drafts/*.md"]
```

A pattern that ends in `/` leaves out everything in that folder, at any depth, as `archive/**` does. A name with no `/` or wildcard, such as `archive`, matches only a file of that name. Patterns work the same with any content root, `.` included, so a project whose pages sit beside its code can leave out `build/`. A pattern starts at the content root, so `fixtures/` leaves out only the folder there; `**/fixtures/` leaves out one at any depth, such as `packages/app/fixtures/`.

Some folders need no pattern, since the content root leaves them out by itself, with everything in them: a folder whose name starts with `.`, such as `.git` or `.github`, a folder named `node_modules`, at any depth, and a folder that holds an `ascribe.toml` of its own, which is another project's ([SPEC §2.1]({repo}/blob/main/SPEC.md#21-files)). A pattern that names only those matches nothing.

A file a pattern matches isn't a source file, as one in a folder whose name starts with `.` isn't. `ascribe check` doesn't check it, a build doesn't publish it, search doesn't find it, and a link or an include that names it is to a file that doesn't exist (`link-target-missing`, `include-target-missing`). The editor shows no problems in it, open or not. An image a pattern matches is still a file a page can show, and isn't reported as unused or large. A type's `template` or `guide` can be a file a pattern matches, since no page is read from it. To bring a page in, take its pattern out, or narrow it.

A pattern that matches no `.md` file is advice at the pattern (`project-exclude-unmatched`): it's misspelled, it names a folder without the `/`, or what it named has gone.
