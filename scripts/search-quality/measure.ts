// How often `ascribe search` puts the page a question is about first, on
// Ascribe's own docs. It measures and fails nothing: a change to how search
// orders or matches places runs it before and after, and records both in
// project-docs/measures.md. tests/search-quality/README.md says how.
//
//   node scripts/search-quality/measure.ts                  build the debug binary, then measure
//   node scripts/search-quality/measure.ts --binary <path>  measure that binary instead
//
// It prints a Markdown table, one row a question, and the totals.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseArgs } from "node:util";
import { parse } from "smol-toml";

const root = fileURLToPath(new URL("../..", import.meta.url));
export const QUESTIONS = "tests/search-quality/questions.toml";

// The command run and how its order is read are here alone, so a new order
// (a ranked one, or another command) changes these two and nothing else.

/** The arguments that ask the binary one question. */
function command(query: string): string[] {
  // Every place, not the first 500, so a page listed late still counts as listed.
  return ["search", query, "--config", "docs", "--format", "json", "--limit", "1000000"];
}

interface SearchReport {
  places: { pages: { page: string }[] }[];
}

/** The pages an answer lists, in the order a reader meets them. */
export function order(stdout: string): string[] {
  const report = JSON.parse(stdout) as SearchReport;
  const pages: string[] = [];
  for (const place of report.places) {
    for (const { page } of place.pages) if (!pages.includes(page)) pages.push(page);
  }
  return pages;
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

/** The questions, from questions.toml. */
export function questions(): Question[] {
  const { question } = parse(readFileSync(path.join(root, QUESTIONS), "utf8")) as unknown as {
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

function ask(binary: string, query: string): string[] {
  const result = spawnSync(binary, command(query), {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 256 * 1024 * 1024,
  });
  // Search exits non-zero when nothing matches, and still writes its report.
  if (result.stdout.trim() === "") {
    throw new Error(`\`ascribe ${command(query).join(" ")}\` wrote nothing:\n${result.stderr}`);
  }
  return order(result.stdout);
}

function main(): void {
  const { values } = parseArgs({ options: { binary: { type: "string" } } });
  const binary = values.binary ?? build();

  const lines = [
    "| Question | Right page | Pages listed | Its place | First | In the first five |",
    "|---|---|---|---|---|---|",
  ];
  const scores: Score[] = [];
  for (const question of questions()) {
    const pages = ask(binary, question.query);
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
  );
  process.stdout.write(`${lines.join("\n")}\n`);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) main();
