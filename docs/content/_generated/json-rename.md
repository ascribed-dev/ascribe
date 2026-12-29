@memo: Generated from the Rust types by crates/ascribe-cli/src/shapes.rs, with schemas/rename.schema.json; change the types, then run `ASCRIBE_BLESS=1 cargo test -p ascribe-cli shapes` to rewrite it.
The fields of [`schemas/rename.schema.json`]({repo}/blob/v{version}/schemas/rename.schema.json):

### The document
@id: rename-document

What `ascribe rename --format json` writes, and the MCP server's `ascribe_rename` gives.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | `integer` | yes | no | The version of this schema. It changes only when a field is removed or changes meaning. |
| `ascribe_version` | `string` | yes | no | The release of Ascribe that wrote it, as `0.4.5`. |
| `files` | `object[]` | yes | no | Each file the rename changes, in path order, with its whole text after. The file that moves is under where it was, and `ascribe.addresses` is one of them when the rename records a move. |
| `recorded` | `object[]` | yes | no | The entries of `ascribe.addresses`'s `[moved]` the rename records, in key order, so the build forwards the old addresses; none when it records nothing, as for a phrase, a fragment, or a project with no `ascribe.addresses`. |
| `unchanged_links` | `object[]` | yes | no | The links in `@table`s' Markdown cells to what's renamed, which the rename leaves as they are, by the data file they're written in: a rename doesn't change data files. `ascribe check` reports each that no longer names anything. |
| `written` | `boolean` | yes | no | Whether the files were written and the file moved: `--dry-run`, and the MCP server's `ascribe_rename`, write nothing, and give the changes to make. |
| `moved` | `object` | no | no | The page or fragment that moves, when one does. |

### `files[]`
@id: rename-document-files

Each file the rename changes, in path order, with its whole text after. The file that moves is under where it was, and `ascribe.addresses` is one of them when the rename records a move.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `files[].file` | `string` | yes | no | The file, from the current folder. |
| `files[].text` | `string` | yes | no | Its whole text after the rename. |
| `files[].edits` | `integer` | yes | no | How many places in it change. |

### `recorded[]`
@id: rename-document-recorded

The entries of `ascribe.addresses`'s `[moved]` the rename records, in key order, so the build forwards the old addresses; none when it records nothing, as for a phrase, a fragment, or a project with no `ascribe.addresses`.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `recorded[].key` | `string` | yes | no | The entry's key: where the page was. |
| `recorded[].value` | `string` | yes | no | The entry's value: where it is now. |

### `unchanged_links[]`
@id: rename-document-unchanged-links

The links in `@table`s' Markdown cells to what's renamed, which the rename leaves as they are, by the data file they're written in: a rename doesn't change data files. `ascribe check` reports each that no longer names anything.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `unchanged_links[].data` | `string` | yes | no | The data file the links are written in, from the current folder. |
| `unchanged_links[].tables` | `object[]` | yes | no | Each `@table` that reads the data file with such a link, in path order, then line order. |
| `unchanged_links[].tables[].file` | `string` | yes | no | The page or fragment it's in, from the current folder. |
| `unchanged_links[].tables[].line` | `integer` | yes | no | Its line, from 1. |
| `unchanged_links[].links` | `string[]` | yes | no | Each link's destination as the data file writes it, once each. |
| `unchanged_links[].repository` | `string` | no | no | The repository the data file is a copy from, when its source is in another repository: where it's changed. |

### `moved`
@id: rename-document-moved

The page or fragment that moves, when one does.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `moved.from` | `string` | yes | no | Where it is, from the current folder. |
| `moved.to` | `string` | yes | no | Where it goes, from the current folder. Its folder is made when it isn't there. |
