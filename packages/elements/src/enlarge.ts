// Opening a picture larger (CONTRACT.md §13). The site emitter marks each
// picture a reader may open larger with `data-ascribe-enlarge`, which
// `[images] enlarge` turns off. Once such a picture has loaded, and whenever
// the window is resized or a section is opened, a picture that the overlay
// would show noticeably larger than the page does, at least `GROWTH` times as
// wide, is put in a link to its file, and one that no longer would is taken
// out of it. A click or Enter on the link opens the picture over the page, as
// large as the window allows and never larger than its file, in an overlay
// that closes with Escape, its close button, or a click outside the picture,
// and gives focus back to the link; the file is the one for the color scheme
// the reader has when they open it. A click with a modifier key follows the
// link as a link written by hand would, and with scripts off there's no
// link. A picture already in a link keeps that link. Nothing is requested but
// the picture's own file, and nothing is stored.
//
// The element library starts it on every page; the archive's pages, which
// don't load the library's script, load it alone, bundled as `images.js` by
// `packages/archive`, for every picture in their `<main>`, marked or not.

import {
  CLASS_ENLARGE,
  CLASS_ENLARGED,
  CLASS_ENLARGED_CLOSE,
  CLASS_ENLARGED_OPEN,
  CLASS_ENLARGED_TALL,
  DATA_ENLARGE,
} from "./names.js";

/** The class of the link a picture is put in. */
export const LINK_CLASS = CLASS_ENLARGE;

/**
 * How many times as wide as the page shows it the overlay must show a
 * picture for it to open: a quarter wider. A screenshot of 700 pixels in a
 * column of 640 would gain a tenth, not worth a click or a zoom pointer; one
 * of 1,200 shown at 600 doubles.
 */
export const GROWTH = 1.25;

/** A width and a height, in CSS pixels. */
export interface Size {
  width: number;
  height: number;
}

/**
 * The room the overlay gives a picture in `doc`'s window: the window, less
 * the overlay's padding of one `--ascribe-space` at the sides and the bottom
 * and three at the top, as the stylesheet has it, taking the space as the
 * root's font size, its default.
 */
export function roomFor(doc: Document): Size {
  const win = doc.defaultView;
  const root = doc.documentElement;
  const space = Number.parseFloat(win?.getComputedStyle(root).fontSize ?? "") || 16;
  const width = root.clientWidth || win?.innerWidth || 0;
  const height = root.clientHeight || win?.innerHeight || 0;
  return { width: width - space * 2, height: height - space * 4 };
}

/**
 * Whether a picture `natural` pixels in size, shown `shown` pixels wide in
 * the page, would be drawn narrower than that if fitted into `room`: a
 * picture taller than the window, which the overlay then fits to the
 * window's width alone and lets scroll.
 */
export function tooTall(natural: Size, shown: number, room: Size): boolean {
  if (natural.width === 0 || natural.height === 0) return false;
  const fitted = Math.min(
    natural.width,
    room.width,
    (room.height * natural.width) / natural.height,
  );
  return fitted < Math.min(shown, natural.width, room.width);
}

/**
 * How wide the overlay draws a picture `natural` pixels in size, shown
 * `shown` wide in the page: as large as `room` allows and no larger than its
 * file, or as wide as the room when fitting its height too would draw it
 * narrower than the page does.
 */
export function overlayWidth(natural: Size, shown: number, room: Size): number {
  const wide = Math.min(natural.width, room.width);
  if (natural.height === 0 || tooTall(natural, shown, room)) return wide;
  return Math.min(wide, (room.height * natural.width) / natural.height);
}

/**
 * Whether the overlay would show `img` at least `GROWTH` times as wide as
 * the page does in `room`: loaded, laid out, and not in a link or a button
 * of the page's own.
 */
export function opensLarger(
  img: HTMLImageElement,
  room: Size = roomFor(img.ownerDocument),
): boolean {
  if (!img.complete || img.naturalWidth === 0) return false;
  const around = img.closest("a, button");
  if (around !== null && !around.classList.contains(LINK_CLASS)) return false;
  const shown = img.getBoundingClientRect().width;
  // Hidden, as in a closed section: decided once it's opened.
  if (shown === 0) return false;
  const natural = { width: img.naturalWidth, height: img.naturalHeight };
  return overlayWidth(natural, shown, room) >= shown * GROWTH;
}

/** Takes the picture in `a`, a link this script made, out of it again. */
function unlink(a: HTMLAnchorElement): void {
  a.replaceWith(...a.childNodes);
}

/**
 * Puts `img` in a link to its file, around its `<picture>` when it has one,
 * named by the picture's text, or by its file's name when it has none.
 */
export function link(img: HTMLImageElement): HTMLAnchorElement {
  const doc = img.ownerDocument;
  const a = doc.createElement("a");
  a.className = LINK_CLASS;
  a.href = fileFor(img);
  if ((img.getAttribute("alt") ?? "").trim() === "") {
    const name = new URL(a.href).pathname.split("/").pop() ?? "";
    let file = name;
    try {
      file = decodeURIComponent(name);
    } catch {
      // A name that isn't valid percent-encoding is read as it's written.
    }
    a.setAttribute("aria-label", file === "" ? "The picture at full size" : file);
  }
  const parent = img.parentElement;
  const wrapped = parent instanceof HTMLPictureElement ? parent : img;
  wrapped.replaceWith(a);
  a.append(wrapped);
  return a;
}

/** The largest candidate of a `srcset`, by its `w` or `x` descriptor, or "" when it has none. */
export function largest(srcset: string): string {
  let best = "";
  let bestSize = -1;
  // A candidate ends at a comma followed by whitespace, or at the end; a
  // comma inside a URL stays in it.
  for (const candidate of srcset.split(/,\s+/)) {
    const [url = "", descriptor = ""] = candidate.trim().split(/\s+/);
    if (url === "") continue;
    const size = Number.parseFloat(descriptor) || 1;
    if (size > bestSize) {
      best = url.replace(/,$/, "");
      bestSize = size;
    }
  }
  return best;
}

/**
 * The file of `img` for the color scheme, and anything else a `<source>`'s
 * `media` asks, that the reader has now, rather than when the page loaded:
 * the first `<source>` of its `<picture>` whose `media` matches, or else the
 * `<img>`'s own file. A picture outside a `<picture>` gives the file it shows.
 */
export function fileFor(img: HTMLImageElement): string {
  const doc = img.ownerDocument;
  const picture = img.parentElement;
  if (!(picture instanceof HTMLPictureElement)) return img.currentSrc || img.src;
  const win = doc.defaultView;
  const matches = (media: string): boolean =>
    win !== null && typeof win.matchMedia === "function" && win.matchMedia(media).matches;
  for (const source of picture.querySelectorAll(":scope > source")) {
    const media = (source.getAttribute("media") ?? "").trim();
    if (media !== "" && !matches(media)) continue;
    const type = source.getAttribute("type") ?? "";
    if (type !== "" && !type.startsWith("image/")) continue;
    const file = largest(source.getAttribute("srcset") ?? "");
    if (file !== "") return new URL(file, doc.baseURI).href;
  }
  const own = largest(img.getAttribute("srcset") ?? "");
  return own !== "" ? new URL(own, doc.baseURI).href : img.src;
}

/** The class of the overlay a picture opens in. */
export const OVERLAY_CLASS = CLASS_ENLARGED;

/** The class the overlay has while its picture, fitted to the window's height, would be narrower than the page shows it. */
export const TALL_CLASS = CLASS_ENLARGED_TALL;

/** The class the page's root has while the overlay is open, so the page behind it doesn't scroll. */
export const OPEN_CLASS = CLASS_ENLARGED_OPEN;

/** The room the overlay gives its picture: its own size, less its padding. */
function roomOf(dialog: HTMLDialogElement): Size {
  const style = dialog.ownerDocument.defaultView?.getComputedStyle(dialog);
  const px = (value: string | undefined): number => Number.parseFloat(value ?? "") || 0;
  return {
    width: dialog.clientWidth - px(style?.paddingLeft) - px(style?.paddingRight),
    height: dialog.clientHeight - px(style?.paddingTop) - px(style?.paddingBottom),
  };
}

/** What the overlay of `a` is named: the picture's text, or the link's name. */
function nameOf(a: HTMLAnchorElement, img: HTMLImageElement): string {
  const alt = (img.getAttribute("alt") ?? "").trim();
  return alt !== "" ? alt : (a.getAttribute("aria-label") ?? "The picture at full size");
}

/** The page's overlay, made the first time a picture is opened. */
function overlayOf(doc: Document): HTMLDialogElement {
  const found = doc.querySelector<HTMLDialogElement>(`dialog.${OVERLAY_CLASS}`);
  if (found !== null) return found;
  const dialog = doc.createElement("dialog");
  dialog.className = OVERLAY_CLASS;
  const close = doc.createElement("button");
  close.type = "button";
  close.className = CLASS_ENLARGED_CLOSE;
  close.textContent = "Close";
  const picture = doc.createElement("img");
  picture.alt = "";
  dialog.append(close, picture);
  close.addEventListener("click", () => closeOverlay(doc));
  // A click on the overlay but not on the picture or its button.
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) closeOverlay(doc);
  });
  dialog.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    closeOverlay(doc);
  });
  // Closed some other way, as by a browser's own gesture.
  dialog.addEventListener("close", () => returnFocus(dialog));
  doc.body.append(dialog);
  return dialog;
}

/** The link each open overlay gives focus back to. */
const opener = new WeakMap<HTMLDialogElement, HTMLAnchorElement>();

function returnFocus(dialog: HTMLDialogElement): void {
  dialog.ownerDocument.documentElement.classList.remove(OPEN_CLASS);
  const a = opener.get(dialog);
  opener.delete(dialog);
  a?.focus();
}

/**
 * Opens the picture `a` links to over the page, in the file for the reader's
 * color scheme now, and moves focus to the overlay's close button.
 */
export function openOverlay(a: HTMLAnchorElement): HTMLDialogElement | null {
  const img = a.querySelector("img");
  if (img === null) return null;
  const doc = a.ownerDocument;
  const file = fileFor(img);
  a.href = file;
  const dialog = overlayOf(doc);
  dialog.setAttribute("aria-label", nameOf(a, img));
  const picture = dialog.querySelector("img");
  if (picture !== null) {
    picture.src = file;
    picture.alt = (img.getAttribute("alt") ?? "").trim();
  }
  opener.set(dialog, a);
  if (!dialog.hasAttribute("open")) {
    if (typeof dialog.showModal === "function") dialog.showModal();
    else dialog.setAttribute("open", "");
  }
  doc.documentElement.classList.add(OPEN_CLASS);
  const shown = img.getBoundingClientRect().width;
  const natural = { width: img.naturalWidth, height: img.naturalHeight };
  dialog.classList.toggle(TALL_CLASS, tooTall(natural, shown, roomOf(dialog)));
  dialog.scrollTop = 0;
  dialog.querySelector<HTMLButtonElement>("button")?.focus();
  return dialog;
}

/** Closes the page's overlay, if it's open, and gives focus back to the picture's link. */
export function closeOverlay(doc: Document): void {
  const dialog = doc.querySelector<HTMLDialogElement>(`dialog.${OVERLAY_CLASS}`);
  if (dialog === null || !dialog.hasAttribute("open")) return;
  if (typeof dialog.close === "function") dialog.close();
  else dialog.removeAttribute("open");
  returnFocus(dialog);
}

/** Opens a full-size link's picture in the overlay on a plain click or Enter; any other click follows the link. */
function onClick(event: MouseEvent): void {
  if (event.defaultPrevented || event.button !== 0) return;
  if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
  const target = event.target;
  if (!(target instanceof Element)) return;
  const a = target.closest<HTMLAnchorElement>(`a.${LINK_CLASS}`);
  if (a === null) return;
  if (openOverlay(a) !== null) event.preventDefault();
}

/**
 * The pictures a reader may open larger on a site: those the site output
 * marks, since the library can't tell the documentation's pictures from the
 * layout's own. An archive's pages, whose `<main>` is all documentation,
 * pass `main img` instead, so a picture written as raw HTML opens too.
 */
const MARKED = `img[${DATA_ENLARGE}]`;

/**
 * Links each picture under `root` that `pictures` selects and the overlay
 * would show larger, and takes out of its link each one this script linked
 * that it no longer would; returns how many it linked.
 */
export function linkAll(root: ParentNode, room?: Size, pictures = MARKED): number {
  let linked = 0;
  for (const img of root.querySelectorAll<HTMLImageElement>(pictures)) {
    const ours = img.closest<HTMLAnchorElement>(`a.${LINK_CLASS}`);
    if (ours === null && img.closest("a, button") !== null) continue;
    // Hidden, as in a closed section: left as it is until it's shown.
    if (img.getBoundingClientRect().width === 0) continue;
    const larger = opensLarger(img, room ?? roomFor(img.ownerDocument));
    if (larger && ours === null) {
      link(img);
      linked++;
    } else if (!larger && ours !== null) unlink(ours);
  }
  return linked;
}

/**
 * Links the pictures of `doc` that `pictures` selects, the marked ones
 * unless it says otherwise, as they load, those added later too,
 * decides again when the window is resized or a section opened, and opens a
 * link's picture in the overlay when it's followed.
 */
export function start(doc: Document, pictures = MARKED): void {
  const win = doc.defaultView;
  let frame = 0;
  // Once per frame, however many pictures load or windows resize in it.
  const again = (): void => {
    if (win === null || typeof win.requestAnimationFrame !== "function") {
      void linkAll(doc, undefined, pictures);
      return;
    }
    win.cancelAnimationFrame(frame);
    frame = win.requestAnimationFrame(() => void linkAll(doc, undefined, pictures));
  };
  // A picture that loads is decided at once, alone.
  const loaded = (img: HTMLImageElement) => (): void => {
    if (img.closest(`a.${LINK_CLASS}`) === null && opensLarger(img)) link(img);
  };
  const watch = (root: ParentNode): void => {
    const own = root instanceof Element && root.matches(pictures) ? [root] : [];
    for (const img of [...own, ...root.querySelectorAll<HTMLImageElement>(pictures)]) {
      if (img instanceof HTMLImageElement && !img.complete)
        img.addEventListener("load", loaded(img), { once: true });
    }
  };
  watch(doc);
  void linkAll(doc, undefined, pictures);
  // Pictures a script adds, or a page swapped in place, as the editor's
  // preview does.
  if (typeof MutationObserver === "function") {
    new MutationObserver((records) => {
      let added = false;
      for (const record of records) {
        for (const node of record.addedNodes) {
          // A picture this script put in its link is already decided.
          if (!(node instanceof Element) || node.classList.contains(LINK_CLASS)) continue;
          if (node.matches(pictures) || node.querySelector(pictures) !== null) {
            added = true;
            watch(node);
          }
        }
      }
      if (added) again();
    }).observe(doc, { childList: true, subtree: true });
  }
  doc.addEventListener("click", onClick);
  // `toggle` doesn't bubble: a `<details>` opened anywhere on the page.
  doc.addEventListener("toggle", () => void linkAll(doc, undefined, pictures), true);
  if (win === null) return;
  win.addEventListener("resize", again);
  // A link leads to the file for the scheme the reader has now, for a
  // click with a modifier key too.
  if (typeof win.matchMedia !== "function") return;
  win.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
    for (const a of doc.querySelectorAll<HTMLAnchorElement>(`a.${LINK_CLASS}`)) {
      const img = a.querySelector("img");
      if (img !== null) a.href = fileFor(img);
    }
  });
}
