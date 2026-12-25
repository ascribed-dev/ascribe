---
section: The language
---

**A mistake in `[checks]` leaves out its entry, and the content model still loads.** An unknown check, a level that isn't one, a check that can't be set, or a mistake in `[checks.vale]` or `[checks.links]` is set aside (`ContentModel::set_aside`): `ascribe check`, `ascribe build`, and the editor report it as an error with the rest, so the check fails and checks everything else with the other entries in force; every other command prints a warning naming it on standard error and answers, and its JSON is as it would be without the mistake. A mistake anywhere else in `ascribe.toml` still stops every command. The content model contract's §25 says so. _Why:_ `[checks]` only sets how loudly each check speaks, and nothing about the pages depends on it, so one misspelt check shouldn't leave the agents working on a branch without `search`, `outline`, and the MCP tools. _From:_ Kyle, [#1473](https://github.com/ascribed-dev/ascribe/issues/1473), 25 December 2026.
