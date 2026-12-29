---
type: reference
title: Output-layout contract
description: "Where `ascribe build` writes each build's output, how it records what it wrote, and how it replaces a previous output."
permalink: output-layout-contract
---

This contract says where `ascribe build` writes each build's output, how it records what it wrote, and how it replaces a previous build's output without ever deleting a file it didn't write. It's implemented once for every emitter, and the site emitter uses the same code; the Astro integration reads the output it describes.

## 1. Directory layout

```text
<output-dir>/                   [project] output-dir, default .ascribe/build
  .lock                         held while a build writes (§4)
  .staging/                     work in progress (§4)
  <build>/
    <emitter>/                  one emitter's output: the emitter root
    <emitter>.manifest.json     what that emitter root holds (§3)
  _ascribe/                     what the builds share, with [releases] (§1.5)
    versions.json
    manifest.json               what this folder holds (§3)
```

- `<build>` is the build's name from `ascribe.toml`, as written (`site`, `cloud`, `self-managed-3.3`). Build names are unique ignoring case (content-model.md, `model-build-name-case`), and start with a letter, so they can't clash with `.lock`, `.staging`, or `_ascribe`. A versioned build ([content-model.md §16](content-model/output.md#16-buildsname)) has one `<build>` for each live line: its current line is named as the build is, and each other `<build>@<line>`, such as `site@3.4`.
- `<emitter>` is `site`, `plain`, or `json`.
- Each emitter root is complete on its own: its pages, and a copy of every asset they use ([asset contract](assets.md)). Nothing is shared between emitter roots or builds, with one exception: `_ascribe/versions.json` ([§1.5](output-layout/versions.md#15-the-versions-file)), which says what each line of a versioned build knows about the others.

Besides pages and assets, Ascribe writes these files. Each but the shared manifest itself is `generated` in its folder's manifest (§3), and each path is in the emitter root but the last two, which are in `<output-dir>`. The format of each data file is on a page of its own, which keeps its section's number:

| File | Defined in | Written |
|---|---|---|
| `_ascribe/schema.ts` | SPEC §9.6 | In the site output, for every build |
| `_ascribe/permalinks.json` | [§1.2 The permalinks file](output-layout/addresses.md#12-the-permalinks-list) | In the site output, for every build |
| `_ascribe/pages.json` | [§1.3 The page records](output-layout/pages.md#13-the-page-records) | In the site output, for every build |
| `_ascribe/headers.json` | [§1.4 The headers](output-layout/host.md#14-the-headers) | In the site output, for every build |
| `_ascribe/nav.json` | [§1.6 The navigation](output-layout/pages.md#16-the-navigation) | In the site and JSON outputs, for every build |
| `_ascribe/help.json` | [§1.7 The help file](output-layout/help.md#17-the-help-file) | In the site output, for every build |
| `_ascribe/redirects.json` | [§1.8 The redirects](output-layout/addresses.md#18-the-redirects) | In the site output, for every build |
| `_ascribe/host/_redirects`, `_ascribe/host/_headers` | [§1.9 The host's files](output-layout/host.md#19-the-hosts-files) | In the site output, with `[consumer] host` |
| `llms.txt`, `<folder>/llms.txt` | [§1.1](#11-inside-an-emitter-root), below | In the plain output, with `[consumer] agents = true` |
| `_ascribe/versions.json` | [§1.5 The versions file](output-layout/versions.md#15-the-versions-file) | In `<output-dir>`, for a project with `[releases]` |
| `_ascribe/manifest.json` | [§1.5](output-layout/versions.md#15-the-versions-file), and [§3](#3-the-manifest) | In `<output-dir>`, beside `versions.json` |

### 1.1 Inside an emitter root

Pages mirror their source paths relative to the content root:

| Emitter | Page `guides/install.md` is written to |
|---|---|
| `site` | `guides/install.md` |
| `plain` | `guides/install.md` |
| `json` | `guides/install.json`, in the format the [JSON output contract](json-output.md) gives |

Only pages the build publishes are written (SPEC §9.3); fragments never are.

**With `[consumer] agents = true`** ([content-model.md §15](content-model/output.md#15-consumer)), the `plain` root is laid out by URL instead, so that copying it to the site's base path publishes what agents read:

| Emitter | Page `Guides/My Setup.md` is written to |
|---|---|
| `plain` | `guides/my-setup.md`: the page's Astro entry id with `.md` |

A folder's `index.md`, whose entry id is the folder's, is written as the folder's name with `.md` (`tips/index.md` is `tips.md`), and the root `index.md` stays `index.md`.

Each of these pages opens with the blockquote `> For the complete documentation index, see [llms.txt](<url>).` and a blank line, `<url>` being `llms.txt`'s absolute URL. After the page's title, and its availability line when it has one, comes a blockquote saying what the page is for: its page type with its first letter capitalized, then ` · ` and its description, the field its type marks `role = "description"`, as plain text on one line, as `llms.txt` shows it: `> Reference · Every option of ascribe.toml.` A page of the implicit `page` type, in a project that declares no types, has the description alone, a page without a description the type alone, and a page with neither no blockquote (decision #1028).

For a project with `[releases]`, the opening blockquote, and the summary of each `llms.txt`, ends with the releases the build describes, each target by its label. A project without `[releases]` writes neither.

- A line of a versioned build names its line: `This documentation describes Self-managed 3.5.` A page of a versioned build with more than one live line, which a blockquote naming its line follows (SPEC §9.4), leaves the line to that blockquote.
- A build that filters for a version names that version, and a build that filters for a target without lines names none.
- Any other build names each target's live lines, and when a target has a planned line, adds a sentence saying that what's marked planned is in none of them: `This documentation describes Ascribe 0.4.4. Anything marked planned isn't in that release yet.` The word is `[releases] planned-label`.

A link in these pages to a page the build publishes, a glossary link included:

- is the absolute URL of that page's Markdown version (`https://docs.example.com/docs/guides/my-setup.md`);
- has as its fragment, when it names a heading, the anchor a Markdown reader gives that heading there: the `github` slug of the heading's text as the page's Markdown writes it, numbered across the page as the slugger numbers. That's the heading's page id (SPEC §5.5), unless the heading has an `@id`, or is in a variant arm, whose label its heading ends with in the Markdown (SPEC §9.4); either way it's the heading the page id names on the page.

A link out of a line of a versioned build, a link to an operation, and the sections in `_ascribe/help.json` ([§1.7](output-layout/help.md#17-the-help-file)) keep the HTML address, as the `plain` output without agents does (decision #1023).

Beside the pages it holds `llms.txt`, and one `<folder>/llms.txt` per section when the index is split; both are `generated` in the manifest. `llms.txt` is the index of every page the build publishes and offers, in the sections of the build's navigation (the [navigation contract](navigation.md)):

- It's `# <name>`, a blank line, `> <summary>`, then a section each, `## <heading>` followed by a line per page, `- [<title>](<url>)` or `- [<title>](<url>): <description>`, with `<url>` the absolute URL of the page's Markdown.
- `<name>` and `<summary>` are the title and description of the page whose entry id is `index`; without one, the site's host and a fixed sentence.
- `<title>` is the page's title, never its `nav-label`. A page's description is the field its type marks `role = "description"` ([content-model.md §5.4](content-model.md#54-field-roles)), as plain text on one line (its Markdown's text: a link is its text).
- The first section is the content root's own page and its pages, in order, headed by the root's label, "Start" unless `ascribe.nav` gives another; a page beside a top folder with its name isn't among them, but first in that folder's section.
- Then each top section, in order, with its own page first and its nested sections' pages folded in, in reading order, headed by its `label` from `ascribe.nav`, else its own page's title, else the folder's name with `-` and `_` as spaces and its first letter capitalized. A section with no page to list is left out.

When `llms.txt` would be longer than 50,000 characters, it's split: the root file keeps the header and the root's section, and adds `## Sections` with a line per top section linking to `<segment>/llms.txt`, `<segment>` being the first segment of its pages' entry ids, described by its own page's description or "N pages". Each `<segment>/llms.txt` is a whole index of its own: the section's heading as its name, its own page's description (or a sentence naming the site and the section) as its summary, and the section. A file still over the limit is written, and `ascribe check` reports it (`llms-section-large`).

Every asset the pages use is under `_ascribe/files/`, mirroring its source path, linked by absolute URL, with its `url` in the manifest. The `site` and `json` roots don't change.

Assets go where the [asset contract §3](assets.md#3-where-copies-go) puts them: at their mirrored path, or, for links in the site output, under `_ascribe/files/`.

**`_ascribe/` is reserved** in every emitter root for files Ascribe places other than pages and assets inside the content root: assets from outside the content root (`_ascribe/up/`), the published files of the site output and of the plain output with agents (`_ascribe/files/`), the host's files (`_ascribe/host/`, [§1.9](output-layout/host.md#19-the-hosts-files)), and the generated files the table above lists. In the site output, `_ascribe/gone/` is reserved too: no file is written there, but that's where a site serves the page saying an address was retired ([§1.8](output-layout/addresses.md#18-the-redirects), `gone[].page`).

## 2. What Ascribe owns

Ascribe owns exactly these, and touches nothing else under `<output-dir>`:

- the files listed in a manifest (§3), the shared folder's included ([§1.5](output-layout/versions.md#15-the-versions-file));
- the manifests themselves;
- `<output-dir>/.staging/` and everything in it;
- `<output-dir>/.lock`.

Everything else under `<output-dir>` belongs to the user, even inside an emitter root. A user's file is never deleted, moved, or overwritten, and a build that would need to overwrite one fails instead (§4). A directory is removed only when a build empties it by removing files it owned.

**Links.** A build writes and removes only through real folders. It fails, naming the link and touching nothing, when a symbolic link (or, on Windows, a junction) is any of these:

- a folder on the way from the project's folder to `<output-dir>`, or `<output-dir>` itself;
- `<output-dir>/.lock`, `.staging/`, or a folder in it on the way to a build's staging;
- `<build>/`, an emitter root, or a manifest;
- a folder between an emitter root and a file the build writes or removes, or that file.

A link is never followed, replaced, or removed. The folders above the project's folder aren't looked at.

**`output-dir` outside the project.** `output-dir` may lead outside the project's folder with `..` (content-model contract). Ascribe then writes there as it would inside, under the same rules, and the folders on the way out of the project aren't checked for links: whoever set `output-dir` chose that folder.

## 3. The manifest

Each emitter root has a manifest beside it, `<output-dir>/<build>/<emitter>.manifest.json`, listing every file in the root that Ascribe wrote. It's JSON:

```json
{
  "format": "ascribe-manifest",
  "version": 1,
  "build": "site",
  "emitter": "site",
  "files": [
    { "path": "_ascribe/files/downloads/quill.yaml", "kind": "asset", "source": "downloads/quill.yaml",
      "url": "/docs/_ascribe/files/downloads/quill.yaml" },
    { "path": "_ascribe/up/shared/logo.png", "kind": "asset", "source": "../shared/logo.png" },
    { "path": "guides/img/settings.png", "kind": "asset", "source": "guides/img/settings.png" },
    { "path": "guides/install.md", "kind": "page", "source": "guides/install.md" }
  ]
}
```

| Field | Meaning |
|---|---|
| `format` | Always `"ascribe-manifest"`. A file at a manifest's path without it isn't a manifest, and isn't Ascribe's (§4). |
| `version` | The manifest format's version: `1`. A reader rejects versions it doesn't know. |
| `build`, `emitter` | Which output this is: the `<build>` and `<emitter>` of the emitter root. The shared folder's manifest ([§1.5](output-layout/versions.md#15-the-versions-file)) has `"_ascribe"` for both. |
| `anchors` | `true` when the site output has source anchors (`ascribe build --anchors`; [site-render contract §7](site-render.md#7-source-anchors)). Absent otherwise. |
| `files` | Every file in the emitter root that Ascribe wrote, sorted by `path`. |
| `files[].path` | The file's path relative to the emitter root, `/`-separated. A manifest is read as input, not trusted as Ascribe's own: a path that's absolute, has a `.` or `..` segment, or that the operating system reads as on a drive (`C:/x`, `C:x` on Windows) isn't a manifest's, and fails the build. |
| `files[].kind` | `"page"`, `"asset"`, or `"generated"` (anything else Ascribe writes, such as a schema). |
| `files[].source` | For a page or asset, its source path relative to the content root, starting with `..` for a file outside it. Absent for generated files. |
| `files[].url` | For an asset under `_ascribe/files/` (the site output's, or the plain Markdown output's with `agents = true`), its root-relative URL, which the consumer must serve it at ([asset contract §3.2](assets.md#32-placement-in-each-output)). Absent otherwise. |

The manifest lists files only. Directories are implied by their paths.

## 4. Replacing a previous build's output

A build writes to a staging directory and replaces the previous output only when it has succeeded. Each build-and-emitter pair is replaced separately: building one build, or one emitter, doesn't touch the others.

1. **Lock.** Take an exclusive advisory lock on `<output-dir>/.lock` (creating it if needed), held until the build ends and released by the operating system if the process dies. If another build holds it, fail: "another ascribe build is writing to `<output-dir>`".
2. **Read the previous manifest**, if there is one. A file at the manifest's path that isn't a manifest (§3) fails the build: Ascribe can't tell what it owns. So does a link on the way to where the build writes or removes (§2, **Links**), before anything is touched.
3. **Emit into staging:** `<output-dir>/.staging/<build>/<emitter>/`, removing any leftover staging for that pair first. If emitting fails, or the build has errors (SPEC §8.2: "a build MUST fail on errors"), remove the staging directory and stop. The previous output is untouched.
4. **Check before touching anything.** Fail, naming every problem, and leave the output untouched, if:
   - a file would be written where a file exists that the previous manifest doesn't list (a user's file is in the way);
   - a file would be written where a directory exists (even one holding only Ascribe's files: a directory is removed only when a build empties it), or a directory is needed where a file exists that the previous manifest doesn't list. A file the previous manifest lists, in the way of a directory, is Ascribe's: it's removed just before the directory is made;
   - two new files have the same path, or paths that differ only in case (they'd be one file on macOS and Windows).
5. **Record ownership first.** Write the manifest listing every file in the previous manifest *and* every new file. Write each manifest by writing a temporary file in `.staging/` and renaming it into place, so it's never half-written.
6. **Move the new files into place**, replacing the previous build's files at the same paths. A file whose content hasn't changed may be left as it is, so watchers such as Astro's dev server see only real changes.
7. **Remove stale files:** those in the previous manifest that this build didn't produce. Then remove any directory that this step emptied.
8. **Write the final manifest**, listing only this build's files, the same way as in step 5.
9. **Clean up:** remove the staging directory and release the lock.

**The invariant:** at every moment, every file Ascribe has written into an emitter root is listed in the manifest on disk. So if a build is interrupted, the root holds either the previous output or a mix of old and new files that are all listed, and the next build removes what it no longer produces. A user's file is never at risk, because Ascribe only deletes files a manifest lists.

A file listed in a manifest that the user has since edited is still Ascribe's: the next build overwrites or removes it. The output directory is generated; edit the source instead.

**An output no longer declared is left in place, except an archived line's.** A line moved to `[releases.<target>] archived` has its output removed by the next build, through its manifests, so `site@3.4/` goes once 3.4 is archived. Otherwise a build replaces only the outputs it writes, so a `<build>/` folder that `ascribe.toml` no longer declares, such as that of a build removed or renamed, or of a line taken out of `[releases]` altogether, stays as the last build that wrote it left it, with its manifests. Whatever deploys the output removes it, or deploys only the folders the current builds write.
