// @vitest-environment jsdom
// The element library's larger pictures (packages/elements/src/enlarge.ts),
// which the archive bundles as images.js, tested here in jsdom; the element
// library's browser suite tests them laid out, on a site's page.
// jsdom lays nothing out, so each picture is given the width of its file and
// the width it's shown at.
import { afterEach, describe, expect, it } from "vitest";
import {
  LINK_CLASS,
  OPEN_CLASS,
  OVERLAY_CLASS,
  TALL_CLASS,
  closeOverlay,
  fileFor,
  largest,
  link,
  GROWTH,
  linkAll,
  openOverlay,
  opensLarger,
  overlayWidth,
  roomFor,
  start,
  tooTall,
} from "../../elements/src/enlarge.js";

/**
 * Gives `img` a file `natural` pixels wide, and `tall` high, shown `shown`
 * wide, loaded unless `complete` is false. A height of 0 is a picture whose
 * height doesn't bound it.
 */
function size(
  img: HTMLImageElement,
  natural: number,
  shown: number,
  complete = true,
  tall = 0,
): HTMLImageElement {
  Object.defineProperty(img, "naturalWidth", { configurable: true, get: () => natural });
  Object.defineProperty(img, "naturalHeight", { configurable: true, get: () => tall });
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

/** The reader's color scheme, as `matchMedia` answers it, and who's told when it changes. */
const scheme = { dark: false, listeners: [] as (() => void)[] };

/** Gives the window a `matchMedia` that answers `prefers-color-scheme` from `scheme`. */
function stubMatchMedia(): void {
  window.matchMedia = ((query: string) => ({
    media: query,
    get matches() {
      if (query.includes("prefers-color-scheme: dark")) return scheme.dark;
      if (query.includes("prefers-color-scheme: light")) return !scheme.dark;
      return false;
    },
    addEventListener: (_: string, listener: () => void) => scheme.listeners.push(listener),
    removeEventListener: () => undefined,
  })) as unknown as typeof window.matchMedia;
}

/** Switches the reader's color scheme. */
function switchScheme(dark: boolean): void {
  scheme.dark = dark;
  for (const listener of scheme.listeners) listener();
}

const DARK_PICTURE = `<picture><source media="(prefers-color-scheme: dark)" srcset="window-dark.png"><img data-ascribe-enlarge="" src="window.png" alt="The window"></picture>`;

const file = (name: string): string => new URL(name, document.baseURI).href;

afterEach(() => {
  closeOverlay(document);
  document.body.innerHTML = "";
  scheme.dark = false;
  scheme.listeners = [];
});

describe("which pictures are linked", () => {
  // A window of 1,280 by 800, less the overlay's padding.
  const room = { width: 1248, height: 736 };

  it("links one the overlay would show at least a quarter wider", () => {
    main(`<p><img data-ascribe-enlarge="" src="playground.png" alt="The playground"></p>`);
    size(img(), 1200, 600, true, 720);
    expect(opensLarger(img(), room)).toBe(true);
  });

  it("leaves one shown at its own size", () => {
    main(`<p><img data-ascribe-enlarge="" src="checklist.png" alt="A checklist"></p>`);
    size(img(), 560, 560);
    expect(opensLarger(img(), room)).toBe(false);
  });

  it("leaves one only a little narrower than its file", () => {
    // 700 shown at 640 would grow by a tenth.
    main(`<p><img data-ascribe-enlarge="" src="dialog.png" alt="A dialog"></p>`);
    size(img(), 700, 640, true, 400);
    expect(opensLarger(img(), room)).toBe(false);
    size(img(), 800, 640, true, 400);
    expect(opensLarger(img(), room)).toBe(true);
  });

  it("leaves a wide one the window has no more room for than the page", () => {
    // 3,000 by 2,000 shown 704 wide: fitted to 736 high it's 1,104 wide,
    // but in a window of 800 by 600 it's 768 wide, under 704 × 1.25.
    main(`<p><img data-ascribe-enlarge="" src="map.png" alt="A map"></p>`);
    size(img(), 3000, 704, true, 2000);
    expect(opensLarger(img(), room)).toBe(true);
    expect(opensLarger(img(), { width: 768, height: 536 })).toBe(false);
  });

  it("links a picture taller than the window, which the overlay fits to its width", () => {
    // 900×5000 shown 600 wide: fitted to the height it would be 132 wide,
    // so it's drawn 900 wide and scrolls. Shown 760 wide, 900 isn't enough.
    main(`<p><img data-ascribe-enlarge="" src="long.png" alt="A long page"></p>`);
    size(img(), 900, 600, true, 5000);
    expect(overlayWidth({ width: 900, height: 5000 }, 600, room)).toBe(900);
    expect(opensLarger(img(), room)).toBe(true);
    size(img(), 900, 760, true, 5000);
    expect(opensLarger(img(), room)).toBe(false);
  });

  it("never draws a picture larger than its file", () => {
    expect(overlayWidth({ width: 400, height: 300 }, 200, room)).toBe(400);
    expect(overlayWidth({ width: 400, height: 0 }, 200, room)).toBe(400);
  });

  it("leaves one already in a link with its link", () => {
    main(
      `<p><a href="https://example.com/"><img data-ascribe-enlarge="" src="logo.png" alt="Example"></a></p>`,
    );
    size(img(), 1200, 600);
    expect(opensLarger(img(), room)).toBe(false);
    expect(linkAll(document.body, room)).toBe(0);
    expect(img().closest("a")?.getAttribute("href")).toBe("https://example.com/");
  });

  it("leaves one not loaded yet, or that didn't load", () => {
    main(`<p><img data-ascribe-enlarge="" src="a.png" alt="A"></p>`);
    size(img(), 1200, 600, false);
    expect(opensLarger(img(), room)).toBe(false);
    size(img(), 0, 600);
    expect(opensLarger(img(), room)).toBe(false);
  });

  it("leaves one that isn't shown, as in a closed section", () => {
    main(
      `<details><summary>More</summary><img data-ascribe-enlarge="" src="a.png" alt="A"></details>`,
    );
    size(img(), 1200, 0);
    expect(opensLarger(img(), room)).toBe(false);
  });

  it("takes one out of its link when the window no longer has room to show it larger, and back", () => {
    main(`<p><img data-ascribe-enlarge="" src="playground.png" alt="The playground"></p>`);
    size(img(), 1200, 600, true, 720);
    expect(linkAll(document.body, room)).toBe(1);
    expect(img().closest("a")?.className).toBe(LINK_CLASS);
    expect(linkAll(document.body, { width: 700, height: 500 })).toBe(0);
    expect(img().closest("a")).toBeNull();
    expect(img().parentElement?.tagName).toBe("P");
    expect(linkAll(document.body, room)).toBe(1);
  });

  it("measures the room from the window, less the overlay's padding", () => {
    const { width, height } = roomFor(document);
    expect(width).toBe(window.innerWidth - 32);
    expect(height).toBe(window.innerHeight - 64);
    expect(GROWTH).toBe(1.25);
  });
});

describe("the link", () => {
  it("leads to the picture's file, in the same tab, named by the picture", () => {
    main(`<p><img data-ascribe-enlarge="" src="images/playground.png" alt="The playground"></p>`);
    const a = link(size(img(), 1200, 600));
    expect(a.className).toBe(LINK_CLASS);
    expect(a.getAttribute("href")).toBe(new URL("images/playground.png", document.baseURI).href);
    expect(a.hasAttribute("target")).toBe(false);
    expect(a.hasAttribute("aria-label")).toBe(false);
    expect(a.firstElementChild).toBe(img());
    expect(a.parentElement?.tagName).toBe("P");
  });

  it("is named by the file when the picture has no text", () => {
    main(`<p><img data-ascribe-enlarge="" src="images/settings%20window.png" alt=""></p>`);
    expect(link(size(img(), 1200, 600)).getAttribute("aria-label")).toBe("settings window.png");
  });

  it("goes around a <picture>", () => {
    main(
      `<picture><source srcset="wide.webp"><img data-ascribe-enlarge="" src="wide.png" alt="Wide"></picture>`,
    );
    const a = link(size(img(), 1200, 600));
    expect(a.firstElementChild?.tagName).toBe("PICTURE");
    expect(a.parentElement?.tagName).toBe("MAIN");
  });
});

describe("on the page", () => {
  it("links each picture shown smaller once it loads, and leaves the rest", () => {
    const page = main(
      `<p><img data-ascribe-enlarge="" id="big" src="big.png" alt="Big"></p><p><img data-ascribe-enlarge="" id="small" src="small.png" alt="Small"></p>`,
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
    main(
      `<details><summary>More</summary><img data-ascribe-enlarge="" src="a.png" alt="A"></details>`,
    );
    size(img(), 1200, 0);
    start(document);
    expect(img().closest("a")).toBeNull();
    size(img(), 1200, 600);
    document.querySelector("details")?.dispatchEvent(new Event("toggle"));
    expect(img().closest("a")?.className).toBe(LINK_CLASS);
  });

  it("leaves a picture the site output didn't mark, on a site", () => {
    main(`<p><img src="a.png" alt="A"></p>`);
    size(img(), 1200, 600);
    start(document);
    expect(linkAll(document.body)).toBe(0);
    expect(img().closest("a")).toBeNull();
  });

  it("links an unmarked picture in an archive page's <main>, as one written as raw HTML", () => {
    document.body.innerHTML = `<header><img id="logo" src="logo.png" alt="Logo"></header><main><p><img id="raw" src="a.png" alt="A"></p></main>`;
    size(img("#logo"), 1200, 600);
    size(img("#raw"), 1200, 600);
    start(document, "main img");
    expect(img("#raw").closest("a")?.className).toBe(LINK_CLASS);
    expect(img("#logo").closest("a")).toBeNull();
  });

  it("links a marked picture added to the page later, once it loads", async () => {
    main("");
    start(document);
    const added = document.createElement("img");
    added.setAttribute("data-ascribe-enlarge", "");
    added.alt = "Added";
    size(added, 1200, 600, false);
    document.querySelector("main")?.append(added);
    // The observer is told after this task.
    await new Promise((resolve) => setTimeout(resolve, 0));
    size(added, 1200, 600);
    added.dispatchEvent(new Event("load"));
    expect(added.closest("a")?.className).toBe(LINK_CLASS);
  });

  it("links each picture once", () => {
    main(`<p><img data-ascribe-enlarge="" src="a.png" alt="A"></p>`);
    size(img(), 1200, 600);
    expect(linkAll(document.body)).toBe(1);
    expect(linkAll(document.body)).toBe(0);
    expect(document.querySelectorAll("a")).toHaveLength(1);
  });
});

describe("the file for the reader's color scheme", () => {
  it("is the largest candidate of a srcset", () => {
    expect(largest("a.png")).toBe("a.png");
    expect(largest("a.png 1x, b.png 2x")).toBe("b.png");
    expect(largest("small.png 600w, big.png 1200w, mid.png 900w")).toBe("big.png");
    expect(largest("")).toBe("");
  });

  it("is the source whose media matches now, not when the page loaded", () => {
    stubMatchMedia();
    main(`<p>${DARK_PICTURE}</p>`);
    expect(fileFor(img())).toBe(file("window.png"));
    switchScheme(true);
    expect(fileFor(img())).toBe(file("window-dark.png"));
    switchScheme(false);
    expect(fileFor(img())).toBe(file("window.png"));
  });

  it("is the file shown, for a picture outside a <picture>", () => {
    main(`<p><img data-ascribe-enlarge="" src="images/playground.png" alt="The playground"></p>`);
    expect(fileFor(img())).toBe(file("images/playground.png"));
  });

  it("follows a switch after load, in the link and the overlay", () => {
    stubMatchMedia();
    main(`<p>${DARK_PICTURE}</p>`);
    size(img(), 1200, 600);
    start(document);
    const a = img().closest("a") as HTMLAnchorElement;
    expect(a.href).toBe(file("window.png"));
    switchScheme(true);
    expect(a.href).toBe(file("window-dark.png"));
    a.click();
    const shown = document.querySelector(`dialog.${OVERLAY_CLASS} img`) as HTMLImageElement;
    expect(shown.src).toBe(file("window-dark.png"));
  });
});

describe("the overlay", () => {
  /** A page with one linked picture, its script started, and the link. */
  function page(
    html = `<p><img data-ascribe-enlarge="" src="playground.png" alt="The playground"></p>`,
  ): HTMLAnchorElement {
    main(html);
    size(img(), 1200, 600);
    start(document);
    return img().closest("a") as HTMLAnchorElement;
  }

  const overlay = (): HTMLDialogElement | null =>
    document.querySelector<HTMLDialogElement>(`dialog.${OVERLAY_CLASS}`);

  it("opens the file over the page on a click, instead of following the link", () => {
    const a = page();
    const click = new MouseEvent("click", { bubbles: true, cancelable: true, button: 0 });
    a.dispatchEvent(click);
    expect(click.defaultPrevented).toBe(true);
    expect(overlay()?.hasAttribute("open")).toBe(true);
    expect(overlay()?.getAttribute("aria-label")).toBe("The playground");
    const shown = overlay()?.querySelector("img");
    expect(shown?.src).toBe(file("playground.png"));
    expect(shown?.alt).toBe("The playground");
  });

  it("follows the link on a click with a modifier key", () => {
    const a = page();
    const click = new MouseEvent("click", {
      bubbles: true,
      cancelable: true,
      button: 0,
      ctrlKey: true,
    });
    // Seen after the script's own listener, then kept from navigating jsdom.
    let followed = false;
    const after = (event: Event): void => {
      followed = !event.defaultPrevented;
      event.preventDefault();
    };
    window.addEventListener("click", after, { once: true });
    a.dispatchEvent(click);
    expect(followed).toBe(true);
    expect(overlay()).toBeNull();
  });

  it("is named by the file when the picture has no text", () => {
    const a = page(`<p><img data-ascribe-enlarge="" src="settings%20window.png" alt=""></p>`);
    a.click();
    expect(overlay()?.getAttribute("aria-label")).toBe("settings window.png");
  });

  it("moves focus to its close button, and back to the picture's link when it closes", () => {
    const a = page();
    a.focus();
    a.click();
    const close = overlay()?.querySelector("button");
    expect(close?.textContent).toBe("Close");
    expect(document.activeElement).toBe(close);
    close?.click();
    expect(overlay()?.hasAttribute("open")).toBe(false);
    expect(document.activeElement).toBe(a);
  });

  it("closes with Escape", () => {
    const a = page();
    a.click();
    const escape = new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true });
    document.activeElement?.dispatchEvent(escape);
    expect(escape.defaultPrevented).toBe(true);
    expect(overlay()?.hasAttribute("open")).toBe(false);
    expect(document.activeElement).toBe(a);
  });

  it("closes on a click outside the picture, and stays open on a click on it", () => {
    const a = page();
    a.click();
    overlay()?.querySelector("img")?.click();
    expect(overlay()?.hasAttribute("open")).toBe(true);
    overlay()?.click();
    expect(overlay()?.hasAttribute("open")).toBe(false);
    expect(document.activeElement).toBe(a);
  });

  it("is one per page, opened again for each picture", () => {
    main(
      `<p><img data-ascribe-enlarge="" id="one" src="one.png" alt="One"></p><p><img data-ascribe-enlarge="" id="two" src="two.png" alt="Two"></p>`,
    );
    size(img("#one"), 1200, 600);
    size(img("#two"), 1200, 600);
    start(document);
    (img("#one").closest("a") as HTMLAnchorElement).click();
    closeOverlay(document);
    const two = img("#two").closest("a") as HTMLAnchorElement;
    two.click();
    expect(document.querySelectorAll(`dialog.${OVERLAY_CLASS}`)).toHaveLength(1);
    expect(overlay()?.querySelector("img")?.src).toBe(file("two.png"));
    closeOverlay(document);
    expect(document.activeElement).toBe(two);
  });

  it("is opened only from a full-size link", () => {
    main(`<p><img data-ascribe-enlarge="" src="a.png" alt="A"></p>`);
    expect(openOverlay(document.createElement("a"))).toBeNull();
    expect(overlay()).toBeNull();
  });
});

describe("a picture taller than the window", () => {
  const room = { width: 1248, height: 736 };

  it("is fitted to the window's width alone, so it isn't drawn smaller than in the page", () => {
    // 900×5000, shown 704 wide: fitted to 736 high, it would be 132 wide.
    expect(tooTall({ width: 900, height: 5000 }, 704, room)).toBe(true);
    // On a phone: 900×5000 shown 358 wide, in 358×600.
    expect(tooTall({ width: 900, height: 5000 }, 358, { width: 358, height: 600 })).toBe(true);
  });

  it("is fitted to the whole window when that's at least as large as the page shows it", () => {
    expect(tooTall({ width: 1200, height: 720 }, 600, room)).toBe(false);
    expect(tooTall({ width: 2400, height: 1600 }, 704, room)).toBe(false);
    expect(tooTall({ width: 0, height: 0 }, 600, room)).toBe(false);
  });

  it("marks the overlay so it scrolls from the top, and keeps the page from scrolling while it's open", () => {
    main(`<p><img data-ascribe-enlarge="" src="long.png" alt="A long settings page"></p>`);
    size(img(), 900, 704);
    Object.defineProperty(img(), "naturalHeight", { configurable: true, get: () => 5000 });
    start(document);
    const a = img().closest("a") as HTMLAnchorElement;
    const proto = HTMLElement.prototype;
    const width = Object.getOwnPropertyDescriptor(proto, "clientWidth");
    const height = Object.getOwnPropertyDescriptor(proto, "clientHeight");
    Object.defineProperty(proto, "clientWidth", { configurable: true, get: () => 1280 });
    Object.defineProperty(proto, "clientHeight", { configurable: true, get: () => 800 });
    try {
      a.click();
    } finally {
      if (width) Object.defineProperty(proto, "clientWidth", width);
      if (height) Object.defineProperty(proto, "clientHeight", height);
    }
    const dialog = document.querySelector(`dialog.${OVERLAY_CLASS}`) as HTMLDialogElement;
    expect(dialog.classList.contains(TALL_CLASS)).toBe(true);
    expect(document.documentElement.classList.contains(OPEN_CLASS)).toBe(true);
    closeOverlay(document);
    expect(document.documentElement.classList.contains(OPEN_CLASS)).toBe(false);
  });
});
