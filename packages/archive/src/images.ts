// The full-size links of an archive's pictures. `ascribe versions export`,
// `ascribe export`, and `ascribe preview` write this script, bundled, as the
// folder's `images.js`, and a `<script>` for it in the head of each page.
// Once a picture of the page has loaded, and whenever the window is resized
// or a section is opened, a picture shown narrower than its file is put in a
// link to the file, so a click or Enter opens it at full size in the same
// tab, as a link written by hand would. A picture already in a link keeps
// that link, and one shown at its own size is left as it is. Nothing is
// requested, and nothing is stored.

/** The class of the link a picture is put in. */
export const LINK_CLASS = "archive-full-size";

/** Whether `img` is shown narrower than its file: loaded, laid out, and not already in a link. */
export function shownSmaller(img: HTMLImageElement): boolean {
  if (!img.complete || img.naturalWidth === 0) return false;
  if (img.closest("a, button") !== null) return false;
  const shown = img.getBoundingClientRect().width;
  // Hidden, as in a closed section: decided once it's opened.
  if (shown === 0) return false;
  return img.naturalWidth > Math.ceil(shown);
}

/**
 * Puts `img` in a link to its file, around its `<picture>` when it has one,
 * named by the picture's text, or by its file's name when it has none.
 */
export function link(img: HTMLImageElement): HTMLAnchorElement {
  const doc = img.ownerDocument;
  const a = doc.createElement("a");
  a.className = LINK_CLASS;
  a.href = img.currentSrc || img.src;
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

/** Links each picture under `root` that's shown narrower than its file; returns how many it linked. */
export function linkAll(root: ParentNode): number {
  let linked = 0;
  for (const img of root.querySelectorAll("img")) {
    if (shownSmaller(img)) {
      link(img);
      linked++;
    }
  }
  return linked;
}

/** Links the pictures of `doc`'s `<main>` as they load, and again when the window is resized or a section opened. */
export function start(doc: Document): void {
  const main = doc.querySelector("main") ?? doc.body;
  const again = (): void => void linkAll(main);
  for (const img of main.querySelectorAll("img")) {
    if (!img.complete)
      img.addEventListener("load", () => shownSmaller(img) && link(img), { once: true });
  }
  again();
  const win = doc.defaultView;
  if (win === null) return;
  let frame = 0;
  win.addEventListener("resize", () => {
    win.cancelAnimationFrame(frame);
    frame = win.requestAnimationFrame(again);
  });
  // `toggle` doesn't bubble: a `<details>` opened anywhere on the page.
  doc.addEventListener("toggle", again, true);
}

if (typeof document !== "undefined") start(document);
