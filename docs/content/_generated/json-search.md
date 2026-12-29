@memo: Generated from the Rust types by crates/ascribe-cli/src/shapes.rs, with schemas/search.schema.json; change the types, then run `ASCRIBE_BLESS=1 cargo test -p ascribe-cli shapes` to rewrite it.
The fields of [`schemas/search.schema.json`]({repo}/blob/v{version}/schemas/search.schema.json):

### The document
@id: search-document

What `ascribe search <QUERY>` answers: what `--format json` writes.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `schema_version` | `integer` | yes | no | The version of this schema. It changes only when a field is removed or changes meaning. |
| `ascribe_version` | `string` | yes | no | The release of Ascribe that wrote it, as `0.4.5`. |
| `query` | `string` | yes | no | The query, as given. |
| `builds` | `string[]` | yes | no | The builds searched, in the content model's order. |
| `order` | `Order` | yes | no | The order of what's listed: `relevance`, `sections` best first, or `path`, `places` in a fixed order. A search asked for relevance that finds no section is in `path` order, with what that says. |
| `sections` | `object[]` | yes | no | In `relevance` order, the sections that have any of the words a match needs, best first, then, with a `score` of 0 and in path order, those where path order's matching finds a block; at most `shown` of them. Empty in `path` order, and with `--summary`. |
| `places` | `SearchPlace[]` | yes | no | In `path` order, the places, at most `shown` of them: titles, then headings, then the rest; in each, the places written in pages, then those in fragments and code files, each in path order and in order within a file. Empty in `relevance` order, and with `--summary`. |
| `pages` | `object[]` | yes | yes | With `--summary`, in place of the sections or places: each page that shows a place and how many it shows; in `relevance` order, the pages in the order of their best section, and in `path` order most places first, then in path order; at most `shown` of them. `null` without it. |
| `pages_matched` | `integer` | yes | no | How many pages show a section, or in `path` order, a place. |
| `total` | `integer` | yes | no | How many sections match, or in `path` order, places. |
| `shown` | `integer` | yes | no | How many sections are listed, or in `path` order, places, or with `--summary`, pages. |
| `truncated` | `boolean` | yes | no | Whether the list was cut: `shown` is less than `total`, or with `--summary`, than `pages_matched`. When the text leaves out the folded sections, whether one it doesn't leave out was cut. |
| `next_command` | `string` | yes | yes | The command that lists them all, when the list was cut. |
| `source_places` | `object[]` | yes | no | When nothing matched, the first places the source writes the words as given, at most three, though no build searched publishes them there; empty when something matched, or when the words aren't written. |
| `not_searched_builds` | `string[]` | yes | no | When nothing matched, the builds that weren't searched that publish the words, in the content model's order; empty otherwise. |
| `stop_words` | `string[]` | yes | no | The query's stop words, as written: common English words, such as `how`, `do`, and `the`, that a place or a section doesn't need to have, though a section that has them ranks higher. Empty when every word is one, since then a match needs them all. |
| `partial_places` | `object[]` | yes | no | When nothing matched and a place needs two or more words or phrases, the places that have some of them, at most 10: those that have the most first, then those with the most stop words, then in the order of `places`. Each is a place as in `places`, its `match` covering the words it has, with how many it `has` and what it `lacks`. Empty when something matched. |
| `corrected` | `object[]` | yes | no | In `relevance` order, the query's words that no section has and that were read as typos, each with the words searched for in its place, in the query's order; empty in `path` order. |

### `sections[]`
@id: search-document-sections

In `relevance` order, the sections that have any of the words a match needs, best first, then, with a `score` of 0 and in path order, those where path order's matching finds a block; at most `shown` of them. Empty in `path` order, and with `--summary`.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `sections[].file` | `string` | yes | no | The page's file, from the project root, as `ascribe check` reports it. |
| `sections[].line` | `integer` | yes | no | The line of the section's heading, from 1, in the file it's written in, which is `file` unless a fragment writes it; for the text before the first heading, the title's line. |
| `sections[].page` | `string` | yes | no | The page's content path. |
| `sections[].id` | `string` | yes | yes | The heading's id on the page, or `null` for the text before the first heading. |
| `sections[].address` | `string` | yes | no | The section as `ascribe resolve` reads it: `file#id`, or `file` for the text before the first heading. |
| `sections[].title` | `string` | yes | yes | The page's title, as a reader reads it. |
| `sections[].heading` | `string` | yes | yes | The section's heading, as a reader reads it; `null` for the text before the first heading. |
| `sections[].parents` | `string[]` | yes | no | The headings the section is under, outermost first, as a reader reads them: those between the page's title and its own heading. A heading that opens the page with every other under it names the page as its title does, and isn't one of them (decision #1602). |
| `sections[].description` | `string` | yes | yes | The page's description: the field its type marks `role = "description"`. |
| `sections[].score` | `number` | yes | no | How well it matches: higher is better. It orders the sections of one search, and means nothing beside another's. |
| `sections[].has` | `string[]` | yes | no | The query's words and phrases it has, as the query writes them, a phrase in its quotes, its stop words included, in the query's order. |
| `sections[].lacks` | `string[]` | yes | no | The words and phrases a match needs that it lacks, in the query's order. |
| `sections[].places` | `SearchPlace[]` | yes | no | The places in its text that have a word a match needs, in the order of the page, at most three, each a place as in `places`: not its title, description, or heading, which the section names. A section that matches through those alone has none. |
| `sections[].places_total` | `integer` | yes | no | How many places in its text have a word a match needs. |
| `sections[].builds` | `string[]` | yes | no | The builds that publish it, in the content model's order. |
| `sections[].type` | `string` | yes | yes | The type of its page (decision #1568). |
| `sections[].folded` | `boolean` | yes | no | Whether the text leaves it out: its page has three sections before it in this order. The text lists a page's first three sections, and after the third, how many more the page has (#1559). |

### `pages[]`
@id: search-document-pages

With `--summary`, in place of the sections or places: each page that shows a place and how many it shows; in `relevance` order, the pages in the order of their best section, and in `path` order most places first, then in path order; at most `shown` of them. `null` without it.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `pages[].page` | `string` | yes | no | The page, from the project root. |
| `pages[].places` | `integer` | yes | no | How many places it shows. |

### `source_places[]`
@id: search-document-source-places

When nothing matched, the first places the source writes the words as given, at most three, though no build searched publishes them there; empty when something matched, or when the words aren't written.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `source_places[].file` | `string` | yes | no | The file, from the project root. |
| `source_places[].line` | `integer` | yes | no | The line, from 1. |

### `partial_places[]`
@id: search-document-partial-places

When nothing matched and a place needs two or more words or phrases, the places that have some of them, at most 10: those that have the most first, then those with the most stop words, then in the order of `places`. Each is a place as in `places`, its `match` covering the words it has, with how many it `has` and what it `lacks`. Empty when something matched.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `partial_places[].file` | `string` | yes | no | The file, from the project root, as `ascribe check` reports it: a page, a fragment, a snippet's code file, or `ascribe.toml` for a phrase. |
| `partial_places[].line` | `integer` | yes | no | The line, from 1. |
| `partial_places[].column` | `integer` | yes | no | The column of the match's first character, from 1, in Unicode characters. |
| `partial_places[].end_line` | `integer` | yes | yes | For a snippet's code that can't be lined up with its file, the last line the snippet shows: the place is its lines, from `line`, and not the line the match is on. `null` for every other place. |
| `partial_places[].in` | `string` | yes | no | What it is: `title`, `description`, `heading`, `text`, `table`, `code`, or `phrase`, a phrase's value at its line in `ascribe.toml`. |
| `partial_places[].text` | `string` | yes | no | The block's text as a reader reads it, or for a phrase, its value: whole when it's at most 240 characters, and otherwise cut to about that many around the match's first character, at words, with `…` where it's cut. `line` and `column` say where to read the rest. |
| `partial_places[].match` | `integer[]` | yes | no | Where the match is in `text`: its first character and the one after its last, in Unicode characters; when `text` is cut before the match's last character, the end ends where it's cut, before the `…`. |
| `partial_places[].through` | `SearchThrough[]` | yes | no | What the match reads through that the line doesn't spell, in order. |
| `partial_places[].arm` | `string` | yes | yes | The arm of a group the block is written in, as its attributes are written (`deployment=cloud`), or else its title. |
| `partial_places[].pages` | `SearchPage[]` | yes | no | The pages that show it, in path order, at most three. |
| `partial_places[].pages_total` | `integer` | yes | no | How many pages show it; for a phrase, how many places in the source use it. |
| `partial_places[].refs_command` | `string` | yes | yes | The `ascribe refs` command that lists where it's used, for a phrase, and for a fragment's place when `pages` was cut. |
| `partial_places[].has` | `integer` | yes | no | How many of the words and phrases a place needs it has. |
| `partial_places[].lacks` | `string[]` | yes | no | The words and phrases it lacks, as the query writes them, a phrase in its quotes, in the query's order. |

### `corrected[]`
@id: search-document-corrected

In `relevance` order, the query's words that no section has and that were read as typos, each with the words searched for in its place, in the query's order; empty in `path` order.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `corrected[].word` | `string` | yes | no | The word, as the query writes it. |
| `corrected[].read_as` | `string[]` | yes | no | The words searched for in its place, as the pages first write them: at most three, those in the most sections first, each within one edit of it, or two from eight characters. |

### `Order`
@id: search-order

The order `ascribe search` lists what it finds in.

One of:

| Value | Description |
| --- | --- |
| `"relevance"` | Sections, best first: any of the query's words is a match. |
| `"path"` | Places, in a fixed order: titles, then headings, then the rest, each in path order; a place needs every word in one block. |

### `SearchPlace`
@id: search-search-place

A place a query matches: a line of the source to edit.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `file` | `string` | yes | no | The file, from the project root, as `ascribe check` reports it: a page, a fragment, a snippet's code file, or `ascribe.toml` for a phrase. |
| `line` | `integer` | yes | no | The line, from 1. |
| `column` | `integer` | yes | no | The column of the match's first character, from 1, in Unicode characters. |
| `end_line` | `integer` | yes | yes | For a snippet's code that can't be lined up with its file, the last line the snippet shows: the place is its lines, from `line`, and not the line the match is on. `null` for every other place. |
| `in` | `string` | yes | no | What it is: `title`, `description`, `heading`, `text`, `table`, `code`, or `phrase`, a phrase's value at its line in `ascribe.toml`. |
| `text` | `string` | yes | no | The block's text as a reader reads it, or for a phrase, its value: whole when it's at most 240 characters, and otherwise cut to about that many around the match's first character, at words, with `…` where it's cut. `line` and `column` say where to read the rest. |
| `match` | `integer[]` | yes | no | Where the match is in `text`: its first character and the one after its last, in Unicode characters; when `text` is cut before the match's last character, the end ends where it's cut, before the `…`. |
| `through` | `SearchThrough[]` | yes | no | What the match reads through that the line doesn't spell, in order. |
| `arm` | `string` | yes | yes | The arm of a group the block is written in, as its attributes are written (`deployment=cloud`), or else its title. |
| `pages` | `SearchPage[]` | yes | no | The pages that show it, in path order, at most three. |
| `pages_total` | `integer` | yes | no | How many pages show it; for a phrase, how many places in the source use it. |
| `refs_command` | `string` | yes | yes | The `ascribe refs` command that lists where it's used, for a phrase, and for a fragment's place when `pages` was cut. |

### `SearchThrough`
@id: search-search-through

What a match reads through that its line doesn't spell.

One of these options.

### `SearchThrough` with `phrase`
@id: search-search-through-1

A phrase's value, by its key.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `phrase` | `string` | yes | no |  |

### `SearchThrough` with `title`
@id: search-search-through-2

The title of a page a link with no text takes, or the text of the heading it names: `page.md` or `page.md#id`.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `title` | `string` | yes | no |  |

### `SearchThrough` with `code`
@id: search-search-through-3

A snippet's code: its address, as written (`code:app.py#main`).

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `code` | `string` | yes | no |  |

### `SearchPage`
@id: search-search-page

A page that shows a place.

| Field | Type | Required | Nullable | Description |
| --- | --- | --- | --- | --- |
| `page` | `string` | yes | no | The page's content path. |
| `title` | `string` | yes | yes | Its title, as a reader reads it in the first build searched that publishes the page. |
| `heading` | `string` | yes | yes | The heading the place is under there, as a reader reads it; for a heading, the heading itself. |
| `id` | `string` | yes | yes | That heading's id. |
| `builds` | `string[]` | yes | no | The builds that show it there, in the content model's order. |
