---
type: how-to
title: Put your pages in order
description: "Choose the order of a project's sections and pages and their labels, in `ascribe.nav` or by dragging in the editor."
---

A site's sidebar, previous and next, `llms.txt`, and an archive all take their order from the project's [navigation](index.md). A project has one before you write anything, [the default order](index.md#the-default-order): in each section, its own page first, then its pages by page type and title. This guide is for when you want another: a page earlier in its section, a section first, or a shorter label.

A section is a folder, and a page is in its folder's section. To put a page in another section, move the file, with [`ascribe rename`](../command/references.md#cli-rename) or in the editor; `ascribe.nav` only orders a section's pages. Links to the page and `ascribe.nav`'s names of it change with it.

## Write `ascribe.nav`

@steps
1. Run `ascribe model --section navigation` to see the navigation as it is now: each section with its label and folder, and its pages in the order the sidebar has them, each with its label and file. The editor's [**Pages** view](../editor/pages-and-model.md#pages) shows the same.
2. Add `ascribe.nav` beside `ascribe.toml`, and list the sections in the order you want them, each a `[[sections]]` table with its `folder`, from the content root, ending in `/`; `""` is the content root. A nested folder is a section of its own, with its own table.
3. For a section whose pages you want in another order, list its file names in `pages`, without the section's own `index.md`:

   ```toml
   version = 1

   [[sections]]
   folder = ""

   [[sections]]
   folder = "Reference/"

   [[sections]]
   folder = "Guides/"
   pages = ["My Setup.md", "Upgrade.md"]
   ```

   Whatever the file leaves out keeps the default order, after what it names. A nested section whose own page is beside its folder [moves with that page](index.md#a-nested-section-s-place), in its parent's `pages`. To put a top section before Start, the root's pages, list it before `folder = ""` ([Where Start sits](index.md#where-start-sits)).

4. For a large doc set, sort the top sections into parts, by product, workflow, or role: list each in a `[[parts]]` table with its `label`, in order, and give each top section's table, and the root's, `part = "<label>"`. A sidebar can show the parts above the groups, with `sidebarParts()` in `@ascribed/astro`, as Ascribe's own docs do; one drawn with `sidebar()` gets the groups in part order ([Parts](index.md#parts)).
5. To give a section a label other than its own page's title, add `label = "How-to guides"` to its table. To give a page a shorter label in the sidebar and in previous and next, give it a [`nav-label`](index.md#a-page-s-label) in its frontmatter.
6. Run `ascribe check`. A name that isn't a page, or a folder that isn't a section, is an error at the value, and the pages a section's `pages` doesn't name are advice, `nav-page-unplaced`, once for the section at its `pages`, naming them: `ascribe check --fix` adds them where they show now, and you move them from there. Every key and problem is in [the reference](index.md#the-file).

## Or drag them in the editor

In VS Code, the Ascribe sidebar's [**Pages** view](../editor/pages-and-model.md#pages) shows the navigation. Drag a page or a section to where you want it, and the view writes `ascribe.nav` for you as typing does, keeping its comments: the file opens with the change unsaved, and **Undo** takes it back, the file too when the drag made it.

- **Drag a section** onto another beside it, and it's put before it when you drag it up and after it when you drag it down. The sections beside it are listed in the file in the order they had, so nothing else moves.
- A section whose own page sits beside its folder is drawn [where that page sits](index.md#a-nested-section-s-place), and dragging it moves that page in the parent's `pages`.
- **Drag a page** onto another of its section the same way, or onto its section to put it first. The section's `pages` lists its pages as they stood, with the one you moved where you put it.
- **Drag a page onto another section**, or a page of one, and it asks first, since the page's address changes. On **Move**, its file moves to that section's folder, and the links to it and `ascribe.nav` follow, as they do when you move a file in the Explorer.
- A page `ascribe.nav` leaves out of a section that lists its pages is at the end of its section, marked **not placed**; **Place Here** in its menu adds it to the end of the section's `pages`. A page that's `unlisted` is in no sidebar, so it's marked **unlisted** instead, and needs no place.
- **Rename Label…** in a section's menu sets its `label` in `ascribe.nav`, and in a page's menu its `nav-label`, in its frontmatter, unsaved as a drag's change is. It offers the label as it's written; leave it empty for the default, which for a page is its title.

## Leave a page out

A page that's [`listing: unlisted`](../content-model/types.md#listing-a-page) is published at its address and left out of the navigation, so out of the sidebar, previous and next, and `llms.txt`. A page a build doesn't publish isn't in that build's navigation either.

## See also

- [Navigation](index.md), the file's keys, the default order, and its problems
- [Move a site's own list to the navigation](site-list.md), for a site an earlier `init` started with a list of its own
- [The sidebar](../astro/reference.md#sidebar), `sidebar()` and `neighbors()` in `@ascribed/astro`
- [The navigation contract](../contracts/navigation.md), `_ascribe/nav.json` in the site output
