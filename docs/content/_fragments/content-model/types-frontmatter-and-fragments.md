### 4.2 Frontmatter values

Frontmatter is YAML. For type checking, it's parsed with the YAML 1.2 **core schema**: `true` and `false` are booleans (`yes`, `no`, `on`, and `off` are strings), and `3.10` is the number 3.1. So a `string` field whose value is `3.10` unquoted is a type error, and the message suggests quoting it.

### 4.3 Fragments

@snippet: code:examples/content-models/full.toml#fragments

@include: ../../_generated/content-model-fragments.md

Page types never apply to fragments: a fragment names no type.

**Reserved keys on fragments.** `type`, `available`, `variant`, `permalink`, `listing`, `replaces`, `nav-label`, and `draft` are a page's, so a fragment whose frontmatter has one is an error on the fragment (`frontmatter-reserved-in-fragment`), and `[fragments.frontmatter]` can't declare them (`model-field-reserved`). To mark what a fragment contributes, put `@available` inside it. A fragment can use `intended`, which `[fragments.frontmatter]` can't declare either. The error says why the file is a fragment: its name, or a folder's, starts with `_`, or a `[fragments]` pattern matches it. A file meant as a page left out of the sidebar is a page with `listing: unlisted`, not a fragment.
