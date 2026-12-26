// The issue a publishing release that failed opens (release.yml's `notify`
// job).
//
//   node scripts/release/release-run.ts issue --run <id> --tag <tag>
//
// `notify` runs once every other job of a publishing release has ended,
// however it ended, and this decides from the run's jobs whether to say
// anything. A job GitHub cancels because it found no runner for it ("The job
// was not acquired by Runner …", most often a macOS one) is `cancelled`, not a
// failure, so `failure()` alone would leave it unreported, as on Release #41.
// The issue opens when a job failed or timed out, or GitHub found no runner for
// one. A release that passed, or that a person cancelled, opens nothing.
//
// Releases don't re-run themselves, unlike the canary (canary-retry.yml): a
// re-run that passes publishes straight away, so whoever is watching the
// release decides. For a job that never got a runner, the issue says to use
// "Re-run failed jobs" on the run.
import process from "node:process";
import { parseArgs } from "node:util";
import { fetchRun, type Job, openIssue, unacquired } from "./canary-run.ts";

export const title = (tag: string) => `Release failed: ${tag}`;

const timedOutMessage = /exceeded the maximum execution time/;

/** Jobs that failed, or ran past their `timeout-minutes`. */
function failures(jobs: Job[]): Job[] {
  return jobs.filter(
    (job) =>
      job.conclusion === "failure" ||
      job.conclusion === "timed_out" ||
      (job.conclusion === "cancelled" &&
        job.annotations.some((message) => timedOutMessage.test(message))),
  );
}

/** Whether the run's jobs call for the failure issue. */
export function shouldReport(jobs: Job[]): boolean {
  return failures(jobs).length > 0 || unacquired(jobs).length > 0;
}

/** How a job that didn't finish ended, for the issue's list. */
function ending(job: Job, noRunner: Job[], failed: Job[]): string | undefined {
  if (noRunner.includes(job)) return "GitHub found no runner for it";
  if (failed.includes(job)) return job.conclusion === "failure" ? "failed" : "timed out";
  if (job.conclusion === "cancelled") return "cancelled";
  return undefined;
}

/** The failure issue's body. */
export function issueBody(tag: string, runUrl: string, attempt: number, jobs: Job[]): string {
  const noRunner = unacquired(jobs);
  const failed = failures(jobs);
  const listed = jobs.flatMap((job) => {
    const how = ending(job, noRunner, failed);
    return how === undefined ? [] : [`- ${job.name}: ${how}`];
  });
  const lines = [
    `The release of \`${tag}\` failed.`,
    "",
    `[The run](${runUrl}), attempt ${attempt}. Jobs that didn't finish:`,
    "",
    ...listed,
  ];
  if (noRunner.length > 0) {
    lines.push(
      "",
      "GitHub cancels a job it finds no runner for after about 15 minutes in the queue. Once it has runners free, use **Re-run failed jobs** on the run: it re-runs only the jobs that didn't finish and those that depend on them.",
    );
  }
  lines.push(
    "",
    "Some packages may already be published. Check npm, the Marketplace, and the GitHub release before running this again.",
  );
  return `${lines.join("\n")}\n`;
}

function issueCommand(id: string, tag: string) {
  const { run, jobs } = fetchRun(id);
  if (!shouldReport(jobs)) {
    console.log("No job failed, and GitHub found a runner for every job: nothing to report.");
    return;
  }
  openIssue(title(tag), issueBody(tag, run.html_url, run.run_attempt, jobs));
}

if (import.meta.main) {
  const { values: options, positionals } = parseArgs({
    allowPositionals: true,
    options: { run: { type: "string" }, tag: { type: "string" } },
  });
  const { run, tag } = options;
  if (positionals[0] !== "issue" || run === undefined || !/^\d+$/.test(run) || !tag) {
    console.error("usage: release-run.ts issue --run <id> --tag <tag>");
    process.exit(1);
  }
  issueCommand(run, tag);
}
