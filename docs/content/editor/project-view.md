---
type: reference
title: The Project view
description: "The Project view at the top of the Ascribe sidebar in VS Code: its top bar, its Actions, Health's counts and when each is current, About, edits to the whole project, and addresses lost."
---

**Project** heads the [Ascribe sidebar](sidebar.md). It's about the whole project, where [This page](this-page.md) is about one page, and it shows the same project as the views below it.

![The Project view for the project quill, with its name, folder, server, and Build switch at the top, then its Actions, Health, and About sections.](../images/project-light.png){scheme=light}
![The Project view for the project quill, with its name, folder, server, and Build switch at the top, then its Actions, Health, and About sections.](../images/project-dark.png){scheme=dark}

Its sections are **Actions**, open at first, then **Health** and **About**. Actions come first so they stay put as Health's counts change. The view has no badge: This page's badge is the one that counts what to do.

The view follows the file you're in, and stays on its project when you click in it or open a file of no project. It shows nothing for a project whose server hasn't started: filling it never starts one.

## The top bar

- **Show Output** and **Restart** do what the [status bar](status-bar.md) menu's **Show output** and **Restart server** do. They're there once the server has started, so you restart a failed server where you see it.
- **Build** is the build you're looking at, with every build of the project, and each line of a versioned build, to switch to. It's the same choice as the status bar's **Switch build** and the preview's **Build** picker. Switching it in any of them moves the others, the preview, and the [build lens](preview.md#the-build-lens).
- The gear opens [Project Settings](settings.md): the project's `ascribe.toml`, which everyone working on it shares. The button beside it opens VS Code's Settings at Ascribe's, which are yours alone.
- **Switch Project**, in the title bar, is there in a workspace with several projects: see [Switch Project](status-bar.md#switch-project).

## Actions

**Actions** act on the project the view shows, wherever the cursor is. They're in three groups, each under its label: **Check**, **Write**, and **Review and agents**. Each one's tooltip says how it runs:

| Group | Action | How it runs |
|---|---|---|
| Check | **Check Every Build** | The extension checks every build and puts their problems in the Problems panel |
| Write | **Apply Every Safe Fix** | The language server, as one edit, left unsaved: see [Edits to the whole project](#edits-to-the-whole-project) |
| Write | **Format Every Page** | The language server, as one edit, left unsaved |
| Write | **Build** | A task: `ascribe build`, in the terminal |
| Write | **Sync Agent Files** | A task: `ascribe agents sync`, in the terminal |
| Write | **Observe Examples** | A task: `ascribe observe`, in the terminal, in the folder of a source with [tested examples](../examples/tested.md). It lists the commands `ascribe.examples.toml` names and asks before running them. |
| Review and agents | **Start Review** | As **Ascribe: Start Review**: marks what changed in the preview, against a base it asks for. See [Review in the page preview](review.md). |
| Review and agents | **Prompt Agent to Fix This Project** | As **Ascribe: Prompt Agent to Fix This Project**: builds a prompt about the project's problems for your agent, without sending it. See [Prompt your agent](../agents/prompts.md). |

The tasks are in **Tasks: Run Task** too, and [Tasks](settings.md#tasks) says where they run.

## Health

**Health** counts what needs doing, in groups by when each count is from. **To do**, in its header, counts the counts above zero. Only the counts that need doing are shown: a group's counts of none are behind a **Nothing else to do** line, and a group with nothing to do is its head alone. A dash means the count isn't known now: the group's head says why, with the action that brings it current.

```text
Health                                   1 to do
  Every build · not checked yet    ▷ Check Every Build
    Problems                  —
    Tested examples           —
    Rechecks overdue           —
    Permalinks behind         —
  As you type
    Unused model entries      5 entries
    › Nothing else to do
  At the last save · 3:30 PM       › Nothing to do
```

| Group | Count | Counts | Opens |
|---|---|---|---|
| **Every build** | **Problems** | What the last **Check Every Build** found, an icon per severity with its count, leaving out a severity there's none of, as the status bar counts | The Problems panel |
| | **Tested examples** | That check's `example-stale` and `example-unobserved`: examples changed since they were tested, or never tested | The Problems panel, and the first of them in the editor |
| | **Rechecks overdue** | That check's `recheck-overdue` | The Problems panel, and the first of them in the editor |
| | **Permalinks behind** | That check's `permalinks-list-behind` | The Problems panel, and the first of them in the editor |
| **As you type** | **Pages nothing links to** | Pages and fragments nothing links to or includes | Pages, with **Orphans Only** on |
| | **Unused model entries** | Content model entries nothing uses | Content model, with **Unused Only** on |
| **At the last save** | **Agent files out of date** | What `ascribe agents sync --check` reports | **Sync Agent Files**, which names the files it would change and asks first |

In a project that keeps its addresses, a fourth group, **Against the base**, counts [Addresses lost](#addresses-lost).

### What a group's head says

A group's head says when its counts are from: "checked at 3:30 PM", "checked yesterday at 3:30 PM", "not checked yet", "checking…", "out of date" with why, or why its check couldn't finish. While its counts aren't current, the action that brings them current is at its head, once for the group: **Check Every Build**, or **Check Agent Files**.

A group's counts of none are behind one line under its other counts, **Nothing else to do**, which shows them. A group with nothing to do and nothing out of date is its head alone, with **Nothing to do** at its end. Each stays shown or hidden as you leave it.

Shown, a count of none is `0`, dimmed, and opens nothing. A count that isn't current shows a dash, and its group's head says why. A dash is never dimmed, and an out-of-date group has a warning icon, so none and not known never look alike. **To do** counts only the current counts above zero: a group that isn't current isn't a thing to do, and its head says so, with its action.

A count of problems has a tooltip that says it in words, such as "2 errors and 1 warning" or "1 warning and advice on 2 lines", and so does a screen reader. A screen reader reads a count's dash as its group's note.

### When each group goes out of date

The view never checks every build by itself, since that can take a few seconds on a large project. Each group goes out of date by its own rule:

- **Every build** goes out of date on any change to a file of the project, saved or not: a page, `ascribe.toml`, `ascribe.nav`, `ascribe.permalinks`, a memo, a template, or a file in one of its [sources](../examples/sources.md)' folders. A check that read files with unsaved changes says so: it reads files as they're saved.
- **Rechecks overdue** counts for the day the check ran, so it depends on the day as well as the files. When the check is current but from another day, that count alone is a dash, with its own note, such as "checked on 20 October; rechecks fall due by the day", and **Check Every Build** beside it.
- **As you type** comes from the language server, which reads your unsaved text, so its counts are current as you type. **Pages nothing links to** is its list of orphans, as Pages' **Orphans Only** has it, and **Unused model entries** its count of each content model entry's uses, as Content model's **Unused Only** has it. While the server is starting, or isn't running, they show a dash.
- **At the last save**: agent files are made from the content model and the pages, so most saves can change them. The view checks them when it first shows the project, and again after each save of a file of the project while it's showing, at most once every few seconds and never as you type. A change on disk that isn't a save, such as a `git checkout`, makes the count out of date, with **Check Agent Files** at the group's head.

### The last check, remembered

**Every build** is remembered between sessions, for each project in the workspace. When VS Code opens, the view reads the last check back as it first shows the project, which takes a moment ("reading the last check…").

A remembered check is current if no file of the project was modified after the check started, added, or removed: its counts are as if it had just run, with its problems back in the Problems panel. If one was, as a `git checkout` or a branch switch does, or a file of the project is open with unsaved changes, they're out of date, "the project changed after the check yesterday at 3:30 PM", with nothing put back.

Only names and modification times are compared, so a file put back with its old time isn't seen as a change, and in a source's folder only the files the source reads count. A check made by another version of the extension isn't remembered, nor one with more than 5,000 problems: the project is not checked yet.

## About

**About**, closed at first, says what the project is made of:

- Its content root.
- Its builds, with the editor build marked, and the release lines of each versioned build.
- Its [sources](../examples/sources.md), with those that have tested examples marked.
- Its page types, each with how many pages have it.

Its builds and page types are the language server's, so they're known once it runs. Its sources are what `ascribe model` says.

## Edits to the whole project

**Apply Every Safe Fix** applies every [safe fix](problems.md#apply-the-safe-fixes) of the problems the editor shows, in every page and fragment of the project, as **Apply the safe fixes in this page** applies one page's. They're the editor build's problems, the ones in the Problems panel. A problem only another build has, or one that takes every build to tell, is [`ascribe check --fix`](../checks/check.md#applying-the-safe-fixes)'s to fix.

**Format Every Page** formats every page and fragment, as [Format Document](writing.md#formatting) and `ascribe fmt` do. Both are in the Command Palette too, as **Ascribe: Apply Every Safe Fix** and **Ascribe: Format Every Page**, for the active file's project.

Each first says how much it changes and asks: "Apply 6 safe fixes in 4 files? They're left unsaved, to read before you save them." When there's nothing to change, it says so and asks nothing. If a file changes while the question is up, nothing is applied; choose the action again.

Each is one edit to the text the editor has, so a page you've changed and not saved is fixed or formatted as you have it, never as it is on disk. It opens the files it changes, unsaved, on purpose: on a large project an edit can change hundreds of files, and you can read each before you save it. **File: Save All** saves them, and **Undo** takes the edit back. When you undo, VS Code asks whether to undo the edit in every file it changed or only in the one you're in.

## Addresses lost

In a project that [keeps its addresses](../publishing/redirects.md), Health has a group after **Every build**, **Against the base**, with one count:

```text
  Against the base · main at 3:30 PM
    Addresses lost            1 page
```

**Addresses lost** counts the pages whose addresses the base published and nothing accounts for now, [`address-lost`](../checks/diagnostics/project-files.md#ASC255). It opens the Problems panel at `ascribe.addresses`, where its problems have their quick fixes. The head says which base it compared with, and when. A project without `ascribe.addresses` has no group.

The language server compares the addresses with the base's on its own, between checks:

- When the project loads.
- After a save.
- After a change on disk, such as a page deleted in the Explorer or a `git checkout`.
- As you edit `ascribe.addresses`, so a move's entry counts before you save it.

It doesn't compare as you type in a page. While the server is starting, or when the base can't be read, the count is a dash and the head says why, with the reason in the Problems panel.

The group's problems are in the Problems panel at `ascribe.addresses`, as **Check Every Build** puts them. **Check Every Build** replaces them with its own when it runs, so the same problem is never listed twice, and the server's next comparison replaces the check's.

## Keys and Restricted Mode

The view's sections stay open or closed as you leave them. **Escape** puts the cursor back in the editor.

In Restricted Mode, the view says Ascribe isn't running in place of the counts, with **Manage Workspace Trust**, and every action is off until you trust the folder. [While a server starts, fails, or isn't trusted](status-bar.md#while-a-server-starts-fails-or-isnt-trusted) has what each view shows then.
