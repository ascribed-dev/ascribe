---
type: reference
title: "`ascribe.toml` format contract: validation rules"
nav-label: "Validation rules"
description: "Every rule a content model loader enforces, and the map of SPEC §7.2 to the contract."
---

Part of the [`ascribe.toml` format contract](../content-model.md), whose [contents](../content-model.md#contents) list every section. Each rule's fix, for someone writing `ascribe.toml`, is in the diagnostics reference: [from the file to names](../../checks/diagnostics/content-model.md), and [from `[releases]` to `[checks]`](../../checks/diagnostics/content-model-builds.md).

## 25. Validation rules

A loader MUST enforce every rule below when it loads `ascribe.toml`, and report each violation at the span of the offending key or value. Every rule is an error unless marked **warning**. A model with errors doesn't load, and no document is checked against it; warnings don't stop loading. An error inside `[checks]` is the exception: `[checks]` only sets how loudly each check speaks, so the loader leaves out the entry the error is in and the model loads with the rest. A checker still reports the error, as an error; a tool that only reads the project may go on, and warns of it.

- **Slugs** are stable identifiers, for tests and for the diagnostics registry, [`crates/ascribe-core/data/diagnostics.toml`]({repo}/blob/main/crates/ascribe-core/data/diagnostics.toml), which gives each one a code. Only `model-name-multiple-roles` corresponds to a row of SPEC §8.2 ("Content model"); the rest are loader rules this reference adds.
- **Messages** are templates. `{name}` is a placeholder. Where a rule has several messages, each covers one case of it.
- Rules about documents, such as a page matching no page type or an unknown frontmatter key, aren't loader rules.
- **Filesystem rules** (`model-content-root-missing`, `model-source-path-missing`, `model-source-outside-repository`, and `model-listing-folder` for a folder that isn't there) need the project directory. A loader given only the file's text, such as an unsaved editor buffer or a unit test, skips them; `ascribe check` and the language server always run them.

### 25.1 File, structure, and `[from]`

@include: ../../_generated/validation-file.md

### 25.2 Project

@include: ../../_generated/validation-project.md

### 25.3 Content types, fragments, and fields

@include: ../../_generated/validation-content-types.md

### 25.4 Dimensions, names, lifecycle, notes, and features

@include: ../../_generated/validation-names.md

### 25.5 Versions, phrases, glossary, and images

@include: ../../_generated/validation-releases-phrases.md

`[versions] scheme` is covered by `model-invalid-value`. A `[glossary] terms` table is `model-unknown-key`. Terms are read from pages, so their rules are checks of the project: two terms with the same text or the same id are `glossary-term-duplicate`, a term with no definition `glossary-definition-missing`, and `@term` on a page `pages` doesn't list `term-off-glossary-page`. Image attribute types are covered by the rules in §25.3.

### 25.6 Widgets

@include: ../../_generated/validation-widgets.md

`primary`, `title`, and `binding` values are covered by `model-invalid-value`; attribute types by §25.3.

### 25.7 Consumer, builds, and editor

@include: ../../_generated/validation-consumer.md

### 25.8 Sources

@include: ../../_generated/validation-sources.md

### 25.9 Checks

@include: ../../_generated/validation-checks.md

### 25.10 Permalinks

None: `[permalinks]` is a replaced key (§19, §25.1).

### 25.11 Crawlers

@include: ../../_generated/validation-crawlers.md

### 25.12 Listing

@include: ../../_generated/validation-listing.md

`model-listing-looser` holds `older-lines` to `default` too.

### 25.13 APIs

@include: ../../_generated/validation-apis.md

### 25.14 Search

@include: ../../_generated/validation-search.md

---

## 26. Map of SPEC §7.2 to this file

Every declaration SPEC §7.2 lists, and every setting SPEC §9.3 and §9.5 need, maps to one section:

| SPEC declaration | Section of `ascribe.toml` | Here |
|---|---|---|
| Spec version (§11) | `spec` | [§2](../content-model.md#2-top-level-spec) |
| Values taken from another project's `ascribe.toml` (§7.9) | `[from]` | [§2.1](../content-model.md#21-from), and its rules in [§25.1](#251-file-structure-and-from) |
| Content root (§2.2); output directory (§9.4) | `[project]` | [§3](../content-model.md#3-project) |
| Page types: page schemas and the fragment schema (§2.1, §2.2) | `[frontmatter]`, `[types.<name>]`, `[fragments.frontmatter]` | [§4](../content-model.md#4-typesname-and-fragments) |
| Field roles (§7.2) | The `role` field option | [§5.4](../content-model.md#54-field-roles) |
| Fragment patterns (§2.2) | `[fragments] patterns` | [§4.3](../content-model.md#43-fragments) |
| Field types (§7.2) | Field type syntax | [§5](../content-model.md#5-field-and-attribute-types) |
| Directive schemas for project widgets (§3, §6) | `[widgets.<name>]` | [§10](content.md#10-widgetsname) |
| Dimensions: names, values, display labels, versionless values (§4.3, §4.4) | `[dimensions.<name>]` | [§11](variation.md#11-dimensionsname) |
| Version scheme (§4.4) | `[versions]` | [§12](variation.md#12-versions) |
| Lifecycle states (§4.4) | `[lifecycle.<state>]` | [§13](variation.md#13-lifecyclestate) |
| Features registry (§4.4) | `[features.<key>]` | [§14](variation.md#14-featureskey) |
| Note types (§4.5) | `[notes.<type>]` | [§6](content.md#6-notestype) |
| Phrases registry; phrases in frontmatter (§5.1) | `[phrases]`; the `phrases` field option | [§7](content.md#7-phrases) |
| Glossary (§5.4) | `[glossary]` | [§8](content.md#8-glossary) |
| Image attributes (§5.3) | `[images.attributes]` | [§9](content.md#9-images) |
| Consumer profile (§9.5) | `[consumer]` | [§15](output.md#15-consumer) |
| Builds (§9.3) | `[builds.<name>]` | [§16](output.md#16-buildsname) |
| Name roles (§7.2, last paragraph) | Validation rule `model-name-multiple-roles` | [§25](#25-validation-rules) |
| Sources: the folders outside the content a snippet may read (§4.8, §7.3) | `[sources.<name>]` | [§20](sources.md#20-sourcesname) |
| Acknowledgements of a content model entry's or an image's problems (§4.9) | `[[intended]]` | [§22.1](checks.md#221-intended) |
| Retired and moved permalinks (§7.6) | None: they're entries of `ascribe.addresses` (§7.10), and `[permalinks]` is a replaced key | [§19](output.md#19-permalinks) |
| The project's own `robots.txt` lines (§7.2, §9.4) | `[crawlers]` | [§18](output.md#18-crawlers) |
| How the site's, a folder's, or a type's pages are listed (§2.1, §7.2) | `[listing]` | [§17](output.md#17-listing) |
| The OpenAPI specs pages link into (§7.11) | `[apis.<name>]` | [§21](sources.md#21-apisname) |
| Processor settings (§7.2): which of Ascribe's checks run, and at what level; Vale; the link checker | `[checks]`, `[checks.vale]`, `[checks.links]` | [§22](checks.md#22-checks) |
| Processor settings (§7.2): a page type's template and guide | A type's `template` and `guide` | [§4](../content-model.md#4-typesname-and-fragments) |
| Processor settings (§7.2): the editor's default build | `[editor]` | [§23](checks.md#23-editor) |
