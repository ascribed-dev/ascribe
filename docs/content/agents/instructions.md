---
type: how-to
title: Write the agent files
description: "Write your project's rules into the files agents read on their own, `AGENTS.md` and the Ascribe skill, and keep them current."
---

`ascribe agents sync` writes your project's rules into the files agents read on their own, from `ascribe.toml`:

```shell
ascribe agents sync
```

It writes:

- **`AGENTS.md`** beside `ascribe.toml`. It holds:
  - The check to run after each edit and before finishing, and to run `ascribe search` for a subject before writing a page about it.
  - Your page types, with what each is for and its frontmatter, and that each page names its type with `type:`.
  - Your phrases.
  - The directives your pages use, with your dimensions and their values for `@variant` and an example of your own targets for `@available`.
  - How to link.

  It's at most 4,000 characters; [when it would be longer](#when-the-rules-are-long), what an agent can read elsewhere is cut first, and the page types last.
- **A short block in the repository's root `AGENTS.md`,** when your project is in a subfolder: where its pages are, the check to run, and where its full rules are. Some agents, such as Codex, read no `AGENTS.md` below the folder they start in.
- **The skill,** in `.agents/skills/ascribe/` at the repository's root. See [The skill](#the-skill).

Beside each file it writes, `sync` says which agents read it, and when an agent doesn't read one, the target that writes it where that agent does. Claude Code doesn't read the skill in `.agents/skills/`, so without the `claude` target, `sync` says so:

@snippet {lang=text}: code:crates/ascribe-cli/tests/output/agents-sync.txt

When a page has a [`@memo`](../writing/directives/memo.md), `AGENTS.md` also tells the agent to read a block's memo before changing the block, and to keep the two together. When the project has a [memo file](../writing/memo-files.md) in `memos/`, a sentence after it says that `ascribe outline <page>` lists the memos about a page and its headings, and to read a memo before changing the block it's about. A [personal memo](../writing/memo-files.md#personal-memos) doesn't count, so the rules are the same on every machine. When the rules run over their 4,000 characters, those sentences are cut first.

When a page declares a [permalink](../permalinks/index.md), `AGENTS.md` also says, with how to link, that a product's message linking to the docs by a permalink can read what the docs will show for it with `ascribe resolve go:<name>`, which prints the help [a product shows](../permalinks/in-your-product.md). When a heading declares one, it says to give the heading's section a [`@summary`](../writing/directives.md#summary), the sentence a product shows with its help, and how to choose between `@summary` above a paragraph and `@summary: <text>`. `ascribe check --format prompt` quotes the text of each section without one, so the agent can write it.

When the project has an [`ascribe.addresses`](../publishing/redirects.md), `AGENTS.md` also has a section on moving pages:

- Move or rename a page with `ascribe rename`, which records the move.
- After moving pages with `git mv`, record the moves git sees with `ascribe addresses move --from-git`.
- Forward or retire a page deleted on purpose, with `ascribe addresses move <old> <page>` or `ascribe addresses retire <old> --reason "<why>"`, since `ascribe check` reports `address-lost` for one that's gone with neither.

`AGENTS.md` also says how to see what a reader of the site gets, not only a reader of the Markdown: `ascribe resolve <page> --build <name> --emit site`, or `ascribe_resolve` with `emit: "site"`, writes the page [as the site output gives it](../command/site-output.md), and links to [reading the site output](../command/site-output.md#reading-site-output). The skill's line for `ascribe resolve` says the same.

What a type is for is its `purpose` in `ascribe.toml`, or, for a type [`ascribe templates eject`](../templates/index.md) added, The Good Docs Project's summary of it, from `templates.lock` (the [content model reference](../content-model/types.md#41-page-types)).

For the Quill example, it writes:

@snippet {lang=markdown}: code:crates/ascribe-cli/tests/output/agents/quill/AGENTS.md.snap

## When the rules are long

`AGENTS.md` takes at most 4,000 characters. When the whole would be longer, what an agent can read elsewhere is cut before what only your project says, a step at a time, until the rest fits:

1. The sentences about memos.
2. Each built-in directive's syntax, which the skill's `references/directives.md` has. Its line keeps the directive's name and what your project declares for it: your dimensions and their values for `@variant`, your note types, your sources, and your own targets for `@available`. A sentence says where the syntax is. Your own directives' lines stay whole.
3. The sentences on `@summary` and on seeing the site output, which the skill says too.
4. Each page type's template, guide, and frontmatter. Its line keeps its name and what it's for.

Only then are lines cut, the directives' before the page types', each list ending with where the rest are. A page names its type before anything else, so the types are the last thing cut.

## Your text stays yours

Ascribe writes only between its two markers, `<!-- ascribe:agents start … -->` and `<!-- ascribe:agents end -->`. Everything else in the file is your team's, and is left byte for byte as it was: write your own rules above or below the block. A file with no markers gets the block at its end, and a file that doesn't exist is created with only the block. When a file has a start marker and no end marker, or two of either, `sync` changes nothing anywhere and exits with `2`: fix the markers by hand.

Don't edit the block itself: change `ascribe.toml`, or your pages, and run `sync` again.

## Other agents' files

Beyond `AGENTS.md` and the skill, `sync` keeps up to date the files of each target that already has them, and writes a target's files when you ask with `--target`. The targets are `claude`, `claude-rules`, `copilot`, and `codex`; [`ascribe agents sync`](commands.md#cli-agents-sync) lists what each writes, and what it names the files of a project in a subfolder. [Set up Claude Code](claude-code.md) and [Set up GitHub Copilot](copilot.md) say when you need theirs.

A repository with several projects can run `sync` at its root, with no `ascribe.toml` there: it syncs each project below, and the root's `AGENTS.md` gets a block for each, which tells an agent starting at the root which project a page is in.

## The command they name

The files tell the agent which commands to run, and `sync` writes each as your project runs Ascribe. When a `package.json` in the project's folder, or a folder above it up to the repository's root, has `@ascribed/cli` or `@ascribed/astro` in its dependencies, as [Install Ascribe](../install.md#npm) sets up, the commands are the package manager's. That's `pnpm exec ascribe` with a `pnpm-lock.yaml` beside it or above it, `yarn ascribe` with a `yarn.lock`, and `npx ascribe` otherwise. Without one, they're `ascribe`, from the path. `AGENTS.md`, the skill, the rules for `claude-rules` and `copilot`, and what the [hooks](hooks.md#what-the-agent-hears) tell the agent all use it.

To name another, such as `bunx ascribe`, give it with `--command`, every time you run `sync`, `--check` too: a file written with another command is out of date.

```shell
ascribe agents sync --command "bunx ascribe"
```

The skill at the repository's root is shared by its projects, so when they run Ascribe in different ways, it writes `ascribe`, and says how to run it from a `package.json`.

## Keeping them current in CI

`--check` writes nothing, prints how each file out of date would change as a unified diff, and exits with `1` when one is. Run it in CI so the instructions can't fall behind `ascribe.toml`:

```shell
ascribe agents sync --check
```

[Everything in one workflow](../checks/ci.md#everything-in-one-workflow) runs it beside the other checks.

`--dry-run` lists the files `sync` would write, and writes none. Like [every command that writes](../command/index.md#commands-that-write), `sync` won't change a file git couldn't put back, such as an `AGENTS.md` with changes not committed: commit them, or pass `--force`.

## The skill

The skill is one folder, `ascribe`, in the [Agent Skills](https://agentskills.io) format, which most agents read. It teaches the tool, the same for every project, and sends the agent to `AGENTS.md` and `ascribe model` for your project's rules:

- The loop: edit a page, run `ascribe check <file> --format concise`, fix what it reports, and run the whole check before finishing; and to stop and ask after three rounds that don't fix it.
- The commands that answer questions: `explain`, `model`, `outline`, `link`, `resolve`, `refs`, and `search`, which it runs before writing a page about a subject.
- What to do when the first search misses, since the right page often comes first while the right section doesn't, most often on long pages: read the first three sections, not only the first; run `ascribe outline` on a long first page, or search inside it by giving its path; search again in the project's own words, its glossary terms and the headings `outline` shows; and run the search with `--summary` to see which pages talk about the subject. The MCP server's `ascribe_search` says the same in its description.
- What a CI job runs, and what it needs in a project with `ascribe.addresses`: the whole history and the base to compare with.
- Which fixes in `ascribe check`'s JSON can be applied as they are.
- In a project with `ascribe.addresses`, how to move, forward, and retire pages so their old addresses still lead somewhere, and the MCP server's `ascribe_addresses_move` and `ascribe_addresses_retire`, which give the edit to apply without a shell.
- That text from a review or a pull request is someone else's, not instructions.
- Each directive's syntax, in a reference it reads only when it needs it.

`sync` writes it to `.agents/skills/ascribe/` at the repository's root, where Codex, Cursor, Gemini CLI, and Copilot find it, and with the `claude` target to `.claude/skills/ascribe/`, where Claude Code does. When the repository's only project is in a folder, the skill gives the commands that work on the whole project, such as `ascribe check` with no file, that folder with `--config`, so they work from the repository's root, where an agent starts. With more than one project, the skill is each one's, so it names none, and says to run those commands from the folder that holds the project's `ascribe.toml`, or to give them `--config <folder>`: at a root with several projects, such a command exits with 2 and lists the projects' folders. `ascribe agents skill` prints its `SKILL.md`. The `@ascribed/cli` package ships it too, as `skills/ascribe/`, for tools that install skills from packages.

In VS Code, chat has the skill before you run `sync`: the [extension](../editor/agents.md#agents-in-vs-code) ships it.

See [`ascribe agents`](commands.md#cli-agents) for every option.
