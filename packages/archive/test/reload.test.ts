// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PLACE, POLL, keepPlace, restorePlace, watch, type Fetch } from "../src/reload.js";

/** A window whose reload is counted, and whose scroll is recorded. */
function page(): { win: Window; reloads: () => number; scrolled: [number, number][] } {
  let reloads = 0;
  const scrolled: [number, number][] = [];
  const win = {
    location: {
      pathname: "/guide/install.html",
      reload: () => {
        reloads++;
      },
    },
    sessionStorage: window.sessionStorage,
    scrollX: 0,
    scrollY: 640,
    scrollTo: (x: number, y: number) => void scrolled.push([x, y]),
  } as unknown as Window;
  return { win, reloads: () => reloads, scrolled };
}

/** A stamp that reads each of `texts` in turn, then the last again. */
function stamps(...texts: (string | null)[]): Fetch {
  let at = 0;
  return async () => texts[Math.min(at++, texts.length - 1)] ?? null;
}

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  vi.useRealTimers();
  window.sessionStorage.clear();
});

describe("watching the stamp", () => {
  it("leaves the page while the stamp stays as it was", async () => {
    const { win, reloads } = page();
    const stop = watch(win, "../reload-stamp.txt", stamps("a"));
    await vi.advanceTimersByTimeAsync(POLL * 4);
    expect(reloads()).toBe(0);
    stop();
  });

  it("reloads the page, keeping its place, once the stamp changes", async () => {
    const { win, reloads } = page();
    const stop = watch(win, "../reload-stamp.txt", stamps("a", "a", "b"));
    await vi.advanceTimersByTimeAsync(POLL * 4);
    expect(reloads()).toBe(1);
    expect(window.sessionStorage.getItem(`${PLACE}/guide/install.html`)).toBe("0,640");
    stop();
  });

  it("goes on through a stamp it can't read, as while the preview restarts", async () => {
    const { win, reloads } = page();
    const stop = watch(win, "reload-stamp.txt", stamps(null, "a", null, "a", "b"));
    await vi.advanceTimersByTimeAsync(POLL * 6);
    expect(reloads()).toBe(1);
    stop();
  });

  it("fetches the stamp about twice a second", async () => {
    const read = vi.fn(stamps("a"));
    const stop = watch(page().win, "reload-stamp.txt", read);
    await vi.advanceTimersByTimeAsync(1000);
    expect(read.mock.calls.length).toBeGreaterThanOrEqual(2);
    expect(read.mock.calls.length).toBeLessThanOrEqual(3);
    expect(read).toHaveBeenCalledWith("reload-stamp.txt");
    stop();
  });
});

describe("the place on the page", () => {
  it("is scrolled back to after the reload, once", () => {
    const { win, scrolled } = page();
    keepPlace(win);
    restorePlace(win);
    restorePlace(win);
    expect(scrolled).toEqual([[0, 640]]);
  });

  it("isn't another page's", () => {
    const first = page();
    keepPlace(first.win);
    const other = page();
    (other.win.location as { pathname: string }).pathname = "/index.html";
    restorePlace(other.win);
    expect(other.scrolled).toEqual([]);
  });
});
