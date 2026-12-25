/* The reload script of the pages `ascribe preview` writes, generated from
   packages/archive by `pnpm --filter @ascribed/archive embed`. Don't edit it. */
"use strict";
(() => {
  // src/reload.ts
  var POLL = 500;
  var PLACE = "ascribe-preview-place:";
  var fetchStamp = async (stamp) => {
    try {
      const response = await fetch(stamp, { cache: "no-store" });
      return response.ok ? await response.text() : null;
    } catch {
      return null;
    }
  };
  function watch(win, stamp, read = fetchStamp) {
    let seen = null;
    let timer;
    let stopped = false;
    const check = async () => {
      const text = await read(stamp);
      if (stopped) return;
      if (text !== null) {
        if (seen === null) {
          seen = text;
        } else if (text !== seen) {
          keepPlace(win);
          win.location.reload();
          return;
        }
      }
      timer = setTimeout(() => void check(), POLL);
    };
    void check();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }
  function keepPlace(win) {
    try {
      win.sessionStorage.setItem(PLACE + win.location.pathname, `${win.scrollX},${win.scrollY}`);
    } catch {
    }
  }
  function restorePlace(win) {
    let kept = null;
    try {
      const key = PLACE + win.location.pathname;
      kept = win.sessionStorage.getItem(key);
      win.sessionStorage.removeItem(key);
    } catch {
      return;
    }
    if (kept === null) return;
    const [x, y] = kept.split(",").map(Number);
    if (Number.isFinite(x) && Number.isFinite(y)) win.scrollTo(x ?? 0, y ?? 0);
  }
  var current = typeof document === "undefined" ? null : document.currentScript;
  if (current instanceof HTMLScriptElement && current.dataset["stamp"] !== void 0) {
    const stamp = current.dataset["stamp"];
    if (document.readyState === "complete") restorePlace(window);
    else window.addEventListener("load", () => restorePlace(window), { once: true });
    watch(window, stamp);
  }
})();
