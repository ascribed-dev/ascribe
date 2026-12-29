---
type: reference
title: "`@intended`"
description: "Acknowledging a review check's problem with a reason: which checks it takes, where it's written for each, and what it reports when it covers nothing."
permalink: intended
---

`@intended` says that a problem a check reports is intended: you've looked at it and are keeping it. Write the check's name and why.

```markdown
@intended {check=link-external-broken}: help.example.com refuses link checkers; checked by hand.
Read the [vendor's deployment notes](https://help.example.com/deploy) first.
```

- **Only review checks,** whose next step is *review*, since what they report may be fine as it is, such as a page nothing links to. A problem that's always wrong is fixed instead. A review check the project raises to an error in [`[checks]`](../../content-model/checks.md#22-checks) can still be acknowledged. The [diagnostics reference](../../checks/diagnostics.md) says where each review check is acknowledged, and [Quieting a problem](../../checks/check.md#quieting-a-problem) compares `@intended` with the other ways to set one aside.
- **The names are Ascribe's.** A check is named as the diagnostics reference names it. The specification names no checks, so another tool that reads Ascribe may name its checks differently, and reports a name it doesn't know as an error, as Ascribe does ([`intended-check`](../../checks/diagnostics/sources.md#ASC143)).
- **Where it's written** depends on the check, which reports its problems at one kind of place:
  - **A block:** `@intended` directly above it, as above. It covers the check's problems anywhere in the block, including inside a container. Above a block of a fragment, it covers that block in every page that includes it.
  - **A heading:** `@intended` at the top of its section, among the directives under the heading. It covers the check's problems at the heading, and, when no blank line comes between, in the block directly under the `@intended` line, so a section's first block is acknowledged as any other block is. It covers nothing else in the section. An unused glossary term is acknowledged this way:

    ```markdown
    ## Workspace
    @term
    @intended {check=glossary-term-unused}: Linked from the product's own screens.

    The space a team's projects are in.
    ```
  - **A page or a fragment:** the [`intended`](../frontmatter.md#reserved-keys) frontmatter key, a list of entries with a `check` and a `reason`:

    ```yaml
    intended:
      - check: page-orphan
        reason: Linked from the site's sidebar, which Ascribe can't see.
    ```

  - **A content model entry or an image:** an [`[[intended]]` table](../../content-model/checks.md#intended-acknowledgements) in `ascribe.toml`.
- **The reason is required,** and is the rest of the line: `ascribe check` lists it with the problem it covers.
- **It changes no output.** Nothing renders for `@intended`, and the `intended` key isn't in any output's frontmatter.

An acknowledged problem isn't reported, but `ascribe check` and `ascribe build` count it in their summary (`1 acknowledged`), and list it, with its reason, in their [JSON report](../../command/index.md). When an acknowledgement covers nothing in any build, because the problem was fixed or the check changed, `ascribe check` reports it as advice, `intended-unused`, with a fix that removes it. That's reported only when every build is checked: not with `--build` or `--editor-build`, and not in the editor.

In the editor, a review check's problem has a quick fix, **Mark as intended, and write why**, that writes the acknowledgement in the right place for you to fill in the reason. Its placeholder reason is reported as an error until you replace it, so the fix alone silences nothing.

Specification: [§4.9]({repo}/blob/main/SPEC.md#49-intended).
