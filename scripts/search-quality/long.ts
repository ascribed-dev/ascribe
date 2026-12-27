// Search on long pages (#1583): the docs merged into one long page a folder,
// and the held-out questions on the repository's own long files. `measure.ts
// --long` and `measure.ts --held-out` run them; this file builds the projects
// they search and reads the answers, and runs nothing itself.
import { mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";
import { parse } from "smol-toml";

/** The held-out questions, each answered by a section of one of `LONG_FILES`; fixed before any run on them. */
export const HELD_OUT = "tests/search-quality/questions-long.toml";

/** The repository's long files the held-out questions are asked of, by their paths from the root. */
export const LONG_FILES = [
  "SPEC.md",
  "ARCHITECTURE.md",
  "CONTRIBUTING.md",
  "RELEASING.md",
  "AGENTS.md",
  "project-docs/decisions.md",
  "project-docs/checklists.md",
  "project-docs/outside.md",
  "project-docs/measures.md",
];

/**
 * The part of `project-docs/measures.md` that records this measure, left out
 * of the held-out project: its tables quote the questions, which would answer
 * themselves.
 */
export const OWN_RECORD = "## Search on long pages";

/** The model of a project made to be searched: its pages, in `content/`, need no type. */
const MODEL = 'spec = "0.1"\n\n[project]\ncontent-root = "content"\n';

/** A page of the docs as the plain output has it: its path under `docs/content/`, its title, and its body below the title. */
export interface PlainPage {
  page: string;
  title: string;
  body: string;
}

/** Where each merged page starts in a long page: the line of its H2, from 1. */
export interface Start {
  line: number;
  page: string;
}

/** A long page: its file under `content/`, and where each page merged into it starts. */
export interface LongPage {
  file: string;
  text: string;
  starts: Start[];
}

const FENCE = /^ {0,3}(`{3,}|~{3,})/;

/**
 * A page of the plain output, read: its title, from its H1, and the body
 * after it, without the notes the plain output puts around the title (the
 * documentation index above, and the page's type and description below).
 */
export function readPlain(page: string, text: string): PlainPage {
  const lines = text.split("\n");
  const at = lines.findIndex((line) => line.startsWith("# "));
  const title = at === -1 ? page : (lines[at] ?? "").slice(2).trim();
  let rest = at === -1 ? lines : lines.slice(at + 1);
  // The description, a quote straight after the title, and the blank lines around it.
  while (rest.length > 0 && (rest[0] ?? "").trim() === "") rest = rest.slice(1);
  if ((rest[0] ?? "").startsWith("> ")) {
    while (rest.length > 0 && (rest[0] ?? "").startsWith(">")) rest = rest.slice(1);
  }
  return { page, title, body: rest.join("\n").trim() };
}

/** A body with each heading one level lower, `##` becoming `###`, and code blocks as they were. Level 6 stays 6. */
export function lower(body: string): string {
  let fence: string | null = null;
  return body
    .split("\n")
    .map((line) => {
      const opens = FENCE.exec(line);
      if (opens) {
        const mark = opens[1] ?? "";
        if (fence === null) fence = mark;
        else if (mark[0] === fence[0] && mark.length >= fence.length) fence = null;
        return line;
      }
      if (fence === null && /^#{1,5} /.test(line)) return `#${line}`;
      return line;
    })
    .join("\n");
}

/** The folder a page is in, which names the long page it's merged into; `root` for the top folder. */
export function folder(page: string): string {
  const dir = path.posix.dirname(page);
  return dir === "." ? "root" : dir;
}

/**
 * The docs merged into one long page a folder: the folder's name as its
 * title, a description that lists the merged pages' titles, and each merged
 * page's title as an H2 over its sections. The merged pages' own
 * descriptions are left out, as a long page written as one has none.
 */
export function merge(pages: PlainPage[]): LongPage[] {
  const folders = new Map<string, PlainPage[]>();
  for (const page of [...pages].sort((a, b) => a.page.localeCompare(b.page))) {
    const name = folder(page.page);
    folders.set(name, [...(folders.get(name) ?? []), page]);
  }
  const long: LongPage[] = [];
  for (const [name, merged] of folders) {
    const description = `Covers ${merged.map((p) => p.title).join(", ")}.`;
    const lines = [
      "---",
      `title: ${JSON.stringify(name)}`,
      `description: ${JSON.stringify(description)}`,
      "---",
      "",
    ];
    const starts: Start[] = [];
    for (const page of merged) {
      starts.push({ line: lines.length + 1, page: page.page });
      lines.push(`## ${page.title}`, "");
      if (page.body !== "") lines.push(...lower(page.body).split("\n"), "");
    }
    long.push({ file: `${name}.md`, text: lines.join("\n"), starts });
  }
  return long;
}

/** The merged page a line of a long page is in: the last to start at or before it, or null above the first. */
export function origin(line: number, starts: Start[]): string | null {
  let found: string | null = null;
  for (const start of starts) {
    if (start.line <= line) found = start.page;
  }
  return found;
}

/**
 * The path under `docs/content/` of a page of the plain output: a folder's
 * index is written as the folder's name, `agents.md` for `agents/index.md`.
 */
export function sourcePage(plain: string, content: string): string {
  const index = `${plain.slice(0, -".md".length)}/index.md`;
  try {
    if (statSync(path.join(content, index)).isFile()) return index;
  } catch {
    // Not a folder's index.
  }
  return plain;
}

function markdownFiles(dir: string, under = ""): string[] {
  const found: string[] = [];
  for (const entry of readdirSync(path.join(dir, under), { withFileTypes: true })) {
    const rel = under === "" ? entry.name : `${under}/${entry.name}`;
    if (entry.isDirectory()) {
      if (!entry.name.startsWith("_")) found.push(...markdownFiles(dir, rel));
    } else if (entry.name.endsWith(".md")) {
      found.push(rel);
    }
  }
  return found;
}

/**
 * Writes the long-page project into `dir`, from the docs' plain output in
 * `plain` and their sources in `content`, and returns its pages.
 */
export function writeLongProject(plain: string, content: string, dir: string): LongPage[] {
  const pages = markdownFiles(plain).map((file) =>
    readPlain(sourcePage(file, content), readFileSync(path.join(plain, file), "utf8")),
  );
  const long = merge(pages);
  writeProject(
    dir,
    long.map(({ file, text }) => ({ file, text })),
  );
  return long;
}

/** `project-docs/measures.md` without this measure's own record, up to the next H2. */
export function withoutOwnRecord(text: string): string {
  const lines = text.split("\n");
  const at = lines.findIndex((line) => line === OWN_RECORD);
  if (at === -1) return text;
  const next = lines.findIndex((line, i) => i > at && line.startsWith("## "));
  return [...lines.slice(0, at), ...(next === -1 ? [] : lines.slice(next))].join("\n");
}

/** Writes the held-out project into `dir`: each of `LONG_FILES`, read from `root`, as a page at its own path. */
export function writeHeldOutProject(root: string, dir: string): void {
  writeProject(
    dir,
    LONG_FILES.map((file) => {
      const text = readFileSync(path.join(root, file), "utf8");
      return { file, text: file === "project-docs/measures.md" ? withoutOwnRecord(text) : text };
    }),
  );
}

function writeProject(dir: string, files: { file: string; text: string }[]): void {
  writeFileSync(path.join(dir, "ascribe.toml"), MODEL);
  for (const { file, text } of files) {
    const to = path.join(dir, "content", file);
    mkdirSync(path.dirname(to), { recursive: true });
    writeFileSync(to, text);
  }
}

/** A held-out question: the page that answers it, and the headings of its sections that do. */
export interface HeldOutQuestion {
  query: string;
  page: string;
  headings: string[];
}

/** The held-out questions, from their file. */
export function heldOutQuestions(file: string): HeldOutQuestion[] {
  const { q } = parse(readFileSync(file, "utf8")) as unknown as { q: HeldOutQuestion[] };
  return q;
}

/** A heading as search reports it, without the code marks the source has: `4.2 @include` for ``4.2 `@include` ``. */
export function plainHeading(heading: string): string {
  return heading.replaceAll("`", "").trim();
}

/** A section of an answer, as `ascribe search --format json` lists it. */
export interface Row {
  page: string;
  heading: string;
  line: number;
}

/**
 * The rows of a ranked answer, best first: the sections the text shows,
 * leaving out those it folds after a page's third (#1559).
 */
export function rows(stdout: string): Row[] {
  const { sections } = JSON.parse(stdout) as { sections: (Row & { folded?: boolean })[] };
  return sections
    .filter((s) => s.folded !== true)
    .map(({ page, heading, line }) => ({ page, heading, line }));
}

/** The first right row's position, from 1, or null when none is right. */
export function rowPosition(answer: Row[], right: (row: Row) => boolean): number | null {
  const index = answer.findIndex(right);
  return index === -1 ? null : index + 1;
}

/** How many positions are first, in the first three, and in the first 10 rows. */
export function rowTotals(positions: (number | null)[]): {
  first: number;
  firstThree: number;
  firstTen: number;
} {
  const at = (most: number) => positions.filter((p) => p !== null && p <= most).length;
  return { first: at(1), firstThree: at(3), firstTen: at(10) };
}
