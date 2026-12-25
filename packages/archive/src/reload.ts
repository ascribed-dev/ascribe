// The reload of `ascribe preview`'s pages. The preview writes this script,
// bundled, as its folder's `reload.js`, and a `<script>` for it in the head
// of each page, with `data-stamp` saying where the folder's stamp is: a file
// each render writes, which changes when the pages do. The script fetches
// the stamp about twice a second, and when it changes, reloads the page at
// the place it was read. `ascribe versions export`'s pages don't load it.

/** How long between two fetches of the stamp, in milliseconds. */
export const POLL = 500;

/** Where a page about to be reloaded keeps its place, by its path, for the page it reloads as. */
export const PLACE = "ascribe-preview-place:";

/** What fetches the stamp's text, or `null` when there's none to read. */
export type Fetch = (stamp: string) => Promise<string | null>;

/** The stamp's text, fetched past any cache; `null` when it can't be read, as while the preview is stopped. */
const fetchStamp: Fetch = async (stamp) => {
  try {
    const response = await fetch(stamp, { cache: "no-store" });
    return response.ok ? await response.text() : null;
  } catch {
    return null;
  }
};

/**
 * Watches the stamp at `stamp` from `win`'s page: the first text read is the
 * page's own, and the first different one reloads it, after keeping its place.
 * Returns what stops the watch.
 */
export function watch(win: Window, stamp: string, read: Fetch = fetchStamp): () => void {
  let seen: string | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let stopped = false;
  const check = async (): Promise<void> => {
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

/** Keeps where `win`'s page is scrolled to, for the page it reloads as. */
export function keepPlace(win: Window): void {
  try {
    win.sessionStorage.setItem(PLACE + win.location.pathname, `${win.scrollX},${win.scrollY}`);
  } catch {
    // Storage can be off; the browser's own restoring is left.
  }
}

/** Scrolls `win`'s page back to where it was kept before a reload, once, and forgets it. */
export function restorePlace(win: Window): void {
  let kept: string | null = null;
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

const current = typeof document === "undefined" ? null : document.currentScript;
if (current instanceof HTMLScriptElement && current.dataset["stamp"] !== undefined) {
  const stamp = current.dataset["stamp"];
  // Once the page is laid out, so the place is where it was.
  if (document.readyState === "complete") restorePlace(window);
  else window.addEventListener("load", () => restorePlace(window), { once: true });
  watch(window, stamp);
}
