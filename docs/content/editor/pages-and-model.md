---
type: reference
title: The Pages and Content model views
description: "The Pages and Content model views in the Ascribe sidebar in VS Code: the project's navigation and fragments, with their colors, menus, and filter, and what ascribe.toml declares and what uses it."
---

**Pages** and **Content model** come last in the [Ascribe sidebar](sidebar.md). Each shows the active file's project, named beside its title.

## Pages

**Pages** shows the project's [navigation](../navigation/index.md) in its order, then the fragments by folder, each with the files that include it. A page shows its [`nav-label`](../navigation/index.md#a-page-s-label), or else its title. Its tooltip counts the links and includes that reach it. **New Page**, in the title bar, starts a page ([Start a page](actions.md#start-a-page)).

![The Pages view for the project quill while the status bar shows the cloud build, with the pages that build leaves out dimmed.](../images/pages-light.png){scheme=light}
![The Pages view for the project quill while the status bar shows the cloud build, with the pages that build leaves out dimmed.](../images/pages-dark.png){scheme=dark}

Its sections start closed. Opening a page selects it in Pages and opens the sections above it, so you see the open page's path.

To change the order, drag a section or a page where you want it, and Pages writes `ascribe.nav`, unsaved. [Or drag them in the editor](../navigation/order.md#or-drag-them-in-the-editor) has how each drag is placed, **Place Here** for a page the file leaves out, and **Rename Label…**.

Pages updates when you save a file of the project, when a page is added or deleted, as you edit `ascribe.nav`, and when you switch to another project's file.

### Colors and marks

- A page or fragment with a problem is red for an error and yellow for a warning, as in the Explorer.
- A page the status bar's build leaves out is dimmed, title and icon, as the [build lens](preview.md#the-build-lens) dims text, and says "Not in" and the build's name in place of its path. It follows the build as you switch. A problem's red or yellow still shows over its dimming. The dimming is the file's, so the Explorer and the editor's tabs dim it too.
- A page `ascribe.nav` leaves out of its section's order comes last in the section, marked **not placed**.

### Menus and the filter

A page's menu has these, and a fragment's the last three:

- **Open Preview to the Side**, also the page's button.
- **Copy Link** copies the page's path from the content root, such as `/guides/install.md`: the link a page writes to it. Its published address is [This page](this-page.md#about)'s **Address** row.
- **Rename or Move…** asks for its new path and moves it as the Explorer does, the links to it following.
- **Find All References** lists the links and includes that reach it, in a peek at its start.
- **Reveal in Explorer**.

**New Page Here**, in a section's menu, starts a page in its folder ([Start a page](actions.md#start-a-page)).

**Orphans Only**, the filter button in the title bar, lists only the pages and fragments nothing links to or includes, each in its section or folder. It leaves index pages out. Choose it again to list everything.

## Content model

**Content model** lists the project's page types, phrases, features, glossary terms, dimensions, note types, widgets, and builds. Each entry but a build counts the places that use it, and a page type counts its pages. Builds have no count, since pages don't name them. An entry nothing uses is marked **unused**, a candidate to remove. Each dimension lists its values.

Clicking an entry or a value opens its declaration in `ascribe.toml`, or a glossary term's heading on its page.

- **Find All References**, in the menu of an entry pages use, lists those uses in a peek at its declaration. The counts are what it lists for the same entry. On a page type, it lists the pages whose `type` names it, at that value.
- **Rename…**, on a phrase or a dimension's value, asks for the new name and renames it everywhere, with the edits `F2` makes in a page, shown in the refactor preview first.
- **Insert at the Cursor**, on a phrase or a widget, inserts it at the cursor of the project's last Markdown editor. It runs **Insert a phrase** or **Insert a widget** with the entry chosen, and the editor comes to the front. Where the cursor is somewhere the action doesn't apply, it says where to put it and changes nothing.
- **Unused Only**, the filter button in the title bar, lists only the entries nothing uses.

Content model updates when you save a file of the project, when a page is added or deleted, and when you switch to another project's file.

## While a server isn't running

Neither view starts a server. In a workspace with no project, Pages says how to start one. When a project's server fails to start, both say so, with **Show Output** and **Restart**, and in Restricted Mode, Pages says how to trust the folder. [While a server starts, fails, or isn't trusted](status-bar.md#while-a-server-starts-fails-or-isnt-trusted) has the rest of what the editor shows then.
