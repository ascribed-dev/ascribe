// How often `ascribe search` puts the page a question is about first, on
// Ascribe's own docs. It measures and fails nothing: a change to how search
// orders or matches places runs it before and after, and records both in
// project-docs/measures.md. tests/search-quality/README.md says how.
//
//   node scripts/search-quality/measure.ts                  build the debug binary, then measure
//   node scripts/search-quality/measure.ts --binary <path>  measure that binary instead
//   node scripts/search-quality/measure.ts --order path     measure path order, the baseline
//   node scripts/search-quality/measure.ts --typos          measure each question with a typo (#1479)
//   node scripts/search-quality/measure.ts --synonyms       measure the docs with tests/search-quality/synonyms.toml (#1497)
//   node scripts/search-quality/measure.ts --shown          measure the first ten sections the text shows, not those it folds (#1559)
//   node scripts/search-quality/measure.ts --long           measure the docs merged into one long page a folder (#1583)
//   node scripts/search-quality/measure.ts --held-out       measure tests/search-quality/questions-long.toml on the repository's long files (#1583)
//
// It prints, for each set of questions, a Markdown table, one row a
// question, and the totals.
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { parse } from "smol-toml";
import {
  HELD_OUT,
  type LongPage,
  type Row,
  heldOutQuestions,
  origin,
  plainHeading,
  rowPosition,
  rowTotals,
  rows,
  writeHeldOutProject,
  writeLongProject,
} from "./long.ts";

const root = fileURLToPath(new URL("../..", import.meta.url));
/** The question sets, each measured on its own: #1464's, and the held-out set fixed before #1465's ranking ran. */
export const QUESTIONS = [
  "tests/search-quality/questions.toml",
  "tests/search-quality/questions-2.toml",
];

// The command run and how its order is read are here alone, so a new order
// (a ranked one, or another command) changes these two and nothing else.

/** The synonym list `--synonyms` adds to the docs' `ascribe.toml`, Ascribe's docs not having one (#1497). */
export const SYNONYMS = "tests/search-quality/synonyms.toml";

/** The arguments that ask the binary one question, of the project whose `ascribe.toml` is `config`. */
function command(query: string, sort: string, config: string): string[] {
  // Everything, not the first 100 or 500, so a page listed late still counts as listed.
  return [
    "search",
    query,
    "--config",
    config,
    "--format",
    "json",
    "--limit",
    "1000000",
    "--order",
    sort,
  ];
}

/** How many sections the text shows unless `--limit` says otherwise (`TEXT_SECTIONS` in crates/ascribe-cli/src/commands/search.rs): what `--shown` measures. */
export const SHOWN = 10;

interface SearchReport {
  order: "relevance" | "path";
  sections: { page: string; folded?: boolean }[];
  places: { pages: { page: string }[] }[];
}

/**
 * The pages an answer lists, in the order a reader meets them: its sections' pages, best first, or in path order, its places'.
 * With `shown`, only the pages of the first `shown` sections the text lists, leaving out those it folds (#1559).
 */
export function order(stdout: string, shown?: number): string[] {
  const report = JSON.parse(stdout) as SearchReport;
  const pages: string[] = [];
  const add = (page: string) => {
    if (!pages.includes(page)) pages.push(page);
  };
  if (report.order === "relevance") {
    const sections =
      shown === undefined
        ? report.sections
        : report.sections.filter((s) => s.folded !== true).slice(0, shown);
    for (const { page } of sections) add(page);
    return pages;
  }
  for (const place of report.places) {
    for (const { page } of place.pages) add(page);
  }
  return pages;
}

/**
 * The question with a typo: in its longest word, when it has four or more
 * letters, the first pair from the middle whose letters differ swapped
 * (`berw` for `brew`), as the comparison of search libraries made them.
 */
export function typo(query: string): string {
  const words = query.split(/\s+/).filter((w) => w !== "");
  let longest = 0;
  words.forEach((w, i) => {
    if (Array.from(w).length > Array.from(words[longest] ?? "").length) longest = i;
  });
  const letters = Array.from(words[longest] ?? "");
  if (letters.length >= 4) {
    for (let j = Math.floor(letters.length / 2); j < letters.length - 1; j++) {
      if (letters[j] !== letters[j - 1]) {
        [letters[j - 1], letters[j]] = [letters[j] ?? "", letters[j - 1] ?? ""];
        break;
      }
    }
  }
  words[longest] = letters.join("");
  return words.join(" ");
}

export interface Score {
  /** How many pages the answer lists. */
  listed: number;
  /** The first right page's position among them, from 1, or null when none is listed. */
  position: number | null;
}

/** Where the first of the right pages comes in an answer's pages. */
export function score(pages: string[], right: string[]): Score {
  const index = pages.findIndex((page) => right.includes(page));
  return { listed: pages.length, position: index === -1 ? null : index + 1 };
}

/** The totals of a run: how many questions had a right page listed, first, and in the first five. */
export function totals(scores: Score[]): { listed: number; first: number; firstFive: number } {
  const at = (most: number) =>
    scores.filter((s) => s.position !== null && s.position <= most).length;
  return { listed: at(Infinity), first: at(1), firstFive: at(5) };
}

interface Question {
  query: string;
  pages: string[];
}

/** The questions of one set, from its file. */
export function questions(file: string): Question[] {
  const { question } = parse(readFileSync(path.join(root, file), "utf8")) as unknown as {
    question: Question[];
  };
  return question;
}

function cargo(args: string[]): string {
  const result = spawnSync("cargo", args, {
    cwd: root,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.status !== 0) process.exit(result.status ?? 1);
  return result.stdout;
}

/** Builds the debug binary and says where cargo put it. */
function build(): string {
  cargo(["build", "-q", "-p", "ascribe-cli", "--locked"]);
  const metadata = cargo(["metadata", "--format-version", "1", "--no-deps"]);
  const target = (JSON.parse(metadata) as { target_directory: string }).target_directory;
  return path.join(target, "debug", process.platform === "win32" ? "ascribe.exe" : "ascribe");
}

/** The JSON report of one question. */
function report(binary: string, query: string, sort: string, config: string): string {
  const result = spawnSync(binary, command(query, sort, config), {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
  });
  // Search exits non-zero when nothing matches, and still writes its report.
  if (result.stdout.trim() === "") {
    throw new Error(
      `\`ascribe ${command(query, sort, config).join(" ")}\` wrote nothing:\n${result.stderr}`,
    );
  }
  return result.stdout;
}

function ask(
  binary: string,
  query: string,
  sort: string,
  config: string,
  shown: boolean,
): string[] {
  return order(report(binary, query, sort, config), shown ? SHOWN : undefined);
}

/** The table and totals of one set of questions. */
function measure(
  binary: string,
  file: string,
  sort: string,
  typos: boolean,
  config: string,
  shown: boolean,
): string[] {
  const lines = [
    `### \`${file}\`${typos ? ", with a typo" : ""}${shown ? `, the first ${SHOWN} sections shown` : ""}`,
    "",
    `| Question | Right page | ${shown ? `Pages in the first ${SHOWN}` : "Pages listed"} | Its place | First | In the first five |`,
    "|---|---|---|---|---|---|",
  ];
  const scores: Score[] = [];
  for (const asked of questions(file)) {
    const question = typos ? { ...asked, query: typo(asked.query) } : asked;
    const pages = ask(binary, question.query, sort, config, shown);
    const s = score(pages, question.pages);
    scores.push(s);
    const found = s.position === null ? "" : pages[s.position - 1];
    lines.push(
      `| \`${question.query}\` | ${found ? `\`${found}\`` : question.pages.map((p) => `\`${p}\``).join(", ")} | ${s.listed} | ${s.position ?? "not listed"} | ${s.position === 1 ? "yes" : ""} | ${s.position !== null && s.position <= 5 ? "yes" : ""} |`,
    );
  }
  const t = totals(scores);
  const n = scores.length;
  lines.push(
    "",
    `Right page listed: ${t.listed} of ${n}. First: ${t.first} of ${n}. In the first five: ${t.firstFive} of ${n}.`,
    "",
  );
  if (shown) {
    const pages = scores.reduce((sum, s) => sum + s.listed, 0);
    lines.push(
      `Different pages in the first ${SHOWN} sections: ${pages} in all, ${(pages / n).toFixed(1)} a question.`,
      "",
    );
  }
  return lines;
}

/** The row of a table that says where a question's first right row came. */
function rowLine(query: string, right: string, position: number | null): string {
  const within = (most: number) => (position !== null && position <= most ? "yes" : "");
  return `| \`${query}\` | ${right} | ${position ?? "not listed"} | ${within(1)} | ${within(3)} | ${within(10)} |`;
}

function rowSummary(positions: (number | null)[]): string {
  const t = rowTotals(positions);
  const n = positions.length;
  return `First: ${t.first} of ${n}. In the first three: ${t.firstThree} of ${n}. In the first 10: ${t.firstTen} of ${n}.`;
}

const ROW_HEAD = [
  "| Question | Right | Its row | First | In the first three | In the first 10 |",
  "|---|---|---|---|---|---|",
];

/**
 * Each question set on the docs merged into one long page a folder: where
 * the first row whose section is of a right page comes, a row being a
 * section the text shows, best first.
 */
function measureLong(binary: string, sort: string, tmp: string): string[] {
  const docs = spawnSync(
    binary,
    ["build", "--config", "docs", "--emit", "plain", "--color", "never"],
    {
      cwd: root,
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    },
  );
  if (docs.status !== 0) throw new Error(`\`ascribe build --config docs\` failed:\n${docs.stderr}`);
  const plain = path.join(root, "docs/.ascribe/build/site/plain");
  const long = writeLongProject(plain, path.join(root, "docs/content"), tmp);
  const byFile = new Map<string, LongPage>(long.map((page) => [page.file, page]));
  const config = path.join(tmp, "ascribe.toml");
  const lines: string[] = [];
  for (const file of QUESTIONS) {
    lines.push(`### \`${file}\`, on long pages`, "", ...ROW_HEAD);
    const positions: (number | null)[] = [];
    for (const question of questions(file)) {
      const answer = rows(report(binary, question.query, sort, config));
      const merged = (row: Row) => {
        const page = byFile.get(row.page);
        return page ? origin(row.line, page.starts) : null;
      };
      const position = rowPosition(answer, (row) => question.pages.includes(merged(row) ?? ""));
      positions.push(position);
      const found = position === null ? null : merged(answer[position - 1] as Row);
      const right = found ? `\`${found}\`` : question.pages.map((p) => `\`${p}\``).join(", ");
      lines.push(rowLine(question.query, right, position));
    }
    lines.push("", rowSummary(positions), "");
  }
  return lines;
}

/** The held-out questions on the repository's long files: where the first row that is one of a question's sections comes. */
function measureHeldOut(binary: string, sort: string, tmp: string): string[] {
  writeHeldOutProject(root, tmp);
  const config = path.join(tmp, "ascribe.toml");
  const lines = [`### \`${HELD_OUT}\``, "", ...ROW_HEAD];
  const positions: (number | null)[] = [];
  for (const question of heldOutQuestions(path.join(root, HELD_OUT))) {
    const headings = question.headings.map(plainHeading);
    const answer = rows(report(binary, question.query, sort, config));
    const position = rowPosition(
      answer,
      (row) => row.page === question.page && headings.includes(plainHeading(row.heading)),
    );
    positions.push(position);
    const shown = (heading: string) => JSON.stringify(plainHeading(heading));
    const right =
      position === null
        ? `\`${question.page}\`: ${question.headings.map(shown).join(", ")}`
        : `\`${question.page}\`: ${shown((answer[position - 1] as Row).heading)}`;
    lines.push(rowLine(question.query, right, position));
  }
  lines.push("", rowSummary(positions), "");
  return lines;
}

function main(): void {
  const { values } = parseArgs({
    options: {
      binary: { type: "string" },
      order: { type: "string", default: "relevance" },
      typos: { type: "boolean", default: false },
      synonyms: { type: "boolean", default: false },
      shown: { type: "boolean", default: false },
      long: { type: "boolean", default: false },
      "held-out": { type: "boolean", default: false },
    },
  });
  const binary = values.binary ?? build();
  if (values.long || values["held-out"]) {
    // Projects of their own, outside the repository, removed when the run ends.
    const tmp = mkdtempSync(path.join(os.tmpdir(), "ascribe-search-quality-"));
    try {
      const project = (name: string) => {
        const dir = path.join(tmp, name);
        mkdirSync(dir);
        return dir;
      };
      const lines = [
        ...(values.long ? measureLong(binary, values.order, project("long")) : []),
        ...(values["held-out"] ? measureHeldOut(binary, values.order, project("held-out")) : []),
      ];
      process.stdout.write(lines.join("\n"));
    } finally {
      rmSync(tmp, { recursive: true, force: true });
    }
    return;
  }
  // With synonyms, a copy of the docs' model beside it, so its paths read
  // the same, removed when the run ends.
  let config = "docs";
  if (values.synonyms) {
    config = "docs/ascribe.synonyms.toml";
    const model = readFileSync(path.join(root, "docs/ascribe.toml"), "utf8");
    const synonyms = readFileSync(path.join(root, SYNONYMS), "utf8");
    writeFileSync(path.join(root, config), `${model}\n${synonyms}`);
  }
  try {
    const lines = QUESTIONS.flatMap((file) =>
      measure(binary, file, values.order, values.typos, config, values.shown),
    );
    process.stdout.write(`${lines.join("\n")}`);
  } finally {
    if (values.synonyms) rmSync(path.join(root, config), { force: true });
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) main();
