---
type: reference
title: "`@available`"
description: "Saying where content applies and its lifecycle state: availability specs, the planned line, and a table row's availability."
---

`@available` says where content applies and its lifecycle state. Unlike `@variant`, it doesn't select content: every reader sees it, marked with its availability.

```markdown
@available: cloud, self-managed preview 3.4
```

- At the top of a section, it applies to the section, and anywhere else to the block it touches ([binding](../syntax.md#binding-what-a-directive-applies-to)).
- For a whole page, use the frontmatter key [`available`](../frontmatter.md#reserved-keys), with the same spec.
- Several `@available` lines on one heading or block all apply: the content is available only where all of them allow it.

## Availability specs
@id {permalink=true}: availability-specs

A spec is a comma-separated list of [targets](../../glossary.md#target), each with an optional lifecycle:

| Spec | Meaning |
|---|---|
| `cloud` | Generally available on `cloud` |
| `self-managed 3.3` | Generally available on `self-managed` since version 3.3 |
| `self-managed preview 3.4` | In preview on `self-managed` since version 3.4 |
| `self-managed (preview 3.3, ga 3.5, deprecated 4.0)` | A history: each state lasts until the next begins |
| `cloud, self-managed preview 3.3` | Two targets |
| `self-managed preview planned` | In preview on `self-managed` from its planned line |

- A target is a dimension value, or a dimension's name, which stands for all its values. A dimension name takes a state but no version: `deployment beta`.
- A state is a lifecycle state: `preview`, `beta`, `ga`, `deprecated`, `removed`, or one the project declares. No state means `ga`.
- A history is in chronological order. A versionless target (declared in `ascribe.toml`) takes one state and no version.
- There are no ranges, alternatives, or negation. Commas separate targets; `|` belongs to `@variant`.

**Scope.** A section or block's spec can't go beyond the page or section around it: it can't add a target the enclosing scope doesn't list, or name an earlier version. Content with no spec inherits its enclosing scope's availability.

**Feature keys.** A spec that is a single word matching a key in `[features]` stands for that feature's declared spec, so a feature going GA takes one edit in `ascribe.toml`:

```markdown
@available: streaming-sync
```

Each build decides what happens to availability: `badge` keeps everything and marks it, and a filter such as `{ filter = "self-managed 3.3" }` removes what isn't available there.

## The planned line

Where a version goes, `planned` means the target's planned line in [`[releases]`](../../content-model/variation.md#121-releasestarget), so content for a release that hasn't shipped is marked without its number:

```markdown
@available: self-managed planned
```

- It reads as the line's version does, in a filter, a badge, and the checks: with 3.6 planned, `self-managed preview planned` is `self-managed preview 3.6`. Each target says its own, as `self-managed planned, edge beta planned`, and a history can end in one, `self-managed (preview 3.5, ga planned)`.
- The target needs exactly one planned line. With none, or with two, `planned` names no version, and it's an error at the word, [`available-planned-line`](../../checks/diagnostics/directives.md#ASC245): write the version, or declare the line. A versionless target or a dimension name takes no version, `planned` included.
- [`ascribe versions release`](../../versions/release.md#cli-versions-release) rewrites each `planned` for the target to the released line's version, so the availability marks say which release the content came in.
- It's a word, not a feature key: a feature's spec names its versions, and no state, dimension, value, or feature can be named `planned`.
- The editor offers `planned` after a target or a state when the target has one planned line, and its hover on a spec names the line.

## Table rows

A table row takes a spec from an attribute block at the end of its first cell, with the key `available`. Quote a spec that has spaces or commas:

```markdown
| Option | Meaning |
|---|---|
| `timeout` | Seconds to wait for the agent. |
| `stream` {available="self-managed preview 3.4"} | Streams results as they arrive. |
| `sync` {available=streaming-sync} | Keeps the local copy in sync. |
```

- The block goes last in the row's first cell, after a space, and isn't part of the cell's text. The header row can't have one.
- `available` is the only key a row takes. Its spec is checked like an `@available` line's, and can't go beyond the table's own availability.
- A `badge` build marks the row at the end of its first cell, and a filter build removes the row where it isn't available.

@intended {check=phrase-text-written}: An example of prose that says each release's value, which stays as written.
There's no form for part of a sentence: a filter would break the sentence, and a badge in the middle of one gets in the way. Write a value that differs by release as prose, such as "glibc 2.28 or later (2.39 for 0.1.1 and earlier)".

Specification: [§4.4]({repo}/blob/main/SPEC.md#44-available).
