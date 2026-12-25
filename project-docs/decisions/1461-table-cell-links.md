---
section: The language
---

**A link in a `@table`'s Markdown cell is resolved and checked as a link in prose is, from the file the `@table` is written in.** A path is relative to that file, not to the data file, a `#id` alone names one of its headings, and an empty link's text is its target's title; every problem with such a link is reported at the directive line, since the data file has no place in the page to point at. SPEC §4.14's "SHOULD be a full URL" is replaced by this rule. Images in a Markdown cell aren't covered: they're written as they are. _Why:_ a broken link in a table passed the check, and a relative link built a broken page; the data's links are about the docs, so they're read as the docs' links. _From:_ the maintainer, in [issue #1461](https://github.com/ascribed-dev/ascribe/issues/1461), 25 December 2026.
