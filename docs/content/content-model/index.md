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

What pages are, on this page:

1. [Conventions](index.md#1-conventions)
2. [Top level: `spec`](index.md#2-top-level-spec), and [taking from another project](index.md#21-taking-from-another-project)
3. [`[project]`](index.md#3-project)
4. [`[types.<name>]` and `[fragments]`](index.md#4-typesname-and-fragments)
5. [Field and attribute types](index.md#5-field-and-attribute-types)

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
@available: ascribe planned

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

---

## 4. `[types.<name>]` and `[fragments]`

@include: ../_fragments/content-model/types.md

[Define your page types and fields](page-types.md) walks through declaring types and their fields in a project that has pages, and fixing what `ascribe check` reports.

**The page title.** Every page type has `title`, a required `string` field, whether it declares it or not. It's the page's title everywhere Ascribe needs one: an empty link to the page shows it as its text, for one ([SPEC §5.2]({repo}/blob/main/SPEC.md#52-links)). Declaring it, in `[frontmatter]` or in a type's own `frontmatter`, changes only how it's read: it can accept phrases (§11), and code spans (§5.3). A declared `title` that's optional, has a default, or isn't a string is an error at the field (`model-field-reserved`).

**Reserved keys.** These are reserved frontmatter keys. Any page can use them, whatever its type says, and each means what the table says; a type, or `[frontmatter]`, that declares one is an error (`model-field-reserved`).

| Key | What it is |
|---|---|
| `type` | The page's [page type](#4-typesname-and-fragments) |
| `available` | Where the page applies, and its lifecycle state, as [`@available`](../writing/directives.md#available) says for a section ([SPEC §4.4]({repo}/blob/main/SPEC.md#44-available)) |
| `variant` | The dimension values a [whole-page variant](../writing/frontmatter.md#whole-page-variants) is for ([SPEC §4.3]({repo}/blob/main/SPEC.md#43-variant)) |
| `permalink` | A page's [permalink](../writing/frontmatter.md#a-pages-permalink) ([SPEC §2.1]({repo}/blob/main/SPEC.md#21-files)) |
| `listing` | [Listing a page](#listing-a-page), below |
| `replaces` | The page [a page replaces](../writing/frontmatter.md#a-page-that-replaces-another) ([SPEC §2.1]({repo}/blob/main/SPEC.md#21-files)) |
| `nav-label` | A page's name in the sidebar and the previous and next links ([SPEC §2.1]({repo}/blob/main/SPEC.md#21-files)) |
| `draft` | Whether the page is a [draft](../writing/frontmatter.md#a-draft), which no build publishes ([SPEC §2.1]({repo}/blob/main/SPEC.md#21-files)) |
| `intended` | [Acknowledges a check's problem](../writing/directives.md#intended) ([SPEC §4.9]({repo}/blob/main/SPEC.md#49-intended)), on a page or a fragment |

A page type can't declare `formatted`, where the site output writes the formatted form of fields that set `inline` (§5.3), or `source`, where it writes each page's path for a layout's edit link (`model-field-reserved`). With the `astro` profile, it can't declare `slug` either, which Astro keeps for itself. Which of these keys a site's generated schemas include is in the [format contract](../contracts/content-model.md#4-typesname-and-fragments).

### A page's type by path
@available: ascribe planned

`paths` gives a type to pages that can't say what type they are, such as a file another tool writes whole, which loses any frontmatter added by hand each time the tool runs. Each pattern is written from the content root, as `[project] exclude`'s are ([SPEC §7.2]({repo}/blob/main/SPEC.md#72-declarations)):

```toml
[types.generated]
paths = ["tools/AGENTS.md", "generated/"]

[types.generated.frontmatter]
description = { type = "string", default = "Written by a tool." }
```

A pattern that ends in `/` matches everything in that folder, at any depth, as `generated/**` does. A page that writes no `type:` and that a pattern matches is of the type, as if it named it: it's checked against the type's fields, which take their defaults, and the editor's hover, [`ascribe outline`](../command/questions.md#cli-outline), and the site output's frontmatter give it the type. [`ascribe model`](../command/questions.md#cli-model) lists each type's `paths`.

- **A field the type requires with no default** is still missing from such a page (`frontmatter-missing-field`), so a type for files another tool writes makes its fields optional, or gives them defaults. Every page still needs its `title`.
- **A page that writes `type:`** keeps its own, whatever patterns match it.
- **Fragments** are never of a page type, so a pattern matches only pages.
- **A page two types' `paths` match**, and that writes no `type:`, has no type: it's an error at the second type's pattern (`type-paths-overlap`). Narrow the patterns, or give the page `type:`.
- **A pattern that matches no page** is advice at the pattern (`type-paths-unmatched`): it's misspelled, or what it named has gone.

### Listing a page

A page says whether readers that aren't people are offered it with `listing` ([SPEC §2.1]({repo}/blob/main/SPEC.md#21-files)), one of three values, from open to closed: `listed`, the default when a page doesn't set it, `unquoted`, and `unlisted`. What each tells search engines and agents is in [Search engines and crawlers](../publishing/index.md#how-a-page-is-listed). Any other value, or one that isn't a string, is an error (`frontmatter-type-mismatch`).

```yaml
---
title: Migrating from 3.x
listing: unlisted
---
```

Each build writes every page's record, with its `listing`, to `_ascribe/pages.json` in the site output. The site output's frontmatter doesn't carry `listing`, since the record does.

A project can set `listing` for the whole site, a folder, or a page type, in [`[listing]`](output.md#17-listing). A page under a rule can set the same value or a stricter one, never a looser one (`listing-loosened`).

@include: ../_fragments/content-model/types-frontmatter-and-fragments.md

**Reserved keys on fragments.** `type`, `available`, `variant`, `permalink`, `listing`, `replaces`, `nav-label`, and `draft` are a page's, so a fragment that has one in its frontmatter gets an error, and `[fragments.frontmatter]` can't declare them (`model-field-reserved`). To mark what a fragment contributes, put `@available` inside it. A fragment can use `intended`, which `[fragments.frontmatter]` can't declare either. The error says why the file is a fragment: its name, or a folder's, starts with `_`, or a `[fragments]` pattern matches it. A file meant as a page left out of the sidebar is a page with `listing: unlisted`, not a fragment.

---

## 5. Field and attribute types

@include: ../_fragments/content-model/field-types.md

@include: ../_generated/content-model-fields.md

@include: ../_fragments/content-model/field-types-nesting.md

### 5.3 Code in a field

A backtick in a `string` field is just a backtick. To show code in a page title, set `inline = "code"` on the field:

```toml
[types.reference.frontmatter]
title = { type = "string", inline = "code" }
```

```yaml
---
title: "`ascribe.toml` reference"
---
```

The value is then read as Markdown that knows only code spans. A run of backticks opens a code span, and the next run of the same length closes it. Outside code spans, a backslash escapes punctuation, so `` \` `` is a literal backtick. Emphasis, links, and HTML stay literal text, since a title also becomes the text of other links. With `phrases = true` as well, phrases are substituted outside code spans, never inside them.

Each output has the title both ways: as plain text, `ascribe.toml reference`, and formatted, with the code spans kept.

- **Empty link text** and the plain Markdown output's heading keep the code spans: ``[`ascribe.toml` reference](…)``.
- **The site output** writes the field as plain text, for a layout's `<title>`, search, and sorting, and its formatted form as HTML under `formatted`, for the page's heading and navigation. The generated schema types both, so a layout uses `entry.data.formatted.title` with `set:html`. See [Astro](../astro/index.md#the-layout).
- **The JSON output** has the plain text in `title` and `frontmatter`, and the formatted form in `formatted.title`, a list of text and code pieces.
- **Review** shows the formatted title where a page's title is a heading or a list entry. That's the heading of VS Code's page preview, the HTML preview's list of pages and its page headings, and the list of comments in the editor and the site preview. **Ascribe: Changed Pages**, which can show only text, writes the code spans between backticks. Tooltips, buttons, and search keep the plain text.

Only a page type's top-level `string` fields can set it, its own or `[frontmatter]`'s, not fields in objects or the fragment schema, and `"code"` is its only value (`model-inline-field`).

### 5.4 Field roles

A check that needs a page's description or the date it's next due to be checked, or a report that counts pages by owner, reads the field with that role.

A field named for a role has it, when its type is one the role takes:

```toml
[frontmatter]
description = "string?"
recheck-date = "date?"
owner = "enum(docs, platform)"
```

A field's name is yours to choose, so a field of another name takes a role with `role`, and the field named for it then has none:

```toml
[types.guide.frontmatter]
summary = { type = "string?", role = "description" }
review-by = { type = "date?", role = "recheck-date" }
team = { type = "enum(docs, platform)", role = "owner" }
```

| Role | The field's type | What reads it |
|---|---|---|
| `description` | `string`, optional or not | [`page-description-missing`](../checks/diagnostics/content-checks.md#ASC150) reports a page of the type without one. A required field, or one with a default, always has one, so the check has nothing to report: a page that leaves a field with a default out, or empty, has the default as its description, in `llms.txt` and the page records too. [`description-link`](../checks/diagnostics/content-checks.md#ASC198) reports a Markdown link in one: a description is plain text, so the link is shown as written. |
| `recheck-date` | `date`, optional or not | [`recheck-overdue`](../checks/diagnostics/content-checks.md#ASC153) reports a page whose date has passed. `review-date`, the role's old name, still works, as a value of `role` and as a field's name, and so does the check's, `review-overdue`, in `[checks]` and in an acknowledgement, for now. |
| `owner` | `string` or `enum`, optional or not | [`ascribe report inventory`](../checks/report-command.md#cli-report) counts pages by owner. |

Without a field with the role, those checks don't look at the type's pages, and the report counts its pages as having no owner. A role changes nothing in the outputs.

In VS Code, the sidebar's [This page](../editor/sidebar.md#this-page) shows a page's description against its limit, and when it's due for a recheck, from the fields with these roles.

**Rules.** A role is one of the three (`model-field-role`), on a field of its type, in a page type's top-level fields, its own or `[frontmatter]`'s: not a field in an object, nor in the fragment schema. Two fields of one table can't have the same role. A role a type gives one of its own fields with `role` is that field's, and not a field's in `[frontmatter]`. A field named for a role has it only when no other field of the type is given it, and its type is one the role takes: a `description` that's a number is a field like any other.
