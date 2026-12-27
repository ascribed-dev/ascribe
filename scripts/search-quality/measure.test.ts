// The measurement's pure parts, and that each question's pages are pages of
// the docs. The measurement itself is run by hand: tests/search-quality/README.md.
import { existsSync } from "node:fs";
import { expect, test } from "vitest";
import { QUESTIONS, order, questions, score, totals, typo } from "./measure.ts";

test("a ranked answer's pages are its sections' pages, best first, each once", () => {
  const report = {
    order: "relevance",
    sections: [{ page: "b.md" }, { page: "a.md" }, { page: "b.md" }],
    places: [],
  };
  expect(order(JSON.stringify(report))).toEqual(["b.md", "a.md"]);
});

test("the pages shown are those of the first sections the text lists, leaving out the folded ones", () => {
  const report = {
    order: "relevance",
    sections: [
      { page: "a.md", folded: false },
      { page: "a.md", folded: true },
      { page: "b.md", folded: false },
      { page: "c.md", folded: false },
    ],
    places: [],
  };
  expect(order(JSON.stringify(report), 2)).toEqual(["a.md", "b.md"]);
  expect(order(JSON.stringify(report))).toEqual(["a.md", "b.md", "c.md"]);
});

test("an answer's pages in path order are in the order a reader meets them, each once", () => {
  const report = {
    order: "path",
    sections: [],
    places: [
      { pages: [{ page: "b.md" }] },
      { pages: [{ page: "a.md" }, { page: "b.md" }] },
      { pages: [{ page: "c.md" }] },
    ],
  };
  expect(order(JSON.stringify(report))).toEqual(["b.md", "a.md", "c.md"]);
});

test("the first right page's place counts, from 1", () => {
  expect(score(["a.md", "b.md", "c.md"], ["c.md", "b.md"])).toEqual({ listed: 3, position: 2 });
  expect(score(["a.md"], ["z.md"])).toEqual({ listed: 1, position: null });
});

test("the totals count listed, first, and in the first five", () => {
  const scores = [1, 3, 5, 6, null].map((position) => ({ listed: 9, position }));
  expect(totals(scores)).toEqual({ listed: 4, first: 1, firstFive: 3 });
});

test("a typo swaps a pair of letters from the middle of the longest word", () => {
  expect(typo("brew")).toBe("berw");
  expect(typo("install windows")).toBe("intsall windows");
  expect(typo("deploy to github pages")).toBe("delpoy to github pages");
  expect(typo("a bee")).toBe("a bee");
});

test.each(QUESTIONS)("each question's right pages in %s are pages of the docs", (file) => {
  const all = questions(file);
  expect(all.length).toBeGreaterThanOrEqual(30);
  for (const { query, pages } of all) {
    expect(pages.length, query).toBeGreaterThan(0);
    for (const page of pages) {
      expect(existsSync(new URL(`../../docs/content/${page}`, import.meta.url)), page).toBe(true);
    }
  }
});
