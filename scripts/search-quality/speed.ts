// How long `ascribe search` takes, and how much memory, on a project of
// about 5,000 pages: Ascribe's docs copied into folders of their own beside
// themselves (#1531). It measures and fails nothing: a change to how search
// loads, reads, or ranks pages runs it before and after, and records both in
// project-docs/measures.md. tests/search-quality/README.md says how.
//
//   node scripts/search-quality/speed.ts                  build the release binary, then measure
//   node scripts/search-quality/speed.ts --binary <path>  measure that binary instead
//   node scripts/search-quality/speed.ts --copies 15      how many copies of the docs (15, about 5,000 pages)
//   node scripts/search-quality/speed.ts --runs 3         how many times each query runs; the median counts
//
// It prints a Markdown table: each query's median time, its fastest and
// slowest, and its peak memory.
import { spawn, spawnSync } from "node:child_process";
import { cpSync, mkdtempSync, readFileSync, readdirSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

const root = fileURLToPath(new URL("../..", import.meta.url));

/** The queries timed: a plain one, and the same misspelt, which reads the vocabulary for the nearest words (#1479). */
export const QUERIES = ["sidebar configuration", "configuraiton of the sidebar"];

/** The median of some numbers, the lower middle one of an even count. */
export function median(values: number[]): number {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor((sorted.length - 1) / 2)] ?? 0;
}

/** The peak memory in a `/proc/<pid>/status`, in bytes: its `VmHWM`, or null without one. */
export function peak(status: string): number | null {
  const line = status.split("\n").find((l) => l.startsWith("VmHWM:"));
  const kb = line?.match(/(\d+)\s*kB/)?.[1];
  return kb === undefined ? null : Number(kb) * 1024;
}

/**
 * A copy of the docs' project in a new folder, with its content copied
 * `copies` more times into folders `copy-1` and on beside the pages, so each
 * page is there `copies + 1` times. Its `ascribe.toml`'s path.
 */
function project(copies: number): { config: string; pages: number; folder: string } {
  const folder = mkdtempSync(path.join(os.tmpdir(), "ascribe-speed-"));
  const docs = path.join(folder, "docs");
  const tracked = spawnSync("git", ["ls-files", "docs"], { cwd: root, encoding: "utf8" });
  if (tracked.status !== 0) throw new Error(`git ls-files failed:\n${tracked.stderr}`);
  for (const file of tracked.stdout.split("\n").filter((f) => f !== "")) {
    cpSync(path.join(root, file), path.join(folder, file));
  }
  const content = path.join(docs, "content");
  const entries = readdirSync(content);
  for (let n = 1; n <= copies; n++) {
    for (const entry of entries) {
      cpSync(path.join(content, entry), path.join(content, `copy-${n}`, entry), {
        recursive: true,
      });
    }
  }
  const pages = (readdirSync(content, { recursive: true }) as string[]).filter((f) =>
    f.endsWith(".md"),
  ).length;
  return { config: docs, pages, folder };
}

interface Run {
  seconds: number;
  /** Peak memory in bytes, or null where it can't be read. */
  memory: number | null;
}

/** Runs one search, timing it and, where `/proc` is, following its peak memory. */
function run(binary: string, query: string, config: string): Promise<Run> {
  return new Promise((resolve, reject) => {
    const started = process.hrtime.bigint();
    const child = spawn(binary, ["search", query, "--config", config, "--format", "json"], {
      stdio: ["ignore", "ignore", "pipe"],
    });
    let memory: number | null = null;
    let stderr = "";
    child.stderr.on("data", (chunk: Buffer) => {
      stderr += chunk.toString();
    });
    // The high-water mark only grows, so the last one read before the
    // process ends is its peak, short of what it took in its last moments.
    const follow = setInterval(() => {
      try {
        memory = peak(readFileSync(`/proc/${child.pid}/status`, "utf8")) ?? memory;
      } catch {
        // Not Linux, or the process has just ended.
      }
    }, 5);
    child.on("error", reject);
    child.on("close", (code) => {
      clearInterval(follow);
      const seconds = Number(process.hrtime.bigint() - started) / 1e9;
      // Search exits 1 when nothing matches; anything else is a failure.
      if (code !== 0 && code !== 1) {
        reject(new Error(`\`ascribe search ${query}\` exited ${code}:\n${stderr}`));
        return;
      }
      resolve({ seconds, memory });
    });
  });
}

/** Builds the release binary and says where cargo put it. */
function build(): string {
  const cargo = (args: string[]) => {
    const result = spawnSync("cargo", args, {
      cwd: root,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "inherit"],
      maxBuffer: 64 * 1024 * 1024,
    });
    if (result.status !== 0) process.exit(result.status ?? 1);
    return result.stdout;
  };
  cargo(["build", "-q", "--release", "-p", "ascribe-cli", "--locked"]);
  const metadata = cargo(["metadata", "--format-version", "1", "--no-deps"]);
  const target = (JSON.parse(metadata) as { target_directory: string }).target_directory;
  return path.join(target, "release", process.platform === "win32" ? "ascribe.exe" : "ascribe");
}

async function main(): Promise<void> {
  const { values } = parseArgs({
    options: {
      binary: { type: "string" },
      copies: { type: "string", default: "15" },
      runs: { type: "string", default: "3" },
    },
  });
  const binary = values.binary === undefined ? build() : path.resolve(values.binary);
  const copies = Number(values.copies);
  const runs = Number(values.runs);
  const made = project(copies);
  try {
    const cores = os.availableParallelism();
    const lines = [
      `${made.pages} pages (the docs and ${copies} copies), ${runs} runs each, ${cores} cores.`,
      "",
      "| Query | Median | Fastest | Slowest | Peak memory |",
      "|---|---|---|---|---|",
    ];
    for (const query of QUERIES) {
      const done: Run[] = [];
      for (let n = 0; n < runs; n++) done.push(await run(binary, query, made.config));
      const seconds = done.map((r) => r.seconds);
      const memory = done.map((r) => r.memory).filter((m): m is number => m !== null);
      const shown = (s: number) => `${s.toFixed(2)} s`;
      lines.push(
        `| \`${query}\` | ${shown(median(seconds))} | ${shown(Math.min(...seconds))} | ${shown(Math.max(...seconds))} | ${memory.length === 0 ? "not read" : `${(Math.max(...memory) / 1024 ** 3).toFixed(2)} GB`} |`,
      );
    }
    console.log(lines.join("\n"));
  } finally {
    rmSync(made.folder, { recursive: true, force: true });
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  await main();
}
