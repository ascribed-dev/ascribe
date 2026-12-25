# Directives

A directive is a line that starts with `@`. Each built-in one, with its syntax:

- `@id: <id>` on the line under a heading: an id for links to it that doesn't change with its text
- `@include: <file>.md`, or `@include: <file>.md#<id>` for one section: another file's content, in place
- `@variant {<dimension>=<value>}:` before each arm, and one `@end` after the last: content that differs by a dimension
- `@available: <spec>` under a heading or above a block: where it applies, as targets with an optional state and version (`cloud, self-managed preview 3.4`), or a feature's key
- `@note {type=<type>}: <text>`, or `@note:` … `@end` around several blocks: a callout
- `@steps` on the line above an ordered list: the list is a procedure
- `.<Title>` on its own line, then `@details:` … `@end`: collapsible content; the title is required
- `@snippet: <source>:<path>#<region>`: a code example from a file outside the pages
- `@intended {check=<check>}: <reason>` above a block: a review check's problem in it is intended; write one only when the user says the problem is intended
- `@memo: <text>` under a heading or above a block, or `@memo:` … `@end` around several lines: a note for whoever maintains the page, never published
- `@term` on the line under a heading of a glossary page, with `{aliases="<a>|<b>"}` for other forms: the heading is a glossary term, defined by the paragraph under it
- `@summary: <text>` under a heading, or `@summary` on the line above a paragraph: the section's summary, its own text, which the page doesn't show, or the paragraph, which it does
- `@operation: <spec>#<operationId>`, a link to an operation of an API `[apis]` declares: its method, path, and summary, linked to its reference
- `@table {columns="<key>: <header>, <key>"}: <source>:<path>.json#/<key>`: a table of the array of objects the JSON Pointer names, one row for each object; `markdown=<key>` reads a column as Markdown, `code=<key>` writes it as code

A title line, `.<Title>`, goes on the line above a directive that takes one. A directive's attributes go in braces after its name: `{key=value, other="two words"}`.

A project can declare its own directives, widgets, whose names have a hyphen: `cargo run -q -p ascribe-cli -- model --section widgets` lists them, with their attributes. Which note types, dimensions, and sources a project has: `cargo run -q -p ascribe-cli -- model`.

The full reference, with examples: https://ascribed-dev.com/go/directives/

## Declaring a source

A `@snippet` reads a file through a source. Declare one in `ascribe.toml` with the folder the code is in, relative to the folder `ascribe.toml` is in:

```toml
[sources.code]
path = ".."
include = ["src/**", "examples/**"]
```

Mark a region in the code file with two line comments, in its own comment syntax: `:snippet-start: <region>` on the line above, and `:snippet-end:` on the line below.

```ts
// :snippet-start: connect
const client = connect(url);
// :snippet-end:
```

Then `@snippet: code:src/client.ts#connect` shows it, and `@snippet: code:src/client.ts` shows the whole file. `cargo run -q -p ascribe-cli -- model --section sources` lists the sources a project has.

## Declaring a dimension

`@variant` and `@available` name a dimension's values. Declare a dimension in `ascribe.toml` with its values, and optionally the labels readers see:

```toml
[dimensions.platform]
label = "Platform"
values = ["linux", "macos", "windows"]
labels = { macos = "macOS" }
```

A value belongs to one dimension only. `cargo run -q -p ascribe-cli -- model --section dimensions` lists the dimensions a project has.
