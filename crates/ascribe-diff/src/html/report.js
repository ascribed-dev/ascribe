/* The script of `ascribe diff --format html`, generated from packages/review and
   packages/elements by `pnpm --filter @ascribed/review embed`. Don't edit it. */
"use strict";
(() => {
  // ../elements/src/names.ts
  var ELEMENT_TABS = "ascribe-tabs";
  var ELEMENT_TAB = "ascribe-tab";
  var CLASS_TAB_LABEL = "ascribe-tab-label";
  var CLASS_COPY = "ascribe-copy";
  var DATA_COPY = "data-ascribe-copy";
  var CLASS_COPY_STATUS = "ascribe-copy-status";
  var CLASS_ENLARGE = "ascribe-enlarge";
  var CLASS_ENLARGED = "ascribe-enlarged";
  var CLASS_ENLARGED_CLOSE = "ascribe-enlarged-close";
  var CLASS_ENLARGED_TALL = "ascribe-enlarged-tall";
  var CLASS_ENLARGED_OPEN = "ascribe-enlarged-open";
  var ELEMENT_GROUP = "ascribe-group";
  var DATA_ENLARGE = "data-ascribe-enlarge";

  // ../elements/src/copy.ts
  var SHOWN_MS = 2e3;
  var FALLBACK = { copy: "Copy", copied: "Copied", failed: "Couldn't copy" };
  var timers = /* @__PURE__ */ new WeakMap();
  var anchors = /* @__PURE__ */ new WeakMap();
  var anchorCount = 0;
  var status = null;
  function codeOf(element) {
    if (element.localName !== "pre") return null;
    return Array.from(element.children).find((child) => child.localName === "code") ?? null;
  }
  function addButton(pre) {
    if (codeOf(pre) === null || anchors.has(pre)) return void 0;
    const name = `--ascribe-code-${++anchorCount}`;
    anchors.set(pre, name);
    pre.style.setProperty("anchor-name", name);
    const next = pre.nextElementSibling;
    if (next instanceof HTMLButtonElement && next.classList.contains(CLASS_COPY)) {
      next.style.setProperty("position-anchor", name);
      return void 0;
    }
    const button2 = document.createElement("button");
    button2.type = "button";
    button2.className = CLASS_COPY;
    button2.style.setProperty("position-anchor", name);
    pre.after(button2);
    return button2;
  }
  function addButtons(root) {
    const made = [root, ...Array.from(root.querySelectorAll("pre"))].map(addButton).filter((button2) => button2 !== void 0);
    for (const button2 of made) button2.setAttribute("aria-label", wordsOn(button2) || FALLBACK.copy);
  }
  function blockOf(button2) {
    for (let el = button2.previousElementSibling; el !== null; el = el.previousElementSibling) {
      if (codeOf(el) !== null) return el;
    }
    return null;
  }
  function liveRegion() {
    if (status === null || !status.isConnected) {
      status = document.createElement("div");
      status.className = CLASS_COPY_STATUS;
      status.setAttribute("role", "status");
      document.body.append(status);
    }
    return status;
  }
  function wordsOn(button2) {
    const content = getComputedStyle(button2, "::before").content;
    const parts = content.match(/"(?:[^"\\]|\\.)*"/g) ?? [];
    return parts.map((part) => part.slice(1, -1).replace(/\\(.)/g, "$1")).join("");
  }
  function show(button2, outcome) {
    const region = liveRegion();
    button2.setAttribute(DATA_COPY, outcome);
    region.textContent = "";
    region.textContent = wordsOn(button2) || FALLBACK[outcome];
    clearTimeout(timers.get(button2));
    timers.set(
      button2,
      setTimeout(() => {
        button2.removeAttribute(DATA_COPY);
        if (region.textContent !== "") region.textContent = "";
      }, SHOWN_MS)
    );
  }
  async function copy(button2) {
    const block = blockOf(button2);
    const code = block === null ? null : codeOf(block);
    if (code === null) return;
    const text = (code.textContent ?? "").replace(/\n+$/, "");
    try {
      await navigator.clipboard.writeText(text);
      show(button2, "copied");
    } catch {
      show(button2, "failed");
    }
  }
  function onClick(event) {
    const target = event.target;
    if (!(target instanceof Element)) return;
    const button2 = target.closest(`button.${CLASS_COPY}`);
    if (button2 !== null) void copy(button2);
  }
  function setup() {
    addButtons(document.body);
    new MutationObserver((records) => {
      for (const record of records) {
        for (const node of Array.from(record.addedNodes)) {
          if (node instanceof Element) addButtons(node);
        }
      }
    }).observe(document.documentElement, { childList: true, subtree: true });
  }
  var started = false;
  function startCopyButtons() {
    if (started || typeof document === "undefined") return;
    started = true;
    if (typeof navigator.clipboard?.writeText !== "function") return;
    document.addEventListener("click", onClick);
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", setup, { once: true });
    } else {
      setup();
    }
  }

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
  function onClick2(event) {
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
    doc.addEventListener("click", onClick2);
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

  // ../elements/src/group.ts
  var AscribeGroup = class extends HTMLElement {
  };

  // ../elements/src/tabs.ts
  var STORAGE_PREFIX = "ascribe-tabs:";
  var pageChoices = /* @__PURE__ */ new Map();
  var syncedGroups = /* @__PURE__ */ new Set();
  var idCounter = 0;
  function readChoice(dimension) {
    const chosen = pageChoices.get(dimension);
    if (chosen !== void 0) return chosen;
    try {
      return localStorage.getItem(STORAGE_PREFIX + dimension);
    } catch {
      return null;
    }
  }
  function writeChoice(dimension, value) {
    pageChoices.set(dimension, value);
    try {
      localStorage.setItem(STORAGE_PREFIX + dimension, value);
    } catch {
    }
  }
  function valuesOf(tab) {
    return (tab.getAttribute("value") ?? "").split(/\s+/).filter(Boolean);
  }
  function labelOf(tab) {
    const first = tab.firstElementChild;
    return first?.classList.contains(CLASS_TAB_LABEL) ? first : void 0;
  }
  var followChoice;
  var AscribeTab = class extends HTMLElement {
  };
  var AscribeTabs = class extends HTMLElement {
    #tablist = null;
    #tabs = [];
    #buttons = [];
    #selected = 0;
    #ready = false;
    static {
      followChoice = (dimension, value, except) => {
        for (const group of syncedGroups) {
          if (group !== except && group.getAttribute("sync") === dimension) group.#follow(value);
        }
      };
    }
    connectedCallback() {
      if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", () => this.#setup(), { once: true });
      } else {
        this.#setup();
      }
    }
    disconnectedCallback() {
      this.#teardown();
    }
    #setup() {
      if (!this.isConnected || this.#ready) return;
      this.#tabs = Array.from(this.children).filter(
        (child) => child.localName === ELEMENT_TAB
      );
      if (this.#tabs.length === 0) return;
      this.#ready = true;
      const tablist = document.createElement("div");
      tablist.setAttribute("role", "tablist");
      this.#tablist = tablist;
      this.#buttons = this.#tabs.map((tab) => {
        if (!tab.id) tab.id = `ascribe-tab-${++idCounter}`;
        const button2 = document.createElement("button");
        button2.type = "button";
        button2.id = `${tab.id}-button`;
        button2.setAttribute("role", "tab");
        button2.setAttribute("aria-controls", tab.id);
        button2.textContent = tab.getAttribute("label") ?? "";
        button2.addEventListener("click", () => this.#choose(this.#buttons.indexOf(button2)));
        button2.addEventListener("keydown", (event) => this.#onKeydown(event));
        tablist.append(button2);
        tab.setAttribute("role", "tabpanel");
        tab.setAttribute("aria-labelledby", button2.id);
        labelOf(tab)?.setAttribute("aria-hidden", "true");
        return button2;
      });
      this.prepend(tablist);
      const sync = this.getAttribute("sync");
      let initial = 0;
      if (sync !== null) {
        syncedGroups.add(this);
        const remembered = readChoice(sync);
        const match = remembered === null ? -1 : this.#indexOfValue(remembered);
        if (match >= 0) initial = match;
      }
      this.#select(initial);
    }
    #teardown() {
      if (!this.#ready) return;
      syncedGroups.delete(this);
      this.#tablist?.remove();
      for (const tab of this.#tabs) {
        tab.removeAttribute("role");
        tab.removeAttribute("aria-labelledby");
        tab.removeAttribute("hidden");
        labelOf(tab)?.removeAttribute("aria-hidden");
      }
      this.#tablist = null;
      this.#tabs = [];
      this.#buttons = [];
      this.#ready = false;
    }
    #indexOfValue(value) {
      return this.#tabs.findIndex((tab) => valuesOf(tab).includes(value));
    }
    /** Select a tab without recording or syncing the choice. */
    #select(index) {
      this.#selected = index;
      this.#tabs.forEach((tab, i) => {
        tab.toggleAttribute("hidden", i !== index);
      });
      this.#buttons.forEach((button2, i) => {
        button2.setAttribute("aria-selected", String(i === index));
        button2.tabIndex = i === index ? 0 : -1;
      });
    }
    /** The reader picked a tab: select it and, for a synced group, tell the rest. */
    #choose(index) {
      this.#select(index);
      const sync = this.getAttribute("sync");
      const tab = this.#tabs[index];
      const choice = tab ? valuesOf(tab)[0] : void 0;
      if (sync === null || choice === void 0) return;
      writeChoice(sync, choice);
      followChoice(sync, choice, this);
    }
    /** Another group with the same `sync` made a choice; keep our selection if we have no match. */
    #follow(value) {
      const index = this.#indexOfValue(value);
      if (index >= 0) this.#select(index);
    }
    #onKeydown(event) {
      const last = this.#tabs.length - 1;
      let next;
      switch (event.key) {
        case "ArrowRight":
          next = this.#selected === last ? 0 : this.#selected + 1;
          break;
        case "ArrowLeft":
          next = this.#selected === 0 ? last : this.#selected - 1;
          break;
        case "Home":
          next = 0;
          break;
        case "End":
          next = last;
          break;
        default:
          return;
      }
      event.preventDefault();
      this.#choose(next);
      this.#buttons[next]?.focus();
    }
  };

  // ../elements/src/index.ts
  var registry = [
    [ELEMENT_TABS, AscribeTabs],
    [ELEMENT_TAB, AscribeTab],
    [ELEMENT_GROUP, AscribeGroup]
  ];
  for (const [name, constructor] of registry) {
    if (!customElements.get(name)) customElements.define(name, constructor);
  }
  startCopyButtons();
  start(document);

  // src/names.ts
  var ELEMENT_TAB2 = "ascribe-tab";
  var DATA_SOURCE = "data-ascribe-source";
  var DATA_VIA = "data-ascribe-via";
  var ID_REPORT = "ascribe-review";
  var ID_REPORT_DATA = "ascribe-review-data";
  var DATA_SHOW = "data-ascribe-show";
  var DATA_CHANGE = "data-ascribe-change";
  var DATA_UI = "data-ascribe-ui";
  var DATA_LABEL = "data-ascribe-label";
  var DATA_HINT = "data-ascribe-hint";
  var DATA_MOVE = "data-ascribe-move";
  var DATA_HAS_WAS = "data-ascribe-has-was";
  var DATA_WAS_ONLY = "data-ascribe-was-only";
  var DATA_WAS_SOURCE = "data-ascribe-was-source";
  var CLASS_MARKS = "ascribe-marks";
  var CLASS_LABEL = "ascribe-label";
  var CLASS_LABEL_BEFORE = "ascribe-label-before";
  var CLASS_INS = "ascribe-ins";
  var CLASS_DEL = "ascribe-del";
  var CLASS_DEL_GAP = "ascribe-del-gap";
  var CLASS_REMOVED = "ascribe-removed";
  var CLASS_REMOVED_BODY = "ascribe-removed-body";
  var CLASS_TOGGLE = "ascribe-toggle";
  var CLASS_OPEN = "ascribe-open";
  var CLASS_MOVED_FROM = "ascribe-moved-from";
  var CLASS_MOVE_NOTE = "ascribe-move-note";
  var CLASS_MOVE_AFTER = "ascribe-move-after";
  var CLASS_MOVE_LINK = "ascribe-move-link";
  var CLASS_WAS_COPY = "ascribe-was-copy";
  var CLASS_HINT = "ascribe-hint";
  var CLASS_FLASH = "ascribe-flash";
  var CLASS_WHERE = "ascribe-where";

  // src/marks/title.ts
  function titleNodes(formatted, plain, doc = document) {
    if (!formatted || formatted.length === 0) return [plain];
    return formatted.map((piece) => {
      if (piece.type === "text") return piece.value;
      const code = doc.createElement("code");
      code.textContent = piece.value;
      return code;
    });
  }

  // src/marks/index.ts
  var LABELS = {
    added: "Added",
    changed: "Changed",
    removed: "Removed",
    moved: "Moved"
  };
  var LABEL_INSIDE = /* @__PURE__ */ new Set([
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "li",
    "dt",
    "dd",
    "summary",
    "td",
    "th",
    // A tab's panel: before it would put the label among the tab list's panels.
    ELEMENT_TAB2
  ]);
  function parseSource(source) {
    const colon = source.lastIndexOf(":");
    if (colon < 0) return void 0;
    const match = /^(\d+)-(\d+)$/.exec(source.slice(colon + 1));
    if (!match) return void 0;
    let path = source.slice(0, colon);
    try {
      path = decodeURIComponent(path);
    } catch {
    }
    return { path, first: Number(match[1]), last: Number(match[2]) };
  }
  function describeSource(source, via) {
    const parsed = parseSource(source);
    let text = source;
    if (parsed) {
      const lines = parsed.first === parsed.last ? `${parsed.first}` : `${parsed.first}-${parsed.last}`;
      text = `${parsed.path}:${lines}`;
    }
    if (via) {
      const outer = via.split(" ").map((v) => {
        const colon = v.lastIndexOf(":");
        if (colon < 0) return v;
        try {
          return `${decodeURIComponent(v.slice(0, colon))}${v.slice(colon)}`;
        } catch {
          return v;
        }
      });
      text += ` via ${outer.join(", ")}`;
    }
    return text;
  }
  function viaOf(element) {
    return element.getAttribute(DATA_VIA) ?? "";
  }
  function findBlock(root, anchor) {
    const via = anchor.via.join(" ");
    const anchored = Array.from(root.querySelectorAll(`[${DATA_SOURCE}]`));
    const exact = anchored.find(
      (el) => el.getAttribute(DATA_SOURCE) === anchor.source && viaOf(el) === via
    );
    if (exact) return exact;
    const want = parseSource(anchor.source);
    if (!want) return null;
    let best = null;
    let bestSpan = Infinity;
    for (const el of anchored) {
      if (viaOf(el) !== via) continue;
      const has = parseSource(el.getAttribute(DATA_SOURCE) ?? "");
      if (!has || has.path !== want.path) continue;
      if (has.first > want.first || has.last < want.last) continue;
      const span = has.last - has.first;
      if (span < bestSpan) {
        best = el;
        bestSpan = span;
      }
    }
    return best;
  }
  function ui(doc, tag, className, text) {
    const el = doc.createElement(tag);
    el.className = className;
    el.setAttribute(DATA_UI, "");
    if (text !== void 0) el.textContent = text;
    return el;
  }
  function addLabel(element, kind) {
    const doc = element.ownerDocument;
    const label = ui(doc, "span", CLASS_LABEL, LABELS[kind]);
    label.setAttribute(DATA_LABEL, kind);
    if (LABEL_INSIDE.has(element.localName)) {
      element.prepend(label);
    } else {
      label.classList.add(CLASS_LABEL_BEFORE);
      element.before(label);
    }
  }
  function contentOf(holder, before) {
    const copy2 = copyOf(before);
    if (holder.localName === "li" && copy2.localName === "li") return Array.from(copy2.childNodes);
    return [copy2];
  }
  function copyOf(element) {
    const copy2 = element.cloneNode(true);
    for (const el of [copy2, ...Array.from(copy2.querySelectorAll("*"))]) {
      el.removeAttribute(DATA_SOURCE);
      el.removeAttribute(DATA_VIA);
      el.removeAttribute("id");
    }
    return copy2;
  }
  function holderFor(container) {
    return container.localName === "ul" || container.localName === "ol" ? "li" : "div";
  }
  function headingBefore(root, node) {
    const headings = Array.from(root.querySelectorAll("h1, h2, h3, h4, h5, h6"));
    let found;
    for (const heading of headings) {
      if (heading === node || heading.contains(node)) {
        found = heading;
        break;
      }
      if (heading.compareDocumentPosition(node) & Node.DOCUMENT_POSITION_FOLLOWING) found = heading;
      else break;
    }
    return found ? ownText(found).trim() : void 0;
  }
  function ownText(element) {
    let text = "";
    const walk = (node) => {
      for (const child of Array.from(node.childNodes)) {
        if (child.nodeType === Node.TEXT_NODE) text += child.nodeValue ?? "";
        else if (child instanceof Element && !child.hasAttribute(DATA_UI)) walk(child);
      }
    };
    walk(element);
    return text.replace(/\s+/g, " ");
  }
  var Placer = class {
    constructor(root) {
      this.root = root;
    }
    root;
    /** The last element placed after each block, so several stay in order. */
    #last = /* @__PURE__ */ new Map();
    #first = /* @__PURE__ */ new Map();
    /** Puts `make(container)`'s element where `change` was. */
    place(change, make) {
      const after = change.after ? findBlock(this.root, change.after) : null;
      const parent = change.parent ? findBlock(this.root, change.parent) : null;
      if (after && after !== parent && after.parentElement) {
        let previous2 = this.#last.get(after) ?? after;
        for (let next = previous2.nextElementSibling; next && (next.hasAttribute(DATA_WAS_ONLY) || next.classList.contains(CLASS_MOVE_AFTER)); next = next.nextElementSibling) {
          previous2 = next;
        }
        const el2 = make(after.parentElement);
        previous2.after(el2);
        this.#last.set(after, el2);
        return el2;
      }
      const container = parent ?? this.root;
      const el = make(container);
      const previous = this.#first.get(container);
      if (previous) {
        previous.after(el);
      } else {
        const first = Array.from(container.children).find(
          (c) => c.hasAttribute(DATA_SOURCE) || c.hasAttribute(DATA_UI)
        );
        if (first) first.before(el);
        else container.append(el);
      }
      this.#first.set(container, el);
      return el;
    }
  };
  function textMap(element) {
    const chars = [];
    const at = [];
    let space = false;
    let spaceAt;
    const walk = (node) => {
      for (const child of Array.from(node.childNodes)) {
        if (child.nodeType === Node.TEXT_NODE) {
          const value = child.nodeValue ?? "";
          let offset = 0;
          for (const ch of value) {
            if (/\s/.test(ch)) {
              if (!space) spaceAt = { node: child, offset };
              space = true;
            } else {
              if (space && chars.length > 0 && spaceAt) {
                chars.push(" ");
                at.push(spaceAt);
              }
              space = false;
              chars.push(ch);
              at.push({ node: child, offset });
            }
            offset += ch.length;
          }
        } else if (child instanceof Element && !child.hasAttribute(DATA_UI) && !child.hasAttribute(DATA_SOURCE)) {
          walk(child);
        }
      }
    };
    walk(element);
    return { text: chars, at };
  }
  function wrapRange(map, start3, end, make) {
    const parts = [];
    for (let i = start3; i < end; i++) {
      const at = map.at[i];
      if (!at) continue;
      const width = charWidth(at);
      const part = parts[parts.length - 1];
      if (part && part.node === at.node) part.to = at.offset + width;
      else parts.push({ node: at.node, from: at.offset, to: at.offset + width });
    }
    for (const part of parts.reverse()) {
      const range = part.node.ownerDocument.createRange();
      range.setStart(part.node, part.from);
      range.setEnd(part.node, part.to);
      const wrapper = make();
      range.surroundContents(wrapper);
    }
  }
  function charWidth(at) {
    const code = at.node.nodeValue?.codePointAt(at.offset) ?? 0;
    return code > 65535 ? 2 : 1;
  }
  function textHolder(element) {
    const source = element.getAttribute(DATA_SOURCE);
    const via = viaOf(element);
    let holder = element;
    for (; ; ) {
      const inner = Array.from(holder.querySelectorAll(`[${DATA_SOURCE}]`)).find(
        (el) => el.getAttribute(DATA_SOURCE) === source && viaOf(el) === via
      );
      if (!inner) return holder;
      holder = inner;
    }
  }
  function markWords(block, words) {
    const element = textHolder(block);
    const map = textMap(element);
    const nowChars = Array.from(words.now_text);
    const text = map.text.join("");
    const offset = text === words.now_text ? 0 : findChars(map.text, nowChars);
    if (offset < 0) return false;
    const doc = element.ownerDocument;
    const wasChars = Array.from(words.was_text);
    const insertions = [];
    let removedBefore = 0;
    for (const [start3, end] of words.was) {
      const unchangedBefore = start3 - removedBefore;
      insertions.push({
        at: nowPosition(words.now, unchangedBefore),
        text: wasChars.slice(start3, end).join("")
      });
      removedBefore += end - start3;
    }
    const edits = [
      ...words.now.map(([start3, end]) => ({ at: start3, kind: "ins", end })),
      ...insertions.map((i) => ({ at: i.at, kind: "del", text: i.text }))
    ];
    edits.sort((a, b) => b.at - a.at || (a.kind === "del" ? -1 : 1));
    for (const edit of edits) {
      if (edit.kind === "ins") {
        wrapRange(map, offset + edit.at, offset + edit.end, () => ui(doc, "ins", CLASS_INS));
      } else {
        const del = ui(doc, "del", CLASS_DEL, edit.text);
        const next = map.text[offset + edit.at];
        if (next !== void 0 && !/\s/.test(next)) del.classList.add(CLASS_DEL_GAP);
        insertAt(map, offset + edit.at, del, element);
      }
    }
    return true;
  }
  function nowPosition(ranges, unchanged) {
    let position = unchanged;
    for (const [start3, end] of ranges) {
      if (start3 < position) position += end - start3;
      else break;
    }
    return position;
  }
  function findChars(haystack, needle) {
    if (needle.length === 0) return -1;
    outer: for (let i = 0; i + needle.length <= haystack.length; i++) {
      for (let j = 0; j < needle.length; j++) if (haystack[i + j] !== needle[j]) continue outer;
      return i;
    }
    return -1;
  }
  function insertAt(map, index, node, element) {
    const at = map.at[index];
    if (at) {
      const rest = at.node.splitText(at.offset);
      rest.before(node);
      for (let i = index; i < map.at.length; i++) {
        const later = map.at[i];
        if (later && later.node === at.node && later.offset >= at.offset) {
          map.at[i] = { node: rest, offset: later.offset - at.offset };
        }
      }
      return;
    }
    const last = map.at[map.at.length - 1];
    if (last) {
      const rest = last.node.splitText(last.offset + charWidth(last));
      rest.before(node);
    } else {
      element.append(node);
    }
  }
  function markChanges(root, changes, options = {}) {
    clearMarks(root);
    const doc = root.ownerDocument;
    const was = options.was ?? null;
    const placer = new Placer(root);
    const marks = [];
    root.classList.add(CLASS_MARKS);
    if (!root.hasAttribute(DATA_SHOW)) root.setAttribute(DATA_SHOW, "changes");
    let moveCount = 0;
    for (const change of changes) {
      switch (change.kind) {
        case "added":
        case "changed": {
          const element = change.now ? findBlock(root, change.now) : null;
          if (!element || element.hasAttribute(DATA_CHANGE)) break;
          element.setAttribute(DATA_CHANGE, change.kind);
          addLabel(element, change.kind);
          if (change.kind === "changed") {
            if (change.was) element.setAttribute(DATA_WAS_SOURCE, change.was.source);
            const before = was && change.was ? findBlock(was, change.was) : null;
            if (change.words) markWords(element, change.words);
            if (before) {
              const copy2 = copyOf(before);
              copy2.setAttribute(DATA_UI, "");
              copy2.setAttribute(DATA_WAS_ONLY, "");
              element.after(copy2);
              element.setAttribute(DATA_HAS_WAS, "");
            }
          }
          marks.push({ change, element });
          break;
        }
        case "removed": {
          const before = was && change.was ? findBlock(was, change.was) : null;
          const element = placer.place(change, (container) => {
            const holder = ui(doc, holderFor(container), CLASS_REMOVED);
            holder.setAttribute(DATA_CHANGE, "removed");
            if (change.was) holder.setAttribute(DATA_WAS_SOURCE, change.was.source);
            const label = ui(doc, "span", CLASS_LABEL, LABELS.removed);
            label.setAttribute(DATA_LABEL, "removed");
            const body = ui(doc, "div", CLASS_REMOVED_BODY);
            if (before) body.append(...contentOf(holder, before));
            else body.textContent = change.text ?? "";
            const toggle = ui(doc, "button", CLASS_TOGGLE, "Show");
            toggle.type = "button";
            toggle.setAttribute("aria-expanded", "false");
            toggle.addEventListener("click", (event) => {
              event.stopPropagation();
              const open = holder.classList.toggle(CLASS_OPEN);
              toggle.textContent = open ? "Collapse" : "Show";
              toggle.setAttribute("aria-expanded", String(open));
            });
            holder.append(label, body, toggle);
            return holder;
          });
          marks.push({ change, element });
          break;
        }
        case "moved": {
          const element = change.now ? findBlock(root, change.now) : null;
          if (!element || element.hasAttribute(DATA_CHANGE)) break;
          const id = `ascribe-move-${++moveCount}`;
          const before = was && change.was ? findBlock(was, change.was) : null;
          const stub = placer.place(change, (container) => {
            const holder = ui(doc, holderFor(container), CLASS_MOVED_FROM);
            holder.id = `${id}-from`;
            holder.setAttribute(DATA_CHANGE, "moved-from");
            if (change.was) holder.setAttribute(DATA_WAS_SOURCE, change.was.source);
            const note = ui(doc, "span", CLASS_MOVE_NOTE);
            note.append(doc.createTextNode(`A ${blockWord(element)} moved from here `));
            const link2 = ui(doc, "a", CLASS_MOVE_LINK);
            link2.href = `#${id}`;
            note.append(link2);
            holder.append(note);
            const copy2 = ui(doc, "div", CLASS_WAS_COPY);
            copy2.setAttribute(DATA_WAS_ONLY, "");
            if (before) copy2.append(...contentOf(holder, before));
            else copy2.textContent = change.text ?? ownText(element);
            holder.append(copy2);
            return holder;
          });
          element.setAttribute(DATA_CHANGE, "moved");
          element.setAttribute(DATA_MOVE, id);
          if (!element.id) element.id = id;
          addLabel(element, "moved");
          const back = ui(doc, "a", CLASS_MOVE_LINK);
          back.href = `#${stub.id}`;
          back.textContent = `from “${headingBefore(root, stub) ?? "the top of the page"}” ↑`;
          const forward = stub.querySelector(`.${CLASS_MOVE_LINK}`);
          if (forward) {
            forward.href = `#${element.id}`;
            forward.textContent = `to “${headingBefore(root, element) ?? "the top of the page"}” ↓`;
          }
          if (LABEL_INSIDE.has(element.localName)) {
            const note = ui(doc, "span", CLASS_MOVE_NOTE);
            note.append(" ", back);
            element.append(note);
          } else {
            const holder = ui(doc, "div", `${CLASS_MOVE_NOTE} ${CLASS_MOVE_AFTER}`);
            holder.append(back);
            element.after(holder);
          }
          for (const link2 of [back, forward]) {
            link2?.addEventListener("click", (event) => {
              const target = doc.getElementById(link2.hash.slice(1));
              if (!target || !root.contains(target)) return;
              event.preventDefault();
              goTo(target);
            });
          }
          marks.push({ change, element });
          break;
        }
      }
    }
    marks.sort(
      (a, b) => a.element === b.element ? 0 : a.element.compareDocumentPosition(b.element) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1
    );
    hintHidden(root, marks);
    return marks;
  }
  function hintHidden(root, marks) {
    const tabs = /* @__PURE__ */ new Map();
    const summaries = /* @__PURE__ */ new Map();
    for (const { change, element } of marks) {
      for (let el = element; el && el !== root; el = el.parentElement) {
        if (el.localName === ELEMENT_TAB2) {
          const tab = tabs.get(el) ?? { added: false, count: 0 };
          if (el === element && change.kind === "added") tab.added = true;
          else tab.count++;
          tabs.set(el, tab);
        }
        const summary = el !== element ? summaryOf(el) : null;
        if (summary && !summary.contains(element)) {
          summaries.set(summary, (summaries.get(summary) ?? 0) + 1);
        }
      }
    }
    const doc = root.ownerDocument;
    const hint = (kind, text) => {
      const el = ui(doc, "span", CLASS_HINT, ` ${text}`);
      el.setAttribute(DATA_HINT, kind);
      return el;
    };
    const watching = [];
    for (const [tab, { added, count }] of tabs) {
      const el = added ? hint("added", "new") : hint("changed", plural(count, "change"));
      const place = () => {
        const button2 = tabButton(tab);
        if (button2 && !button2.contains(el)) button2.append(el);
      };
      place();
      const group = tab.parentElement;
      const Observer = doc.defaultView?.MutationObserver;
      if (group && Observer) {
        const observer = new Observer(place);
        observer.observe(group, { childList: true });
        watching.push(observer);
      }
    }
    if (watching.length > 0) tabWatchers.set(root, watching);
    for (const [summary, count] of summaries)
      summary.append(hint("changed", plural(count, "change")));
  }
  var tabWatchers = /* @__PURE__ */ new WeakMap();
  function plural(count, word) {
    return `${count} ${word}${count === 1 ? "" : "s"}`;
  }
  function summaryOf(element) {
    if (element.localName !== "details") return null;
    return element.querySelector(":scope > summary");
  }
  function tabButton(tab) {
    const group = tab.parentElement;
    if (tab.localName !== ELEMENT_TAB2 || !group) return null;
    const tabs = Array.from(group.children).filter((c) => c.localName === ELEMENT_TAB2);
    const buttons = group.querySelectorAll(
      ':scope > [role="tablist"] > [role="tab"]'
    );
    return buttons[tabs.indexOf(tab)] ?? null;
  }
  function blockWord(element) {
    const name = element.localName;
    if (name === "p") return "paragraph";
    if (/^h[1-6]$/.test(name)) return "heading";
    if (name === "ul" || name === "ol") return "list";
    if (name === "li") return "list item";
    if (name === "pre") return "code block";
    if (name === "table") return "table";
    return "block";
  }
  function clearMarks(root) {
    for (const observer of tabWatchers.get(root) ?? []) observer.disconnect();
    tabWatchers.delete(root);
    for (const el of Array.from(root.querySelectorAll(`[${DATA_UI}]`))) {
      if (el.localName === "ins") el.replaceWith(...Array.from(el.childNodes));
      else el.remove();
    }
    for (const el of Array.from(root.querySelectorAll(`[${DATA_CHANGE}]`))) {
      el.removeAttribute(DATA_CHANGE);
      el.removeAttribute(DATA_HAS_WAS);
      el.removeAttribute(DATA_WAS_SOURCE);
      if (el.hasAttribute(DATA_MOVE)) {
        if (el.id === el.getAttribute(DATA_MOVE)) el.removeAttribute("id");
        el.removeAttribute(DATA_MOVE);
      }
    }
    root.normalize();
  }
  function setShow(root, show2) {
    root.setAttribute(DATA_SHOW, show2);
  }
  function reveal(element) {
    for (let el = element; el; el = el.parentElement) {
      if (el instanceof HTMLDetailsElement && !el.open) el.open = true;
      if (el.localName === ELEMENT_TAB2 && el.hidden) tabButton(el)?.click();
    }
  }
  function goTo(element) {
    reveal(element);
    if (typeof element.scrollIntoView === "function") {
      element.scrollIntoView({ block: "center", behavior: "smooth" });
    }
    element.classList.remove(CLASS_FLASH);
    element.getBoundingClientRect();
    element.classList.add(CLASS_FLASH);
    if (!element.hasAttribute("tabindex")) element.setAttribute("tabindex", "-1");
    element.focus({ preventScroll: true });
  }
  function showSources(root) {
    const doc = root.ownerDocument;
    const tip = ui(doc, "span", CLASS_WHERE);
    tip.setAttribute("role", "status");
    let current = null;
    const show2 = (target) => {
      const el = target instanceof Element ? target.closest(`[${DATA_SOURCE}], [${DATA_WAS_SOURCE}]`) : null;
      if (el === current) return;
      current = el;
      if (!el || !root.contains(el)) {
        tip.remove();
        current = null;
        return;
      }
      const source = el.getAttribute(DATA_SOURCE);
      tip.textContent = source ? describeSource(source, el.getAttribute(DATA_VIA)) : `was ${describeSource(el.getAttribute(DATA_WAS_SOURCE) ?? "")}`;
      const box = el.getBoundingClientRect();
      const host = root.getBoundingClientRect();
      tip.style.top = `${box.top - host.top}px`;
      root.append(tip);
    };
    const over = (event) => show2(event.target);
    const out = (event) => {
      const to = event.relatedTarget;
      if (!(to instanceof Node) || !root.contains(to)) show2(null);
    };
    root.addEventListener("mouseover", over);
    root.addEventListener("focusin", over);
    root.addEventListener("mouseout", out);
    return () => {
      root.removeEventListener("mouseover", over);
      root.removeEventListener("focusin", over);
      root.removeEventListener("mouseout", out);
      tip.remove();
    };
  }
  function disarm(fragment) {
    for (const el of Array.from(
      fragment.querySelectorAll("script, meta, base, iframe, frame, object, embed")
    )) {
      el.remove();
    }
    for (const el of Array.from(fragment.querySelectorAll("*"))) {
      for (const attr of Array.from(el.attributes)) {
        if (/^on/i.test(attr.name) || runsScript(attr.value) || // A form that submits leaves the page it's shown in.
        /^(action|formaction)$/i.test(attr.name)) {
          el.removeAttribute(attr.name);
        }
      }
    }
  }
  function runsScript(value) {
    const kept = Array.from(value).filter((ch) => ch.charCodeAt(0) > 32).join("");
    return /^javascript:/i.test(kept);
  }

  // src/report/index.ts
  function h(tag, attributes = {}, children = []) {
    const el = document.createElement(tag);
    for (const [name, value] of Object.entries(attributes)) {
      if (name === "class") el.className = value;
      else el.setAttribute(name, value);
    }
    for (const child of children) if (child !== null) el.append(child);
    return el;
  }
  function button(text, className, onClick3, attributes = {}) {
    const el = h("button", { type: "button", class: className, ...attributes }, [text]);
    el.addEventListener("click", onClick3);
    return el;
  }
  async function copyText(text) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      const area = h("textarea", { readonly: "", class: "r-offscreen" }, [text]);
      document.body.append(area);
      area.select();
      let copied = false;
      try {
        copied = document.execCommand("copy");
      } catch {
        copied = false;
      }
      area.remove();
      return copied;
    }
  }
  function describeCounts(counts) {
    const parts = [];
    for (const kind of ["changed", "added", "removed", "moved"]) {
      if (counts[kind] > 0) parts.push(`${counts[kind]} ${kind}`);
    }
    return parts.join(" · ");
  }
  function changedPages(builds) {
    const paths = new Set(builds.flatMap((b) => b.pages.map((p) => p.path)));
    if (paths.size === 0) return "no changed pages";
    const pages = paths.size === 1 ? "1 changed page" : `${paths.size} changed pages`;
    return builds.length > 1 ? `${pages} in ${builds.length} builds` : pages;
  }
  function listBuilds(builds) {
    const out = [];
    for (const build of builds) {
      const name = build.line?.build;
      const same = name === void 0 ? void 0 : out.find((b) => b.lines[0]?.line?.build === name);
      if (same) same.lines.push(build);
      else out.push({ build: name ?? build.build, lines: [build], pages: [] });
    }
    for (const listed of out) {
      const paths = [...new Set(listed.lines.flatMap((b) => b.pages.map((p) => p.path)))].sort(
        (a, b) => a < b ? -1 : a > b ? 1 : 0
      );
      listed.pages = paths.map((path) => ({
        path,
        in: listed.lines.map((b) => b.pages.find((p) => p.path === path))
      }));
    }
    return out.filter((b) => b.pages.length > 0);
  }
  function linesNote(listed, page) {
    if (listed.lines.length < 2) return "";
    const lines = listed.lines.filter((_, i) => page.in[i] !== void 0);
    if (lines.length === listed.lines.length) return "in every line";
    return `only in ${andList(lines.map((b) => b.line?.line ?? b.build))}`;
  }
  function errorsNotice(errors) {
    if (!errors) return null;
    const one = errors === 1;
    const count = one ? "1 error" : `${errors} errors`;
    return `The working tree has ${count}, so a page here may not render as it will once ${one ? "it's" : "they're"} fixed. \`ascribe check\` lists ${one ? "it" : "them"}.`;
  }
  function pageSummary(page) {
    if (page.status === "added") return "New page";
    if (page.status === "removed") return "Removed";
    const parts = [describeCounts(page.counts)];
    if (page.page_changed.length > 0) parts.push(`${andList(page.page_changed)} changed`);
    const changed = parts.filter(Boolean);
    if (page.moved_from === void 0) return changed.join(" · ");
    if (changed.length === 0) changed.push("no change to the page");
    return [`Moved from ${page.moved_from}`, ...changed].join(" · ");
  }
  function causesText(page, only = "through") {
    const moved = page.moved_links ?? [];
    const through = page.because.filter((c) => !moved.some((m) => m.to === c));
    const reasons = [];
    if (through.length > 0) {
      reasons.push(`${page.own_file_changed ? "also through" : only} ${through.join(", ")}`);
    }
    if (!page.own_file_changed && moved.length > 0) {
      const links = moved.length === 1 ? "a link changed" : "links changed";
      reasons.push(`${links} because ${andList(moved.map((m) => m.from))} moved`);
    }
    return reasons.join("; ");
  }
  function andList(items) {
    if (items.length <= 1) return items.join("");
    if (items.length === 2) return `${items[0]} and ${items[1]}`;
    return `${items.slice(0, -1).join(", ")}, and ${items[items.length - 1]}`;
  }
  function bytes(n) {
    if (n >= 1024 * 1024) return `${(n / (1024 * 1024)).toFixed(1)} MB`;
    return `${Math.ceil(n / 1024)} KB`;
  }
  function imageRef(rendered, src) {
    if (!rendered) return void 0;
    const exact = rendered.images[src];
    if (exact) return exact;
    const decode = (s) => {
      try {
        return decodeURIComponent(s);
      } catch {
        return s;
      }
    };
    const want = decode(src);
    for (const [reference, ref] of Object.entries(rendered.images)) {
      if (decode(reference) === want) return ref;
    }
    return void 0;
  }
  function pageFragment(data2, key) {
    const rendered = data2.pages[key];
    const template = document.createElement("template");
    template.innerHTML = rendered?.html ?? "";
    const fragment = template.content;
    for (const img of Array.from(fragment.querySelectorAll("img"))) {
      const src = img.getAttribute("src") ?? "";
      const ref = imageRef(rendered, src.split("#")[0] ?? "");
      const url = ref?.image === void 0 ? void 0 : data2.images[ref.image];
      if (url !== void 0) {
        img.setAttribute("src", url);
        img.removeAttribute("srcset");
        continue;
      }
      let text;
      if (ref?.bytes !== void 0) {
        text = `Image not included: ${ref.path} (${bytes(ref.bytes)}, over the preview's ${bytes(data2.image_limit)} limit)`;
      } else if (ref) {
        text = `Image not found: ${ref.path}`;
      } else {
        text = `Image not loaded: ${src} (the preview makes no network requests)`;
      }
      const placeholder = document.createElement("span");
      placeholder.className = "r-image";
      placeholder.setAttribute("role", "img");
      placeholder.setAttribute("aria-label", img.getAttribute("alt") ?? "");
      placeholder.textContent = text;
      img.replaceWith(placeholder);
    }
    for (const el of Array.from(
      fragment.querySelectorAll("[src], [srcset], [poster], [data], [srcdoc]")
    )) {
      if (el.localName === "img") continue;
      for (const name of ["src", "srcset", "poster", "data", "srcdoc"]) el.removeAttribute(name);
    }
    disarm(fragment);
    return fragment;
  }
  function start2(root, data2) {
    const builds = listBuilds(data2.builds);
    const state = {
      build: 0,
      page: 0,
      line: 0,
      show: "changes",
      at: -1,
      breakdown: false,
      atEnd: false
    };
    let marks = [];
    let stopSources;
    const lineOf = (page, wanted) => {
      if (!page) return 0;
      if (page.in[wanted] !== void 0) return wanted;
      return Math.max(
        page.in.findIndex((p) => p !== void 0),
        0
      );
    };
    const shown = () => builds[state.build]?.pages[state.page]?.in[state.line];
    const hashOf = (b, p, line) => {
      const listed = builds[b];
      const page = listed?.pages[p];
      const build = listed?.lines[line]?.build;
      return page && build !== void 0 ? `#${encodeURIComponent(`${build}/${page.path}`)}` : void 0;
    };
    const fromHash = () => {
      const hash = decodeURIComponent(location.hash.slice(1));
      const slash = hash.indexOf("/");
      if (slash < 0) return;
      const name = hash.slice(0, slash);
      const b = builds.findIndex((x) => x.lines.some((l) => l.build === name));
      if (b < 0) return;
      const listed = builds[b];
      const p = listed?.pages.findIndex((x) => x.path === hash.slice(slash + 1)) ?? -1;
      state.build = b;
      state.page = Math.max(p, 0);
      state.line = lineOf(
        listed?.pages[state.page],
        listed?.lines.findIndex((l) => l.build === name) ?? 0
      );
    };
    const open = (b, p, push = true, line = state.line) => {
      state.build = b;
      state.page = p;
      state.line = lineOf(builds[b]?.pages[p], line);
      state.at = -1;
      state.atEnd = false;
      state.breakdown = false;
      const hash = hashOf(b, p, state.line);
      if (push && hash !== void 0) history.replaceState(null, "", hash);
      render();
      root.querySelector(".r-main")?.scrollTo?.({ top: 0 });
    };
    const step = (by) => {
      if (state.show !== "changes") {
        state.show = "changes";
        if (article.hasAttribute(DATA_SHOW)) setShow(article, "changes");
        else render();
      }
      if (marks.length === 0) return;
      const next = state.at + by;
      if (next >= marks.length || next < 0) {
        state.atEnd = next >= marks.length;
        state.at = next >= marks.length ? marks.length : -1;
        renderControls();
        return;
      }
      state.at = next;
      state.atEnd = false;
      renderControls();
      const mark = marks[next];
      if (mark) goTo(mark.element);
    };
    root.replaceChildren();
    root.className = "r";
    const head = h("header", { class: "r-head" });
    const body = h("div", { class: "r-body" });
    const side = h("nav", { class: "r-side", "aria-label": "Changed pages" });
    const main = h("main", { class: "r-main" });
    const controls = h("div", { class: "r-controls" });
    const article = h("article", { class: "r-page" });
    body.append(side, main);
    root.append(head, body);
    const short = (commit) => commit.slice(0, 7);
    const compared = data2.base.merge_base && data2.base.merge_base !== data2.base.commit ? `${data2.base.requested} (${short(data2.base.commit)}), from its merge base with HEAD (${short(data2.base.merge_base)})` : `${data2.base.requested} (${short(data2.base.commit)})`;
    head.append(
      h("div", { class: "r-title" }, [
        h("b", {}, ["Ascribe review"]),
        ` · ${changedPages(builds)}, compared with ${compared}`
      ]),
      h("div", { class: "r-sub" }, [
        "Each page as Ascribe renders it, without the site's layout, navigation, or styles."
      ])
    );
    const errors = errorsNotice(data2.working_tree_errors);
    if (errors !== null) {
      const words = errors.split("`").map((part, i) => i % 2 === 1 ? h("code", {}, [part]) : part);
      head.append(h("div", { class: "r-notice", role: "note" }, words));
    }
    if (data2.limit.omitted > 0) {
      head.append(
        h("div", { class: "r-notice" }, [
          `This preview renders the first ${data2.limit.pages} changed pages. ${data2.limit.omitted} more are listed by name at the end of the list, not rendered.`
        ])
      );
    }
    if (builds.length === 0) {
      main.append(
        h("p", { class: "r-empty" }, ["Nothing changed: no build publishes a page that differs."])
      );
      side.remove();
      return;
    }
    const renderSide = () => {
      side.replaceChildren();
      if (builds.length > 1) {
        const select = h("select", { id: "r-build", "aria-label": "Build" });
        builds.forEach((b, i) => {
          const option = h("option", { value: String(i) }, [`${b.build} (${b.pages.length})`]);
          if (i === state.build) option.selected = true;
          select.append(option);
        });
        select.addEventListener("change", () => open(Number(select.value), 0));
        side.append(h("label", { class: "r-build", for: "r-build" }, ["Build"]), select);
      } else {
        side.append(h("div", { class: "r-build" }, [`Build: ${builds[0]?.build ?? ""}`]));
      }
      const build = builds[state.build];
      if (!build) return;
      const first = (listed) => listed.in[lineOf(listed, state.line)];
      const included = build.pages.filter((p) => first(p)?.omitted === false);
      const omitted = build.pages.filter((p) => first(p)?.omitted !== false);
      side.append(h("h2", {}, [`Changed pages (${build.pages.length})`]));
      const list = h("ul", { class: "r-pages" });
      build.pages.forEach((listed, i) => {
        const page = first(listed);
        if (!page || !included.includes(listed)) return;
        const lines = linesNote(build, listed);
        const link2 = h("a", { href: hashOf(state.build, i, lineOf(listed, state.line)) ?? "#" }, [
          h(
            "span",
            { class: "r-page-title" },
            titleNodes(page.formatted_title, page.title ?? page.path)
          ),
          h("span", { class: "r-page-path" }, [page.path]),
          h("span", { class: "r-page-counts" }, [pageSummary(page)]),
          lines === "" ? null : h("span", { class: "r-page-lines" }, [lines]),
          !page.own_file_changed && causesText(page) !== "" ? h("span", { class: "r-page-via" }, [causesText(page, "via")]) : null
        ]);
        if (i === state.page) link2.setAttribute("aria-current", "page");
        link2.addEventListener("click", (event) => {
          event.preventDefault();
          open(state.build, i);
        });
        list.append(h("li", {}, [link2]));
      });
      side.append(list);
      if (omitted.length > 0) {
        side.append(
          h("h3", {}, [`Not rendered (${omitted.length})`]),
          h(
            "ul",
            { class: "r-omitted" },
            omitted.map((p) => {
              const page = first(p);
              return h("li", {}, [page ? `${p.path}: ${pageSummary(page)}` : p.path]);
            })
          )
        );
      }
    };
    const status2 = h("div", { class: "r-status", role: "status" });
    const renderControls = () => {
      controls.replaceChildren();
      const build = builds[state.build];
      const listed = build?.pages[state.page];
      const page = shown();
      if (!build || !listed || !page) return;
      if (build.lines.length > 1) {
        const lines = h("div", { class: "r-row r-lines" }, [
          h("span", { class: "r-show" }, [`Line · ${linesNote(build, listed)}`])
        ]);
        const seg2 = h("div", { class: "r-seg", role: "group", "aria-label": "Line" });
        build.lines.forEach((line, i) => {
          const changed = listed.in[i] !== void 0;
          const label = line.line ? `${line.line.line}${line.line.current ? " (current)" : ""}` : line.build;
          const attributes = { "aria-pressed": String(i === state.line) };
          if (!changed) {
            attributes.disabled = "";
            attributes.title = `No change in ${line.line?.line ?? line.build}`;
          }
          seg2.append(button(label, "", () => open(state.build, state.page, true, i), attributes));
        });
        lines.append(seg2);
        controls.append(lines);
      }
      const row = h("div", { class: "r-row" });
      const info = h("span", { class: "r-grow" }, [h("b", {}, [page.path]), ` ${page.route}`]);
      if (page.moved_from !== void 0) info.append(` · moved from ${page.moved_from}`);
      const causes = causesText(page, "changed only through");
      if (causes !== "") info.append(` · ${causes}`);
      row.append(info);
      const blocks = page.status === "changed" && page.changes.length > 0;
      if (page.status === "changed" && !blocks) {
        const quiet = page.moved_from !== void 0 && page.page_changed.length === 0 ? "No change to the page" : "No changes to the page's content";
        row.append(h("span", { class: "r-quiet" }, [quiet]));
      } else if (blocks) {
        const n = marks.length;
        const at = state.at >= 0 && state.at < n && state.show === "changes";
        const text = at ? `${state.at + 1} of ${n} on this page` : `${n} ${n === 1 ? "change" : "changes"} on this page`;
        row.append(
          button(
            text,
            "r-link r-pos",
            () => {
              state.breakdown = !state.breakdown;
              renderControls();
            },
            {
              title: describeCounts(page.counts),
              "aria-label": `${at ? `Change ${state.at + 1} of ${n}` : `${n} changes`} on this page. Show the breakdown.`,
              "aria-expanded": String(state.breakdown)
            }
          )
        );
      }
      const seg = h("div", { class: "r-seg", role: "group", "aria-label": "Show" });
      for (const [value, label] of [
        ["changes", "Changes"],
        ["will", "As it will be"],
        ["was", "As it was"]
      ]) {
        seg.append(
          button(
            label,
            "",
            () => {
              state.show = value;
              render();
            },
            { "aria-pressed": String(state.show === value) }
          )
        );
      }
      row.append(h("span", { class: "r-show" }, ["Show"]), seg);
      if (blocks) {
        row.append(
          button("↑", "r-ghost r-sq", () => step(-1), { "aria-label": "Previous change" }),
          button("↓", "r-ghost r-sq", () => step(1), { "aria-label": "Next change" })
        );
      }
      if (page.prompt) {
        const prompt = page.prompt;
        const copy2 = button("Copy prompt", "r-ghost r-copy", () => {
          void copyText(prompt).then((copied) => {
            status2.textContent = copied ? "Prompt copied. Paste it into your agent." : "The prompt couldn't be copied: the browser didn't allow it.";
          });
        });
        copy2.title = "Copy a prompt that asks an agent to review this page's changes";
        row.append(copy2);
      }
      controls.append(row, status2);
      if (state.breakdown)
        controls.append(h("div", { class: "r-legend" }, [describeCounts(page.counts)]));
      if (page.page_changed.length > 0) {
        controls.append(
          h("div", { class: "r-legend" }, [
            blocks ? `Also changed: the page's ${andList(page.page_changed)}, which this render doesn't show.` : `The page's ${andList(page.page_changed)} changed, which this render doesn't show.`
          ])
        );
      }
      if (state.atEnd) {
        const nextIndex = (state.page + 1) % build.pages.length;
        const nextListed = build.pages[nextIndex];
        const next = nextListed?.in[lineOf(nextListed, state.line)];
        const notice = h("div", { class: "r-notice" }, [
          h("span", {}, ["That was the last change on this page."])
        ]);
        if (next && build.pages.length > 1) {
          notice.append(
            button(
              `${nextIndex === 0 ? "First changed page" : "Next changed page"}: ${next.title ?? next.path}`,
              "r-primary",
              () => {
                open(state.build, nextIndex);
                step(1);
              }
            )
          );
        }
        controls.append(notice);
      }
    };
    const render = () => {
      renderSide();
      stopSources?.();
      stopSources = void 0;
      marks = [];
      const page = shown();
      main.replaceChildren(controls);
      status2.textContent = "";
      article.replaceChildren();
      article.removeAttribute(DATA_SHOW);
      article.className = "r-page";
      if (!page) return;
      main.append(
        h(
          "h1",
          { class: "r-page-heading" },
          titleNodes(page.formatted_title, page.title ?? page.path)
        )
      );
      if (page.omitted || page.now === null && page.was === null) {
        main.append(
          h("p", { class: "r-empty" }, [
            page.omitted ? `${page.path} isn't rendered: the preview renders at most ${data2.limit.pages} changed pages.` : `${page.path} couldn't be rendered.`
          ])
        );
        renderControls();
        return;
      }
      const banner = (text) => {
        main.append(h("p", { class: "r-banner" }, [text]));
      };
      if (page.status === "added") {
        if (state.show === "was") {
          banner("This page is new: it didn't exist before.");
        } else {
          if (state.show === "changes") banner("New page: everything on it is added.");
          article.append(pageFragment(data2, page.now ?? ""));
        }
      } else if (page.status === "removed") {
        if (state.show === "will") {
          banner("This page is removed: the build doesn't publish it any more.");
        } else {
          if (state.show === "changes")
            banner("Removed page: the build doesn't publish it any more.");
          article.append(pageFragment(data2, page.was ?? ""));
        }
      } else {
        article.append(pageFragment(data2, page.now ?? ""));
        main.append(article);
        const was = page.was === null ? null : pageFragment(data2, page.was);
        marks = markChanges(article, page.changes, { was });
        setShow(article, state.show);
      }
      if (article.parentNode !== main) main.append(article);
      stopSources = showSources(article);
      renderControls();
    };
    window.addEventListener("hashchange", () => {
      fromHash();
      open(state.build, state.page, false);
    });
    fromHash();
    render();
  }
  var data = document.getElementById(ID_REPORT_DATA);
  var app = document.getElementById(ID_REPORT);
  if (data && app) start2(app, JSON.parse(data.textContent ?? "{}"));
})();
