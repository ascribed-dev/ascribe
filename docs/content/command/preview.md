---
type: reference
title: "`ascribe preview` and `export`"
description: "Preview a build's pages on this computer as you edit, or export them once to a folder of HTML: options, the files they write, where the preview listens, and exit codes."
---

`ascribe preview` serves a build's pages on this computer and renders them again as you edit, and `ascribe export` renders them once into a folder of HTML that needs nothing else. Both use the same renderer, which needs no Node and no Astro.

@include: ../_fragments/command-options.md

## `ascribe preview`
@id {permalink=true}: cli-preview

@summary
Shows a build's pages as readers see them, with nothing but the `ascribe` command: no Node, no editor, and no Astro. It renders them into `.ascribe/preview/`, serves the folder on this computer, and renders it again as you edit.

It checks the build as `ascribe check --build` does, and prints the problems as that prints them. Then it renders every page into `.ascribe/preview/` with the renderer [`ascribe versions export`](../versions/release.md#cli-versions-export) uses: each page is one HTML file with the element library's styles, a sidebar of the build's navigation, the page's contents (beside the text on a wide window, above it on a narrow one), the previous and next pages, and a search box. A page with errors is rendered as far as it goes: a link that leads nowhere is written as its text, and an image that isn't there as its description.

Then it serves the folder at `http://127.0.0.1:4880/`, and prints the address to open:

```text
checked 1 file for every build, 0 with problems: 0 errors, 0 warnings, 0 advice
rendered build `site`: 1 page, 0 assets, in .ascribe/preview
previewing build `site` at http://127.0.0.1:4880/
it renders again as the project's files change; Ctrl-C stops it
```

With `--open`, it opens that address in your default browser once it's serving.

Each page starts with a line saying it's a preview of the build and that the published site has its own look. Each page's title ends with the project's name, and the search box is labeled with it, when `ascribe.toml` names the project; without a name, they name the build. For a project read only through the preview, with no published site, name it and turn the line off:

```toml
[project]
name = "Field handbook"
preview-banner = false
```

[The content model reference](../content-model/index.md#3-project) has both keys.

When a page, a fragment, `ascribe.toml`, or a file a snippet takes code from changes, it checks and renders the build again, and prints what it found. A page open in the browser reloads within a second of the render, at the place you were reading, and a render with errors reloads it too, to show them. It runs until you stop it.

@include: ../_generated/cli-preview-options.md

### A page's addresses

Each page is the file of its path with `.html`, and the preview serves it at that address and at the address without `.html`, so a script that fetches each page by its route needs no extension:

| Address | What it serves |
|---|---|
| `/guide/setup.html` | The page `guide/setup.html` |
| `/guide/setup` | The same page, when there's no folder `guide/setup/` |
| `/guide/setup/` | A redirect to `/guide/setup.html`, so the page's relative links lead where they should |
| `/guide/` | The folder's `index.html`; `/guide` redirects to it |

A folder comes first: when `guide/` and `guide.html` are both there, `/guide` is the folder. An address has the case of the file's name, as on a published site: `/Change.html` finds nothing when the page is `change.html`, even on Windows and macOS, whose file systems would open it. An address with nothing there answers `404 Not Found` with a page that links to the closest page the preview has, by its path or its file name, when one is close.

### One preview of a project at a time

A project is previewed by one `ascribe preview` at a time. Run it again while one is running, from any folder of the project, and it renders and serves nothing: it says where the running preview is, and exits with `0`. With `--open`, it opens that preview in the browser. So a script or a shortcut that runs `ascribe preview --open` opens the docs whether or not they're already being previewed:

```text
build `site` of this project is already being previewed at http://127.0.0.1:4880/
```

With `--build` naming another build than the running preview's, it stops with an error instead, since both would render into `.ascribe/preview/`.

#### Where the running preview is

Once it's serving, it records where in `.ascribe/preview.json`, for a script to read, and removes the file when you stop it:

```json
{
  "url": "http://127.0.0.1:4880/",
  "build": "site",
  "pid": 4120
}
```

| Field | What it is |
|---|---|
| `url` | The address it serves at, which can be another port than 4880 when that one's taken |
| `build` | The build it shows |
| `pid` | Its process |

The file is written whole once it's serving, never half of it. A preview that's killed, rather than stopped with Ctrl-C, by closing its terminal, or by a request to end, leaves it behind; the next `ascribe preview` knows it's left over and replaces it. While it runs, the preview also holds a lock on `.ascribe/preview.lock`, which is how the next one knows.

#### On a drive without file locks

Some network drives and mounted folders don't support file locks. There, the preview warns once that it can't tell whether another preview of the project is running, and goes on: it renders, serves, and writes `.ascribe/preview.json` as it does elsewhere. A second preview of the project then serves too, at another port, and both render into `.ascribe/preview/`. Any other reason the lock can't be taken, such as a folder you can't write in, stops it with the error `preview_lock_unavailable`.

```text
warning: this file system doesn't support file locks (.ascribe/preview.lock: Operation not supported (os error 95)), so `ascribe preview` can't tell whether another preview of this project is running; it goes on without the lock
```

### Where it listens

Only this computer can open its address: it listens at `127.0.0.1` alone, answers only a request addressed to `127.0.0.1` or `localhost` with its port, so a web page elsewhere can't read it, and connects to nothing; `--open` starts the program your system opens addresses with, `xdg-open`, `open`, or `start`. It writes the preview in `.ascribe/`, which belongs in `.gitignore` ([Files Ascribe writes](project-files.md)).

### What it isn't

The preview isn't the published site, which looks the way its Astro project styles it ([Publish a site with Astro](../astro/index.md)), and isn't the editor's page preview or site preview, two of the four [previews](../glossary.md#preview).

### Exit codes
@id: preview-exit-codes

| Code | Meaning |
|---|---|
| `0` | The project was already being previewed, and it said where |
| `2` | It couldn't start: no `ascribe.toml`, a content model with errors, a build that isn't the model's, several builds and no `--build`, another build of the project being previewed, a preview that can't be written, or a port that can't be listened on |
| `130` | You stopped it |

Once it's serving, problems in the pages never stop it, and a content model that stops loading leaves the last preview served until it loads again.

## `ascribe export`
@id {permalink=true}: cli-export

@summary
Renders a build once into a folder of HTML that needs nothing else, for documentation that's read from a disk or a file share and never published. Open its `index.html` in a browser.

It checks the build as `ascribe build --build` does, and prints each error in full; with an error, it writes nothing. Then it renders every page into the folder `--to` names, with the renderer [`ascribe preview`](#cli-preview) uses: each page is one HTML file with the element library's styles, a sidebar of the build's navigation with a search box, the page's contents, and the previous and next pages. Beside them are a contents page and `all.html`, every page in one document for printing. Every link between them is relative, so the folder works opened from a disk, copied anywhere, or served at any address.

In a copy of `examples/quill`, `ascribe export --build cloud --to handbook` writes the `cloud` build:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/export.txt

`--build` is needed only when `ascribe.toml` has more than one build; of a versioned build, it's the current line, and [`ascribe versions export`](../versions/release.md#cli-versions-export) exports another. The pages carry no statement of what they are, as an archive's and a preview's do. Each page's title ends with the documentation's name, the title of the root page, or the build's name when there's no root page. Every page asks search engines not to list it, and the folder has a `robots.txt` that keeps crawlers out, since a folder like this is rarely meant for them. The [archive and export contract](../contracts/archive.md) has the folder's layout.

Run it again with the same `--to`, and it replaces what it wrote there before, removing the files of pages that are gone and nothing else. A folder that has other files in it is refused, and so is one `ascribe versions export` wrote, so an export never replaces an archive.

@include: ../_generated/cli-export-options.md

With `--format json`, it writes the document its [schema](../contracts/json-reports.md#ascribe-export) describes:

@snippet {lang=json, phrases=true}: code:crates/ascribe-cli/tests/output/export.json


### Exit codes
@id: export-exit-codes

| Code | Meaning |
|---|---|
| `0` | The folder is written |
| `1` | The checks found errors in the build; nothing was written |
| `2` | It couldn't run: no `ascribe.toml`, a content model with errors, a build that isn't the model's, several builds and no `--build`, or a folder that has other files in it or holds an archive |
