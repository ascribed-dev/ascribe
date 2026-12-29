---
type: reference
title: Phrases, links, and images
description: "What a page writes in its prose: phrases, links between files, images, heading ids, and glossary terms."
---

A page's prose takes three things from Ascribe: phrases, links to other files, and glossary terms linked to their definitions. This page has those, and the rules Ascribe checks on links, images, and heading ids. Directives are in the [directive reference](directives.md), and how one is written in [directive syntax](syntax.md). Each section links to its part of the [Ascribe specification]({repo}/blob/main/SPEC.md), which has the exact rules.

## Phrases

([SPEC §5.1]({repo}/blob/main/SPEC.md#51-phrases))

A phrase inserts a string declared in `ascribe.toml`'s `[phrases]`, such as a product name, a version, or a URL base:

```markdown
Sign in to {cloud} and copy an API key.
See the [streaming API reference]({api}streaming).
```

- `{key}` is a phrase only when `key` is declared; otherwise it's literal text. Ascribe warns about undeclared `{key}` text in prose, since declaring the key later would silently change it. Write `\{key}` for text you mean.
- Phrases apply in prose, headings, link text, and link destinations, and in frontmatter fields declared with `phrases = true`.
- In a fenced code block, only when its info string has `phrases=true`: ` ```yaml phrases=true `. Never in code spans, indented code, or raw HTML.
- Values are inserted as literal text.
- `{{key}}` puts the value between literal braces, which is usually a leftover from another tool's templates; Ascribe warns.
- A phrase's value written out, `Quill 3.4.1` where `{product} {version}` would do, goes stale when the value changes: [`phrase-text-written`](../checks/diagnostics/content-checks.md#ASC288) reports it, with a fix that writes the phrase. Acknowledge text meant as written, such as a changelog's version, with `@intended {check=phrase-text-written}` above its block.

## Links

([SPEC §5.2]({repo}/blob/main/SPEC.md#52-links))

Links point at **files**, not URLs. Ascribe writes each output's URLs.

```markdown
[Rotate API keys](keys.md#rotate-keys)
See [](keys.md#rotate-keys).
```

- Paths are relative to the file, or to the content root when they start with `/`. `#id` names a heading on the target page by its id: one of its own, or one from a fragment it includes.
- The file, and the id, must exist. A link to a fragment is an error: link to a page that includes it.
- **Empty link text** is filled in with the target's title: the heading's text with an id, or the page's `title`.
- External URLs (`https://…`) pass through unchanged.
- A destination that looks like a published URL (`/guides/install/`) instead of a file gets a warning, and the editor offers to convert it.
- A link can't name a folder, though GitHub shows one. A link to a folder that's there (`../images/`) gets the same warning, which offers the folder's `index.md` when it has one, and never the page beside the folder with its name, though that page publishes at the folder's address.
- A folder in the content that holds an `ascribe.toml` is another project's, and its pages aren't this project's: a link to one is an error that names the other project, and a link to one of its folders gets the warning. When a [source](../content-model/sources.md) reads the file, the error names it [through the source](#a-file-outside-the-content).
- For a file that doesn't exist, the check names a page only when the path is near enough to it to be the one meant, such as `keys.md` for `key.md`.
- In each build, a link's target page must be published. To link from shared content to a page a build drops, put the link in a [`@variant`](directives.md#variant) alternative the same build removes.
- A link to an OpenAPI spec the content model declares, with an `operationId` as its fragment, `[Get a user](../api/openapi.yaml#getUser)`, is a link to that operation: the spec must have it, and each output writes the operation's address in the published reference. See [Link to your API reference](../openapi/index.md). An operation with no id is linked by its method and path, `#delete/users/{id}`, with Redoc 3: see [Link to an operation with no id](../openapi/no-id.md).

### A file outside the content

A link can name a file outside the content, such as a README or a design note elsewhere in the repository, through a [source](../content-model/sources.md) that `ascribe.toml` declares. Write the source's name, a colon, and the file's path in the source's folder, as a [`@snippet`](directives/snippet.md) names its file:

```toml
[sources.repo]
path = ".."
include = ["notes/**", "README.md"]
```

```markdown
See [the release notes](repo:notes/releasing.md#before-a-release).
```

- The file must be there, with exactly that name, and the source's `include` and `ignore` must take it in. With `#id`, the file must be Markdown and have a heading with that id: the slug of its text, or its `@id`, as a page's heading has.
- Each output shows the file's path in the source's folder as code, after the link's text: "the release notes (`notes/releasing.md`)". A link with no text shows the path alone. No output links to the file or copies it.
- `ascribe check` reports a file that isn't there, one the source's patterns leave out, and a heading the file doesn't have. In the editor, go to definition opens the file at the heading, and completion offers the source's files after the colon and the file's headings after `#`.
- Only a source with `path`, a folder in this repository, can be linked through. A source can't be named like a URL scheme, such as `https` or `mailto`, and a destination with any other scheme, such as `vscode:`, is an external link. A source can be named `data`, and then a link to `data:…` names a file through it; an image's `data:` URL is unaffected.

### Links between lines

In a build versioned by a target, a link to a page a line doesn't publish isn't an error: it goes to the page that [replaces it](frontmatter.md#a-page-that-replaces-another), or that it replaces, and otherwise to the page in the nearest line that has it. [Links between lines](../versions/lines.md#links-between-lines), in the release lines reference, has each step and what the output says about a link out of its line. `ascribe link --from <page> <target>` says where a link goes in each line.

## Images

([SPEC §5.3]({repo}/blob/main/SPEC.md#53-images))

Images are CommonMark images. Attributes, such as a width, go in a block directly after the image, with no space between; `ascribe.toml`'s `[images.attributes]` declares which are accepted.

```markdown
![The Quill settings page](settings.png){width=600}
```

- A local image must exist, and names must match exactly, including case.
- Ascribe warns about an image without alt text.
- The image is copied into each output, so outputs don't need the source files.
- An image file under the content root that no file shows or links to is reported as `image-unused` advice. When every image in a folder, and in the folders inside it, is unused, the folder is reported once, at its first image, and `ascribe check --format json` lists the others as its related places.

### A picture shown smaller than its file

On a published site, and in the pages of [`ascribe preview`](../command/preview.md#cli-preview), [`ascribe export`](../command/preview.md#cli-export), and [`ascribe versions export`](../versions/release.md#cli-versions-export), a picture the reader would see noticeably larger, such as a screenshot 1,600 pixels wide in a column of 700, is a link: a click, or Enter, opens it over the page, as large as the window allows and never larger than its file. A picture taller than the window, such as a long screenshot, fills the window's width and scrolls. Escape, the **Close** button, or a click beside the picture closes it, and focus goes back to the picture. The page needs nothing written for it.

A picture with a dark version in a `<picture>` opens the file for the color scheme the reader has when they open it. A click with a modifier key, such as Ctrl or Command, follows the link to the file instead, and with scripts off the picture isn't a link.

A picture opens only when the overlay would show it at least a quarter wider than the page does, so one shown at its own size, or a little under it, isn't a link and has no zoom pointer; that's worked out again when the window changes size. A picture that's already inside a link keeps that link. On a published site, a picture written as raw HTML is left as it is, since only the pictures Ascribe writes are marked for it.

To leave every picture of a project as it's written, with no link and no overlay, turn it off in `ascribe.toml`:

```toml
[images]
enlarge = false
```

A published site does this with `@ascribed/elements`' script, which `@ascribed/astro`'s `<Elements />` loads; see [Larger pictures](../astro/elements.md#larger-pictures).

## Heading ids

([SPEC §5.5]({repo}/blob/main/SPEC.md#55-heading-ids))

Every heading has an id: its [`@id`](directives.md#id) if it has one, and otherwise a slug of its text, computed the way the site's slugger computes it (GitHub's, for Astro). Links and includes name headings by these ids. Ascribe warns about a heading whose id could change without the heading being edited (its text has a phrase, or duplicates another heading's) and about a heading whose slug is empty; add `@id` to fix each.

For a heading that repeats another's, such as a `### Notes` under each `## …`, `ascribe check --fix` writes the `@id`: its parent heading's slug and its own, such as `beta-notes` under `## Beta`, or the next ancestor's too when that id is taken. The first heading with the slug keeps its id. A heading with an `@id` leaves the numbering, so the numbered ids after it can move, such as `#notes-2` becoming `#notes-1`. When a link or an include names an id that would move, the fix is left for you to choose, in the editor or with `ascribe check`, and says which.

## Glossary terms

([SPEC §5.4]({repo}/blob/main/SPEC.md#54-glossary-terms))

A glossary is a page, or several, that `[glossary] pages` in `ascribe.toml` lists, and each of its headings marked [`@term`](directives.md#term) is a term, defined by the paragraph under it. Ascribe links terms to their definitions in each built page, and you don't mark terms where they're used. A link you write to a term's heading, as `[build](glossary.md#build)`, is a use of the term too: it's how you link a `marked` term, which isn't linked automatically. See [`[glossary]`](../content-model/content.md#8-glossary).
