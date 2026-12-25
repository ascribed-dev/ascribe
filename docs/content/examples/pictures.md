---
type: how-to
title: Keep pictures current
description: "Write a record beside each screenshot saying what it was taken from, and have `ascribe check` say when the picture, a file it shows, or the release it was taken at has moved on."
---

A screenshot goes out of date faster than any other part of a page, and nothing on the page says when it has. A record beside the picture, `<image>.taken.toml`, says what it was taken from: the files of the screen it shows, the release it was taken at, or both. `ascribe check` compares the record with the project and says when the picture may no longer show what the page says.

@available: ascribe planned
Ascribe doesn't take the picture. The script that takes it writes the record, from the format below, and runs nothing else; `ascribe check` reads the record and never runs anything in it.

## 1. Write a record when you take the picture

Beside the image, with its name and `.taken.toml` after it, write the record. For `images/settings.png`, it's `images/settings.png.taken.toml`:

```toml
version = 1
image = "sha256-lf:9f2c…"
command = "node scripts/pictures.ts settings"

[release]
app = "2.3"

[files]
"code:src/settings-panel.ts" = "sha256-lf:41d0…"
```

A light and a dark picture are two images, so each has a record of its own. The record moves, merges, and is deleted with its picture.

## The record

- **`version`** is `1`.
- **`image`** is the picture's own hash. A picture replaced by hand no longer matches it, so an old record can't vouch for a new picture.
- **`command`**, optional, says how to take the picture again. It's shown in the problem `ascribe check` reports, and never run.
- **`[release]`** names, for a release target `ascribe.toml` declares in [`[releases.<target>]`](../content-model/index.md#contents), the line the picture was taken at, such as `app = "2.3"`.
- **`[files]`** names the files the picture was taken from, each by its address as a [`@snippet`](../writing/directives.md#snippet) writes it, `<source>:<path>`, with its hash. They're usually the source files of the screen the picture shows.

A record has `[release]`, `[files]`, or both: with neither, nothing says when the picture is stale.

A hash is `sha256-lf:` and the 64 lowercase hexadecimal digits of the SHA-256 of the file's bytes, with each CR LF read as LF, so a file hashes the same on a Windows checkout and a Linux one. It's the hash an observation of [tested examples](tested.md) records. In Node, a script can write it like this:

```js
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";

// The file's bytes, each CR LF read as LF, hashed with SHA-256.
export function hash(path) {
  const text = readFileSync(path).toString("latin1").replaceAll("\r\n", "\n");
  return `sha256-lf:${createHash("sha256").update(text, "latin1").digest("hex")}`;
}
```

A record that can't be read, because it isn't TOML, has another `version`, has a key the format doesn't have, or names a release target or a source `ascribe.toml` doesn't declare, is reported as [`image-record-invalid`](../checks/diagnostics/output-checks.md#ASC304), a warning, at each place a page shows the image.

## When a picture is stale

`ascribe check`, the editor, and `ascribe build` report [`image-stale`](../checks/diagnostics/output-checks.md#ASC303) at each place a page shows the image, when:

- **The picture changed** since the record was written: its hash isn't `image`.
- **A file in `[files]` changed**, or is gone: its hash isn't the one recorded. A file of a source in another repository isn't compared, since its copies hold only the files snippets show.
- **The release moved on:** the line in `[release]` is behind its target's current line, the first of its `live` lines, by more lines than `[checks.image-stale] limit` allows. The lines counted are the ones `[releases.<target>]` declares, `live`, `archived`, and `planned`, later than the recorded one and no later than the current one.

A changed file doesn't always change what the picture shows, so `image-stale` is advice: it's shown, and doesn't fail the check. To make it fail the check, raise it, and to let pictures stay a release or two behind, set its `limit`, a number of lines, which is 0 unless set:

```toml
[checks.image-stale]
level = "warning"
limit = 1
```

To clear the problem, take the picture again and write its record again. When a file changed in a way the picture doesn't show, write the record again with the file's new hash, and keep the picture.

## What it doesn't do

- It doesn't compare commits: a record names files and their hashes, so checking needs no history.
- It doesn't write the record. A command that does is a possible later step; the format is here so a script can write it now.

## See also

- [Show what an example was tested with](tested.md), the same idea for code.
- [`[checks]`](../content-model/checks.md#22-checks), for a check's level and limit.
