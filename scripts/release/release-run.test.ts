// Whether a publishing release's `notify` job opens the failure issue, and what
// it says, decided from saved runs in fixtures/runs/ (canary-run.test.ts says
// how they were saved):
//
//   51997551545  Release #41 (v0.5.0), 26 December 2026, attempt 1: no macOS
//                runner for a smoke test. "Re-run failed jobs" fixed it.
//   51978170812  Release #39, a dry run, attempt 1: no macOS runner for a build.
//   51977666529  Release #38, cancelled by hand while building.
//   42027463475  Canary #43: `build / pack` failed, in the jobs a release runs.
import { readFileSync } from "node:fs";
import { describe, expect, test } from "vitest";
import type { Job } from "./canary-run.ts";
import { issueBody, shouldReport } from "./release-run.ts";

function jobs(id: string): Job[] {
  return (
    JSON.parse(readFileSync(new URL(`fixtures/runs/${id}.json`, import.meta.url), "utf8")) as {
      jobs: Job[];
    }
  ).jobs;
}

const url = "https://github.com/ascribed-dev/ascribe/actions/runs/51997551545";

describe("a job GitHub found no runner for", () => {
  test.each(["51997551545", "51978170812"])("%s is reported", (id) => {
    expect(shouldReport(jobs(id))).toBe(true);
  });

  test("is named, and the issue says to re-run the failed jobs", () => {
    expect(issueBody("v0.5.0", url, 1, jobs("51997551545"))).toBe(
      `The release of \`v0.5.0\` failed.

[The run](${url}), attempt 1. Jobs that didn't finish:

- build / smoke test (darwin-arm64): GitHub found no runner for it

GitHub cancels a job it finds no runner for after about 15 minutes in the queue. Once it has runners free, use **Re-run failed jobs** on the run: it re-runs only the jobs that didn't finish and those that depend on them.

Some packages may already be published. Check npm, the Marketplace, and the GitHub release before running this again.
`,
    );
  });
});

describe("a failed job", () => {
  test("is reported, without the line about runners", () => {
    const failed = jobs("42027463475");
    expect(shouldReport(failed)).toBe(true);
    const body = issueBody("v0.5.0", url, 1, failed);
    expect(body).toContain("- build / pack: failed\n");
    expect(body).not.toContain("Re-run failed jobs");
    expect(body).toContain("Check npm, the Marketplace, and the GitHub release");
  });

  test("is listed beside one with no runner, and one cancelled", () => {
    const mixed = jobs("51997551545").map((job) =>
      job.name === "build / smoke test (linux-x64)"
        ? { ...job, conclusion: "failure" }
        : job.name === "build / smoke test (win32-x64)"
          ? { ...job, conclusion: "cancelled" }
          : job,
    );
    expect(issueBody("v0.5.0", url, 1, mixed)).toContain(
      `- build / smoke test (win32-x64): cancelled
- build / smoke test (darwin-arm64): GitHub found no runner for it
- build / smoke test (linux-x64): failed
`,
    );
  });

  test("that ran out of time, which GitHub ends `cancelled`", () => {
    const timedOut: Job[] = [
      {
        name: "publish to npm",
        conclusion: "cancelled",
        annotations: [
          "The job running on runner GitHub Actions 1 has exceeded the maximum execution time of 30 minutes.",
        ],
      },
    ];
    expect(shouldReport(timedOut)).toBe(true);
    expect(issueBody("v0.5.0", url, 1, timedOut)).toContain("- publish to npm: timed out\n");
  });
});

describe("nothing is reported for", () => {
  test("a release cancelled by hand", () => {
    expect(shouldReport(jobs("51977666529"))).toBe(false);
  });

  test("a release that passed", () => {
    const passed = jobs("51997551545").map((job) =>
      job.conclusion === "cancelled" ? { ...job, conclusion: "success" } : job,
    );
    expect(shouldReport(passed)).toBe(false);
  });
});
