---
type: reference
title: "`ascribe.toml`: page types and fields"
nav-label: "Page types and fields"
description: "The content model's page types, the frontmatter every page has, fragments, and the types a field or an attribute can have."
---

These sections of `ascribe.toml` say what pages are: the page types and the frontmatter each one has, fragments, and the types a field or an attribute can have. It's part of the [`ascribe.toml` reference](index.md), whose [contents](index.md#contents) list every section; the exact rules are in the contract's [page types and fragments](../contracts/content-model.md#4-typesname-and-fragments) and [field types](../contracts/content-model.md#5-field-and-attribute-types).

## 4. `[types.<name>]` and `[fragments]`

[Define your page types and fields](page-types.md) walks through declaring types and their fields in a project that has pages, and fixing what `ascribe check` reports.

@include: ../_fragments/content-model/types.md

#### 4.1.9 What every page type has

Every page type has `title`, a required `string` field, whether it declares it or not. It's the page's title everywhere Ascribe needs one: an empty link to the page shows it as its text, for one ([SPEC §5.2]({repo}/blob/main/SPEC.md#52-links)). Declaring it, in `[frontmatter]` or in a type's own `frontmatter`, changes only how it's read: it can accept [phrases](content.md#phrases), and code spans (§5.3). A declared `title` that's optional, has a default, or isn't a string is an error at the field (`model-field-reserved`).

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

#### 4.1.10 A page's type by path
@id: a-pages-type-by-path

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

#### 4.1.11 Listing a page
@id: listing-a-page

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
