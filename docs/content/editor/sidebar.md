---
type: reference
title: The sidebar and the status bar
description: "The Ascribe sidebar in VS Code and its views, Project, This page, Pages, and Content model, in order, with the status bar item and switching the project they show."
---

The Ascribe icon in the activity bar opens the Ascribe sidebar. Its views, from the top, each with a page of its own:

- **[Project](project-view.md)**: the whole project, its server, its build, its actions, and what needs doing.
- **Review**, while review is on: see [The Review view](review.md#the-review-view).
- **[This page](this-page.md)**: what's known about the active page, with its connections and memos.
- **[Pages](pages-and-model.md#pages)**: the project's navigation, in its order, and its fragments.
- **[Content model](pages-and-model.md#content-model)**: what `ascribe.toml` declares, and what uses it.

The views follow the active editor, and show the active file's project, named beside Pages' and Content model's titles. They show nothing for a project whose server hasn't started: filling them never starts one.

[The status bar and Switch Project](status-bar.md) has the status bar item, which names the project too, with a menu of the Project view's jobs; choosing the project the views show in a workspace with several; and what each view shows while a server starts, fails, or isn't trusted.
