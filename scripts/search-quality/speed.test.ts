// The speed measurement's pure parts. The measurement itself is run by hand:
// tests/search-quality/README.md.
import { expect, test } from "vitest";
import { QUERIES, median, peak } from "./speed.ts";

test("the median is the middle time, the lower of two", () => {
  expect(median([3, 1, 2])).toBe(2);
  expect(median([4, 1, 3, 2])).toBe(2);
  expect(median([])).toBe(0);
});

test("peak memory is the status's high-water mark, in bytes", () => {
  const status = "Name:\tascribe\nVmPeak:\t 9000 kB\nVmHWM:\t    2048 kB\nVmRSS:\t 1024 kB\n";
  expect(peak(status)).toBe(2048 * 1024);
  expect(peak("Name:\tascribe\n")).toBeNull();
});

test("the queries are a plain one and the same misspelt", () => {
  expect(QUERIES).toEqual(["sidebar configuration", "configuraiton of the sidebar"]);
});
