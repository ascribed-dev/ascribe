---
section: The language
---

**An archive heads the content root's group with the root's label when `ascribe.nav` gives `folder = ""` a `label` or lists it after a top section, in the sidebar and on the contents page; a root group that comes first with no label still has no heading.** The label is the file's, else `Start`, as the site's sidebar has it. The archive contract says so in place of "the content root's pages first with no name". _Why:_ once decision [#1558](1558-root-section-order.md) let the root's group come after a section, a group with no heading read as more of the section above it, and a label the file gave was dropped. Heading the root's group always, with `Start` by default, as the site's sidebar does, was turned down, since it would change every archive already made. _From:_ Kyle, [#1634](https://github.com/ascribed-dev/ascribe/issues/1634), 28 December 2026.
