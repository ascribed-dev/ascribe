---
type: reference
title: Set a problem aside
description: "The five ways to set aside a problem `ascribe check` reports, compared: acknowledging it, turning its check off or down, skipping its check in some files, and baselining it."
---

There are five ways to set aside a problem [`ascribe check`](check.md) reports to set a problem aside: acknowledge it, turn its check off, lower its check, skip its check in a few files, or baseline it. Each has its own rules:

## The five ways

| Way | What it covers | For how long | Reason | Read by |
|---|---|---|---|---|
| [`@intended`](../writing/directives.md#intended), the `intended` frontmatter key, or [`[[intended]]`](../content-model/checks.md#intended-acknowledgements) | One problem of a review check, at its place | For good | Required | Everything |
| [`[checks]`](../content-model/checks.md#22-checks) `<check> = "off"` | A content check, in the whole project | Until it's turned back on | None | Everything |
| `[checks]` `<check> = "advice"` or `"warning"` | Lowers a content check, in the whole project | Until it's set again | None | Everything |
| [`[checks.<check>] skip`](../content-model/checks.md#skipping-files) | A content check, in the files its patterns match | Until the pattern is removed | None | Everything |
| [`ascribe.baseline`](baseline.md) | Many advice-level problems, each by its problem | Until it's fixed and pruned | None | `ascribe check`, `ascribe build`, `ascribe report`, the editor, the hooks, and the MCP server |

## What they can't set aside

- **An error about whether the project is valid is never set aside,** by any of the five: a broken link, an unclosed container, or an unknown attribute makes a page wrong, and is fixed instead. These are the specification's diagnostics ([SPEC §8.2]({repo}/blob/main/SPEC.md#82-diagnostics)), and none is configurable. The five are for the [content checks](diagnostics.md#setting-a-checks-level), Ascribe's own checks of the content's quality.
- **A content check raised to an error isn't the same.** `[checks]` can raise a content check, such as `page-orphan = "error"`: its problems then fail `ascribe check` and stop `ascribe build`, as an error does, but the page is still valid by the specification. A review check raised this way can still be acknowledged with `@intended`, at whatever level the project gives it.
- **The baseline holds advice only.** A check raised to a warning or an error is reported, whatever the baseline lists. To baseline a check's warnings, lower it to `"advice"`, then run `ascribe baseline write` again; to put off its warnings in a few files and keep them everywhere else, name the files in its `skip`. A warning whose check `[checks]` can't set, such as a repeated heading's, is fixed instead; `ascribe check --fix` fixes the ones with a safe fix.

## Which to use

Acknowledge a problem the team has looked at and means to keep, with why, beside it. Turn off or lower a check the project doesn't need, which a reviewer sees in `ascribe.toml`. Skip a check in a few files the team won't fix, such as a page it's about to remove, and keep the check everywhere else. Baseline a backlog of advice, to fix at the team's own pace, so `ascribe check` reports only what's new.
