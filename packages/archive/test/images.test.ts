// @vitest-environment jsdom
// jsdom lays nothing out, so each picture is given the width of its file and
// the width it's shown at.
import { afterEach, describe, expect, it } from "vitest";
import { LINK_CLASS, link, linkAll, shownSmaller, start } from "../src/images.js";

/** Gives `img` a file `natural` pixels wide, shown `shown` wide, loaded unless `complete` is false. */
function size(
  img: HTMLImageElement,
  natural: number,
  shown: number,
  complete = true,
): HTMLImageElement {
  Object.defineProperty(img, "naturalWidth", { configurable: true, get: () => natural });
  Object.defineProperty(img, "complete", { configurable: true, get: () => complete });
  img.getBoundingClientRect = () => ({ width: shown }) as DOMRect;
  return img;
}

/** The page's `<main>`, holding `html`. */
function main(html: string): HTMLElement {
  document.body.innerHTML = `<main id="archive-main">${html}</main>`;
  return document.querySelector("main") as HTMLElement;
}

const img = (selector = "img"): HTMLImageElement =>
  document.querySelector(selector) as HTMLImageElement;

afterEach(() => {
  document.body.innerHTML = "";
});

describe("which pictures are linked", () => {
  it("links one shown narrower than its file", () => {
    main(`<p><img src="playground.png" alt="The playground"></p>`);
    size(img(), 1200, 600);
    expect(shownSmaller(img())).toBe(true);
  });

  it("leaves one shown at its own size", () => {
    main(`<p><img src="checklist.png" alt="A checklist"></p>`);
    size(img(), 560, 560);
    expect(shownSmaller(img())).toBe(false);
  });

  it("leaves one shown at its own size, rounded down by the layout", () => {
    main(`<p><img src="checklist.png" alt="A checklist"></p>`);
    size(img(), 560, 559.6);
    expect(shownSmaller(img())).toBe(false);
  });

  it("leaves one already in a link with its link", () => {
    main(`<p><a href="https://example.com/"><img src="logo.png" alt="Example"></a></p>`);
    size(img(), 1200, 600);
    expect(shownSmaller(img())).toBe(false);
    expect(linkAll(document.body)).toBe(0);
    expect(img().closest("a")?.getAttribute("href")).toBe("https://example.com/");
  });

  it("leaves one not loaded yet, or that didn't load", () => {
    main(`<p><img src="a.png" alt="A"></p>`);
    size(img(), 1200, 600, false);
    expect(shownSmaller(img())).toBe(false);
    size(img(), 0, 600);
    expect(shownSmaller(img())).toBe(false);
  });

  it("leaves one that isn't shown, as in a closed section", () => {
    main(`<details><summary>More</summary><img src="a.png" alt="A"></details>`);
    size(img(), 1200, 0);
    expect(shownSmaller(img())).toBe(false);
  });
});

describe("the link", () => {
  it("leads to the picture's file, in the same tab, named by the picture", () => {
    main(`<p><img src="images/playground.png" alt="The playground"></p>`);
    const a = link(size(img(), 1200, 600));
    expect(a.className).toBe(LINK_CLASS);
    expect(a.getAttribute("href")).toBe(new URL("images/playground.png", document.baseURI).href);
    expect(a.hasAttribute("target")).toBe(false);
    expect(a.hasAttribute("aria-label")).toBe(false);
    expect(a.firstElementChild).toBe(img());
    expect(a.parentElement?.tagName).toBe("P");
  });

  it("is named by the file when the picture has no text", () => {
    main(`<p><img src="images/settings%20window.png" alt=""></p>`);
    expect(link(size(img(), 1200, 600)).getAttribute("aria-label")).toBe("settings window.png");
  });

  it("goes around a <picture>", () => {
    main(`<picture><source srcset="wide.webp"><img src="wide.png" alt="Wide"></picture>`);
    const a = link(size(img(), 1200, 600));
    expect(a.firstElementChild?.tagName).toBe("PICTURE");
    expect(a.parentElement?.tagName).toBe("MAIN");
  });
});

describe("on the page", () => {
  it("links each picture shown smaller once it loads, and leaves the rest", () => {
    const page = main(
      `<p><img id="big" src="big.png" alt="Big"></p><p><img id="small" src="small.png" alt="Small"></p>`,
    );
    size(img("#big"), 1200, 600, false);
    size(img("#small"), 300, 300);
    start(document);
    expect(page.querySelectorAll(`a.${LINK_CLASS}`)).toHaveLength(0);
    size(img("#big"), 1200, 600);
    img("#big").dispatchEvent(new Event("load"));
    expect(img("#big").closest("a")?.className).toBe(LINK_CLASS);
    expect(img("#small").closest("a")).toBeNull();
  });

  it("links a picture in a section once the section is opened", () => {
    main(`<details><summary>More</summary><img src="a.png" alt="A"></details>`);
    size(img(), 1200, 0);
    start(document);
    expect(img().closest("a")).toBeNull();
    size(img(), 1200, 600);
    document.querySelector("details")?.dispatchEvent(new Event("toggle"));
    expect(img().closest("a")?.className).toBe(LINK_CLASS);
  });

  it("links each picture once", () => {
    main(`<p><img src="a.png" alt="A"></p>`);
    size(img(), 1200, 600);
    expect(linkAll(document.body)).toBe(1);
    expect(linkAll(document.body)).toBe(0);
    expect(document.querySelectorAll("a")).toHaveLength(1);
  });
});
