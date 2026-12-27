// What the This page, Pages, and Content model views show, worked out from
// plain values so the unit tests can check it without VS Code.

import * as path from "node:path";
import { pageDetail } from "../preview/reviewText.js";
import { comparable, within } from "../projects.js";
import type { ServerState } from "../serverState.js";
import type {
  ChangedPage,
  InventoryEntry,
  InventoryFragment,
  InventoryPage,
  InventoryResult,
  InventorySection,
  InventoryValue,
  LeftOut,
  LspRange,
  ModelKind,
  PageAbout,
  PageExample,
  PageHealth,
  PageInclude,
  PageMemo,
  PagePermalink,
  PagePlace,
  PageResult,
} from "../shapes.js";
import { problemsText } from "../problems.js";
import type {
  ProblemCounts,
  ThisPageAnswer,
  ThisPageHead,
  ViewItem,
} from "../webview/viewProtocol.js";

export type { ProblemCounts };

/** How an item of a view looks. */
export interface ItemLook {
  label: string;
  /**
   * A row's state, which This page draws first, as a colored label, before
   * its description: "tested", "too long", "1 warning".
   */
  state?: string | undefined;
  description: string;
  tooltip: string;
  /** A codicon. */
  icon: string;
  /** Whether it's dimmed: an entry nothing uses. */
  dimmed: boolean;
  /** Whether it has children. */
  expandable: boolean;
  /** Whether it starts expanded, when it has children. */
  expanded?: boolean;
  /** Its context value, which its menu's commands are shown by. */
  context?: string | undefined;
}

// Pages.

/** An item of the Pages view: the navigation's sections, then the fragments by folder. */
export type PagesNode =
  | {
      kind: "section";
      section: InventorySection;
      /** The section it's nested in; `undefined` for the root. */
      within: InventorySection | undefined;
      /** Whether it sits among its parent's pages, where its page beside the folder sits. */
      placed: boolean;
      parent: PagesNode | undefined;
      children: PagesNode[];
    }
  | {
      kind: "page";
      path: string;
      page: InventoryPage | undefined;
      /** The section it's a page of. */
      section: InventorySection;
      /** Whether it has its place in `ascribe.nav`: one that isn't is marked. */
      placed: boolean;
      /** Whether it's `unlisted`, so no sidebar shows it: it's marked so. */
      unlisted: boolean;
      /** Whether it's its section's own page, which is first and doesn't move. */
      own: boolean;
      parent: PagesNode;
      children: PagesNode[];
    }
  | { kind: "fragments"; parent: undefined; children: PagesNode[] }
  | { kind: "folder"; folder: string; parent: PagesNode; children: PagesNode[] }
  | { kind: "fragment"; fragment: InventoryFragment; parent: PagesNode; children: PagesNode[] }
  | { kind: "includer"; path: string; parent: PagesNode; children: PagesNode[] };

/**
 * The Pages view's top level: the root section, Start, with its own page
 * and its pages, after the top sections `ascribe.nav` lists before the root
 * (decision #1558); each top section, in the navigation's order, a top
 * section's own page beside its folder heading it rather than among Start's
 * pages, as `sidebar()` and `nav.json` have it (decision #610); then the
 * fragments by folder. Every node knows its parent and its children. With
 * `orphansOnly`, only the pages nothing links to or includes, and the
 * fragments nothing includes, in the sections and folders they're in.
 */
export function pagesRoots(inventory: InventoryResult, orphansOnly = false): PagesNode[] {
  const roots = allPages(inventory);
  if (!orphansOnly) return roots;
  const orphans = new Set(inventory.orphans);
  return roots.flatMap((node) => {
    const kept = keptOf(node, undefined, orphans);
    return kept ? [kept] : [];
  });
}

/**
 * A copy of `node` with only its orphans under it, under `parent`; nothing
 * when none is. A section's own page is an index page, or a page beside its
 * folder, which an orphan can be.
 */
function keptOf(
  node: PagesNode,
  parent: PagesNode | undefined,
  orphans: ReadonlySet<string>,
): PagesNode | undefined {
  switch (node.kind) {
    case "page":
      return orphans.has(node.path) && parent ? { ...node, parent, children: [] } : undefined;
    case "fragment":
      return node.fragment.includedBy.length === 0 && parent
        ? { ...node, parent, children: [] }
        : undefined;
    case "includer":
      return undefined;
    default: {
      const copy = { ...node, parent, children: [] } as PagesNode;
      copy.children = node.children.flatMap((child) => {
        const kept = keptOf(child, copy, orphans);
        return kept ? [kept] : [];
      });
      return copy.children.length > 0 ? copy : undefined;
    }
  }
}

function allPages(inventory: InventoryResult): PagesNode[] {
  const pages = new Map(inventory.pages.map((page) => [page.path, page]));
  const roots: PagesNode[] = [];
  const root = inventory.navigation;
  if (root) {
    // No top section sits among the root's pages: Start comes after the
    // ones `ascribe.nav` lists before the root, and first otherwise.
    const after = Math.min(root.after ?? 0, root.sections.length);
    root.sections.forEach((nested, at) => {
      if (at === after) roots.push(sectionNode(root, undefined, false, undefined, pages));
      roots.push(sectionNode(nested, root, false, undefined, pages));
    });
    if (after === root.sections.length)
      roots.push(sectionNode(root, undefined, false, undefined, pages));
  }
  if (inventory.fragments.length > 0) {
    const fragments: PagesNode = { kind: "fragments", parent: undefined, children: [] };
    const byFolder = new Map<string, InventoryFragment[]>();
    for (const fragment of inventory.fragments) {
      const folder = fragment.path.slice(0, fragment.path.lastIndexOf("/") + 1);
      byFolder.set(folder, [...(byFolder.get(folder) ?? []), fragment]);
    }
    for (const [folder, list] of byFolder) {
      const node: PagesNode = { kind: "folder", folder, parent: fragments, children: [] };
      for (const fragment of list) {
        const item: PagesNode = { kind: "fragment", fragment, parent: node, children: [] };
        item.children = fragment.includedBy.map((path) => ({
          kind: "includer",
          path,
          parent: item,
          children: [],
        }));
        node.children.push(item);
      }
      fragments.children.push(node);
    }
    roots.push(fragments);
  }
  return roots;
}

function sectionNode(
  section: InventorySection,
  within: InventorySection | undefined,
  placed: boolean,
  parent: PagesNode | undefined,
  pages: ReadonlyMap<string, InventoryPage>,
): PagesNode {
  const node: PagesNode = { kind: "section", section, within, placed, parent, children: [] };
  const page = (path: string, isPlaced: boolean, unlisted: boolean, own: boolean): PagesNode => ({
    kind: "page",
    path,
    page: pages.get(path),
    section,
    placed: isPlaced,
    unlisted,
    own,
    parent: node,
    children: [],
  });
  if (section.page !== null) node.children.push(page(section.page, true, false, true));
  const sits = new Map<string, InventorySection>();
  for (const nested of section.sections) {
    if (nested.page !== null) sits.set(nested.page, nested);
  }
  const among = new Set<InventorySection>();
  for (const entry of section.pages) {
    const nested = sits.get(entry.path);
    // A top section's own page beside its folder heads that section.
    if (nested && section.folder === "") continue;
    if (nested) {
      among.add(nested);
      node.children.push(sectionNode(nested, section, true, node, pages));
    } else {
      node.children.push(page(entry.path, entry.placed, entry.unlisted, false));
    }
  }
  // The root's sections are on the view's top level.
  if (within !== undefined || parent !== undefined) {
    for (const nested of section.sections) {
      if (!among.has(nested)) node.children.push(sectionNode(nested, section, false, node, pages));
    }
  }
  return node;
}

/** An item's children in the Pages view. */
export function pagesChildren(node: PagesNode): PagesNode[] {
  return node.children;
}

/** An item's parent in the Pages view, which revealing a page walks up. */
export function pagesParent(node: PagesNode): PagesNode | undefined {
  return node.parent;
}

/** The node of a page or a fragment, by its content path: where it's first in the view. */
export function pagesFind(roots: readonly PagesNode[], path: string): PagesNode | undefined {
  for (const node of roots) {
    if (
      (node.kind === "page" && node.path === path) ||
      (node.kind === "fragment" && node.fragment.path === path)
    ) {
      return node;
    }
    const found = pagesFind(node.children, path);
    if (found) return found;
  }
  return undefined;
}

/**
 * The content path of the page or fragment an item is, which VS Code
 * decorates as the Explorer does: its problems' color, for one. An item
 * that only opens a file, as an includer does, isn't that file.
 */
export function pagesResource(node: PagesNode): string | undefined {
  if (node.kind === "page") return node.path;
  if (node.kind === "fragment") return node.fragment.path;
  return undefined;
}

/** The content path of the file an item opens, if it opens one. */
export function pagesPath(node: PagesNode): string | undefined {
  switch (node.kind) {
    case "page":
      return node.path;
    case "fragment":
      return node.fragment.path;
    case "includer":
      return node.path;
    default:
      return undefined;
  }
}

/**
 * The project the sidebar shows: the active file's, when the active editor
 * has just changed to it or the sidebar shows none (or one that's gone);
 * otherwise the one it shows, which Switch Project may have chosen. A file of
 * no project leaves it where it is.
 */
export function followedProject<T>(
  shown: T | undefined,
  active: T | undefined,
  editorChanged: boolean,
  known: readonly T[],
): T | undefined {
  if (active === undefined) return shown;
  if (editorChanged || shown === undefined || !known.includes(shown)) return active;
  return shown;
}

/**
 * The page This page shows: the active editor's, when it's a page's;
 * otherwise the one it shows, while that's still open in a tab. Focus leaving
 * the page's editor, for the view itself, another view, a panel, or a file
 * that isn't a page, in the page's group or another, leaves it on its page;
 * only a page's editor becoming active moves it. Once the page's last tab is
 * closed, and the active editor isn't a page's, it shows none.
 */
export function shownPage<T>(
  shown: T | undefined,
  active: T | undefined,
  open: readonly T[],
  isPage: (page: T) => boolean,
): T | undefined {
  if (active !== undefined && isPage(active)) return active;
  return shown !== undefined && open.includes(shown) ? shown : undefined;
}

/** What Pages and Content model show above their items, while their project's server can't answer. */
export interface ViewsNotice {
  /** The message above each view's items; `""` for none, which leaves the welcome showing. */
  message: string;
  /** The views' description: the project's name. */
  description: string;
}

/**
 * What the views show while their project's server has failed or is
 * starting, from its state, its project's name, and the inventory they
 * have: a failed one's welcome, with Show Output and Restart, under the
 * project's name; a starting one's message, until it answers. `undefined`
 * otherwise, when the inventory decides.
 */
export function viewsNotice(
  state: ServerState | undefined,
  name: string,
  inventory: InventoryResult | undefined,
): ViewsNotice | undefined {
  if (state === "failed") return { message: "", description: name };
  if (state === "starting" && !inventory) {
    return { message: "Starting the project's language server.", description: name };
  }
  return undefined;
}

/**
 * The content path of `file`, a file system path, in the content root
 * `root`, or `undefined` outside it. Windows paths compare without case, as
 * the server writes the drive in upper case and VS Code in lower; the path
 * keeps the file's own case.
 */
export function contentPathOf(file: string, root: string): string | undefined {
  if (!within(file, root) || comparable(file) === comparable(root)) return undefined;
  // `comparable` folds a Windows path's case, so the path is cut from the
  // file's own, normalised the same way but in its case.
  const normal = /^[a-zA-Z]:|^\\\\/.test(file)
    ? path.win32.normalize(file).replace(/\\/g, "/")
    : path.posix.normalize(file);
  return normal.slice(comparable(root).length + 1);
}

/** The context value of an item, which its menu's commands are shown by. */
export const PAGES_CONTEXT = {
  section: "ascribe.pages.section",
  page: "ascribe.pages.page",
  /** A section's own page, which doesn't move among its pages. */
  own: "ascribe.pages.own",
  unplaced: "ascribe.pages.unplaced",
  fragment: "ascribe.pages.fragment",
} as const;

/**
 * Whether a page is left out of the build the status bar shows: its
 * `builds`, which list a versioned build's lines (`site@3.4`) too, don't
 * have it. Nothing is left out while no build is known.
 */
export function leftOut(page: InventoryPage | undefined, build: string | undefined): boolean {
  return page !== undefined && build !== undefined && !page.builds.includes(build);
}

/**
 * How an item of the Pages view looks: a section by its label and folder, a
 * page by its title. A page the build the status bar shows, `build`, leaves
 * out is dimmed, and says so.
 */
export function pagesLook(node: PagesNode, build?: string): ItemLook {
  switch (node.kind) {
    case "section": {
      const { section } = node;
      const root = section.folder === "";
      return {
        label: section.label,
        description: root ? "" : section.folder,
        tooltip: [
          root ? "The content root's section" : `The section of ${section.folder}`,
          section.listed
            ? "Listed in ascribe.nav"
            : "In its default place: ascribe.nav doesn't list it",
          ...(section.listsPages ? [] : ["Its pages are in the default order"]),
        ].join("\n"),
        icon: root ? "home" : "folder",
        dimmed: false,
        expandable: node.children.length > 0,
        // Every section starts closed: opening a page reveals its path.
        expanded: false,
        context: PAGES_CONTEXT.section,
      };
    }
    case "fragments":
      return group(
        "Fragments",
        node.children.reduce((n, folder) => n + folder.children.length, 0),
        "file-symlink-file",
        "Files that exist to be included",
      );
    case "folder":
      return group(
        node.folder === "" ? "the content root" : node.folder,
        node.children.length,
        "folder",
        `The fragments in ${node.folder === "" ? "the content root" : node.folder}`,
      );
    case "page": {
      const { path } = node;
      const incoming = node.page?.incoming ?? 0;
      const out = leftOut(node.page, build);
      return {
        label: node.page?.label ?? basename(path),
        description: out
          ? `Not in ${build}`
          : node.unlisted
            ? "unlisted"
            : node.placed
              ? path
              : "not placed",
        tooltip: [
          path,
          ...(node.page?.navLabel != null && node.page.title !== null
            ? [`Its nav-label shortens its title, ${node.page.title}`]
            : []),
          `${count(incoming, "link or include", "links and includes")} from other files`,
          ...(node.own ? ["The section's own page, which comes first"] : []),
          ...(node.unlisted
            ? ["It's unlisted, so no sidebar shows it and nothing reaches it but its address"]
            : []),
          ...(node.placed
            ? []
            : [
                `ascribe.nav lists ${node.section.folder || "the root"}'s pages and leaves it out, so it comes after them. Place Here appends it.`,
              ]),
          ...(out ? [`The build ${build}, which the status bar shows, leaves it out`] : []),
        ].join("\n"),
        icon: node.unlisted ? "eye-closed" : node.placed ? "file" : "warning",
        dimmed: out,
        expandable: false,
        context: node.own
          ? PAGES_CONTEXT.own
          : node.placed
            ? PAGES_CONTEXT.page
            : PAGES_CONTEXT.unplaced,
      };
    }
    case "fragment":
      return {
        label: basename(node.fragment.path),
        description:
          node.fragment.includedBy.length === 0
            ? "not included"
            : count(node.fragment.includedBy.length, "file", "files"),
        tooltip: `${node.fragment.path}\nIncluded by ${count(node.fragment.includedBy.length, "file", "files")}`,
        icon: "file-symlink-file",
        dimmed: node.fragment.includedBy.length === 0,
        expandable: node.fragment.includedBy.length > 0,
        context: PAGES_CONTEXT.fragment,
      };
    case "includer":
      return {
        label: node.path,
        description: "includes it",
        tooltip: node.path,
        icon: "references",
        dimmed: false,
        expandable: false,
      };
  }
}

/** What Rename Label… on an item of Pages asks for, and the edit it asks the server for. */
export type LabelRename =
  | { action: "setSectionLabel"; folder: string; value: string; prompt: string }
  | { action: "setPageLabel"; page: string; value: string; prompt: string };

/**
 * What Rename Label… on `node` asks: a section's `label` in `ascribe.nav`,
 * or a page's `nav-label`, each offering the label as written, else the one
 * it has. `undefined` for an item with no label to rename.
 */
export function labelRename(node: PagesNode): LabelRename | undefined {
  if (node.kind === "section") {
    const { section } = node;
    return {
      action: "setSectionLabel",
      folder: section.folder,
      value: section.labelSet ?? section.label,
      prompt: "The section's label in every sidebar. Leave it empty for its default.",
    };
  }
  if (node.kind === "page") {
    return {
      action: "setPageLabel",
      page: node.path,
      // The title as written, not the label, which is plain text: a
      // `nav-label` taken from it keeps its code spans (decision #594).
      value: node.page?.navLabel ?? node.page?.title ?? node.page?.label ?? basename(node.path),
      prompt:
        "The page's name in every sidebar and in its neighbors' links, its nav-label. Leave it empty for its title.",
    };
  }
  return undefined;
}

/** Why `to` can't be the new path of the file at `from`, or `undefined` when it can. */
export function newPathProblem(from: string, to: string): string | undefined {
  const path = to.trim();
  if (path === from) return "That's its path now: enter a new one.";
  if (!path.endsWith(".md")) return "A page's or fragment's path ends in .md.";
  if (
    path.startsWith("/") ||
    path.includes("\\") ||
    path.split("/").some((part) => part === "" || part === ".." || part === ".")
  ) {
    return "Enter a path from the content root, such as guides/install.md.";
  }
  return undefined;
}

/**
 * Whether a file already at `to` keeps the one at `from` from moving there.
 * It doesn't when the two paths differ only in case: on a case-insensitive
 * file system the file found at `to` is the one being renamed, and on a
 * case-sensitive one a different file there still stops the move, which
 * doesn't overwrite.
 */
export function blocksMove(from: string, to: string): boolean {
  return from.toLowerCase() !== to.toLowerCase();
}

/** Whether an item can be dragged: any section but the root, and any page but a section's own. */
export function pagesDraggable(node: PagesNode): boolean {
  if (node.kind === "section") return node.section.folder !== "";
  return node.kind === "page" && !node.own;
}

/** What dropping a dragged item on another does. */
export type PagesDrop =
  /** An `ascribe/edit` operation on `ascribe.nav`. */
  | { kind: "edit"; action: "moveSection" | "movePage"; args: Record<string, string | null> }
  /** A page's file moving to another section's folder, which is asked first. */
  | { kind: "move"; page: string; folder: string; label: string }
  /** Nothing, and why when it's worth saying. */
  | { kind: "none"; why?: string };

/**
 * What dropping `dragged` on `target` does. A section moves among the
 * sections beside it, and a page among its section's pages: dropped on an
 * item above, it goes before it, and on one below, after it. A page dropped
 * on its own section goes first. A page dropped on another section, or on a
 * page of one, moves its file there.
 */
export function pagesDrop(dragged: PagesNode, target: PagesNode): PagesDrop {
  if (dragged === target) return { kind: "none" };
  // A section beside its page sits among its parent's pages, as its page.
  const asPage = (node: PagesNode): { path: string; section: InventorySection } | undefined => {
    if (node.kind === "page" && !node.own) return { path: node.path, section: node.section };
    if (node.kind === "section" && node.placed && node.within && node.section.page !== null) {
      return { path: node.section.page, section: node.within };
    }
    return undefined;
  };
  const page = asPage(dragged);
  if (page) {
    const there = asPage(target);
    if (there && there.section === page.section) {
      const order = page.section.pages.map((p) => p.path);
      return {
        kind: "edit",
        action: "movePage",
        args: { page: page.path, before: placeAt(order, page.path, there.path) },
      };
    }
    const into =
      target.kind === "section" && !target.placed
        ? target.section
        : target.kind === "page"
          ? target.section
          : target.kind === "section" && target.placed
            ? target.section
            : undefined;
    if (into === page.section) {
      const first = page.section.pages.find((p) => p.path !== page.path);
      return {
        kind: "edit",
        action: "movePage",
        args: { page: page.path, before: first?.path ?? null },
      };
    }
    if (into && dragged.kind === "page") {
      return { kind: "move", page: page.path, folder: into.folder, label: into.label };
    }
    if (into) return { kind: "none", why: "A section moves to another folder with its files." };
    return { kind: "none" };
  }
  if (dragged.kind === "section" && dragged.section.folder !== "") {
    const within = dragged.within;
    if (target.kind === "section" && !target.placed && target.within === within && within) {
      const order = within.sections.filter((s) => !isPlaced(within, s)).map((s) => s.folder);
      return {
        kind: "edit",
        action: "moveSection",
        args: {
          folder: dragged.section.folder,
          before: placeAt(order, dragged.section.folder, target.section.folder),
        },
      };
    }
    return { kind: "none", why: "A section moves among the sections beside it." };
  }
  return { kind: "none" };
}

/**
 * Whether a section sits among its parent's pages, where its page beside the
 * folder sits. A top section never does (decision #610).
 */
function isPlaced(parent: InventorySection, section: InventorySection): boolean {
  return (
    parent.folder !== "" &&
    section.page !== null &&
    parent.pages.some((p) => p.path === section.page)
  );
}

/**
 * What `moved` goes before when it's dropped on `on`, in `order`: `on` when
 * it's above, and what's after `on` when it's below; `null` for the end.
 */
function placeAt(order: readonly string[], moved: string, on: string): string | null {
  const from = order.indexOf(moved);
  const at = order.indexOf(on);
  if (from > at) return on;
  const rest = order.filter((item) => item !== moved);
  return rest[rest.indexOf(on) + 1] ?? null;
}

// Content model.

/** An item of the Content model view. */
export type ModelNode =
  | { kind: "kind"; modelKind: ModelKind; entries: readonly InventoryEntry[] }
  | { kind: "entry"; entry: InventoryEntry }
  | { kind: "value"; dimension: InventoryEntry; value: InventoryValue };

/** Each kind's name, codicon, and order. */
const KINDS: readonly { kind: ModelKind; name: string; icon: string }[] = [
  { kind: "type", name: "Page types", icon: "symbol-file" },
  { kind: "phrase", name: "Phrases", icon: "symbol-string" },
  { kind: "feature", name: "Features", icon: "tag" },
  { kind: "term", name: "Glossary", icon: "symbol-key" },
  { kind: "dimension", name: "Dimensions", icon: "symbol-enum" },
  { kind: "note", name: "Note types", icon: "note" },
  { kind: "widget", name: "Widgets", icon: "symbol-class" },
  { kind: "build", name: "Builds", icon: "package" },
];

/**
 * The Content model view's top level: a node per kind the model has, in a
 * fixed order. With `unusedOnly`, only the entries nothing uses, and the
 * kinds that have one.
 */
export function modelRoots(inventory: InventoryResult, unusedOnly = false): ModelNode[] {
  return KINDS.flatMap(({ kind }) => {
    const entries = inventory.model.filter((e) => e.kind === kind && (!unusedOnly || e.uses === 0));
    return entries.length > 0 ? [{ kind: "kind" as const, modelKind: kind, entries }] : [];
  });
}

/** An item's children in the Content model view: a kind's entries, and a dimension's values. */
export function modelChildren(node: ModelNode): ModelNode[] {
  if (node.kind === "kind") return node.entries.map((entry) => ({ kind: "entry", entry }));
  if (node.kind === "entry") {
    return (node.entry.values ?? []).map((value) => ({
      kind: "value",
      dimension: node.entry,
      value,
    }));
  }
  return [];
}

/**
 * What an item of the Content model view offers in its menu, as words of
 * its context value: `references` (Find All References) on an entry pages
 * use, declared in `ascribe.toml`; `rename` (Rename…) on a phrase or a
 * dimension's value declared there; `insert` (Insert at the Cursor) on a
 * phrase or a widget.
 */
const MODEL_CONTEXT = {
  references: "references",
  rename: "rename",
  insert: "insert",
} as const;

/** The kinds pages use, whose uses Find All References lists. */
const USED: readonly ModelKind[] = [
  "phrase",
  "feature",
  "term",
  "dimension",
  "note",
  "widget",
  "type",
];

function modelContext(node: ModelNode): string | undefined {
  if (node.kind === "kind") return undefined;
  if (node.kind === "value") {
    return node.value.declaration === null
      ? "ascribe.model.value"
      : `ascribe.model.value ${MODEL_CONTEXT.rename}`;
  }
  const { entry } = node;
  const words = [`ascribe.model.${entry.kind}`];
  const declared = entry.declaration !== null;
  if (declared && USED.includes(entry.kind)) words.push(MODEL_CONTEXT.references);
  if (declared && entry.kind === "phrase") words.push(MODEL_CONTEXT.rename);
  if (entry.kind === "phrase" || entry.kind === "widget") words.push(MODEL_CONTEXT.insert);
  return words.join(" ");
}

/** How an item of the Content model view looks. An entry nothing uses is marked and dimmed. */
export function modelLook(node: ModelNode): ItemLook {
  if (node.kind === "kind") {
    const kind = KINDS.find((k) => k.kind === node.modelKind);
    const unused = node.entries.filter((e) => e.uses === 0).length;
    const noun =
      node.modelKind === "type"
        ? count(node.entries.length, "type", "types")
        : count(node.entries.length, "entry", "entries");
    const none = node.modelKind === "type" ? "without pages" : "unused";
    return {
      ...group(kind?.name ?? node.modelKind, node.entries.length, kind?.icon ?? "symbol-misc", ""),
      tooltip: `${noun}${unused > 0 ? `, ${unused} ${none}` : ""}`,
    };
  }
  if (node.kind === "value") {
    const { value, dimension } = node;
    return {
      label: value.value,
      description: value.label ?? "",
      tooltip: [
        `A value of ${dimension.key}`,
        ...(value.label === null ? [] : [value.label]),
        ...(value.declaration === null ? ["Not found in ascribe.toml"] : []),
      ].join("\n"),
      icon: "symbol-enum-member",
      dimmed: false,
      expandable: false,
      context: modelContext(node),
    };
  }
  const { entry } = node;
  const icon = KINDS.find((k) => k.kind === entry.kind)?.icon ?? "symbol-misc";
  const unused = entry.uses === 0;
  const pageType = entry.kind === "type";
  const uses =
    entry.uses === null
      ? undefined
      : pageType
        ? count(entry.uses, "page", "pages")
        : count(entry.uses, "use", "uses");
  const tooltip = [entry.key];
  if (entry.label !== null) tooltip.push(entry.label);
  if (uses !== undefined) {
    tooltip.push(
      pageType
        ? unused
          ? "No page has it"
          : `${uses} of this type`
        : unused
          ? "Unused: nothing uses it"
          : `${uses} in pages`,
    );
  }
  if (entry.page !== null) tooltip.push(`On ${entry.page}`);
  if (entry.declaration === null) {
    tooltip.push(
      entry.kind === "note"
        ? "Built in"
        : pageType
          ? "The type every page has while ascribe.toml declares none"
          : "Not found in ascribe.toml",
    );
  }
  return {
    label: entry.key,
    description: unused ? (pageType ? "no pages" : "unused") : (uses ?? ""),
    tooltip: tooltip.join("\n"),
    icon,
    dimmed: unused,
    expandable: (entry.values ?? []).length > 0,
    context: modelContext(node),
  };
}

/** The place in `ascribe.toml` an item of Content model opens: its declaration. */
export function modelDeclaration(node: ModelNode): LspRange | undefined {
  if (node.kind === "entry") return node.entry.declaration ?? undefined;
  if (node.kind === "value") return node.value.declaration ?? undefined;
  return undefined;
}

// This page.

/** A link to or an include of the active page, or of the heading at the cursor. */
export type Place = PagePlace;

/** An item of the This page view. */
export type ThisPageNode =
  | { kind: "about"; rows: readonly AboutRow[] }
  | { kind: "health"; rows: readonly AboutRow[] }
  | { kind: "review"; review: ThisPageReview }
  | { kind: "threads"; threads: readonly PageThread[] }
  | { kind: "thread"; thread: PageThread }
  | {
      kind: "connections";
      heading: string | undefined;
      linked: number;
      included: number;
      groups: readonly ThisPageNode[];
    }
  | { kind: "memos"; heading: string | undefined; memos: readonly PageMemo[] }
  | { kind: "memo"; memo: PageMemo }
  | { kind: "group"; group: "links" | "includes"; files: readonly PlacesInFile[] }
  | { kind: "file"; file: PlacesInFile }
  | { kind: "place"; place: Place }
  | { kind: "included"; includes: readonly PageInclude[] }
  | { kind: "include"; include: PageInclude }
  | { kind: "row"; row: AboutRow };

/**
 * A row of About or Health: a label and what it says, and where it goes. A
 * row whose state can warn says the state first, and the rest after it.
 */
interface AboutRow {
  label: string;
  /** Its state, when it has one: "tested", "overdue", "1 warning". */
  state?: string | undefined;
  value: string;
  tooltip: string;
  /** Whether it says something needs doing: overdue, too long, stale. */
  warn?: boolean | undefined;
  /** Its problems, which This page draws as icons in place of its state, which says them in words. */
  problems?: ProblemCounts | undefined;
  /** What choosing it does, if anything. */
  opens?: RowTarget | undefined;
}

/**
 * Where a row goes: a place in a file, a file opened beside the page, a
 * command, or an address on the published site, which the extension opens
 * outside VS Code.
 */
type RowTarget =
  | { kind: "place"; uri: string; range: LspRange }
  | { kind: "beside"; uri: string }
  | { kind: "command"; command: string; title: string }
  | { kind: "site"; url: string };

/** What This page knows besides the server's answer. */
export interface ThisPageContext {
  /** The page's `file:` URI, which rows in its frontmatter open. */
  uri?: string | undefined;
  /** Its problems, as the Problems panel counts them. */
  problems?: ProblemCounts | undefined;
  /**
   * The build the status bar shows, by the name `builds` gives it
   * (`site@3.4` for a line): a page it leaves out isn't on the site there.
   */
  build?: string | undefined;
}

/** What an Address or Markdown row that opens the published site says on hover. */
export const ON_THE_SITE =
  "Open on the site: the published site, which may not have this branch's changes yet";

/** The command a Builds row runs: the build picker. */
export const SWITCH_BUILD = "ascribe.switchBuild";

/** The command a Template row runs. */
export const NEXT_PLACEHOLDER = "ascribe.nextPlaceholder";

/** The command a Problems row runs. */
export const SHOW_PROBLEMS = "workbench.action.problems.focus";

/** What review says about the page, while review is on for its project. */
export interface ThisPageReview {
  /** The base's name, as the Review view says it. */
  base: string;
  /** The page as the branch changes it; `null` when the branch doesn't change it. */
  page: Omit<ChangedPage, "changes"> | null;
  /** Its open threads; `undefined` when the pull request's threads aren't known. */
  threads: readonly PageThread[] | undefined;
}

/** An open thread that shows on the page: on its own file, or on a file it includes. */
export interface PageThread {
  id: string;
  /** The content path of the file it's on. */
  path: string;
  /** Its first line, from 1; `undefined` for a thread on the whole file, or one that's detached. */
  line: number | undefined;
  /** Its first comment's author's login, when GitHub reports one. */
  author: string | undefined;
  /** Its first comment's first line. */
  excerpt: string;
}

/** The places in one file. */
interface PlacesInFile {
  uri: string;
  path: string;
  places: readonly Place[];
}

/**
 * The This page view's top level: About, then Review while review is on,
 * then Health, Connections, and Memos; nothing for a file that isn't a page.
 */
export function thisPageRoots(
  page: PageResult,
  review?: ThisPageReview,
  context: ThisPageContext = {},
): ThisPageNode[] {
  const { about } = page;
  if (!about) return [];
  const live = onTheSite(about, context.build);
  const rows: AboutRow[] = [
    about.fragment
      ? {
          label: "Address",
          value: "only where it's included",
          tooltip: "A fragment has no address of its own",
        }
      : addressRow("Address", about.address ?? "", "Its address on the site", live),
  ];
  if (!about.fragment) {
    rows.push(
      about.markdownAddress === null
        ? {
            label: "Markdown",
            value: "not published",
            tooltip: "The project publishes no Markdown versions ([consumer] agents)",
          }
        : addressRow(
            "Markdown",
            about.markdownAddress,
            "Its Markdown version's address, which agents read",
            live,
          ),
    );
  }
  for (const old of about.alsoAnswersAt) {
    rows.push({
      label: "Also answers at",
      value: old.address,
      tooltip: `An old address, which the build redirects here: ascribe.addresses' entry for ${old.entry}`,
    });
  }
  rows.push(...aboutRows(about, context.uri));
  const links = byFile(page.linkedFrom);
  const includes = byFile(page.includedBy);
  return [
    { kind: "about", rows },
    ...(review ? [{ kind: "review" as const, review }] : []),
    {
      kind: "health",
      rows: healthRows(page.health, page.includes, context, fieldRows(about, context.uri)),
    },
    {
      kind: "connections",
      heading: page.heading?.text,
      linked: page.linkedFrom.length,
      included: page.includedBy.length,
      groups: [
        { kind: "group", group: "links", files: links },
        { kind: "group", group: "includes", files: includes },
        { kind: "included", includes: page.includes },
      ],
    },
    { kind: "memos", heading: page.heading?.text, memos: page.memos },
  ];
}

/**
 * The published site's origin, when an address of the page opens on it: the
 * project names its site, with `http:` or `https:`, and the build shown
 * doesn't leave the page out. A fragment has no address of its own.
 */
function onTheSite(about: PageAbout, build: string | undefined): string | undefined {
  if (about.fragment || about.site === null) return undefined;
  if (about.builds.some((b) => b.name === build && b.leftOut !== null)) return undefined;
  try {
    const { protocol, origin } = new URL(about.site);
    return protocol === "http:" || protocol === "https:" ? origin : undefined;
  } catch {
    return undefined;
  }
}

/**
 * An Address or Markdown row: a link to the address on the published site,
 * the address as shown appended to `site`, or the address as text without it.
 */
function addressRow(
  label: string,
  address: string,
  tooltip: string,
  site: string | undefined,
): AboutRow {
  return site === undefined || !address.startsWith("/")
    ? { label, value: address, tooltip }
    : { label, value: address, tooltip: ON_THE_SITE, opens: { kind: "site", url: site + address } };
}

/**
 * Health's rows for the page's own fields that can warn: its description,
 * its recheck date, and what its template leaves to fill in.
 */
function fieldRows(about: PageAbout, uri: string | undefined): AboutRow[] {
  const rows: AboutRow[] = [];
  const at = (range: LspRange | null): RowTarget | undefined =>
    uri && range ? { kind: "place", uri, range } : undefined;
  const { description, recheck, template } = about;
  if (description) {
    const { length, limit } = description;
    const long = description.reported;
    rows.push({
      label: "Description",
      state: length === null ? "missing" : long ? "too long" : undefined,
      value:
        length === null
          ? ""
          : limit === null
            ? count(length, "character", "characters")
            : `${length} of ${limit} characters`,
      tooltip:
        length === null
          ? `No \`${description.field}\`: write a sentence saying what the page is for`
          : limit === null
            ? `Its \`${description.field}\`, which search results show with its title`
            : `Its \`${description.field}\`, its line in llms.txt, reads best under ${limit} characters`,
      warn: length === null || long,
      opens: at(description.range),
    });
  }
  if (recheck) {
    rows.push({
      label: "Recheck",
      state: recheck.overdue ? "overdue" : undefined,
      value: recheckText(recheck.date, recheck.days, recheck.overdue),
      tooltip: `\`${recheck.field}\`: ${recheck.date}`,
      warn: recheck.reported,
      opens: at(recheck.range),
    });
  }
  if (template) {
    rows.push({
      label: "Template",
      state: `${count(template.left, "placeholder", "placeholders")} left`,
      value: `${template.type} template`,
      tooltip: "Goes to the next place the template left to fill in",
      warn: true,
      opens: { kind: "command", command: NEXT_PLACEHOLDER, title: "Go to Next Placeholder" },
    });
  }
  return rows;
}

/** About's rows past where the page is: each only when it has something to say. */
function aboutRows(about: PageAbout, uri: string | undefined): AboutRow[] {
  const rows: AboutRow[] = [];
  const at = (range: LspRange | null): RowTarget | undefined =>
    uri && range ? { kind: "place", uri, range } : undefined;
  const { listing } = about;
  if (about.availability !== null) {
    rows.push({
      label: "Availability",
      value: about.availability,
      tooltip: "Its own `available`: where and since when it applies",
    });
  }
  if (about.builds.length > 0) {
    const published = about.builds.filter((b) => b.leftOut === null).map((b) => b.name);
    const left = about.builds.flatMap((b) =>
      b.leftOut === null ? [] : [{ name: b.name, leftOut: b.leftOut }],
    );
    const parts = [
      published.length > 0 ? `published by ${published.join(", ")}` : "",
      left.length > 0 ? `left out by ${left.map((b) => b.name).join(", ")}` : "",
    ].filter((part) => part !== "");
    rows.push({
      label: "Builds",
      value: capitalized(parts.join("; ")),
      tooltip: [
        ...left.map((b) => `${b.name} leaves it out: ${LEFT_OUT_BECAUSE[b.leftOut]}`),
        "Choose a build to see the page as it publishes it",
      ].join("\n"),
      opens: { kind: "command", command: SWITCH_BUILD, title: "Switch Build" },
    });
  }
  if (listing) {
    const rule = listing.rule === null ? "" : `\n${listing.rule}`;
    rows.push({
      label: "Listing",
      value: `${capitalized(listing.listing)}${listingFrom(listing.from)}`,
      tooltip: `In build ${listing.build}${rule}`,
      opens:
        listing.uri && listing.range
          ? { kind: "place", uri: listing.uri, range: listing.range }
          : undefined,
    });
  }
  for (const permalink of about.permalinks) {
    rows.push({
      label: "Permalink",
      value: permalink.name,
      tooltip: permalinkTooltip(permalink),
      opens: at(permalink.range),
    });
  }
  return rows;
}

/**
 * A Permalink row's tooltip: where it leads, and the summary a product
 * shows with its help, as `_ascribe/help.json` writes it, or that a
 * heading's section has none, which `summary-missing` reports.
 */
function permalinkTooltip(permalink: PagePermalink): string {
  const leads =
    permalink.heading === null
      ? "The page's permalink: an address that keeps leading here"
      : `A permalink to “${permalink.heading}”: an address that keeps leading here`;
  if (permalink.summary !== null) return `${leads}\nSummary: ${permalink.summary}`;
  if (permalink.heading === null) return leads;
  return `${leads}\nNo summary: give its section a \`@summary\` to show with its help`;
}

/** "since 3 October", after the state "overdue"; "due in 12 days", "due today". */
function recheckText(date: string, days: number | null, overdue: boolean): string {
  const [year, month, day] = date.split("-").map(Number);
  const months = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
  ];
  const thisYear =
    days === null
      ? undefined
      : new Date(Date.UTC(year ?? 0, (month ?? 1) - 1, (day ?? 1) - days)).getUTCFullYear();
  const named = `${day} ${months[(month ?? 1) - 1] ?? ""}${thisYear === year ? "" : ` ${year}`}`;
  if (overdue) return `since ${named}`;
  if (days === null) return `due ${named}`;
  if (days === 0) return "due today";
  return `due in ${count(days, "day", "days")}`;
}

/** Where a listing comes from, as the end of its row. */
function listingFrom(from: string): string {
  switch (from) {
    case "default":
      return " (the default)";
    case "page":
      return ", by its own `listing`";
    case "site":
      return ", by `[listing] default`";
    case "older-lines":
      return ", by `[listing] older-lines`";
    case "folder":
      return ", by `[listing.folders]`";
    case "type":
      return ", by `[listing.types]`";
    default:
      return "";
  }
}

/**
 * Health's rows, every row of the view that can warn: the problems, the
 * page's fields that can (`fields`), the size, and each tested example, which
 * opens the file its `@snippet` shows, beside the page, as the include does.
 */
function healthRows(
  health: PageHealth,
  includes: readonly PageInclude[],
  { uri, problems }: ThisPageContext,
  fields: readonly AboutRow[],
): AboutRow[] {
  const rows: AboutRow[] = [];
  if (problems) {
    const said = problemsText(problems);
    rows.push({
      label: "Problems",
      state: said || "none",
      value: "",
      tooltip: "Opens the Problems panel, where Show Active File Only keeps it to this page",
      warn: problems.errors > 0 || problems.warnings > 0,
      problems: said ? problems : undefined,
      opens: { kind: "command", command: SHOW_PROBLEMS, title: "Show Problems" },
    });
  }
  rows.push(...fields);
  const { size } = health;
  if (size) {
    const over = size.limit !== null && size.characters >= size.limit;
    rows.push({
      label: "Size",
      state: over ? "too large" : undefined,
      value: `${thousands(size.characters)}${size.limit === null ? "" : ` of ${thousands(size.limit)}`} characters, in ${size.build}`,
      tooltip: [
        `Its Markdown in build ${size.build}, the largest of the builds that publish it`,
        size.limit === null
          ? "page-size is off"
          : `page-size reports a page at ${thousands(size.limit)} characters`,
      ].join("\n"),
      warn: over,
    });
  }
  for (const example of health.examples) {
    const shown = includes.find(
      ({ range }) =>
        range.start.line === example.range.start.line &&
        range.start.character === example.range.start.character,
    )?.uri;
    rows.push({
      label: "Example",
      state: exampleState(example),
      value: [
        example.address,
        // An empty line is a config's `show-os = false` with no entries.
        example.tested === null || example.tested === "" ? "" : `with ${example.tested}`,
        example.heading === null ? "" : `under “${example.heading}”`,
      ]
        .filter((part) => part !== "")
        .join(", "),
      tooltip: example.tested || exampleState(example),
      warn: example.state !== "tested",
      opens: shown
        ? { kind: "beside", uri: shown }
        : uri
          ? { kind: "place", uri, range: example.range }
          : undefined,
    });
  }
  return rows;
}

function exampleState(example: PageExample): string {
  switch (example.state) {
    case "tested":
      return "tested";
    case "stale":
      return "changed since it was tested";
    case "untested":
      return "not tested";
  }
}

function byFile(places: readonly Place[]): PlacesInFile[] {
  const files = new Map<string, PlacesInFile & { places: Place[] }>();
  for (const place of places) {
    const file = files.get(place.uri) ?? { uri: place.uri, path: place.path, places: [] };
    file.places.push(place);
    files.set(place.uri, file);
  }
  // The server lists places file by file in content path order.
  return [...files.values()];
}

/** How many rows warn: those with a warning icon and their state in the warning color. */
function toDo(rows: readonly AboutRow[]): number {
  return rows.filter((row) => row.warn).length;
}

/**
 * How many of Health's rows warn, which its header says and the view's
 * badge shows, so they're seen with Health closed.
 */
function healthToDo(roots: readonly ThisPageNode[]): number {
  const health = roots.find((node) => node.kind === "health");
  return health?.kind === "health" ? toDo(health.rows) : 0;
}

/** The view's badge: how many of Health's rows warn, when any do. */
export function healthBadge(
  roots: readonly ThisPageNode[],
): { value: number; tooltip: string } | undefined {
  const n = healthToDo(roots);
  return n === 0 ? undefined : { value: n, tooltip: `Health: ${warnings(n)} on this page` };
}

/**
 * This page's head: the page's title, its code spans as code when its type's
 * `title` reads them, its type, and its path.
 */
export function thisPageHead(about: PageAbout): ThisPageHead {
  return {
    title: about.formattedTitle ?? [{ type: "text", value: about.title ?? basename(about.path) }],
    type: about.fragment ? "fragment" : about.type,
    path: about.path,
  };
}

/**
 * What This page shows in place of a page: none is open, the page's server
 * is starting or has failed, or the folder is in Restricted Mode.
 */
export type ThisPageNotice =
  | { kind: "noPage" }
  | { kind: "starting" }
  | { kind: "failed"; project: string }
  | { kind: "restricted" };

/** The keys of the buttons under This page's message, which the extension runs. */
export const NOTICE_ACTIONS = {
  showOutput: "notice/showOutput",
  restart: "notice/restart",
  manageTrust: "notice/manageTrust",
} as const;

/** What This page says in place of a page, with the buttons that help. */
export function thisPageNotice(notice: ThisPageNotice): ThisPageAnswer {
  const said = (message: string, actions: ThisPageAnswer["actions"] = []): ThisPageAnswer => ({
    message,
    actions,
    head: null,
    sections: [],
  });
  switch (notice.kind) {
    case "noPage":
      return said(NO_PAGE);
    case "starting":
      return said("Waiting for the project's language server.");
    case "failed":
      return said(`${notice.project}: the language server failed to start.`, [
        { key: NOTICE_ACTIONS.showOutput, label: "Show Output" },
        { key: NOTICE_ACTIONS.restart, label: "Restart" },
      ]);
    case "restricted":
      return said(
        "This folder is in Restricted Mode, so Ascribe doesn't run or check its projects.",
        [{ key: NOTICE_ACTIONS.manageTrust, label: "Manage Workspace Trust" }],
      );
  }
}

/** What This page says when the active file isn't a page of a project. */
export const NO_PAGE = "Open a page to see what's known about it.";

/** An item's children in the This page view. */
export function thisPageChildren(node: ThisPageNode): ThisPageNode[] {
  switch (node.kind) {
    case "about":
    case "health":
      return node.rows.map((row) => ({ kind: "row", row }));
    case "included":
      return node.includes.map((include) => ({ kind: "include", include }));
    case "review":
      return reviewRows(node.review);
    case "threads":
      return node.threads.map((thread) => ({ kind: "thread", thread }));
    case "connections":
      return [...node.groups];
    case "memos":
      return node.memos.map((memo) => ({ kind: "memo", memo }));
    case "group":
      return node.files.map((file) => ({ kind: "file", file }));
    case "file":
      return node.file.places.map((place) => ({ kind: "place", place }));
    case "place":
    case "include":
    case "row":
    case "thread":
    case "memo":
      return [];
  }
}

/** Review's rows: what the branch changed on the page, then its open threads when they're known. */
function reviewRows({ page, threads }: ThisPageReview): ThisPageNode[] {
  const rows: ThisPageNode[] = [
    {
      kind: "row",
      row: page
        ? {
            label: page.status === "added" ? "Added" : "Changed",
            value: pageDetail(page),
            tooltip: "What this branch changes on the page",
          }
        : {
            label: "Unchanged",
            value: "this branch doesn't change it",
            tooltip: "Neither the page nor a file it includes changed on this branch",
          },
    },
  ];
  if (threads) rows.push({ kind: "threads", threads });
  return rows;
}

/** How an item of the This page view looks. */
export function thisPageLook(node: ThisPageNode): ItemLook {
  switch (node.kind) {
    case "about":
      return { ...section("About", "", "info", "What the page is"), expanded: true };
    case "health": {
      const warned = toDo(node.rows);
      return {
        ...section(
          "Health",
          warned === 0 ? "" : warnings(warned),
          "pulse",
          "What can warn: its problems, description, recheck date, template, size, and tested examples",
        ),
        expandable: node.rows.length > 0,
        dimmed: node.rows.length === 0,
      };
    }
    case "included": {
      const size = node.includes.length;
      return {
        ...group("Includes", size, "file-submodule", "The fragments and code files it shows"),
        dimmed: size === 0,
        expandable: size > 0,
      };
    }
    case "include": {
      const { include } = node;
      const snippet = include.kind === "snippet";
      return {
        label: include.written,
        description:
          include.path === null
            ? "not found"
            : include.path === include.written
              ? ""
              : include.path,
        tooltip: `${snippet ? "@snippet" : "@include"}: ${include.written}, line ${include.range.start.line + 1}`,
        icon: snippet ? "code" : "file-symlink-file",
        dimmed: include.uri === null,
        expandable: false,
      };
    }
    case "review":
      return {
        ...section(
          "Review",
          `against ${node.review.base}`,
          "git-pull-request",
          `This branch's changes to the page, against ${node.review.base}, and its open threads`,
        ),
      };
    case "threads": {
      const size = node.threads.length;
      return {
        ...group(
          "Open threads",
          size,
          "comment-discussion",
          `${count(size, "open thread", "open threads")} on the page, or on a file it includes`,
        ),
        dimmed: size === 0,
        expandable: size > 0,
        expanded: true,
      };
    }
    case "thread": {
      const { thread } = node;
      const where = thread.line === undefined ? thread.path : `${thread.path}:${thread.line}`;
      const by = thread.author === undefined ? "" : `${thread.author} · `;
      return {
        label: thread.excerpt,
        description: `${by}${where}`,
        tooltip: `${thread.excerpt}\n${by}${where}\nOpens the thread in the preview`,
        icon: "comment",
        dimmed: false,
        expandable: false,
      };
    }
    case "connections": {
      const to = node.heading === undefined ? "to the page" : `to “${node.heading}”`;
      return {
        ...section(
          "Connections",
          to,
          "references",
          `${count(node.linked, "link", "links")} and ${count(node.included, "include", "includes")} ${to}`,
        ),
      };
    }
    case "memos": {
      const about = node.heading === undefined ? "about the page" : `about “${node.heading}”`;
      const size = node.memos.length;
      return {
        ...section(
          "Memos",
          size === 0 ? "none" : about,
          "note",
          `${count(size, "memo", "memos")} ${about}: why it's written the way it is`,
        ),
        dimmed: size === 0,
        expandable: size > 0,
      };
    }
    case "memo": {
      const { memo } = node;
      const notes = [memo.personal ? "personal" : "", memo.state === "outdated" ? "outdated" : ""]
        .filter((note) => note !== "")
        .join(", ");
      return {
        label: memo.firstLine || basename(memo.path),
        description: notes === "" ? memo.path : `${memo.path} · ${notes}`,
        tooltip:
          memo.state === "outdated"
            ? `${memo.path}\nIts quote isn't on the page any more: read it against the page`
            : memo.path,
        icon: memo.personal ? "lock" : "note",
        dimmed: false,
        expandable: false,
      };
    }
    case "group": {
      const places = node.files.reduce((n, f) => n + f.places.length, 0);
      const look =
        node.group === "links"
          ? group("Linked from", places, "link", count(node.files.length, "file", "files"))
          : group(
              "Included by",
              places,
              "file-symlink-file",
              count(node.files.length, "file", "files"),
            );
      return { ...look, dimmed: places === 0, expandable: places > 0 };
    }
    case "file":
      return {
        label: basename(node.file.path),
        description: folder(node.file.path),
        tooltip: node.file.path,
        icon: "file",
        dimmed: false,
        expandable: true,
      };
    case "place":
      return {
        label: node.place.text,
        description: `line ${node.place.range.start.line + 1}`,
        tooltip: `${node.place.path}:${node.place.range.start.line + 1}`,
        icon: "references",
        dimmed: false,
        expandable: false,
      };
    case "row":
      return {
        label: node.row.label,
        state: node.row.state,
        description: node.row.value,
        tooltip: node.row.tooltip,
        icon: node.row.warn ? "warning" : "blank",
        dimmed: false,
        expandable: false,
      };
  }
}

/**
 * The kinds of This page's nodes below a section that hold others, which the
 * webview draws as headings over them, even when they're empty.
 */
const GROUPS = new Set<ThisPageNode["kind"]>(["group", "file", "included", "threads"]);

/**
 * This page's items as its webview draws them, from the model: each with a
 * key, and whether choosing it does something (`acts`), with the node each
 * key names. A section's key is its kind, so which sections are open is kept
 * for every page; the rest are keyed by where they are under it.
 */
export function thisPageItems(
  roots: readonly ThisPageNode[],
  acts: (node: ThisPageNode) => boolean,
): { items: ViewItem[]; nodes: Map<string, ThisPageNode> } {
  const nodes = new Map<string, ThisPageNode>();
  const item = (node: ThisPageNode, key: string, depth: number): ViewItem => {
    nodes.set(key, node);
    const look = thisPageLook(node);
    const children = look.expandable ? thisPageChildren(node) : [];
    return {
      key,
      kind:
        depth === 0
          ? "section"
          : node.kind === "row"
            ? "row"
            : GROUPS.has(node.kind)
              ? "group"
              : "item",
      label: look.label,
      state: look.state ?? "",
      description: look.description,
      tooltip: look.tooltip,
      icon: look.icon,
      problems: (node.kind === "row" && node.row.problems) || null,
      dimmed: look.dimmed,
      warn: node.kind === "row" && node.row.warn === true,
      acts: acts(node),
      link: node.kind === "row" && node.row.opens?.kind === "site",
      open: depth === 0 && look.expanded === true,
      children: children.map((child, i) => item(child, `${key}/${i}`, depth + 1)),
    };
  };
  return { items: roots.map((root) => item(root, root.kind, 0)), nodes };
}

// Shared.

function section(label: string, description: string, icon: string, tooltip: string): ItemLook {
  return { label, description, tooltip, icon, dimmed: false, expandable: true };
}

function group(label: string, size: number, icon: string, tooltip: string): ItemLook {
  return { label, description: String(size), tooltip, icon, dimmed: false, expandable: true };
}

function count(n: number, one: string, many: string): string {
  return `${n} ${n === 1 ? one : many}`;
}

/** Why a build leaves a page out, for the Builds row's tooltip. */
const LEFT_OUT_BECAUSE: Record<LeftOut, string> = {
  variant: "its `variant` names none of the build's values",
  availability: "its `available` makes it unavailable there",
  draft: "it's a draft, which no build publishes",
};

function capitalized(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1);
}

/** A number with commas between its thousands, as `page-size` writes it. */
function thousands(n: number): string {
  return String(n).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
}

/** "2 rows warn": how Health's header and the badge count the rows that warn. */
function warnings(n: number): string {
  return `${n} ${n === 1 ? "row warns" : "rows warn"}`;
}

/** A path's folder, or "" for a file at the root, which its name says in full. */
function folder(path: string): string {
  return path.slice(0, Math.max(path.lastIndexOf("/"), 0));
}

function basename(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1);
}
