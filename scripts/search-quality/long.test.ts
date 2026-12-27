// The long-page measure's pure parts, and that each held-out question's
// sections are sections of the repository's long files. The measure itself is
// run by hand: tests/search-quality/README.md.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";
import {
  HELD_OUT,
  LONG_FILES,
  OWN_RECORD,
  folder,
  heldOutQuestions,
  lower,
  merge,
  origin,
  plainHeading,
  readPlain,
  rowPosition,
  rowTotals,
  rows,
  withoutOwnRecord,
} from "./long.ts";

const root = fileURLToPath(new URL("../..", import.meta.url));

test("a plain page's title is its H1, and its body leaves out the notes around the title", () => {
  const text = [
    "> For the complete documentation index, see llms.txt.",
    "",
    "# Install Ascribe",
    "",
    "> How-to · Install the ascribe command.",
    "",
    "There are two ways.",
    "",
    "## Platforms",
    "",
    "> A quote of the body stays.",
  ].join("\n");
  expect(readPlain("install.md", text)).toEqual({
    page: "install.md",
    title: "Install Ascribe",
    body: "There are two ways.\n\n## Platforms\n\n> A quote of the body stays.",
  });
});

test("headings go one level lower, outside code blocks, and level 6 stays", () => {
  const body = ["## A", "### B", "```md", "## not a heading", "```", "###### F", "#hashtag"].join(
    "\n",
  );
  expect(lower(body)).toBe(
    ["### A", "#### B", "```md", "## not a heading", "```", "###### F", "#hashtag"].join("\n"),
  );
});

test("a page's folder names its long page, and the top folder is root", () => {
  expect(folder("install.md")).toBe("root");
  expect(folder("agents/index.md")).toBe("agents");
  expect(folder("checks/diagnostics/pages.md")).toBe("checks/diagnostics");
});

test("each folder becomes one long page, each merged page an H2 under the folder's title", () => {
  const long = merge([
    { page: "b/two.md", title: "Two", body: "## Part\n\nText." },
    { page: "a.md", title: "A page", body: "Top." },
    { page: "b/one.md", title: "One", body: "" },
  ]);
  expect(long.map((p) => p.file)).toEqual(["root.md", "b.md"]);
  const b = long[1];
  expect(b?.text.split("\n")).toEqual([
    "---",
    'title: "b"',
    'description: "Covers One, Two."',
    "---",
    "",
    "## One",
    "",
    "## Two",
    "",
    "### Part",
    "",
    "Text.",
    "",
  ]);
  expect(b?.starts).toEqual([
    { line: 6, page: "b/one.md" },
    { line: 8, page: "b/two.md" },
  ]);
});

test("a line of a long page is in the last merged page to start at or before it", () => {
  const starts = [
    { line: 6, page: "one.md" },
    { line: 8, page: "two.md" },
  ];
  expect(origin(3, starts)).toBeNull();
  expect(origin(6, starts)).toBe("one.md");
  expect(origin(7, starts)).toBe("one.md");
  expect(origin(40, starts)).toBe("two.md");
});

test("a heading is compared without its code marks", () => {
  expect(plainHeading("4.2 `@include`")).toBe("4.2 @include");
});

test("the first right row counts from 1, and the totals count first, first three, and first 10", () => {
  const rows = [1, 2, 3].map((line) => ({ page: "a.md", heading: "", line }));
  expect(rowPosition(rows, (row) => row.line === 2)).toBe(2);
  expect(rowPosition(rows, () => false)).toBeNull();
  expect(rowTotals([1, 3, 4, 10, 11, null])).toEqual({ first: 1, firstThree: 2, firstTen: 4 });
});

test("the held-out project leaves out this measure's own record, up to the next H2", () => {
  const text = [
    "# Measures",
    "## Before",
    "a",
    OWN_RECORD,
    "b",
    "### Kept out",
    "c",
    "## After",
    "d",
  ].join("\n");
  expect(withoutOwnRecord(text)).toBe(["# Measures", "## Before", "a", "## After", "d"].join("\n"));
  expect(withoutOwnRecord("# None")).toBe("# None");
});

/** The headings of a Markdown file, outside code blocks, without their marks. */
function headings(text: string): string[] {
  let fenced = false;
  const found: string[] = [];
  for (const line of text.split("\n")) {
    if (/^ {0,3}(`{3,}|~{3,})/.test(line)) fenced = !fenced;
    const m = fenced ? null : /^#{1,6} (.*)$/.exec(line);
    if (m) found.push(plainHeading(m[1] ?? ""));
  }
  return found;
}

test("each held-out question's sections are headings of one of the long files", () => {
  const all = heldOutQuestions(`${root}/${HELD_OUT}`);
  expect(all).toHaveLength(35);
  for (const { query, page, headings: right } of all) {
    expect(LONG_FILES, query).toContain(page);
    const there = headings(readFileSync(`${root}/${page}`, "utf8"));
    for (const heading of right)
      expect(there, `${query}: ${heading}`).toContain(plainHeading(heading));
  }
});

test("an answer's rows are the sections the text shows, best first, without the folded ones", () => {
  const report = {
    sections: [
      { page: "a.md", heading: "One", line: 1 },
      { page: "a.md", heading: "Four", line: 9, folded: true },
      { page: "b.md", heading: "Two", line: 3, folded: false },
    ],
  };
  expect(rows(JSON.stringify(report))).toEqual([
    { page: "a.md", heading: "One", line: 1 },
    { page: "b.md", heading: "Two", line: 3 },
  ]);
});
