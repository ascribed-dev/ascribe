// What canary-retry.yml does once a canary run ends, decided from saved runs:
// each file in fixtures/canary-runs/ is a real run's conclusion, attempt, and
// jobs, with the annotations of every job that didn't succeed, as GitHub's API
// gave them.
//
//   51938456969  Canary #93, 26 December 2026: no macOS runner for a smoke test.
//   43870461329  Canary #54, 16 November 2026: the same.
//   42027463475  Canary #43, 5 November 2026: `build / pack` failed.
//   51977666529  Release #38, cancelled by hand while building, the same jobs
//                (release-build.yml) a canary runs.
import { readFileSync } from "node:fs";
import { describe, expect, test } from "vitest";
import { attempts, decide, issueBody, type Job, type Run } from "./canary-run.ts";

function saved(id: string): { run: Run; jobs: Job[] } {
  return JSON.parse(
    readFileSync(new URL(`fixtures/canary-runs/${id}.json`, import.meta.url), "utf8"),
  ) as { run: Run; jobs: Job[] };
}

const withAttempt = (id: string, attempt: number) => {
  const { run, jobs } = saved(id);
  return decide({ ...run, attempt }, jobs);
};

describe("a run with no runner for a job", () => {
  test.each(["51938456969", "43870461329"])("%s is retried", (id) => {
    const { run, jobs } = saved(id);
    expect(decide(run, jobs)).toEqual({
      action: "retry",
      wait: 15,
      unacquired: ["build / smoke test (darwin-arm64)"],
    });
  });

  test("is retried later each attempt, up to the limit", () => {
    expect(withAttempt("51938456969", 2)).toMatchObject({ action: "retry", wait: 30 });
    expect(withAttempt("51938456969", attempts)).toEqual({
      action: "report",
      why: `After ${attempts} attempts, GitHub still found no runner for build / smoke test (darwin-arm64).`,
    });
  });

  test("whose issue names the job", () => {
    const { jobs } = saved("51938456969");
    const body = issueBody("https://example.com/run", "abc", attempts, jobs);
    expect(body).toContain(
      `Jobs GitHub found no runner for, after ${attempts} attempts:\n\n- build / smoke test (darwin-arm64)\n`,
    );
    expect(body).not.toContain("Failed jobs:");
  });
});

describe("never retried", () => {
  test("a run with a failed job, which the canary's notify job reports", () => {
    const { run, jobs } = saved("42027463475");
    expect(decide(run, jobs)).toEqual({
      action: "none",
      why: "A job failed (build / pack), so the canary's own notify job reported it.",
    });
    expect(issueBody("https://example.com/run", "abc", 1, jobs)).toContain(
      "Failed jobs:\n\n- build / pack\n",
    );
  });

  test("a run with a failed job besides one with no runner", () => {
    const { run, jobs } = saved("51938456969");
    const failing = jobs.map((job) =>
      job.name === "cargo test (windows-2025)" ? { ...job, conclusion: "failure" } : job,
    );
    expect(decide(run, failing)).toMatchObject({ action: "none" });
  });

  test("a run cancelled by hand", () => {
    const { run, jobs } = saved("51977666529");
    expect(run.conclusion).toBe("cancelled");
    expect(decide(run, jobs)).toMatchObject({ action: "none" });
    // Even were it to end `failure`, its jobs weren't cancelled for want of a runner.
    expect(decide({ ...run, conclusion: "failure" }, jobs)).toMatchObject({ action: "report" });
  });

  test("a run that passed", () => {
    const { jobs } = saved("51938456969");
    const passing = jobs.map((job) =>
      job.conclusion === "cancelled" ? { ...job, conclusion: "success" } : job,
    );
    expect(decide({ conclusion: "success", attempt: 1 }, passing)).toMatchObject({
      action: "none",
    });
  });
});
