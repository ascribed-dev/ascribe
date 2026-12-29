---
type: reference
title: "`@table`"
description: "Showing a table of rows from a JSON file outside the content: its address and pointer, its columns, what a cell shows, and what's an error."
---

`@table` shows a table of rows from a JSON file outside the content: one row for each object of an array, and one column for each key you name. As with [`@snippet`](snippet.md), there's no copy: Ascribe reads the file whenever it checks, builds, or diffs, so a reference table made from data, such as a command's options or a list of error codes, changes when the data does.

```markdown
@table {columns="name: Option, default: Default, help: What it does", code=name|default, markdown=help}: code:data/options.json#/commands/build/options
```

- **The address** is a [snippet's](snippet.md), `<source>:<path>`, then `#` and a [JSON Pointer](https://www.rfc-editor.org/info/rfc6901/) to the array of rows: `#/commands/build/options` is the `options` of `build` in `commands`. Without a pointer, the whole file is the array. In a key, write `~1` for `/` and `~0` for `~`.
- The file must be JSON, with a name that ends in `.json`, and the source's `include` must take it in. Data a command prints has to be saved to a file first.
- **Point at names, not positions.** A step such as `#/commands/3/options` takes the fourth command, so a command added above it makes the page show another command's options, and every check still passes. `ascribe check` reports a step by position as advice. Key the data by name, as `"commands": {"build": {...}}`, and name it in the pointer.
- **Attributes:**
  - `columns`, required, lists the keys to show, in order, separated by commas. A key followed by a colon and a header shows that header, and a key alone is its own header: `columns="name: Option, default"`. A header can't hold a comma.
  - `markdown` names the columns whose cells are read as inline Markdown, with [phrases](../inline.md#phrases): `markdown=help`, or `markdown=help|summary` for two. A cell read this way can hold HTML, as any Markdown can: `<id>` in it is a tag, so write `\<id>` or put it in a code span.
  - `code` names the columns whose cells are written as code: `code=name|default`.
- **What a cell shows.** Every other cell is literal text: `<id>`, `*`, and `|` in the data show as they are. A number shows as the file writes it, so `995.0` stays `995.0`, and a list of plain values is joined with commas; in a `code` column, each item is its own code span. A key a row doesn't have, or `null`, is an empty cell.
- **A link in a Markdown cell** is checked and resolved as a link in the page is: write a path relative to the page with the `@table`, not to the data file, such as `[Rotate keys](guide/keys.md#rotate-keys)`, or `#id` for a heading of the page itself. A broken one is reported at the `@table` line. An image in a Markdown cell is written as it is, not checked or resolved, so give it a full URL. Glossary terms aren't linked in a table's cells.
- **Data from another repository.** When the data file comes through a [source in another repository](../../content-model/sources.md#a-source-in-another-repository), someone else wrote it, so a Markdown cell can't put HTML or a script on your page. In those cells, HTML shows as its text, and a link or an image whose address starts with anything but `http:`, `https:`, or `mailto:`, such as `javascript:` or `data:`, shows as its text or alt text. Links to pages, headings, and files through a source work as usual. `ascribe check` warns at the `@table` line for each cell this changes, naming the row and column. Data in your own repository is read as the page is.
- **What's an error:** the file missing or not JSON, a pointer that names nothing or something other than an array of objects, a key in `columns` that no row has, a key named twice, `markdown` or `code` naming a column `columns` doesn't list, and a cell whose value is an object, or a list holding one; the message says which pointer shows that value in a table of its own. A table with an error shows nothing.
- It's a block, so a following-block directive directly above it, such as `@note` or `@available`, applies to it.
- **In the outputs,** it's an ordinary table: a Markdown table in the site and plain Markdown outputs, with `|` escaped in a cell, and a block of type `table` in the JSON output.

In VS Code, Go to Definition on the address opens the data file at the rows, and a hover says how many rows and columns the table has.

Specification: [§4.14]({repo}/blob/main/SPEC.md#414-table).
