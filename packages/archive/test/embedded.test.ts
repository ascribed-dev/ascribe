// The Rust crate embeds the archive's scripts; its copies must be what
// `pnpm --filter @ascribed/archive embed` writes from the sources.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { bundle, images, reload, scripts, search } from "../embed.js";

describe("the scripts the crate embeds", () => {
  it.each(scripts.map((s) => [s.target.split("/").pop(), s] as const))(
    "%s is current",
    async (_, script) => {
      const js = await bundle(script);
      const stale = "is out of date: run `pnpm --filter @ascribed/archive embed`";
      expect(readFileSync(script.target, "utf8") === js, `${script.target} ${stale}`).toBe(true);
    },
  );

  it("search makes no network request and stores nothing", async () => {
    const js = await bundle(search);
    expect(js).not.toMatch(/\bfetch\(|XMLHttpRequest|WebSocket|sendBeacon|EventSource/);
    expect(js).not.toMatch(/localStorage|sessionStorage|indexedDB|document\.cookie/);
  });

  it("reload fetches only its stamp, and keeps only the page's place", async () => {
    const js = await bundle(reload);
    expect(js.match(/\bfetch\(/g)).toHaveLength(1);
    expect(js).not.toMatch(/XMLHttpRequest|WebSocket|sendBeacon|EventSource/);
    expect(js).not.toMatch(/localStorage|indexedDB|document\.cookie/);
  });

  it("images makes no network request and stores nothing", async () => {
    const js = await bundle(images);
    expect(js).not.toMatch(/\bfetch\(|XMLHttpRequest|WebSocket|sendBeacon|EventSource/);
    expect(js).not.toMatch(/localStorage|sessionStorage|indexedDB|document\.cookie/);
  });
});
