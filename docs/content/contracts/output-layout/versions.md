---
type: reference
title: "Output-layout contract: the versions file"
nav-label: "The versions file"
description: "The format of `_ascribe/versions.json`: each versioned build's lines, and which line publishes each page at which route."
---

Part of the [output-layout contract](../output-layout.md), which says where each file is written, who owns it, and how a build replaces it.

## 1.5 The versions file

A project with `[releases]` ([content-model.md §12.1](../content-model/variation.md#121-releasestarget)) has `<output-dir>/_ascribe/versions.json`: for each versioned build, its lines and which of them publishes each page, at which route, so a site can link a page to the same page in another line.

- **Where it is.** It's above the builds' folders, the one file they share. It's owned through the folder's own manifest, `_ascribe/manifest.json`, in the format of [§3](../output-layout.md#3-the-manifest), so the rules of [§2](../output-layout.md#2-what-ascribe-owns) and [§4](../output-layout.md#4-replacing-a-previous-builds-output) hold for it as for an emitter root.
- **When it's written.** Every `ascribe build` of a project with `[releases]` writes it, for every versioned build, whichever builds it was asked for.
- **When it's removed.** The first build of a project without `[releases]` removes it, then the manifest, then the folder when nothing else is in it.
- **A folder that isn't Ascribe's.** An `_ascribe` folder that has files and no manifest isn't Ascribe's: a build that would write there fails and leaves it alone, and one that wouldn't leaves it alone too.

```json
{
  "version": 1,
  "builds": {
    "site": {
      "target": "self-managed",
      "label": "Self-managed",
      "lines": [
        { "line": "3.5", "status": "current", "build": "site", "base": "/docs/" },
        { "line": "3.4", "status": "live", "build": "site@3.4", "base": "/docs/3.4/", "ends": "2027-01-31" },
        { "line": "3.3", "status": "archived", "url": "https://archive.example.com/3.3/", "ended": "2026-06-30" }
      ],
      "pages": {
        "configure-legacy.md": { "lines": { "3.4": "/docs/3.4/configure-legacy/" }, "replaced-by": "configure.md" },
        "configure.md": { "lines": { "3.5": "/docs/configure/" }, "replaces": "configure-legacy.md" },
        "install.md": { "lines": { "3.5": "/docs/install/", "3.4": "/docs/3.4/install/" } },
        "webhooks.md": { "lines": { "3.5": "/docs/webhooks/" } }
      }
    }
  }
}
```

| Field | Meaning |
|---|---|
| `version` | The file's format version: `1`. A reader rejects versions it doesn't know. |
| `builds` | Each versioned build, by the name it's declared with, sorted by name. Empty when no build is versioned. |
| `builds.<name>.target` | The target the build is versioned by. |
| `builds.<name>.label` | The target's label (content-model.md, `labels`), or its name when it has none: what a banner calls the line, as in "Self-managed 3.4". |
| `builds.<name>.lines` | Its live lines, newest first, then its archived lines, newest first. |
| `lines[].line` | The line, as `[releases.<target>]` writes it. |
| `lines[].status` | `current` for the newest live line, `live` for each other, `archived` for a line in `archived`. |
| `lines[].build` | A live line's: the name of the line's output, `<build>/` under `<output-dir>`. An archived line has no output, and no `build` or `base`. |
| `lines[].base` | A live line's: the path the line's pages are under, starting and ending with `/`: the base path, then the line's number for every line but the current one. |
| `lines[].ends` | A live line's last day of support, `YYYY-MM-DD`, from `[releases.<target>] ends`. Absent when the project doesn't say. |
| `lines[].url` | An archived line's address, from its `url`. Absent when it has none. |
| `lines[].ended` | The day an archived line's support ended, from its `ended`. Absent when the project doesn't say. |
| `builds.<name>.pages` | Each page a line publishes, by its source path from the content root, sorted by path. |
| `pages.<path>.lines` | Its route in each line that publishes it, by line, newest first. A line that doesn't publish the page isn't in it. |
| `pages.<path>.replaces` | The page it says it replaces (SPEC §2.1), when that page is in `pages` too. Absent otherwise. |
| `pages.<path>.replaced-by` | The page that says it replaces this one, when that page is in `pages` too; the first by path when more than one does. Absent otherwise. A site lists a page's lines together with those of the pages these lead to, so a page's old and new addresses link to each other. |

A later version adds keys and changes none of these.
