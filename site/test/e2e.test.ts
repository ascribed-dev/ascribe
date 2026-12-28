// The built site in Chromium: the landing page, the changelog and its entries, the head, the
// header and the footer, each page's social card, variants, availability, code
// titles, wide tables, a docs page's lead, copy buttons, links between pages, search, the
// edit link, the 404 page, the narrow layout, the landing page's call to action, tools,
// mark, demonstration, pillars and their links, audiences, marks, phone width, and reading
// without a script, Why Ascribe, with its screenshots, and Credits; the notes' split bar,
// and the hero's mark in motion, still for a reader who asks.
import { afterAll, beforeAll, expect, test } from "vitest";
import type { Browser, Page } from "playwright-core";
import { readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import {
  launchChromium,
  outputDir,
  publishedPages,
  requireBuild,
  serve,
  siteAddress,
  siteDir,
} from "./built.ts";

let server: Awaited<ReturnType<typeof serve>>;
let browser: Browser;

beforeAll(async () => {
  requireBuild();
  server = await serve();
  browser = await launchChromium();
});

afterAll(async () => {
  await browser?.close();
  await server?.close();
});

/** `#rrggbb` as getComputedStyle writes it. */
function rgb(hex: string): string {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  return `rgb(${r}, ${g}, ${b})`;
}

async function open(path: string, width = 1280): Promise<Page> {
  const page = await browser.newPage({ viewport: { width, height: 900 } });
  await page.goto(server.url + path);
  return page;
}

test("the head names the icons, the social card, and a theme color per scheme", async () => {
  const page = await open("/docs/getting-started/");
  const icons = await page
    .locator('link[rel="icon"], link[rel="apple-touch-icon"]')
    .evaluateAll((links) => links.map((link) => (link as HTMLLinkElement).href));
  expect(icons.map((href) => new URL(href).pathname)).toEqual([
    "/favicon.ico",
    "/favicon.svg",
    "/apple-touch-icon.png",
  ]);
  for (const href of icons) {
    const response = await page.request.get(href);
    expect(response.status(), href).toBe(200);
  }

  // A shared link's card is an absolute address on the site; it's served here.
  const card = await page.locator('meta[property="og:image"]').getAttribute("content");
  expect(card).toBe(`${await siteAddress()}/social-card.png`);
  const served = await page.request.get(`${server.url}${new URL(card ?? "").pathname}`);
  expect(served.status()).toBe(200);
  expect(served.headers()["content-type"]).toBe("image/png");
  expect(await page.locator('meta[name="twitter:card"]').getAttribute("content")).toBe(
    "summary_large_image",
  );

  const themes = await page
    .locator('meta[name="theme-color"]')
    .evaluateAll((metas) =>
      metas.map((meta) => [meta.getAttribute("media"), meta.getAttribute("content")]),
    );
  expect(themes.map(([media]) => media)).toEqual([
    "(prefers-color-scheme: light)",
    "(prefers-color-scheme: dark)",
  ]);
  // Each is the page's background in its scheme.
  for (const [media, color] of themes) {
    const scheme = media?.includes("dark") ? "dark" : "light";
    await page.emulateMedia({ colorScheme: scheme });
    const background = await page.evaluate(() => getComputedStyle(document.body).backgroundColor);
    expect(background, scheme).toBe(rgb(color ?? ""));
  }
  await page.close();
});

test("a screenshot shows the reader's scheme, optimized by Astro, with text that says what it shows", async () => {
  for (const scheme of ["light", "dark"] as const) {
    const page = await open("/why/");
    await page.emulateMedia({ colorScheme: scheme });
    const shown = page.locator("claim-example img[scheme]:visible");
    await expect(shown.count()).resolves.toBe(2);
    for (const image of await shown.all()) {
      await image.scrollIntoViewIfNeeded();
      expect(await image.getAttribute("scheme")).toBe(scheme);
      expect(await image.getAttribute("src")).toMatch(/^\/_astro\/.+\.webp$/);
      expect((await image.getAttribute("alt"))?.length).toBeGreaterThan(40);
      await expect
        .poll(() => image.evaluate((img) => (img as HTMLImageElement).naturalWidth))
        .toBeGreaterThan(0);
    }
    await page.close();
  }
});

test("each page outside the docs names its own social card, which is served", async () => {
  // Generated into public/cards/ by ../design: one per page of home/, by its
  // entry id, and the changelog's.
  const cards = readdirSync(path.join(siteDir, "public", "cards")).map((f) => f.slice(0, -4));
  expect(cards.sort()).toEqual(["changelog", "credits", "index", "why"]);
  for (const name of cards) {
    const page = await open(name === "index" ? "/" : `/${name}/`);
    const card = await page.locator('meta[property="og:image"]').getAttribute("content");
    expect(card, name).toBe(`${await siteAddress()}/cards/${name}.png`);
    const served = await page.request.get(`${server.url}${new URL(card ?? "").pathname}`);
    expect(served.status(), name).toBe(200);
    expect(served.headers()["content-type"]).toBe("image/png");
    const alt = await page.locator('meta[property="og:image:alt"]').getAttribute("content");
    const heading = await page.locator("h1").textContent();
    expect(alt, name).toBe(`Ascribe: ${heading?.trim()}`);
    await page.close();
  }
});

test("the header's mark links home and is named, and Docs links to the docs", async () => {
  const page = await open("/docs/astro/");
  const home = page.getByRole("link", { name: "Ascribe", exact: true });
  expect(await home.getAttribute("href")).toBe("/");
  expect(await home.getByRole("img", { name: "Ascribe" }).isVisible()).toBe(true);
  const docs = page.getByRole("link", { name: "Docs", exact: true });
  expect(await docs.getAttribute("href")).toBe("/docs/");
  expect(await docs.getAttribute("aria-current")).toBe("true");
  await page.close();
});

test("the landing page is at the root, with one heading in its hero and no docs furniture", async () => {
  const page = await open("/");
  expect(await page.title()).toBe("Ascribe");
  expect(await page.locator("hero-banner").count()).toBe(1);
  const heading = page.locator("h1");
  expect(await heading.count()).toBe(1);
  expect(await page.locator("hero-banner h1").isVisible()).toBe(true);
  // The hero is drawn by the stylesheet: its heading takes the hero's size.
  const size = await heading.evaluate((el) => parseFloat(getComputedStyle(el).fontSize));
  expect(size).toBeGreaterThan(36);
  for (const docsOnly of ["#sidebar", ".search-button", ".menu-button", ".toc"]) {
    expect(await page.locator(docsOnly).count(), docsOnly).toBe(0);
  }
  expect(
    await page.getByRole("link", { name: "Docs", exact: true }).getAttribute("aria-current"),
  ).toBeNull();
  await page.close();
});

test("the hero's call to action, the install command and getting started, is above the fold", async () => {
  for (const [width, height] of [
    [1280, 800],
    [375, 667],
  ] as const) {
    const page = await browser.newPage({ viewport: { width, height } });
    await page.goto(server.url + "/");
    const action = page.locator("hero-banner call-to-action");
    // The command is getting started's; scripts/docs-site/facts.test.ts holds it there.
    expect(await action.locator("pre").textContent()).toBe("npm install --save-dev @ascribed/cli");
    const link = action.getByRole("link", { name: "Read getting started" });
    for (const shown of [action.locator("pre"), link]) {
      const box = await shown.boundingBox();
      if (box === null) throw new Error("not drawn");
      expect(box.y + box.height, `${width}: above the fold`).toBeLessThanOrEqual(height);
      expect(box.x + box.width, `${width}: inside the page`).toBeLessThanOrEqual(width);
    }
    // Drawn as a button: the accent behind the label.
    const background = await link.evaluate((el) => getComputedStyle(el).backgroundColor);
    expect(background).not.toBe("rgba(0, 0, 0, 0)");
    await page.close();
  }
});

test("the hero names the tools, each leading to the first pillar", async () => {
  const page = await open("/");
  const tools = page.locator("hero-banner tool-list a");
  expect(await tools.allTextContents()).toEqual([
    "Reusable content",
    "Variants",
    "Versions",
    "Page types",
    "Templates",
  ]);
  for (const href of await tools.evaluateAll((links) => links.map((a) => a.getAttribute("href")))) {
    expect(href).toBe("/#tools");
  }
  expect(await page.locator("h2#tools").textContent()).toBe("The tools of a docs team");
  await page.close();
});

test("the hero's mark is beside the headline on a wide screen, in the reader's scheme, and gone on a phone", async () => {
  for (const scheme of ["light", "dark"] as const) {
    const page = await open("/");
    await page.emulateMedia({ colorScheme: scheme });
    const shown = page.locator("hero-banner img[scheme]:visible");
    expect(await shown.count()).toBe(1);
    expect(await shown.getAttribute("scheme")).toBe(scheme);
    expect(await shown.getAttribute("src")).toMatch(/\/hero-mark-\w+\.[\w-]+\.svg$/);
    const [heading, mark] = [
      await page.locator("hero-banner h1").boundingBox(),
      await shown.boundingBox(),
    ];
    if (heading === null || mark === null) throw new Error("not drawn");
    expect(mark.x).toBeGreaterThan(heading.x + heading.width);
    // At its own size, so each cell is whole pixels on the page's grid.
    expect(mark.width).toBe(await shown.evaluate((img: HTMLImageElement) => img.naturalWidth));
    await page.close();
  }
  const phone = await open("/", 390);
  expect(await phone.locator("hero-banner img[scheme]:visible").count()).toBe(0);
  await phone.close();
});

test("the landing page's link to getting started opens it under /docs/", async () => {
  const page = await open("/");
  const link = page.locator("hero-banner").getByRole("link", { name: "Read getting started" });
  // The permalink's address on the site the build was for.
  const href = new URL((await link.getAttribute("href")) ?? "");
  expect(href.origin).toBe(await siteAddress());
  expect(href.pathname).toBe("/go/getting-started/");
  await page.goto(server.url + href.pathname);
  await page.waitForURL(`${server.url}/docs/getting-started/`);
  expect(await page.locator("h1").textContent()).toBe("Getting started");
  await page.close();
});

/** The story's three loud pillars, by their headings' ids, in the page's order. */
const PILLARS = [
  ["tools", "The tools of a docs team"],
  ["checks", "Checked like code"],
  ["for-agents", "Built for AI agents, writing and reading"],
] as const;

test("each pillar has its heading with the split bar, and its proofs beside their examples", async () => {
  for (const [width, beside] of [
    [1280, true],
    [390, false],
  ] as const) {
    const page = await open("/", width);
    const headings = page.locator("article > h2:has(+ story-pillar)");
    expect(await headings.evaluateAll((hs) => hs.map((h) => [h.id, h.textContent]))).toEqual(
      PILLARS.map(([id, text]) => [id, text]),
    );
    for (const [id] of PILLARS) {
      // The split bar, the site's own, before the heading.
      const bar = await page
        .locator(`h2#${id}`)
        .evaluate((h) => getComputedStyle(h, "::before").backgroundImage);
      expect(bar, id).toContain("linear-gradient");
    }
    // Each proof is under a pillar's heading, and its example follows it.
    const proofs = page.locator("article > pillar-proof");
    const under = await proofs.evaluateAll((els) =>
      els.map((el) => {
        let at = el.previousElementSibling;
        while (at !== null && at.localName !== "h2") at = at.previousElementSibling;
        return [at?.id, el.nextElementSibling?.localName];
      }),
    );
    expect(new Set(under.map(([id]) => id))).toEqual(new Set(PILLARS.map(([id]) => id)));
    expect(under.every(([, next]) => next === "proof-example")).toBe(true);
    for (const proof of await proofs.all()) {
      const example = proof.locator("xpath=following-sibling::*[1]");
      const [left, right] = [await proof.boundingBox(), await example.boundingBox()];
      if (left === null || right === null) throw new Error("not drawn");
      expect(right.x >= left.x + left.width, `${width}: beside`).toBe(beside);
      expect(right.y >= left.y + left.height, `${width}: under`).toBe(!beside);
    }
    await page.close();
  }
});

test("every link in the pillars is a permalink that lands on its page", async () => {
  const page = await open("/");
  const site = await siteAddress();
  const hrefs = await page
    // Not the link the element library puts around a screenshot that opens larger
    // (a.ascribe-enlarge), which leads to the picture's own file.
    .locator("article > :is(pillar-proof, proof-example) a:not(.ascribe-enlarge)")
    .evaluateAll((links) => links.map((a) => a.getAttribute("href") ?? ""));
  expect(hrefs.length).toBeGreaterThan(15);
  const names = new Set<string>();
  for (const href of hrefs) {
    // Into the docs by permalink, which test/projects.test.ts verifies by name.
    expect(href, href).toMatch(new RegExp(`^${site}/go/[\\w-]+/$`));
    names.add(new URL(href).pathname);
  }
  for (const name of names) {
    const response = await page.goto(server.url + name);
    expect(response?.status(), name).toBe(200);
    await page.waitForURL((url) => url.pathname.startsWith("/docs/"));
    const landed = new URL(page.url());
    expect(await page.locator("h1").count(), `${name}: ${landed.pathname}`).toBe(1);
    expect(await page.title(), name).not.toContain("not found");
    if (landed.hash !== "") {
      expect(await page.locator(landed.hash).count(), `${name}: ${landed.hash}`).toBe(1);
    }
  }
  await page.close();
});

test("the audiences each say what leads for them and link to where they start", async () => {
  const page = await open("/");
  const entries = page.locator("audience-list > audience-entry");
  expect(await entries.locator("h3").allTextContents()).toEqual(["Engineers", "Writers", "Agents"]);
  const site = await siteAddress();
  const starts: string[] = [];
  for (const entry of await entries.all()) {
    // What leads: a link to a pillar on this page.
    const leads = entry.locator("h3 + p a");
    const target = (await leads.getAttribute("href")) ?? "";
    expect(target).toMatch(/^\/#/);
    expect(await page.locator(`h2${target.slice(1)}`).count(), target).toBe(1);
    // Where they start: the last link, into the docs.
    starts.push((await entry.locator("p:last-child a").getAttribute("href")) ?? "");
  }
  expect(starts).toEqual(
    ["for-engineers", "for-writers", "for-agent-builders"].map((name) => `${site}/go/${name}/`),
  );
  // Side by side on a wide screen.
  const tops = await entries.evaluateAll((els) => els.map((el) => el.getBoundingClientRect().top));
  expect(new Set(tops).size).toBe(1);
  await page.close();
});

test("the footer links to Credits, the changelog, the license, the repository, and Bryo Studio, on every kind of page", async () => {
  for (const path of ["/", "/docs/astro/", "/changelog/", "/no/such/page/"]) {
    const page = await open(path);
    const footer = page.locator("footer.site-footer");
    expect(await footer.count(), path).toBe(1);
    const links = footer.getByRole("link");
    expect(await links.allTextContents(), path).toEqual([
      "Credits",
      "Changelog",
      "License",
      "Repository",
      "Bryo Studio",
    ]);
    expect(await footer.getByRole("link", { name: "Bryo Studio" }).getAttribute("href")).toBe(
      "https://bryostudio.com",
    );
    expect(await footer.getByRole("link", { name: "Credits" }).getAttribute("href")).toBe(
      "/credits/",
    );
    expect(await footer.getByRole("link", { name: "Changelog" }).getAttribute("href")).toBe(
      "/changelog/",
    );
    expect(await footer.getByRole("link", { name: "License" }).getAttribute("href")).toBe(
      "https://github.com/ascribed-dev/ascribe/blob/main/LICENSE",
    );
    expect(await footer.getByRole("link", { name: "Repository" }).getAttribute("href")).toBe(
      "https://github.com/ascribed-dev/ascribe",
    );
    // The header keeps the site's main pages, and the changelog isn't one.
    expect(await page.locator("header").getByRole("link", { name: "Changelog" }).count()).toBe(0);
    await page.close();
  }
});

test("the footer's Changelog opens the changelog, in the frame of the site's own pages", async () => {
  const page = await open("/");
  const link = page
    .locator("footer.site-footer")
    .getByRole("link", { name: "Changelog", exact: true });
  expect(await link.getAttribute("href")).toBe("/changelog/");
  await link.click();
  await page.waitForURL(`${server.url}/changelog/`);
  expect(await page.title()).toBe("Changelog · Ascribe");
  expect(await link.getAttribute("aria-current")).toBe("page");
  expect(await page.locator("h1").textContent()).toBe("Changelog");
  for (const docsOnly of ["#sidebar", ".search-button", ".menu-button", ".toc"]) {
    expect(await page.locator(docsOnly).count(), docsOnly).toBe(0);
  }
  // The unreleased section says so, when there is one: just after a release,
  // with nothing unreleased, there's none, empty. Each release has its
  // version's anchor.
  const unreleased = page.locator(".release:has(#unreleased)");
  if ((await unreleased.count()) > 0) {
    expect(await page.locator("#unreleased + .unreleased-note").isVisible()).toBe(true);
    expect(await unreleased.locator(".entry").count()).toBeGreaterThan(0);
  }
  expect(await page.locator("h2[id^='v0.']").count()).toBeGreaterThan(1);
  // A link to a docs page's source opens the page, once its entry is open.
  await page.getByRole("button", { name: "Expand all" }).click();
  await page.locator("article a[href^='/docs/']").first().click();
  await page.waitForURL(new RegExp(`^${server.url}/docs/.+`));
  expect(await page.locator("h1").count()).toBe(1);
  await page.close();
});

test("the changelog's entries open one at a time or all at once, and can be only behavior changes", async () => {
  const page = await open("/changelog/");
  const entries = page.locator(".entry > details");
  const first = entries.first();
  expect(await entries.count()).toBeGreaterThan(50);
  // Each entry shows what it says first, and the rest when it's opened.
  expect(await first.evaluate((details) => (details as HTMLDetailsElement).open)).toBe(false);
  expect(await first.locator(".entry-body").isVisible()).toBe(false);
  await first.locator("summary").click();
  expect(await first.locator(".entry-body").isVisible()).toBe(true);
  await page.getByRole("button", { name: "Collapse all" }).click();
  expect(await page.locator(".entry > details[open]").count()).toBe(0);
  await page.getByRole("button", { name: "Expand all" }).click();
  expect(await page.locator(".entry > details:not([open])").count()).toBe(0);

  // Each area's heading counts its entries. Just after a release the
  // unreleased section has none, so this is the newest release that has some.
  const area = page.locator(".release:has(.area)").first().locator(".area").first();
  const count = Number(await area.locator("h3 .count").textContent());
  expect(await area.locator(".entry").count()).toBe(count);

  // Behavior changes only hides the rest, and the areas with none.
  const filter = page.getByRole("button", { name: "Behavior changes only" });
  await filter.click();
  expect(await filter.getAttribute("aria-pressed")).toBe("true");
  const shown = await page
    .locator(".entry")
    .evaluateAll((all) =>
      all
        .filter((entry) => (entry as HTMLElement).offsetParent !== null)
        .map((entry) => entry.className),
    );
  expect(shown.length).toBeGreaterThan(0);
  expect(shown.every((name) => name.includes("behavior"))).toBe(true);
  expect(await page.locator(".badge").first().isVisible()).toBe(true);
  await filter.click();
  expect(await page.locator(".entry:not(.behavior)").first().isVisible()).toBe(true);

  // The contents beside the page lead to each release and the newest ones' areas.
  const contents = page.locator(".contents");
  expect(await contents.locator("summary").isVisible()).toBe(false);
  await contents
    .getByRole("link")
    .filter({ hasText: /^Fixes/ })
    .first()
    .click();
  await page.waitForURL(/#(unreleased|v\d+\.\d+\.\d+)-fixes$/);
  expect(await contents.getByRole("link", { name: /^0\.1\.0/ }).isVisible()).toBe(true);
  await page.close();
});

test("at phone width, the changelog's contents are above it, behind a button", async () => {
  const page = await open("/changelog/", 390);
  const contents = page.locator(".contents");
  const box = await contents.boundingBox();
  const release = await page.locator(".release").first().boundingBox();
  expect(box && release && box.y < release.y).toBe(true);
  expect(await contents.getByRole("link").first().isVisible()).toBe(false);
  await contents.locator("summary").click();
  expect(await contents.getByRole("link").first().isVisible()).toBe(true);
  await page.close();
});

test("a variant group is a switcher, and the reader's choice holds on the next page", async () => {
  const page = await open("/docs/getting-started/");
  const tabs = page.locator("ascribe-tabs").first();
  await expect.poll(() => tabs.getByRole("tab").allTextContents()).toEqual(["npm", "pnpm"]);
  expect(await tabs.getByText("npm install --save-dev @ascribed/cli").isVisible()).toBe(true);
  expect(await tabs.getByText("pnpm add --save-dev @ascribed/cli").isVisible()).toBe(false);

  await tabs.getByRole("tab", { name: "pnpm" }).click();
  expect(await tabs.getByText("pnpm add --save-dev @ascribed/cli").isVisible()).toBe(true);

  await page.goto(`${server.url}/docs/astro/`);
  const next = page.locator("ascribe-tabs").first();
  await expect
    .poll(() => next.getByRole("tab", { name: "pnpm" }).getAttribute("aria-selected"))
    .toBe("true");
  expect(await next.getByText("pnpm add @ascribed/astro").isVisible()).toBe(true);
  await page.close();
});

test("a page or section marked with an availability shows its badge", async (ctx) => {
  // Before 1.0 the docs mark only what no release has yet, and a release
  // removes those marks (decision #973), so the page is whichever has one
  // now: one marked as a whole if there is one, for the layout's badge.
  // Just after a release, none is marked, and there's nothing to show.
  const marked = await markedPage();
  if (marked === undefined) {
    ctx.skip();
    return;
  }
  const page = await open(marked.address);
  const badge = page
    .locator(
      `ascribe-availability[scope${marked.whole ? '="page"' : ""}] ascribe-availability-target`,
    )
    .first();
  expect(await badge.getAttribute("target")).toBe("ascribe");
  expect(await badge.isVisible()).toBe(true);
  // The element library's stylesheet draws it as a badge.
  const radius = await badge.evaluate((el) => getComputedStyle(el).borderTopLeftRadius);
  expect(radius).not.toBe("0px");
  await page.close();
});

/**
 * A page of the site output marked with an availability, as its address:
 * one marked as a whole, by its frontmatter's `available`, before one with a
 * marked section or block. Undefined when none is.
 */
async function markedPage(): Promise<{ address: string; whole: boolean } | undefined> {
  let section: string | undefined;
  for (const file of await publishedPages()) {
    const text = readFileSync(path.join(outputDir, file), "utf8");
    const frontmatter = text.startsWith("---\n") ? text.slice(0, text.indexOf("\n---", 4)) : "";
    const address = `/docs/${file.replace(/(^|\/)index\.md$/, "$1").replace(/\.md$/, "/")}`;
    if (/^available:/m.test(frontmatter)) return { address, whole: true };
    // The element opens a line; a page that names it in a code span isn't marked.
    if (section === undefined && /^<ascribe-availability[\s>]/m.test(text)) section = address;
  }
  return section === undefined ? undefined : { address: section, whole: false };
}

test("notes and steps render as elements", async () => {
  const install = await open("/docs/install/");
  expect(await install.locator('ascribe-note[type="tip"]').isVisible()).toBe(true);
  await install.close();
  const page = await open("/docs/getting-started/");
  expect(await page.locator("ascribe-steps ol > li").count()).toBe(3);
  await page.close();
});

/** The element library's note types (packages/elements/CONTRACT.md, §1). */
const NOTE_TYPES = ["note", "tip", "important", "warning", "caution"] as const;

test("every type of note has the gutter's split bar, in its own color, in both schemes", async () => {
  for (const scheme of ["light", "dark"] as const) {
    const page = await open("/docs/install/");
    await page.emulateMedia({ colorScheme: scheme });
    // A note of each type, beside the page's tip, as the library draws it.
    const bars = await page.locator('ascribe-note[type="tip"]').evaluate((tip, types) => {
      return types.map((type) => {
        const note = tip.cloneNode(true) as HTMLElement;
        note.setAttribute("type", type);
        tip.after(note);
        const style = getComputedStyle(note);
        return {
          type,
          label: getComputedStyle(note, "::before").color,
          width: style.borderLeftWidth,
          border: style.borderLeftColor,
          radius: style.borderTopLeftRadius,
          layers: style.backgroundImage,
          clips: style.backgroundClip,
        };
      });
    }, NOTE_TYPES);
    for (const bar of bars) {
      const where = `${scheme} ${bar.type}`;
      // The library's border keeps the note's size, and the marks are drawn under it.
      expect(bar.width, where).toBe("4px");
      expect(bar.border, where).toBe("rgba(0, 0, 0, 0)");
      expect(bar.radius, where).toBe("0px");
      expect(bar.clips, where).toBe("padding-box, border-box");
      // Two marks in the note's color, its label's, and the page between them.
      const marks = bar.layers.split("linear-gradient(")[2] ?? "";
      const colors = marks.match(/rgba?\([^)]*\)/g) ?? [];
      const runs = colors.filter((c, i) => c !== colors[i - 1]);
      expect(runs, `${where}: ${bar.layers}`).toEqual([bar.label, "rgba(0, 0, 0, 0)", bar.label]);
    }
    expect(new Set(bars.map((b) => b.label)).size).toBe(NOTE_TYPES.length);
    await page.close();
  }
});

test("the hero's mark is the mark in motion, generated, which holds still for a reader who asks", async () => {
  const page = await open("/");
  const src = await page.locator("hero-banner img[scheme=light]").getAttribute("src");
  const svg = await (await fetch(server.url + src)).text();
  expect(svg).toContain("@keyframes cursor");
  expect(svg).toContain("@media (prefers-reduced-motion:reduce){.cursor,.marks{animation:none}}");
  // The image's own document follows the preference: still, in the changed
  // state, with no cursor.
  for (const [reducedMotion, cursor, marks] of [
    ["no-preference", "cursor", "marks"],
    ["reduce", "none", "none"],
  ] as const) {
    await page.emulateMedia({ reducedMotion });
    await page.goto(server.url + src);
    const animations = await page.evaluate(() =>
      [".cursor", ".marks"].map((selector) => {
        const el = document.querySelector(selector);
        return el === null ? "missing" : getComputedStyle(el).animationName;
      }),
    );
    expect(animations, reducedMotion).toEqual([cursor, marks]);
    if (reducedMotion === "reduce") {
      expect(await page.locator(".cursor").evaluate((el) => getComputedStyle(el).opacity)).toBe(
        "0",
      );
    }
  }
  await page.close();
});

test("with reduced motion set in Chromium, the hero's mark on the page doesn't move", async () => {
  // An image's own document takes the browser's setting, not a page's
  // emulation, so this browser is started with the setting.
  const still = await launchChromium(["--force-prefers-reduced-motion"]);
  const page = await still.newPage({ viewport: { width: 1280, height: 900 } });
  await page.goto(server.url + "/");
  const mark = page.locator("hero-banner img[scheme]:visible");
  await mark.evaluate((img: HTMLImageElement) => img.decode());
  const first = await mark.screenshot();
  // Long enough for the cursor to have blinked and stepped, were it moving.
  await page.waitForTimeout(2000);
  expect((await mark.screenshot()).equals(first)).toBe(true);
  await still.close();
});

test("a code example taken from a file shows its title", async () => {
  const page = await open("/docs/astro/");
  const figure = page.locator("figure.code-title", { hasText: "export default defineConfig" });
  await expect.poll(() => figure.locator("figcaption").textContent()).toBe("astro.config.mjs");
  await page.close();
});

test("a table wider than the page takes focus and scrolls with the keyboard, and one that fits doesn't", async () => {
  const page = await open("/docs/contracts/assets/");
  const tables = page.locator(".page table");
  await expect.poll(() => tables.count()).toBeGreaterThan(1);
  const wide = tables.filter({ has: page.locator("xpath=self::*[@tabindex='0']") });
  await expect.poll(() => wide.count()).toBeGreaterThan(0);
  // Each table takes focus exactly when it scrolls.
  const states = await tables.evaluateAll((all) =>
    all.map((table) => [table.scrollWidth > table.clientWidth, table.getAttribute("tabindex")]),
  );
  for (const [scrolls, tabindex] of states) expect(tabindex).toBe(scrolls ? "0" : null);
  const table = wide.first();
  await table.focus();
  await page.keyboard.press("ArrowRight");
  await expect.poll(() => table.evaluate((element) => element.scrollLeft)).toBeGreaterThan(0);
  await page.close();
});

test("a docs page's lead shows its code and curls its quotes, as the body does", async () => {
  const page = await open("/docs/openapi/");
  const lead = page.locator(".page .description");
  expect(await lead.locator("code").allTextContents()).toEqual(["ascribe.toml", "operationId"]);
  expect(await lead.textContent()).toContain("the operation’s address");
  await page.close();
});

test("a code block's copy button copies its code, and says so", async () => {
  const page = await open("/docs/getting-started/");
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  const clipboard = () => page.evaluate(() => navigator.clipboard.readText());
  // In a tab: the shown tab's block.
  const tabs = page.locator("ascribe-tabs").first();
  await tabs.getByRole("tab", { name: "pnpm" }).click();
  const tab = tabs.locator("ascribe-tab:not([hidden])");
  await tab.getByRole("button", { name: "Copy" }).click();
  await expect.poll(clipboard).toMatch(/^pnpm add --save-dev @ascribed\/cli\n/);
  expect(await clipboard()).toBe((await tab.locator("pre code").textContent())?.trimEnd());
  await expect.poll(() => page.getByRole("status").textContent()).toBe("Copied");
  // The button is beside the code, not in it.
  expect(await tab.locator("pre").textContent()).not.toContain("Copy");
  await page.close();

  // A block with a title copies its code, not its title.
  const titled = await open("/docs/astro/");
  await titled.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  const figure = titled.locator("figure.code-title", { hasText: "export default defineConfig" });
  await figure.getByRole("button", { name: "Copy" }).click();
  const copied = await titled.evaluate(() => navigator.clipboard.readText());
  expect(copied).toContain("export default defineConfig");
  expect(copied).not.toContain("astro.config.mjs");
  expect(copied.endsWith("\n")).toBe(false);
  await titled.close();
});

test("a link between pages lands on the page, and a glossary link on its heading", async () => {
  const page = await open("/docs/getting-started/");
  await page.locator('article a[href="/docs/astro/"]').first().click();
  await page.waitForURL(`${server.url}/docs/astro/`);
  expect(await page.locator("h1").textContent()).toBe("Publish a site with Astro");

  await page.goto(`${server.url}/docs/review/`);
  // A glossary link to a heading.
  const term = page.locator('article a[data-ascribe-term][href*="#"]').first();
  const href = await term.getAttribute("href");
  expect(href).toMatch(/#/);
  await term.click();
  const id = decodeURIComponent(new URL(page.url()).hash.slice(1));
  expect(await page.locator(`[id="${id}"]`).count()).toBe(1);
  await page.close();
});

test("the sidebar lists the pages and marks the current one", async () => {
  const page = await open("/docs/command/");
  const current = page.locator('#sidebar a[aria-current="page"]');
  expect(await current.textContent()).toContain("Command reference");
  expect(await page.locator("#sidebar a").count()).toBeGreaterThanOrEqual(13);
  await page.close();
});

// The sidebar is ../docs/ascribe.nav's order over the docs' pages, held to
// test/fixtures/sidebar.json part by part, group by group, and page by page.
// A page added, moved, or relabeled changes the fixture with it, which
// ../crates/ascribe-emit/tests/all/site_sidebar.rs rewrites:
// `ASCRIBE_BLESS=1 cargo test -p ascribe-emit --test all site_sidebar`.
test("the sidebar is the docs' navigation, entry by entry", async () => {
  const fixture = path.join(siteDir, "test", "fixtures", "sidebar.json");
  const parts = JSON.parse(readFileSync(fixture, "utf8")) as {
    label: string;
    href: string;
    groups: unknown[];
  }[];
  const page = await open("/docs/");
  for (const part of parts) {
    // Each part's link leads to its first page, where its groups are drawn.
    await page.goto(`${server.url}${part.href}`);
    const row = await page.evaluate(() =>
      [...document.querySelectorAll("#sidebar .parts a")].map((link) => ({
        label: link.textContent?.trim() ?? "",
        href: link.getAttribute("href") ?? "",
        current: link.getAttribute("aria-current") === "true",
      })),
    );
    expect(row).toEqual(
      parts.map((each) => ({ label: each.label, href: each.href, current: each === part })),
    );
    // Every group and folded list opened, so each page is read as a reader sees it.
    await page.evaluate(() => {
      for (const details of document.querySelectorAll<HTMLDetailsElement>("#sidebar details"))
        details.open = true;
    });
    const groups = await page.evaluate(() =>
      [...document.querySelectorAll("#sidebar details.group")].map((group) => ({
        label: group.querySelector(":scope > summary")?.textContent ?? "",
        pages: [...group.querySelectorAll("li")].map((li) => {
          const link = li.querySelector(":scope > a");
          return {
            href: link?.getAttribute("href") ?? "",
            label: link?.textContent?.trim() ?? "",
            ...(li.classList.contains("nested") ? { nested: true } : {}),
          };
        }),
      })),
    );
    expect(groups, part.label).toEqual(part.groups);
  }
  await page.close();
});

// The docs' parts (src/components/Sidebar.astro): a row of links above the
// groups, the current page's part marked, and only its groups drawn.
test("the sidebar shows the current page's part, and links to the others", async () => {
  const page = await open("/docs/astro/deploy/");
  const current = page.locator('#sidebar .parts a[aria-current="true"]');
  expect(await current.textContent()).toBe("Publish");
  expect(
    await page.locator("#sidebar details.group > summary", { hasText: /^Writing pages$/ }).count(),
  ).toBe(0);
  await page.locator("#sidebar .parts a", { hasText: /^Reference$/ }).click();
  await page.waitForURL(/\/docs\/command\/$/);
  expect(await page.locator('#sidebar .parts a[aria-current="true"]').textContent()).toBe(
    "Reference",
  );
  await page.close();
});

// Each group folds (src/components/Sidebar.astro): the build opens only the
// one holding the current page, and a nested section's pages stay folded
// under its own page until the current page is that page or among them.
test("the sidebar opens only the current page's group, and fits on one screen", async () => {
  const page = await open("/docs/checks/baseline/");
  const groups = page.locator("#sidebar details.group");
  const current = page.locator("#sidebar details.group[open]");
  expect(await current.count()).toBe(1);
  expect(await current.locator(":scope > summary").textContent()).toBe("Checks and reports");
  expect(await current.locator('a[aria-current="page"]').isVisible()).toBe(true);
  // Every group's row is on the first screen, the open one's pages included.
  const last = await groups.last().locator(":scope > summary").boundingBox();
  expect(last && last.y + last.height).toBeLessThanOrEqual(900);
  // Diagnostics' pages are folded, behind a count that names them.
  const diagnostics = current.locator("li.folds", {
    has: page.locator(':scope > a[href="/docs/checks/diagnostics/"]'),
  });
  const count = diagnostics.locator(":scope > details > summary");
  expect(await count.getAttribute("aria-label")).toMatch(/^\d+ pages in Diagnostics$/);
  const folded = diagnostics.locator("li").first();
  expect(await folded.isVisible()).toBe(false);
  await count.click();
  expect(await folded.isVisible()).toBe(true);
  await page.close();
});

test("a closed sidebar group opens on a click", async () => {
  const page = await open("/docs/checks/baseline/");
  const review = page.locator("#sidebar details.group", {
    has: page.locator(":scope > summary", { hasText: /^Review$/ }),
  });
  expect(await review.getAttribute("open")).toBeNull();
  const first = review.locator("a").first();
  expect(await first.isVisible()).toBe(false);
  await review.locator(":scope > summary").click();
  expect(await first.isVisible()).toBe(true);
  await page.close();
});

test("a nested section's pages are open when the current page is among them", async () => {
  const page = await open("/docs/checks/diagnostics/content-checks/");
  const current = page.locator('#sidebar a[aria-current="page"]');
  expect(await current.isVisible()).toBe(true);
  const folds = page.locator("#sidebar li.folds", {
    has: page.locator(':scope > a[href="/docs/checks/diagnostics/"]'),
  });
  expect(await folds.locator(":scope > details").getAttribute("open")).not.toBeNull();
  // On Diagnostics' own page too.
  await page.goto(`${server.url}/docs/checks/diagnostics/`);
  expect(await folds.locator(":scope > details").getAttribute("open")).not.toBeNull();
  // And not from a page beside it.
  await page.goto(`${server.url}/docs/checks/baseline/`);
  expect(await folds.locator(":scope > details").getAttribute("open")).toBeNull();
  await page.close();
});

test("the page comes before the sidebar in the HTML, and the sidebar is drawn on its left", async () => {
  const page = await open("/docs/command/");
  const follows = await page.evaluate(() => {
    const main = document.querySelector("main");
    const sidebar = document.getElementById("sidebar");
    return Boolean(
      main && sidebar && main.compareDocumentPosition(sidebar) & Node.DOCUMENT_POSITION_FOLLOWING,
    );
  });
  expect(follows).toBe(true);
  const main = await page.locator("main").boundingBox();
  const sidebar = await page.locator("#sidebar").boundingBox();
  expect(sidebar && main && sidebar.x + sidebar.width <= main.x).toBe(true);
  // The second skip link reaches it from the top of the page.
  await page.keyboard.press("Tab");
  await page.keyboard.press("Tab");
  await page.keyboard.press("Enter");
  expect(await page.evaluate(() => location.hash)).toBe("#sidebar");
  await page.close();
});

test("search finds a known word, with no network", async () => {
  const page = await open("/docs/");
  await page.route(/^(?!http:\/\/127\.0\.0\.1)/, (route) => route.abort());
  await page.keyboard.press("/");
  const input = page.locator("#search input");
  await input.fill("slugger");
  // The page among the results, not the first: Pagefind ranks by how often
  // a page says the word for its length, which moves as pages grow.
  const result = page.locator('.pagefind-ui__result-link[href="/docs/content-model/output/"]');
  await result.waitFor();
  expect(await result.textContent()).toBeTruthy();
  await result.click();
  await page.waitForURL(/\/docs\/content-model\/output\//);
  await page.close();
});

test("each page links to its source on GitHub", async () => {
  const page = await open("/docs/astro/");
  const edit = page.getByRole("link", { name: "Edit this page on GitHub" });
  expect(await edit.getAttribute("href")).toBe(
    "https://github.com/ascribed-dev/ascribe/edit/main/docs/content/astro/index.md",
  );
  await page.close();
});

test("an unknown address gets the 404 page", async () => {
  const page = await browser.newPage();
  const response = await page.goto(`${server.url}/no/such/page/`);
  expect(response?.status()).toBe(404);
  expect(await page.locator("h1").textContent()).toBe("Page not found");
  expect(await page.getByText("This address is a permalink").isVisible()).toBe(false);
  expect(await page.getByRole("link", { name: "docs' start page" }).getAttribute("href")).toBe(
    "/docs/",
  );
  await page.close();
});

test("a permalink the docs don't have gets the 404 page, which says so", async () => {
  const page = await browser.newPage();
  const response = await page.goto(`${server.url}/go/no-such-name/`);
  expect(response?.status()).toBe(404);
  const note = page.getByText("This address is a permalink");
  expect(await note.isVisible()).toBe(true);
  expect(await note.locator("code").textContent()).toBe("no-such-name");
  await page.close();
});

test("at phone width, the sidebar opens from the menu and nothing scrolls sideways", async () => {
  const page = await open("/docs/content-model/", 390);
  const sidebar = page.locator("#sidebar");
  expect(await sidebar.isVisible()).toBe(false);
  await page.getByRole("button", { name: "Menu" }).click();
  expect(await sidebar.isVisible()).toBe(true);
  // It follows the page in the HTML, so opening it moves focus into it.
  expect(await page.evaluate(() => document.activeElement?.getAttribute("aria-current"))).toBe(
    "page",
  );
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
  await page.close();
});

test("at phone width, the menu moves focus into the sidebar on a page with no current page", async () => {
  const page = await browser.newPage({ viewport: { width: 390, height: 900 } });
  await page.goto(`${server.url}/no/such/page/`);
  // Every group is closed here, so focus goes to the first thing in the
  // drawer, the first part's link.
  expect(await page.locator("#sidebar details.group[open]").count()).toBe(0);
  await page.getByRole("button", { name: "Menu" }).click();
  expect(
    await page.evaluate(() => document.getElementById("sidebar")?.contains(document.activeElement)),
  ).toBe(true);
  expect(await page.evaluate(() => document.activeElement?.textContent?.trim())).toBe("Write");
  await page.close();
});

test("at phone width, the open menu dims the page, and the backdrop or Escape closes it", async () => {
  const page = await open("/docs/content-model/", 390);
  const menu = page.getByRole("button", { name: "Menu" });
  const backdrop = page.locator(".menu-backdrop");
  expect(await backdrop.isVisible()).toBe(false);
  await menu.click();
  expect(await backdrop.isVisible()).toBe(true);
  // It covers the page beside the drawer, so nothing there takes a click.
  const covering = await page.evaluate(
    () => document.elementFromPoint(window.innerWidth - 10, window.innerHeight / 2)?.className,
  );
  expect(covering).toBe("menu-backdrop");
  expect(await backdrop.evaluate((element) => getComputedStyle(element).backgroundColor)).not.toBe(
    "rgba(0, 0, 0, 0)",
  );

  // A click on it closes the drawer, and focus returns to the menu.
  await page.mouse.click(380, 450);
  expect(await page.locator("#sidebar").isVisible()).toBe(false);
  expect(await backdrop.isVisible()).toBe(false);
  expect(await menu.getAttribute("aria-expanded")).toBe("false");
  expect(await page.evaluate(() => document.activeElement?.className)).toBe("menu-button");

  // So does Escape.
  await menu.click();
  expect(await backdrop.isVisible()).toBe(true);
  await page.keyboard.press("Escape");
  expect(await page.locator("#sidebar").isVisible()).toBe(false);
  expect(await backdrop.isVisible()).toBe(false);
  expect(await page.evaluate(() => document.activeElement?.className)).toBe("menu-button");

  // It's the drawer's alone: wider, there's none.
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.locator(".menu-button").evaluate((button: HTMLElement) => button.click());
  expect(await backdrop.isVisible()).toBe(false);
  await page.close();
});

test("each docs page ends with links to the pages before and after it in the sidebar", async () => {
  const page = await open("/docs/getting-started/");
  // The pages of the part's groups, without the parts' row above them.
  const pages = (on: Page) =>
    on
      .locator("#sidebar .group a")
      .evaluateAll((links) => links.map((link) => link.getAttribute("href")));
  const order = await pages(page);
  const at = order.indexOf("/docs/getting-started/");
  expect(at).toBeGreaterThan(0);
  const neighbors = page.getByRole("navigation", { name: "Previous and next" });
  const previous = neighbors.locator('a[rel="prev"]');
  const next = neighbors.locator('a[rel="next"]');
  expect(await previous.getAttribute("href")).toBe(order[at - 1]);
  expect(await next.getAttribute("href")).toBe(order[at + 1]);
  // Each is labeled as the sidebar labels its page.
  const label = await page
    .locator(`#sidebar a[href="${order[at + 1]}"]`)
    .evaluate((link) => link.innerHTML.trim());
  expect(await next.locator("span").nth(1).innerHTML()).toBe(label);
  expect(await previous.textContent()).toMatch(/^Previous/);
  expect(await next.textContent()).toMatch(/^Next/);
  await next.click();
  await page.waitForURL(`${server.url}${order[at + 1]}`);
  expect(await page.locator("#sidebar a[aria-current='page']").getAttribute("href")).toBe(
    order[at + 1],
  );

  // The first page has no previous; the last page of a part leads to the
  // next part's first; and the last part's last page has no next.
  await page.goto(`${server.url}${order[0]}`);
  expect(await page.locator('.neighbors a[rel="prev"]').count()).toBe(0);
  expect(await page.locator('.neighbors a[rel="next"]').getAttribute("href")).toBe(order[1]);
  const parts = await page
    .locator("#sidebar .parts a")
    .evaluateAll((links) => links.map((link) => link.getAttribute("href")));
  await page.goto(`${server.url}${order.at(-1)}`);
  expect(await page.locator('.neighbors a[rel="next"]').getAttribute("href")).toBe(parts[1]);
  await page.goto(`${server.url}${parts.at(-1)}`);
  const last = await pages(page);
  await page.goto(`${server.url}${last.at(-1)}`);
  expect(await page.locator('.neighbors a[rel="next"]').count()).toBe(0);
  await page.close();
});

test("On this page keeps its headings' code, and marks the section in view", async () => {
  const page = await open("/docs/getting-started/");
  const toc = page.getByRole("navigation", { name: "On this page" });
  const create = toc.getByRole("link", { name: "Create ascribe.toml" });
  expect(await create.locator("code").textContent()).toBe("ascribe.toml");
  const current = () =>
    toc
      .locator('a[aria-current="location"]')
      .evaluateAll((links) => links.map((link) => link.getAttribute("href")));
  // At the top, the first section.
  expect(await current()).toEqual(["#before-you-start"]);
  // A link to a section marks it.
  await create.click();
  await expect.poll(current).toEqual(["#create-ascribetoml"]);
  // Scrolled past it, the next one.
  await page.locator("#write-a-page").evaluate((heading) => heading.scrollIntoView());
  await expect.poll(current).toEqual(["#write-a-page"]);
  // At the foot of the page, the last.
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  await expect.poll(current).toEqual(["#next-steps"]);

  // A numbered heading keeps its code too.
  await page.goto(`${server.url}/docs/content-model/`);
  expect(
    await page
      .getByRole("navigation", { name: "On this page" })
      .getByRole("link", { name: "3. [project]" })
      .innerHTML(),
  ).toBe("3. <code>[project]</code>");
  await page.close();
});

test("at phone width, the changelog and the landing page don't scroll sideways", async () => {
  for (const path of ["/changelog/", "/"]) {
    const page = await open(path, 390);
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    expect(overflow, path).toBe(0);
    expect(await page.getByRole("link", { name: "Changelog", exact: true }).isVisible()).toBe(true);
    await page.close();
  }
});

test("the demonstration draws its page beside its source, and under it at phone width", async () => {
  for (const [width, beside] of [
    [1280, true],
    [390, false],
  ] as const) {
    const page = await open("/", width);
    const source = page.locator("source-and-result > figure");
    const result = page.locator("source-and-result > .result");
    expect(await result.locator(".result-title").textContent()).toBe("Install Quill");
    // Drawn by the element library, as on any page.
    expect(await result.locator("ascribe-note").count()).toBe(1);
    expect(await result.locator("ascribe-tabs").count()).toBe(1);
    expect(await result.locator("ascribe-steps").count()).toBe(1);
    const [left, right] = [await source.boundingBox(), await result.boundingBox()];
    if (left === null || right === null) throw new Error("not drawn");
    expect(right.x > left.x + left.width, `${width}: beside`).toBe(beside);
    expect(right.y >= left.y + left.height, `${width}: under`).toBe(!beside);
    await page.close();
  }
});

test("the landing page marks a claim no release has, as the docs do", async () => {
  const page = await open("/");
  // Just after a release, every claim is one a release has, and none is marked.
  const marks = page.locator("article ascribe-availability");
  if ((await marks.count()) > 0) {
    expect(await marks.first().isVisible()).toBe(true);
    expect(await marks.first().textContent()).toContain("not yet released");
  }
  await page.close();
});

test("at phone width, nothing on the landing page scrolls sideways", async () => {
  const page = await open("/", 390);
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
  await page.close();
});

test("the landing page reads without a script", async () => {
  const context = await browser.newContext({
    javaScriptEnabled: false,
    viewport: { width: 1280, height: 900 },
  });
  const page = await context.newPage();
  await page.goto(server.url + "/");
  for (const text of [
    "Docs as code, with the tools docs need.",
    "Install Quill",
    "Checked",
    "Reviewed as pages",
    "npm install --save-dev @ascribed/cli",
    "Early, and open source",
  ]) {
    expect(await page.getByText(text, { exact: true }).first().isVisible(), text).toBe(true);
  }
  expect(await page.locator("source-and-result .result ascribe-note").isVisible()).toBe(true);
  await context.close();
});

test("the header's Why Ascribe opens the page, in the frame of the site's own pages", async () => {
  const page = await open("/");
  const link = page.locator("header").getByRole("link", { name: "Why Ascribe", exact: true });
  expect(await link.getAttribute("href")).toBe("/why/");
  await link.click();
  await page.waitForURL(`${server.url}/why/`);
  expect(await page.title()).toBe("Why Ascribe · Ascribe");
  expect(await link.getAttribute("aria-current")).toBe("page");
  const heading = page.locator("h1");
  expect(await heading.count()).toBe(1);
  expect(await page.locator("hero-banner h1").textContent()).toBe("Why Ascribe");
  // The badge is the landing page's: this hero has no status.
  expect(await page.locator("hero-banner[status]").count()).toBe(0);
  for (const docsOnly of ["#sidebar", ".search-button", ".menu-button", ".toc"]) {
    expect(await page.locator(docsOnly).count(), docsOnly).toBe(0);
  }
  await page.close();
});

test("the landing page links to Why Ascribe", async () => {
  const page = await open("/");
  const link = page.locator("article").getByRole("link", { name: "Why Ascribe", exact: true });
  expect(await link.getAttribute("href")).toBe("/why/");
  await page.close();
});

test("Why Ascribe shows its examples, marks what no release has, and links to the comparison", async () => {
  const page = await open("/why/");
  const problems = page.locator("claim-example");
  expect(await problems.count()).toBeGreaterThan(3);
  // Each example is a code block read from a file in the repository.
  expect(await page.locator("claim-example pre").count()).toBeGreaterThan(3);
  const marks = page.locator("claim-example ascribe-availability");
  if ((await marks.count()) > 0) {
    expect(await marks.first().textContent()).toContain("not yet released");
  }
  const comparison = page.getByRole("link", { name: "examples/comparison" });
  expect(await comparison.getAttribute("href")).toBe(
    "https://github.com/ascribed-dev/ascribe/tree/main/examples/comparison",
  );
  expect(await page.getByRole("heading", { name: "What it doesn’t do" }).isVisible()).toBe(true);
  await page.close();
});

test("the landing page and the footer link to Credits, which names comrak's release and fits a phone", async () => {
  const landing = await open("/");
  const link = landing.locator("article").getByRole("link", { name: "Credits", exact: true });
  expect(await link.getAttribute("href")).toBe("/credits/");
  await link.click();
  await landing.waitForURL(`${server.url}/credits/`);
  expect(await landing.title()).toBe("Credits · Ascribe");
  expect(await landing.locator("hero-banner h1").textContent()).toBe("Credits");
  expect(await landing.locator("hero-banner[status]").count()).toBe(0);
  // The `comrak-release` phrase, which scripts/docs-site/credits.test.ts holds to FORK.md.
  expect(await landing.locator("article").textContent()).toMatch(/at its release v\d+\.\d+\.\d+ /);
  // Bryo Studio is the maker (project-docs/brand/story.md), named first.
  const maker = landing.locator("h2#who-builds-ascribe + p");
  expect(await maker.textContent()).toMatch(/^Made by Bryo Studio\b/);
  expect(await maker.getByRole("link", { name: "Bryo Studio" }).getAttribute("href")).toBe(
    "https://bryostudio.com",
  );
  await landing.close();

  const footer = await open("/");
  const fromFooter = footer
    .locator("footer.site-footer")
    .getByRole("link", { name: "Credits", exact: true });
  await fromFooter.click();
  await footer.waitForURL(`${server.url}/credits/`);
  expect(await fromFooter.getAttribute("aria-current")).toBe("page");
  await footer.close();

  const page = await open("/credits/", 390);
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
  await page.close();
});

test("at phone width, nothing on Why Ascribe scrolls sideways, and it reads without a script", async () => {
  const page = await open("/why/", 390);
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBe(0);
  await page.close();

  const context = await browser.newContext({ javaScriptEnabled: false });
  const plain = await context.newPage();
  await plain.goto(server.url + "/why/");
  for (const text of [
    "Examples stop matching the code",
    "Ascribe hosts nothing. Whatever serves your site now serves it.",
  ]) {
    expect(await plain.getByText(text, { exact: true }).first().isVisible(), text).toBe(true);
  }
  await context.close();
});
