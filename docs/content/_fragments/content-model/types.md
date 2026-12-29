### 4.1 Page types

A **page type** is a frontmatter schema for a kind of page. A page names its type in its frontmatter, with `type`.

```toml
[frontmatter]
description = "string?"

[types.guide]

[types.reference.frontmatter]
api-version = "string"
```

`<name>` is the type's name: a lowercase letter, then lowercase letters, digits, or `-` (a [key](../../content-model/index.md#12-names)). It appears in problems' messages and on each page of the type, as the value of `type`.

Every page type has a required string `title`, whether it's declared or not (§4.1.9), so a type with nothing else of its own needs no keys: `[types.guide]` above is a type a page can name, with `title` and the shared fields.

@include: ../../_generated/content-model-types.md

#### 4.1.1 Frontmatter every type shares

`[frontmatter]` declares the fields every page type has, written as a type's own are, so a field every page has is written once. A type's own `frontmatter` adds fields to them. A type that declares a field `[frontmatter]` has replaces it whole, for that type: an index page's type can make a shared `description` optional, or give it a default. The two aren't merged key by key, so a field reads as one declaration, wherever it's written. The implicit `page` type of a project that declares no types has them too.

@include: ../../_generated/content-model-frontmatter.md

In VS Code, hover a field's key in `ascribe.toml`, or a frontmatter key in a page, to see whether the field is `[frontmatter]`'s, the type's own, or the `title` every type has. On a field of `[frontmatter]`, the hover names the types that replace it. `ascribe model --section types` says the same after each field's type, and its JSON in each field's `declared`: `frontmatter`, `type`, or `implicit`. A type's field that's the same as `[frontmatter]`'s, key for key, changes nothing, and is reported as advice at the type's field (`frontmatter-field-repeated`), with a fix that deletes it. Written in another form, as `{ type = "string" }` for `"string"`, it's still the same field.

#### 4.1.2 Which type a page is

A page says what type it is with `type` in its frontmatter, the first key by convention, wherever its file is: a folder can hold pages of every type.

```yaml
---
type: reference
title: Commands
api-version: "3"
---
```

- **A project that declares no types** has one, the implicit `page`, whose fields are a required string `title` and `[frontmatter]`'s. Its pages need no `type`, and a page that has one is an error (`content-type-unknown`), with a fix that removes it.
- **A project that declares types** has no implicit one. A page that names no type, and that no type's [`paths`](../../content-model/types.md#a-pages-type-by-path) match, is an error on the page (`content-type-missing`), with a fix for each declared type that adds `type:` to the page's frontmatter. A page whose `type` names a type that isn't declared is an error at the value (`content-type-unknown`), with a fix to the closest name when one is close.
- **Fragments** have no type (§4.3), and can't use `type` (`frontmatter-reserved-in-fragment`).

A page that can say what type it is says it on the page. For a file another tool writes whole, a type's [`paths`](../../content-model/types.md#a-pages-type-by-path) name it instead. `files` and `default`, which once gave a type its pages, are unknown keys (`model-unknown-key`), whose message says to name the type on its pages.

A page whose frontmatter has a key its type doesn't declare, and that isn't reserved (§4.1.9), is an error on the page.

#### 4.1.3 A type's template and guide

`template` and `guide` are both paths from the folder `ascribe.toml` is in:

```toml
[types.how-to]
template = "templates/how-to.md"
guide = ["templates/how-to.guide.md", "templates/how-to.ascribe.md"]
```

Each file must be there, with its name's case as it is on disk, inside the folder `ascribe.toml` is in, and outside the output folder, which a build writes and removes. A symbolic link is followed to where it leads (`model-type-file`).

A template isn't a page, so it must be outside the content root, where it would be read as a page and its placeholders would fail the check. In the content root, a template can be named only where no page is read from it: when its name, or a folder's on the way, starts with `.`, such as `docs/.templates/how-to.md`, when `[project] exclude` leaves it out, such as `docs/templates/how-to.md` with `exclude = ["templates/"]`, when its name doesn't end in `.md`, or when it's in another project's folder. A guide `exclude` leaves out isn't a page, and isn't a fragment either, though a folder's name on the way starts with `_`.

A guide can be a page. One in the content root, such as the project's page of writing rules, is the guide and a page as well, checked, published, and found by search as any other page, so it needs what any page needs, such as its `type`. It can't be a fragment, a file whose name or a folder's on the way starts with `_`, or that `[fragments]` matches, since a guide is read whole (`model-type-file`). Tools read a guide by its path, wherever it is.

`guide` is always a list, even with one file in it (`model-wrong-type`). The template is read when the content model loads, and must read as a page: valid YAML between its `---` lines, and no error in its Ascribe syntax (`model-type-template`). Either is a problem with the content model, reported at the path, once, rather than on every page made from the template.

#### 4.1.4 A guide for every type

`guide` under `[project]` names what to read before writing a page of any type, such as the project's own writing rules, held to the same rules as a type's `guide`:

```toml
[project]
guide = ["writing/rules.md"]
```

A type that writes no `guide`, the implicit `page` included, takes it. A type that names its own `guide` reads only that one: it replaces the project's. To have one type read no guide, write `guide = []` in its table; it still takes its template from the lock (below) when it names none. [`ascribe new`](../../templates/command.md#cli-new), [`ascribe model`](../../command/questions.md#cli-model), the MCP server, and the instructions [`ascribe agents sync`](../../agents/commands.md#cli-agents-sync) writes show each type the guide it takes.

#### 4.1.5 A template from the lock

A type with neither key takes its template and guide from `templates/templates.lock`, the file [`ascribe templates eject`](../../templates/command.md#cli-templates-eject) writes, when the lock records a template under the type's name. It takes the template, then their guide and Ascribe's notes on the type, in the order to read them. That's how a type `eject` added or kept has its template, with nothing about it in `ascribe.toml`. A type that names either key keeps what it names and takes nothing from the lock, so a project without one, or a template written by hand, names its files as above. A type that takes its template from the lock takes `[project] guide` in place of the lock's guide, when the project has one, and a type that writes `guide = []` takes the lock's template and no guide.

The files the lock gives are held to the same rules, and a problem with one is the type's (`model-type-template`), reported at the type's `[types.<name>]`, since `ascribe.toml` has no path to point at. A lock that isn't there, or isn't one `eject` wrote, gives nothing; [`ascribe templates status`](../../templates/command.md#cli-templates-status) says what's wrong with it. In VS Code, the hover on a type's name in `ascribe.toml` says where its template comes from.

#### 4.1.6 What a type is for

`purpose` is one string, for a project's own types, and for a team that wants to say what one of the starter set's types means to it:

```toml
[types.how-to]
purpose = "One task, done step by step, for someone who knows why they're doing it."
```

The rules for agents say it at the end of the type's line. A type `ascribe templates eject` added and that has no `purpose` says their index's summary instead, from the `templates.lock` beside its template. When the rules don't fit in their 4,000 characters, a type's line keeps its name and what it's for after the rest of it is cut, and the page types are [the last thing cut](../../agents/instructions.md#when-the-rules-are-long), with `ascribe model --section types` named for the rest.

#### 4.1.7 Where its pages come in search

`search = "after"` puts a type's pages after the other pages that match as well in [`ascribe search`](../../command/search-ranking.md#page-types-that-come-after), and in the agents' tool that shares it, for pages that should still be found, but not first:

```toml
[types.record]
search = "after"
```

A section of its pages comes after every matching section of the types that don't set it that has at least as many of the query's words, best first among themselves, and the text marks where they start. A section whose heading or title is the whole query isn't moved. `"normal"`, the default, ranks the type's pages with every other. Any other value is an error at the value (`model-invalid-value`). `--order path` is the same either way.

#### 4.1.8 A page that still has its template's text

On a page of a type with a template, `ascribe check` reports each of the template's placeholders the page still has word for word, and a frontmatter field with the template's value. In a draft, that's advice (`template-placeholder-left`); in a page that publishes, an error (`template-placeholder-published`). The [guide to page templates](../../templates/index.md#whats-left-to-fill-in) says what it finds and what it can't.

A section the template gives nothing under its heading but memos, and that a page of the type still leaves empty, builds as a heading with nothing under it. `ascribe check` reports it as advice at its heading (`template-section-empty`). The [guide to page templates](../../templates/index.md#whats-left-to-fill-in) says what counts as empty.
