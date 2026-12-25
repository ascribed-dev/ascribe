/* The full-size links of the pictures of an archive's pages, generated from
   packages/archive by `pnpm --filter @ascribed/archive embed`. Don't edit it. */
"use strict";
(() => {
  // src/images.ts
  var LINK_CLASS = "archive-full-size";
  function shownSmaller(img) {
    if (!img.complete || img.naturalWidth === 0) return false;
    if (img.closest("a, button") !== null) return false;
    const shown = img.getBoundingClientRect().width;
    if (shown === 0) return false;
    return img.naturalWidth > Math.ceil(shown);
  }
  function link(img) {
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
      }
      a.setAttribute("aria-label", file === "" ? "The picture at full size" : file);
    }
    const parent = img.parentElement;
    const wrapped = parent instanceof HTMLPictureElement ? parent : img;
    wrapped.replaceWith(a);
    a.append(wrapped);
    return a;
  }
  function linkAll(root) {
    let linked = 0;
    for (const img of root.querySelectorAll("img")) {
      if (shownSmaller(img)) {
        link(img);
        linked++;
      }
    }
    return linked;
  }
  function start(doc) {
    const main = doc.querySelector("main") ?? doc.body;
    const again = () => void linkAll(main);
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
    doc.addEventListener("toggle", again, true);
  }
  if (typeof document !== "undefined") start(document);
})();
