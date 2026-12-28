---
type: reference
title: The status bar and Switch Project
description: "Ascribe's status bar item in VS Code, its project menu, Switch Project in a workspace with several projects, and what the status bar and the sidebar show while a server starts, fails, or isn't trusted."
---

While a page or an `ascribe.toml` is the active editor, the status bar names its project and the [build you're looking at](preview.md#the-build-youre-looking-at). Its icon shows the language server's state:

- A slashed circle before a page of the project has opened ("docs: not checked yet").
- A spinning arrow while the server starts.
- A book while it runs.
- An eye while the build lens dims by a build.
- A warning when the server failed.

While it runs, it also says which builds the Problems panel covers, such as "problems: this build only". Its tooltip gives the project's folder, its `ascribe.toml`, the `ascribe` binary in use, and the server's state.

![The status bar item in five states, one above another, each with its own icon.](../images/status-bar-light.png){scheme=light}
![The status bar item in five states, one above another, each with its own icon.](../images/status-bar-dark.png){scheme=dark}

## The project menu

Click the item, or run **Ascribe: Project Menu**, for a menu of the project: **Switch build**, **Check every build**, **Show output**, **Switch project** in a workspace with several projects, **Restart server**, and, for a page, **Dim what the build leaves out** and **Open preview**. The [Project view](project-view.md) has the same jobs for its project, and each does the same there.

## Switch Project

In a workspace with several projects, **Ascribe: Switch Project** chooses the project the [sidebar](sidebar.md) shows. It's in the Command Palette, the [Project view](project-view.md)'s title bar, and the status bar item's menu. With one project, it's in none of them.

It lists every project the editor found, the sidebar's first and marked, each with its folder, its server's state, and its `ascribe` binary. A server's state reads such as "running, site build", "not checked yet", or "failed". Each project has a button to show its server's output, and one to restart it when the server is running or failed. **Refresh**, in the list's title, asks the running servers for their builds again. Listing them starts no server.

The list leaves out [build output, dependencies, and what git ignores](settings.md#workspaces-with-several-projects).

Choosing a project shows it in the sidebar and starts its server, if it hasn't started. It's a jump, not a pin: the sidebar stays on it until a file of another project becomes active, then follows that file as before.

## While a server starts, fails, or isn't trusted

- In a workspace with no project, Pages says how to start one.
- Until a project's language server starts ([When servers start](settings.md#when-servers-start)), nothing has checked it. While no page of a project is active, the status bar says so, counting the projects when there are several, and its tooltip names them. Otherwise a file that isn't in a project shows nothing.
- In place of a page, This page says when no page is open, and when the page's language server is starting.
- When a project's server fails to start, Pages, Content model, and This page say so, with **Show Output** and **Restart**.
- While the project has several builds and the Problems panel holds the problems of the editor build alone, the status bar's tooltip says what the panel covers. Once you [check every build](problems.md#the-problems-panel), and until something changes, it doesn't.

In Restricted Mode, Ascribe runs nothing, since it would run the project's own `ascribe` binary:

- Pages says how to trust the folder.
- The Project view says so in place of the counts, with **Manage Workspace Trust**, and every action is off until you trust the folder.
- This page says Ascribe isn't checking the folder, with **Manage Workspace Trust**.
- The status bar shows **Ascribe: not checking**, and the Problems panel's "No problems" doesn't mean the project is clean. Click it to manage the folder's trust; once you trust it, Ascribe starts.
