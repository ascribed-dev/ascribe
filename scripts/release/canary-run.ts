// What to do once a canary run has ended (canary-retry.yml), and the issue a
// canary that failed opens (canary.yml's `notify` job, and canary-retry.yml's).
//
//   node scripts/release/canary-run.ts decide --run <id>
//   node scripts/release/canary-run.ts issue --run <id>
//
// decide: reads the run, its jobs, and their annotations from GitHub, and
// writes `action` (retry, report, or none), `wait` (minutes), and `attempt` to
// $GITHUB_OUTPUT. A run is retried only when it failed, no job failed, and
// every job that didn't succeed was cancelled because GitHub found no runner
// for it ("The job was not acquired by Runner …"), up to `attempts` attempts in
// all. GitHub does the cancelling, after about 15 minutes in the queue, and a
// cancel isn't a failure, so the canary's own `notify` job doesn't run: when
// the attempts run out, or a job was cancelled for some other reason with
// none failing, the action is `report`, and canary-retry.yml opens the issue
// instead. A job that failed is never retried: the canary's `notify` job has
// already opened the issue. A run cancelled by hand ends `cancelled`, not
// `failure`, so it's never retried either.
//
// issue: opens the issue titled "Canary failed", or updates the one that's
// open, naming the run's failed jobs and the jobs that never got a runner.
import { execFileSync } from "node:child_process";
import { appendFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import process from "node:process";
import { parseArgs } from "node:util";

/** Attempts in all, the first run included. */
export const attempts = 3;
/** Minutes to wait before attempt n + 1, after attempt n. */
export const wait = (attempt: number) => 15 * attempt;
export const title = "Canary failed";

const unacquiredMessage = /The job was not acquired by Runner/;

export interface Run {
  conclusion: string | null;
  attempt: number;
}

export interface Job {
  name: string;
  conclusion: string | null;
  /** The messages of the job's annotations. */
  annotations: string[];
}

export type Decision =
  | { action: "retry"; wait: number; unacquired: string[] }
  | { action: "report"; why: string }
  | { action: "none"; why: string };

const finished = new Set(["success", "skipped", "neutral"]);
const failed = (job: Job) => job.conclusion === "failure" || job.conclusion === "timed_out";

/** Jobs cancelled because GitHub found no runner for them. */
export function unacquired(jobs: Job[]): Job[] {
  return jobs.filter(
    (job) =>
      job.conclusion === "cancelled" &&
      job.annotations.some((message) => unacquiredMessage.test(message)),
  );
}

/** What to do about a canary run that has ended. */
export function decide(run: Run, jobs: Job[]): Decision {
  if (run.conclusion !== "failure") {
    return {
      action: "none",
      why: `The run ended ${run.conclusion ?? "without a conclusion"}, not failure.`,
    };
  }
  const failures = jobs.filter(failed);
  if (failures.length > 0) {
    return {
      action: "none",
      why: `A job failed (${names(failures)}), so the canary's own notify job reported it.`,
    };
  }
  const unfinished = jobs.filter((job) => !finished.has(job.conclusion ?? ""));
  const noRunner = unacquired(jobs);
  if (unfinished.length === 0 || noRunner.length < unfinished.length) {
    const other = unfinished.filter((job) => !noRunner.includes(job));
    return {
      action: "report",
      why:
        other.length > 0
          ? `No job failed, but ${names(other)} didn't finish for a reason other than no runner.`
          : "The run failed, but every job finished.",
    };
  }
  if (run.attempt >= attempts) {
    return {
      action: "report",
      why: `After ${run.attempt} attempts, GitHub still found no runner for ${names(noRunner)}.`,
    };
  }
  return { action: "retry", wait: wait(run.attempt), unacquired: noRunner.map((job) => job.name) };
}

/** The failure issue's body. */
export function issueBody(runUrl: string, sha: string, attempt: number, jobs: Job[]): string {
  const lines = [
    "The nightly canary failed, so `next` stays on the newest canary that passed.",
    "",
    `[The run](${runUrl}) on \`${sha}\`, attempt ${attempt}.`,
  ];
  const failures = jobs.filter(failed);
  if (failures.length > 0) {
    lines.push("", "Failed jobs:", "", ...failures.map((job) => `- ${job.name}`));
  }
  const noRunner = unacquired(jobs);
  if (noRunner.length > 0) {
    lines.push(
      "",
      `Jobs GitHub found no runner for, after ${attempt} ${attempt === 1 ? "attempt" : "attempts"}:`,
      "",
      ...noRunner.map((job) => `- ${job.name}`),
      "",
      "Re-run the failed jobs once GitHub has runners free (RELEASING.md, the nightly canary).",
    );
  }
  return `${lines.join("\n")}\n`;
}

function names(jobs: Job[]): string {
  return jobs.map((job) => job.name).join(", ");
}

const repository = () => process.env["GITHUB_REPOSITORY"] ?? "ascribed-dev/ascribe";

function gh(...args: string[]): string {
  return execFileSync("gh", args, { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] });
}

export interface ApiRun {
  conclusion: string | null;
  run_attempt: number;
  html_url: string;
  head_sha: string;
}

interface ApiJob {
  id: number;
  name: string;
  conclusion: string | null;
}

/** The run, and its latest attempt's jobs with their annotations, from GitHub. */
export function fetchRun(id: string): { run: ApiRun; jobs: Job[] } {
  const run = JSON.parse(gh("api", `repos/${repository()}/actions/runs/${id}`)) as ApiRun;
  const jobs: Job[] = [];
  for (let page = 1; ; page++) {
    const { jobs: batch } = JSON.parse(
      gh("api", `repos/${repository()}/actions/runs/${id}/jobs?per_page=100&page=${page}`),
    ) as { jobs: ApiJob[] };
    for (const job of batch) {
      // Only an unfinished job's annotations matter, and a job is a check run.
      const annotations = finished.has(job.conclusion ?? "")
        ? []
        : (
            JSON.parse(gh("api", `repos/${repository()}/check-runs/${job.id}/annotations`)) as {
              message: string;
            }[]
          ).map((annotation) => annotation.message);
      jobs.push({ name: job.name, conclusion: job.conclusion, annotations });
    }
    if (batch.length < 100) break;
  }
  return { run, jobs };
}

function output(values: Record<string, string>) {
  const file = process.env["GITHUB_OUTPUT"];
  const lines = Object.entries(values).map(([key, value]) => `${key}=${value}`);
  if (file !== undefined && file !== "") appendFileSync(file, `${lines.join("\n")}\n`);
  else console.log(lines.join("\n"));
}

function decideCommand(id: string) {
  const { run, jobs } = fetchRun(id);
  const decision = decide({ conclusion: run.conclusion, attempt: run.run_attempt }, jobs);
  if (decision.action === "retry") {
    console.log(
      `::notice::GitHub found no runner for ${decision.unacquired.join(", ")}. Re-running the failed jobs in ${decision.wait} minutes, as attempt ${run.run_attempt + 1} of ${attempts}.`,
    );
  } else {
    console.log(`${decision.action === "report" ? "::warning::" : ""}${decision.why}`);
  }
  output({
    action: decision.action,
    wait: decision.action === "retry" ? String(decision.wait) : "0",
    attempt: String(run.run_attempt),
  });
}

/** Opens the issue with this title, or updates the one that's open. */
export function openIssue(title: string, text: string) {
  const body = path.join(tmpdir(), `issue-${process.pid}.md`);
  writeFileSync(body, text);
  const number = gh(
    "issue",
    "list",
    "--state",
    "open",
    "--search",
    `in:title "${title}"`,
    "--json",
    "number",
    "--jq",
    ".[0].number",
  ).trim();
  if (number !== "") gh("issue", "edit", number, "--body-file", body);
  else gh("issue", "create", "--title", title, "--body-file", body);
}

function issueCommand(id: string) {
  const { run, jobs } = fetchRun(id);
  openIssue(title, issueBody(run.html_url, run.head_sha, run.run_attempt, jobs));
}

if (import.meta.main) {
  const { values: options, positionals } = parseArgs({
    allowPositionals: true,
    options: { run: { type: "string" } },
  });
  const run = options.run;
  if (run === undefined || !/^\d+$/.test(run)) {
    console.error("usage: canary-run.ts decide | issue --run <id>");
    process.exit(1);
  }
  if (positionals[0] === "decide") decideCommand(run);
  else if (positionals[0] === "issue") issueCommand(run);
  else {
    console.error("usage: canary-run.ts decide | issue --run <id>");
    process.exit(1);
  }
}
