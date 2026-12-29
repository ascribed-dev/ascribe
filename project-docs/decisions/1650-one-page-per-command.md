---
section: The docs and the site
---

**Each `ascribe` command's reference is on a page whose title names it, and a contract's link to a section that moves follows it without changing what the contract says.** `ascribe check` keeps `docs/content/checks/check.md`; `ascribe build`, `ascribe preview` with `ascribe export`, and `ascribe fmt` have pages in `docs/content/command/`, and the five ways to set a problem aside are compared in `docs/content/checks/set-aside.md`. The archive and export contract's link to `ascribe export` now names `docs/content/command/preview.md#cli-export`; its rules are unchanged. _Why:_ one page held five commands under a title that named four, so a reader or a search for `export` didn't find it, and a link into a moved section is an error the contract can't keep. _From:_ Kyle, in [#1650](https://github.com/ascribed-dev/ascribe/issues/1650), 28 December 2026, from the docs review of that day.
