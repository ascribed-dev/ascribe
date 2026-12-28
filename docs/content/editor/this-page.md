---
type: reference
title: The This page view
description: "The This page view in the Ascribe sidebar in VS Code: what's known about the active page, its About and Health rows and what each measures, its connections, memos, and old addresses, and its keys."
---

**This page**, in the [Ascribe sidebar](sidebar.md), says what's known about the page you're working in. Its sections are **About**, **Health**, **Connections**, and **Memos**. While review is on, **Review** comes after About ([Review in the page preview](review.md#the-review-view)).

![The This page view beside the page Install the Quill agent, with its About, Health, Connections, and Memos sections for the heading under the cursor.](../images/this-page-light.png){scheme=light}
![The This page view beside the page Install the Quill agent, with its About, Health, Connections, and Memos sections for the heading under the cursor.](../images/this-page-dark.png){scheme=dark}

Only About starts open. The other headers say whether to open them: Health's count of the rows that warn, such as "2 rows warn", Connections' heading, and Memos' "none". The view's badge shows Health's count, so you see it with This page collapsed or Health closed. Its badge goes when you move to another page while the view is collapsed, until you open it again.

The head at the top shows the page's title, its type ("fragment" for a fragment), and its path, so About doesn't say them again. The title draws its code spans as code where its type's `title` field reads them ([`inline = "code"`](../content-model/index.md#53-code-in-a-field)).

## Which page it shows

This page shows the last editor of a page that was active. Clicking in the view, or moving to the preview, another view, a panel, or a file that isn't a page, leaves it on its page. When that page's editor closes, it shows the page of the editor that takes its place. It shows nothing for a project whose server hasn't started: filling it never starts one.

It updates as you move between pages and headings, while it's open, and unsaved edits count. As the cursor moves and the checks run, it changes what it says in place, keeping its scroll and the row you're on.

## About

**About** says what the page is: where it is, and where it's published and listed. **Address** is always there, and **Markdown** for a page. Each other row shows only when it has something to say. A row with somewhere to go opens it:

| Row | Says | Opens |
|---|---|---|
| **Address** | The page's address from the host's root, such as `/guides/install/`; "only where it's included" for a fragment | The page on the live site, when the project names its [`site`](../content-model/output.md#consumer) |
| **Markdown** | Its Markdown version's address, or "not published" | Its Markdown version on the live site |
| **Availability** | The page's own `available` | Nothing |
| **Builds** | "Published by site, agents; left out by cloud", with why in its tooltip | **Switch Build**, to see the page as a build publishes it; **Dim What the Build Leaves Out** shows what that build leaves out of it |
| **Listing** | "Listed (the default)" or "Unlisted, by `[listing.folders]`" | The page's own `listing`, or the rule in `ascribe.toml` |
| **Permalink** | A [permalink](../permalinks/index.md) the page or one of its headings declares, one row each, with its summary in its tooltip | Its `permalink` or its `@id` line |

A fragment has no builds, listing, or size of its own: it's published only where it's included.

### What About's rows read

- **Address** is written as the site output's links write it. It opens the site's origin and the address, in your browser, after VS Code asks about a domain it doesn't trust yet. That's the published site, not your branch: a page that's new or moved on your branch isn't there yet, and the row's tooltip says so. Without a `site`, for a fragment, and where the build the status bar shows leaves the page out, it's text and opens nothing.
- **Markdown** says "not published" when the project publishes no Markdown versions ([`[consumer] agents`](../content-model/output.md#consumer), on by default with a `site`). It opens its Markdown version as Address opens the page. A fragment's address is only where it's included.
- **Builds** names the builds that publish the page and the ones that leave it out.
- **Listing** is what [`pages.json`](../content-model/output.md#17-listing) says of the page, and the rule that sets it.
- **Permalink**'s tooltip has the summary a product shows with its help, as [`help.json`](../permalinks/in-your-product.md#writing-summaries) writes it in the editor's build: the section's `@summary`, or the page's description for its own. Or it says the section has none, which [`summary-missing`](../checks/diagnostics/content-checks.md#ASC252) reports when it's turned on.

### Old addresses

In a project that [keeps its addresses](../publishing/redirects.md), About has an **Also answers at** row after **Markdown** for each old address an entry of `ascribe.addresses` leads to the page. These are the redirects the build writes to it, such as `/docs/guides/my-setup` on a page moved from `guides/my-setup.md`. Its tooltip names the entry. A row goes when the entry does, and an entry you've added and not saved counts.

## Health

**Health** has every row that can warn. **Problems** is always there, and **Size** for a page. Each other row shows only when it has something to say, apart from **Description**, which shows "missing" when the page has none:

| Row | Says | Opens |
|---|---|---|
| **Problems** | The page's problems, an icon per severity with its count, or "none" | The Problems panel, kept to the page |
| **Description** | Its length, or "missing" | The field in the frontmatter |
| **Recheck** | "overdue, since 3 October" or "due in 12 days" | The field |
| **Template** | "2 placeholders left, how-to template": what its [type's template](../templates/index.md#whats-left-to-fill-in) still leaves to fill in | **Go to Next Placeholder** |
| **Size** | "31,200 of 50,000 characters, in site" | Nothing; its tooltip says which build and the limit |
| **Example** | Each [tested example](../examples/tested.md) the page shows, with its state | The file its `@snippet` shows, beside the page |

Each row says its state first, in the warning color, and only when there's something to do: "changed since it was tested" before an example's address, "too long" before a description's length. Each row that warns is marked with the warning icon.

### What Health's rows measure

- **Problems** is VS Code's problems for the page, counted as the status bar counts them, leaving out a severity there's none of. Its filter's **Show Active File Only** keeps the Problems panel to the page. Its tooltip says the count in words, such as "2 errors and 1 warning" or "1 warning and advice on 2 lines", and so does a screen reader.
- **Description** is shown "missing" where [`page-description-missing`](../checks/diagnostics/content-checks.md#ASC150) reports the page. Its length is its field's default's when the page leaves the field out or empty. It's measured against the 300 characters its line in `llms.txt` reads best under, when the project publishes one, and led by "too long", with a warning, only where [`description-too-long`](../checks/diagnostics/output-checks.md#ASC163) reports it.
- **Recheck** comes from the field with the [`recheck-date` role](../content-model/index.md#54-field-roles), as [`recheck-overdue`](../checks/diagnostics/content-checks.md#ASC153) compares it with today, with a warning only where that check reports the page.
- **Size** is the page's Markdown in the build where it's largest, measured as [`page-size`](../content-model/checks.md#22-checks) measures it. It's shown always, so a page is seen growing toward the limit, and led by "too large" once it reaches it.
- **Example** is each tested example a `@snippet` of the page shows: its state first, tested, changed since it was tested, or not tested, then its address, what it was tested with, and the heading it's under.

## Connections

**Connections** lists what links to the page, what includes it, and what it includes. With the cursor under a heading, it narrows to that heading's links and the includes of its section, whichever page they reach it through. Includes stays the page's.

- A file is named, with its folder beside it when it's in one. An include is shown as the page writes it, with the file it reaches beside it when that says more.
- Each item opens its link or include. An include opens in the editor group beside the page's, with the focus left in the view, and This page stays on the page.

## Memos

**Memos** lists the [memo files](actions.md#memo-files) about the heading, or about the page outside any heading, including memos about a block in it. A personal or outdated memo is marked. Each item opens its memo.

## Keys and screen readers

Open or close a section and it stays that way on every page. The rows wrap, so each shows all it says at any width, with more in its tooltip. An open section's header stays at the top of the view while you scroll through its rows.

**Tab**, or **Up** and **Down**, moves between the section headers and the rows that open something. **Enter** or **Space** opens a section or a row. **Escape** puts the cursor back in the page.

When no page is open, when the page's language server is starting or failed to start, and in Restricted Mode, the view says so in place of the page: see [While a server starts, fails, or isn't trusted](status-bar.md#while-a-server-starts-fails-or-isnt-trusted).
