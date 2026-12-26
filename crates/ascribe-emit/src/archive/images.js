/* The larger pictures of an archive's pages, generated from
   packages/archive by `pnpm --filter @ascribed/archive embed`. Don't edit it. */
"use strict";
(() => {
  // ../elements/src/names.ts
  var CLASS_ENLARGE = "ascribe-enlarge";
  var CLASS_ENLARGED = "ascribe-enlarged";
  var CLASS_ENLARGED_CLOSE = "ascribe-enlarged-close";
  var CLASS_ENLARGED_TALL = "ascribe-enlarged-tall";
  var CLASS_ENLARGED_OPEN = "ascribe-enlarged-open";
  var DATA_ENLARGE = "data-ascribe-enlarge";

  // ../elements/src/enlarge.ts
  var LINK_CLASS = CLASS_ENLARGE;
  var GROWTH = 1.25;
  function roomFor(doc) {
    const win = doc.defaultView;
    const root = doc.documentElement;
    const space = Number.parseFloat(win?.getComputedStyle(root).fontSize ?? "") || 16;
    const width = root.clientWidth || win?.innerWidth || 0;
    const height = root.clientHeight || win?.innerHeight || 0;
    return { width: width - space * 2, height: height - space * 4 };
  }
  function tooTall(natural, shown, room) {
    if (natural.width === 0 || natural.height === 0) return false;
    const fitted = Math.min(
      natural.width,
      room.width,
      room.height * natural.width / natural.height
    );
    return fitted < Math.min(shown, natural.width, room.width);
  }
  function overlayWidth(natural, shown, room) {
    const wide = Math.min(natural.width, room.width);
    if (natural.height === 0 || tooTall(natural, shown, room)) return wide;
    return Math.min(wide, room.height * natural.width / natural.height);
  }
  function opensLarger(img, room = roomFor(img.ownerDocument)) {
    if (!img.complete || img.naturalWidth === 0) return false;
    const around = img.closest("a, button");
    if (around !== null && !around.classList.contains(LINK_CLASS)) return false;
    const shown = img.getBoundingClientRect().width;
    if (shown === 0) return false;
    const natural = { width: img.naturalWidth, height: img.naturalHeight };
    return overlayWidth(natural, shown, room) >= shown * GROWTH;
  }
  function unlink(a) {
    a.replaceWith(...a.childNodes);
  }
  function link(img) {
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
      }
      a.setAttribute("aria-label", file === "" ? "The picture at full size" : file);
    }
    const parent = img.parentElement;
    const wrapped = parent instanceof HTMLPictureElement ? parent : img;
    wrapped.replaceWith(a);
    a.append(wrapped);
    return a;
  }
  function largest(srcset) {
    let best = "";
    let bestSize = -1;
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
  function fileFor(img) {
    const doc = img.ownerDocument;
    const picture = img.parentElement;
    if (!(picture instanceof HTMLPictureElement)) return img.currentSrc || img.src;
    const win = doc.defaultView;
    const matches = (media) => win !== null && typeof win.matchMedia === "function" && win.matchMedia(media).matches;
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
  var OVERLAY_CLASS = CLASS_ENLARGED;
  var TALL_CLASS = CLASS_ENLARGED_TALL;
  var OPEN_CLASS = CLASS_ENLARGED_OPEN;
  function roomOf(dialog) {
    const style = dialog.ownerDocument.defaultView?.getComputedStyle(dialog);
    const px = (value) => Number.parseFloat(value ?? "") || 0;
    return {
      width: dialog.clientWidth - px(style?.paddingLeft) - px(style?.paddingRight),
      height: dialog.clientHeight - px(style?.paddingTop) - px(style?.paddingBottom)
    };
  }
  function nameOf(a, img) {
    const alt = (img.getAttribute("alt") ?? "").trim();
    return alt !== "" ? alt : a.getAttribute("aria-label") ?? "The picture at full size";
  }
  function overlayOf(doc) {
    const found = doc.querySelector(`dialog.${OVERLAY_CLASS}`);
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
    dialog.addEventListener("click", (event) => {
      if (event.target === dialog) closeOverlay(doc);
    });
    dialog.addEventListener("keydown", (event) => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      closeOverlay(doc);
    });
    dialog.addEventListener("close", () => returnFocus(dialog));
    doc.body.append(dialog);
    return dialog;
  }
  var opener = /* @__PURE__ */ new WeakMap();
  function returnFocus(dialog) {
    dialog.ownerDocument.documentElement.classList.remove(OPEN_CLASS);
    const a = opener.get(dialog);
    opener.delete(dialog);
    a?.focus();
  }
  function openOverlay(a) {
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
    dialog.querySelector("button")?.focus();
    return dialog;
  }
  function closeOverlay(doc) {
    const dialog = doc.querySelector(`dialog.${OVERLAY_CLASS}`);
    if (dialog === null || !dialog.hasAttribute("open")) return;
    if (typeof dialog.close === "function") dialog.close();
    else dialog.removeAttribute("open");
    returnFocus(dialog);
  }
  function onClick(event) {
    if (event.defaultPrevented || event.button !== 0) return;
    if (event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return;
    const target = event.target;
    if (!(target instanceof Element)) return;
    const a = target.closest(`a.${LINK_CLASS}`);
    if (a === null) return;
    if (openOverlay(a) !== null) event.preventDefault();
  }
  var MARKED = `img[${DATA_ENLARGE}]`;
  function linkAll(root, room, pictures = MARKED) {
    let linked = 0;
    for (const img of root.querySelectorAll(pictures)) {
      const ours = img.closest(`a.${LINK_CLASS}`);
      if (ours === null && img.closest("a, button") !== null) continue;
      if (img.getBoundingClientRect().width === 0) continue;
      const larger = opensLarger(img, room ?? roomFor(img.ownerDocument));
      if (larger && ours === null) {
        link(img);
        linked++;
      } else if (!larger && ours !== null) unlink(ours);
    }
    return linked;
  }
  function start(doc, pictures = MARKED) {
    const win = doc.defaultView;
    let frame = 0;
    const again = () => {
      if (win === null || typeof win.requestAnimationFrame !== "function") {
        void linkAll(doc, void 0, pictures);
        return;
      }
      win.cancelAnimationFrame(frame);
      frame = win.requestAnimationFrame(() => void linkAll(doc, void 0, pictures));
    };
    const loaded = (img) => () => {
      if (img.closest(`a.${LINK_CLASS}`) === null && opensLarger(img)) link(img);
    };
    const watch = (root) => {
      const own = root instanceof Element && root.matches(pictures) ? [root] : [];
      for (const img of [...own, ...root.querySelectorAll(pictures)]) {
        if (img instanceof HTMLImageElement && !img.complete)
          img.addEventListener("load", loaded(img), { once: true });
      }
    };
    watch(doc);
    void linkAll(doc, void 0, pictures);
    if (typeof MutationObserver === "function") {
      new MutationObserver((records) => {
        let added = false;
        for (const record of records) {
          for (const node of record.addedNodes) {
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
    doc.addEventListener("toggle", () => void linkAll(doc, void 0, pictures), true);
    if (win === null) return;
    win.addEventListener("resize", again);
    if (typeof win.matchMedia !== "function") return;
    win.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
      for (const a of doc.querySelectorAll(`a.${LINK_CLASS}`)) {
        const img = a.querySelector("img");
        if (img !== null) a.href = fileFor(img);
      }
    });
  }

  // src/images.ts
  if (typeof document !== "undefined") start(document, "main img");
})();
