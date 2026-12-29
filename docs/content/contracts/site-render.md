---
type: reference
title: Site-render contract
description: The markers the site output writes and how a consumer renders them.
---

The site output (SPEC §9.4) is CommonMark with raw HTML: custom elements for Ascribe's constructs, and ordinary markdown for everything else. A consumer renders most of it with its own markdown pipeline and needs nothing from Ascribe. Four things need more than CommonMark (SPEC §9.5):

- **Explicit heading ids.** A heading's id is its page id (SPEC §5.5), which Ascribe computes and validates. The consumer must use that id, not one of its own, and still treat the heading as a heading, so its table of contents and heading processing keep working.
- **Image attributes.** Attributes such as `width` (SPEC §5.3, [content-model.md §9](content-model/content.md#9-images)) must reach the `<img>`, while the image stays a markdown image, so the consumer's image processing (Astro's optimization) still applies.
- **Glossary terms.** A glossary link (SPEC §5.4) must say which term it links, as `data-ascribe-term` on its `<a>`, so a site can style terms or show their definitions, while it stays a markdown link.
- **Links out of a line.** In a line of a versioned build, a link that leads to a page in another line (SPEC §5.2) must say which line, as `data-ascribe-release-line` on its `<a>`, so a site can show it, while it stays a markdown link.

This contract defines the one syntax the site output uses for all four, the **attribute marker**, and exactly what HTML it must produce. It also defines **source anchors** (§7): in review mode, each block of the output says which source lines it came from. It has two implementations, which must agree:

| Implementation | Used by |
|---|---|
| The Astro markdown plugin in `@ascribed/astro` | The published site |
| `render_site_html()` in `ascribe-emit` | The editor preview |

The shared fixtures in [`tests/render/`]({repo}/tree/main/tests/render/) are what keep them equal: both must pass every fixture.

Everything here applies to spec 0.1's only consumer profile, `astro`. It settles [decision #689k]({repo}/blob/main/project-docs/decisions/689k-profile-fixes-ids-attributes-assets.md), which is why `ascribe.toml` has no keys for heading ids, image attributes, or glossary links.

## 1. The attribute marker

A marker is raw inline HTML: an empty `ascribe-attributes` element.

```html
<ascribe-attributes id="streaming-sync"></ascribe-attributes>
<ascribe-attributes width="600" loading="lazy"></ascribe-attributes>
```

Exactly this form, and nothing else, is a marker:

1. The open tag: `<ascribe-attributes`, then zero or more attributes, then `>`. Each attribute is one space, a name, `="`, a value, and `"`. A name is a lowercase ASCII letter followed by lowercase ASCII letters, digits, or hyphens (SPEC Appendix A `key`). A value is any text without `"` or a line ending.
2. Directly after it, with nothing between, the close tag `</ascribe-attributes>`.

CommonMark parses the two tags as two adjacent raw inline HTML nodes. (An implementation may see them as one node or two; the rule is about the source text they cover.) Anything that differs, such as single quotes, an unquoted value, a space before `>`, text between the tags, or a missing close tag, is not a marker.

**Values.** In a value, `&quot;`, `&amp;`, `&lt;`, and `&gt;` stand for `"`, `&`, `<`, and `>`. Any other `&` is a literal `&`. The emitter writes exactly those four escapes, and escapes every `"`, `&`, `<`, and `>` in a value.

A consumer without the plugin renders a marker as an empty element: invisible, and for a heading, an element carrying the right `id` inside the heading, so links still land. Why the site output uses a marker is [decision #689k]({repo}/blob/main/project-docs/decisions/689k-profile-fixes-ids-attributes-assets.md).

## 2. Where a marker applies

A marker applies in exactly three positions. Anywhere else it's left alone, as raw HTML, and renders as an empty `ascribe-attributes` element.

### 2.1 At the end of a heading

A marker that is the **last inline content of a heading** (ATX or setext, at any level) applies to the heading. The marker, and any spaces, tabs, and line breaks directly before it, are removed. The heading's content is otherwise unchanged. A marker can be a heading's only content.

```markdown
## Run `ascribe check` in *CI* <ascribe-attributes id="run-ascribe-check-in-ci"></ascribe-attributes>
```

```html
<h2 id="run-ascribe-check-in-ci">Run <code>ascribe check</code> in <em>CI</em></h2>
```

"Last inline content" is after CommonMark has removed an ATX heading's closing sequence and trailing whitespace, so `## Title <marker> ##` qualifies. Only the last marker applies; an earlier one in the same heading stays as raw HTML.

### 2.2 Directly after an image

A marker that immediately follows an image, with nothing between the image's closing `)` or `]` and the marker's `<`, applies to the image. This holds for every CommonMark image form: inline `![alt](src)`, full reference `![alt][ref]`, collapsed `![alt][]`, and shortcut `![alt]`, and for an image anywhere inline content can have one, including inside link text. The marker is removed.

```markdown
![The Quill settings page](./settings.png)<ascribe-attributes width="600"></ascribe-attributes>
```

```html
<img src="./settings.png" alt="The Quill settings page" width="600" />
```

A marker after a space, or after anything but an image or a link (§2.3), doesn't apply.

A marker directly after an image that is also the last inline content of a heading applies to the image, not the heading: this rule names the position exactly, and the heading gets no id from it. The emitter never writes this, since its heading marker follows a space.

### 2.3 Directly after a link

A marker that immediately follows a link, with nothing between the link's closing `)` or `]` and the marker's `<`, applies to the link's `<a>`, in every CommonMark link form, as for images. The marker is removed. A marker after an image inside link text is directly after the image, not the link, so it applies to the image (§2.2); one after the link's closing `)` applies to the link.

```markdown
Rotate your [API key](/docs/reference/glossary#api-key "A secret token.")<ascribe-attributes data-ascribe-term="api-key"></ascribe-attributes> often.
```

```html
<p>Rotate your <a href="/docs/reference/glossary#api-key" title="A secret token." data-ascribe-term="api-key">API key</a> often.</p>
```

A marker after a space doesn't apply. A link that is the last inline content of a heading is handled as an image is: the marker applies to the link. Glossary terms aren't matched in headings, but a link an author writes to a term's heading is a use of the term, so the emitter writes this for one that ends a heading, followed by the heading's own marker after a space:

```markdown
## See [widget](/docs/glossary#widget "A part of a page that a model declares.")<ascribe-attributes data-ascribe-term="widget"></ascribe-attributes> <ascribe-attributes id="see-widget"></ascribe-attributes>
```

## 3. What applying a marker does

Each of the marker's attributes is set on the element it applies to (`<h1>`–`<h6>`, `<img>`, or `<a>`), with the same name and its decoded value. The emitter never writes a name the element already has: a heading's marker holds only `id`, a link's only `data-ascribe-term` and `data-ascribe-release-line`, and a content model can't declare an image attribute named `src`, `alt`, `title`, or any other name HTML gives a meaning (SPEC §7.2; content-model.md, `model-attribute-reserved`). If a marker written by hand does repeat one, the marker's value replaces the element's.

The resulting HTML is the CommonMark rendering of the input with the marker removed, plus those attributes. Nothing else changes: implementations don't renumber, deduplicate, or validate ids, since Ascribe has already assigned and checked them.

In Astro, "set on the element" means the attributes must reach the element before Astro's own processing of it: the heading's `id` before Astro's heading-id pass, which keeps an existing id and records it for the table of contents, and an image's attributes before Astro's image processing, which receives the `<img>`'s properties. The Astro plugin is tested against the Astro version it targets for both.

## 4. What the site emitter guarantees

The site emitter writes the site output so that the rules above are all a consumer needs:

- **Every heading ends in a marker with its page id**, one space after the heading's text. So the consumer's own slugger never runs on Ascribe content, and every heading id on the published page is one `ascribe check` validated, including ids numbered for duplicates and ids from `@id`. A heading whose page id is empty (a heading with no text) gets no marker.
- **Headings are ATX headings**, whatever the source used.
- **An image with attributes has a marker directly after it**, holding the image's attributes in canonical order (SPEC §8.3): every attribute the content model declares that the image writes or that has a default, then any it writes that the model doesn't declare, and last, with `[images] enlarge` on, as it is by default, an empty `data-ascribe-enlarge`, which lets a reader open the picture larger (element contract §13). So with it on every image has a marker; with `[images] enlarge = false`, an image with neither attributes nor defaults has none. A value set's members are joined with single spaces (`platform=cloud|on-prem` becomes `platform="cloud on-prem"`); other values are their text (a quoted string without its quotes and escapes).
- **A glossary link has a marker directly after it**, holding `data-ascribe-term` with the term's id ([content-model.md §8](content-model/content.md#8-glossary)). The link is the route of the term's heading on its glossary page, with the term's definition as its title (element contract §7). A link an author writes to a term's heading is a glossary link too, with its own text (SPEC §5.4).
- **A link out of a line has a marker directly after it**, holding `data-ascribe-release-line` with the line it leads to (SPEC §5.2, element contract §10). No other link has a marker.
- **Every page's frontmatter ends with `source`**, the page's path from the content root with `/` between its parts, as `_ascribe/permalinks.json` writes a permalink's `source` ([the permalinks file, output layout §1.2](output-layout/addresses.md#12-the-permalinks-list)). The generated schema types it as a string every page has (SPEC §9.6). A layout's edit link uses it, so it never depends on where the site output is.
- **The emitter writes markers nowhere else.** Raw HTML a writer writes passes through unchanged, as everywhere in the site output, so a writer who writes an `ascribe-attributes` element gets its effect. Element names starting with `ascribe-` belong to Ascribe ([content-model.md §10](content-model/content.md#10-widgetsname)), so there's no reason to. Since the emitter's own heading marker is always last, a writer's marker inside a heading never applies.

The element contract ([`packages/elements/CONTRACT.md`]({repo}/blob/v{version}/packages/elements/CONTRACT.md)) covers the custom elements, which are ordinary raw HTML to a renderer.

## 5. Everything else

Apart from markers, both implementations render CommonMark with raw HTML passed through unchanged (SPEC §9.5, "HTML passthrough"). In particular, the site output's custom elements are HTML blocks, and the markdown they wrap is parsed as markdown because the emitter puts blank lines around it (SPEC §9.4). An element with nothing inside, such as an empty widget, is its opening tag on one line and its closing tag on the next, so it's an HTML block of its own, never in a paragraph (element contract §0). An implementation may also enable GFM and typographic replacements, as Astro does by default. Typographic replacements leave a character escaped with a backslash as it is, as CommonMark has it, so the `\--out` the site output writes for literal text renders `--out`, never a dash. The fixtures avoid other content those would change, except inside markers, which they must not change.

### 5.1 A tested code block

A fenced code block whose info string has a `tested="…"` word after its language, as a `@snippet` of a tested example has (SPEC §4.8), is put in a figure with a caption: the block's title, when its info string has `title="…"`, then a `<div class="ascribe-code-tested">` holding the tested line, escaped as text. An empty tested line, `tested=""`, still makes the caption, with the `<div>` empty, which the element library's stylesheet reads "Tested".

Both are pairs of the info string, read as [SPEC §3.3.1]({repo}/blob/main/SPEC.md) reads them from the info string CommonMark gives, with its Markdown escapes taken off: a quoted value runs to its closing quote, inside it `\"` and `\\` escape, and the pair is followed by a space or the end. The site output writes a quote in a title as `\\"`, which CommonMark reads as `\"`. A word that isn't a pair, such as `title="say "hi""`, gives no title.

```html
<figure class="code-title"><figcaption>connect.ts<div class="ascribe-code-tested">Node 24.9.0 on Linux</div></figcaption><pre><code class="language-ts">…</code></pre></figure>
```

A block with no `tested` word is left as everything else is. The element contract's §9 says how the caption renders.

### 5.2 A code block's language

A fenced code block with a language renders with it as a class on its `<code>`, `<pre><code class="language-sh">`, as CommonMark renders it, and a renderer that highlights the code keeps that class on the `<code>`, so a reader of the HTML that converts it to text or Markdown names the block's language ([decision #1038]({repo}/blob/main/project-docs/decisions/1038-tab-labels-and-code-languages.md)). `@ascribed/astro` adds it to Shiki's output with a transformer of its own; a block Shiki highlights as `plaintext`, which it does for one with no language or one in a language it doesn't know, has none.

## 6. Constructs and fixtures

Each construct below has at least one fixture in [`tests/render/`]({repo}/tree/main/tests/render/), listed in its `fixtures.toml`. [`tests/render/README.md`]({repo}/blob/main/tests/render/README.md) says how implementations run the fixtures and compare HTML.

| Construct | Rule | What the fixtures check |
|---|---|---|
| `heading` | §2.1 | A marker ending an ATX heading gives it an id; the space before the marker goes |
| `heading-markup` | §2.1 | The marker follows code, emphasis, or a link, which stay as they are |
| `heading-setext` | §2.1 | Setext headings work the same way |
| `heading-closed` | §2.1 | An ATX closing sequence after the marker doesn't matter |
| `heading-empty` | §2.1 | A marker as a heading's only content |
| `heading-duplicates` | §3 | Headings with the same text keep the numbered ids they're given |
| `heading-protected` | §1 | Ids that inline parsing or typography would change (`__init__`, `--`, `...`) come through exactly |
| `image-inline` | §2.2 | `![alt](src)` followed by a marker |
| `image-title` | §2.2, §3 | The image's title stays next to the marker's attributes |
| `image-reference-full` | §2.2 | `![alt][ref]` followed by a marker |
| `image-reference-collapsed` | §2.2 | `![alt][]` followed by a marker |
| `image-reference-shortcut` | §2.2 | `![alt]` followed by a marker |
| `image-in-text` | §2.2 | Several images in one paragraph, with text directly after a marker |
| `image-in-link` | §2.2 | An image inside link text |
| `image-enlarge` | §2.2, §4 | With `[images] enlarge` on, each image's marker ends with an empty `data-ascribe-enlarge`, alone, after other attributes, and on an image inside a link |
| `image-enlarge-off` | §4 | With `[images] enlarge = false`, the same images without it: one with no other attributes has no marker |
| `image-ends-heading` | §2.1, §2.2 | A marker directly after an image that ends a heading applies to the image, not the heading |
| `link-inline` | §2.3 | `[text](href "title")` followed by a marker, with code as link text, and a marker after a space that doesn't apply |
| `link-ends-heading` | §2.1, §2.3 | A marker directly after a link that ends a heading applies to the link, not the heading |
| `link-line` | §2.3, §4 | Links out of a line, one with a title and code as its text, each followed by its marker |
| `attribute-values` | §1, §3 | Escaped quotes, ampersands, and angle brackets decode; spaces and commas stay |
| `not-a-marker` | §1, §2 | Markers after a space, mid-heading, or in a paragraph, and malformed markers, stay as raw HTML |
| `raw-html` | §5 | Custom elements wrapping markdown, `<details>`, and markers inside them |
| `widget-empty` | §5 | An empty widget after its heading, in a list item, and alone is an HTML block, with no paragraph around it |
| `for-agents` | §5 | The pointer for agents at the top of a page (element contract §8) wraps a paragraph whose links stay as written |
| `availability-row` | §5 | A table row's availability ends its first cell, its targets between the hidden `(Available: ` and `)` (element contract §4) |
| `availability-planned` | §5 | A planned target keeps its empty `planned` attribute, in a block's availability and a row's (element contract §4) |
| `code-tested` | §5.1 | A code block with a tested line alone, and with a title and a tested line, each in a figure with its caption |
| `escaped-dash` | §5 | An escaped `-` stays a hyphen in a paragraph, a link's text, and a table cell, where typographic replacements would make a dash of `--` |
| `operation` | §5 | An operation from `@operation` (element contract §11) is an HTML block holding its link, with an id and a summary, and deprecated with neither |
| `table-from-data` | §5 | A `@table` is an ordinary table: literal cells with `\|`, `*`, and `.` escaped, Markdown, code, and list columns, empty cells, and links resolved as in prose |
| `table-sourced` | §5 | From another repository's data, raw HTML is text and a `javascript:` or `data:` link or image is its text alone; from the project's own data, the same HTML and links pass through |

## 7. Source anchors
@id {permalink=true}: 7-source-anchors
@summary: With anchors on, every block of a rendered page carries the source file and lines it came from, so a reviewer's tools can point from the page back to the source.

With anchors on (`ascribe build --emit site --anchors`, and always in the editor preview), every block of a rendered page carries the source file and lines it came from, so a reviewer's tools can point from the page back to the source. With anchors off, which is the default, the site output is byte for byte what it is without this section, and nothing here applies.

### 7.1 What an anchor says

A block's anchor is two HTML attributes on the block's own element:

```html
<p data-ascribe-source="guides/install.md:12-14">…</p>
<pre data-ascribe-source="_fragments/prereqs.md:3-9" data-ascribe-via="guides/install.md:20">…</pre>
```

- **A block's source** is `<path>:<first>-<last>`. `<path>` is the content path of the file the block's text is written in, with `/` between segments on every platform, and each segment percent-encoded except for ASCII letters, digits, `-`, `.`, `_`, and `~`. `<first>` and `<last>` are line numbers counted from 1, in decimal, with `<last>` never less than `<first>`. A one-line block still writes both: `guides/install.md:12-12`.
- **An include** is `<path>:<line>`: the file holding the `@include` and its line.
- `data-ascribe-source` holds the block's source. When the block came through includes, `data-ascribe-via` holds them, outermost first, separated by single spaces. A block written in the page itself has no `data-ascribe-via`.

To parse one, split at the last `:`; the path can't contain an unencoded `:`. These are the same facts as the JSON output's `source` ([JSON output contract](json-output.md#4-blocks)), without byte spans.

### 7.2 Which blocks have one

Every block a reviewer could point at: headings, paragraphs, code blocks, lists and each list item, tables, block quotes, a paragraph holding only an image, thematic breaks, raw HTML blocks that start with an element, and each element the emitter writes (`ascribe-note`, `ascribe-steps`, `ascribe-tabs` and each `ascribe-tab`, `details`, `ascribe-availability`, `ascribe-operation`, project widgets, and `ascribe-group` and each element in it). Blocks inside containers have their own.

- An element that wraps the block after it (a line-form `@note`, `@steps`, `@details`, or widget) spans the directive and that block. A line-form directive whose text is its content (`@note: Text.`) gives that text's paragraph its own line too.
- `@summary` writes no element: the paragraph a `@summary` marks has its own anchor, its own lines, not the directive's, and `@summary: Text.` writes nothing, so it has none.
- A paragraph in a tight list has no element (CommonMark renders its text straight into the `<li>`), so it has no anchor: its item's anchor says where it is.
- A tab's label paragraph, `<p class="ascribe-tab-label">` (element contract §3), has no anchor: it's the tab's `label` again, as text, and the tab's anchor says where it is.
- The pointer for agents at the top of a page (`ascribe-for-agents`, element contract §8) has no anchor, nor does its paragraph: no source wrote it.
- A raw HTML block that doesn't start with an open tag (one that starts with a comment, a closing tag, or text) has no anchor.

### 7.3 How an anchor gets through the markdown pipeline

The emitter writes each anchor in one of two ways ([decision #688a]({repo}/blob/main/project-docs/decisions/688a-source-anchors-as-html.md) says why).

**On an element it writes itself**, as attributes of the element's opening tag, after its other attributes:

```html
<ascribe-note type="tip" label="Tip" data-ascribe-source="guides/install.md:9-11">
```

**Before a block the markdown pipeline renders**, as an **anchor comment**: an HTML comment on a line of its own directly before the block, at the block's indentation (inside the list item or block quote that holds it):

```markdown
<!--ascribe-anchor tag="p" source="guides/install.md:12-14"-->
Run the installer, then
restart your shell.

<!--ascribe-anchor tag="ul" source="guides/install.md:16-18" items="16-16 17-18"-->
- Linux
- macOS, with
  Homebrew
```

Exactly this form is an anchor comment: `<!--ascribe-anchor`, then one or more attributes written as a marker's are (§1: one space, a name, `="`, a value, `"`), then directly `-->`. Values are escaped as a marker's are. The attributes:

| Attribute | Meaning |
|---|---|
| `tag` | The element the block renders as: `h1`–`h6`, `p`, `pre`, `ul`, `ol`, `table`, `blockquote`, `hr`, or, for a raw HTML block, the name of the element it starts with, lowercased. Required. |
| `source` | The block's source (§7.1). Required. |
| `via` | The includes it came through (§7.1). Absent when there are none. |
| `items` | For a list, each item's lines, `<first>-<last>`, in order, separated by single spaces. An item's file and includes are its list's. |

A consumer without the plugin renders an anchor comment as an HTML comment: invisible.

### 7.4 Applying an anchor comment

A renderer applies each anchor comment, and removes it, along with the whitespace directly after it (a line ending, or the whitespace-only text node that holds it):

1. The **target** is what follows the comment after only whitespace: its next sibling, skipping whitespace-only text. When that is an element named `tag`, or raw HTML whose text starts with an open tag named `tag` (ASCII case-insensitive), it gets `data-ascribe-source` with the `source` value, and `data-ascribe-via` with the `via` value when there is one. In raw HTML, the attributes are written into its first tag, directly after the tag's name.
2. When the target is a `ul` or `ol` and the comment has `items`, and the list has as many `li` children as `items` has ranges, each `li` gets `data-ascribe-source` with the list's path and its range, and the list's `data-ascribe-via`. Otherwise its items get none.
3. Anything else, such as text, an element of another name, or no next sibling, is no target: the comment is removed and applies to nothing.

An attribute the target already has is replaced. Implementations apply anchors after the consumer's syntax highlighting (which keeps a code block's `<pre>`) and before anything that reads an element's properties. Highlighting that puts a titled code block in a figure with its title as the caption, as `@ascribed/astro` does (`<figure class="code-title">`), makes that figure the target of a `tag="pre"` anchor, so the block's change mark holds its caption.

### 7.5 The same page

With anchors on, each renderer's HTML equals its HTML with anchors off, once the `data-ascribe-source` and `data-ascribe-via` attributes are removed and compared as `tests/render/README.md` says: the same elements, nesting, and text, no list turned loose, and no paragraph added or lost. The emitter writes everything else exactly as it does with anchors off.

### 7.6 Fixtures

The anchor fixtures in [`tests/render/`]({repo}/tree/main/tests/render/) are written by the site emitter from a source in each fixture's `source/`, with anchors (`input.md`) and without (`unanchored.md`). Both implementations render `input.md` to `expected.html`, and check §7.5 on each fixture and on the pages of `examples/quill` in `tests/render/corpus/`.

| Construct | Rule | What the fixtures check |
|---|---|---|
| `anchor-markdown-blocks` | §7.3, §7.4 | Headings, paragraphs, code, a table, a quote, an image's paragraph, and a break get the anchor their comment names |
| `anchor-list-items` | §7.4 | A list's comment gives each item its lines |
| `anchor-tight-list` | §7.2 | A tight list's text has no paragraph and no anchor; a code block or list under it has one, and the list stays tight |
| `anchor-raw-html` | §7.4 | A raw HTML block gets its anchor in its first tag |
| `anchor-elements` | §7.3 | Elements the emitter writes carry their anchor on their own tag |
| `anchor-nesting` | §7.2 | Blocks in containers in containers each have their own anchor |
| `anchor-via` | §7.1 | A block from a fragment, and from a fragment in a fragment, lists its includes outermost first |
