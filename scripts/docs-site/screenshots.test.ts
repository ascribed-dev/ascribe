// The screenshots, the site's and the docs' scenes, are there, in light and
// dark, each image with its record beside it, `<image>.taken.toml`, which
// `node scripts/docs-site/screenshots.ts <name>` writes when it retakes the
// picture. Whether a picture is stale is `ascribe check`'s to say, from the
// record (`image-stale`, a warning in docs/ascribe.toml): this holds that
// every picture has the records it reads, since an image without one is
// never reported.
import { createHash } from "node:crypto";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { parse } from "smol-toml";
import { describe, expect, test } from "vitest";
import {
  codeSources,
  currentRelease,
  FOLDER,
  hash,
  images,
  PICTURES,
  RECORD_SUFFIX,
  record,
  retake,
  SCENES,
  TARGET,
} from "./screenshots.ts";

const root = fileURLToPath(new URL("../..", import.meta.url));

describe.each(PICTURES)("the $name picture", ({ name, folder }) => {
  test.each(images(name))("%s is there, with its record", (image) => {
    const file = path.join(root, folder, image);
    expect(existsSync(file), `${folder}/${image} is missing`).toBe(true);
    const recordFile = `${folder}/${image}${RECORD_SUFFIX}`;
    expect(
      existsSync(path.join(root, recordFile)),
      `${recordFile} is missing: run \`${retake(name)}\``,
    ).toBe(true);
    const written = parse(readFileSync(path.join(root, recordFile), "utf8")) as {
      command?: unknown;
      release?: Record<string, unknown>;
    };
    expect(written.command).toBe(retake(name));
    expect(typeof written.release?.[TARGET]).toBe("string");
  });
});

test("the site's folder holds its pictures and their records, and nothing else", () => {
  const expected = PICTURES.filter(({ folder }) => folder === FOLDER).flatMap(({ name }) =>
    images(name).flatMap((image) => [image, `${image}${RECORD_SUFFIX}`]),
  );
  expect(readdirSync(path.join(root, FOLDER)).sort()).toEqual(expected.sort());
});

test("each record among the docs' images is a scene's", () => {
  const records = readdirSync(path.join(root, SCENES)).filter((file) =>
    file.endsWith(RECORD_SUFFIX),
  );
  const expected = PICTURES.filter(({ folder }) => folder === SCENES).flatMap(({ name }) =>
    images(name).map((image) => `${image}${RECORD_SUFFIX}`),
  );
  expect(records.sort()).toEqual(expected.sort());
});

test("a record is written in the format ascribe check reads", () => {
  const bytes = Buffer.from("a\r\nb\n", "latin1");
  const sha = createHash("sha256").update("a\nb\n").digest("hex");
  expect(hash(bytes)).toBe(`sha256-lf:${sha}`);
  expect(record("review", bytes, "0.4.5")).toBe(
    [
      "version = 1",
      `image = "sha256-lf:${sha}"`,
      'command = "node scripts/docs-site/screenshots.ts review"',
      "",
      "[release]",
      'ascribe = "0.4.5"',
      "",
    ].join("\n"),
  );
});

test("the current release is read from docs/ascribe.toml", () => {
  expect(
    currentRelease('spec = "0.1"\n[releases.ascribe]\nlive = ["1.4.2", "1.10.0", "1.9.3"]\n'),
  ).toBe("1.10.0");
  expect(() => currentRelease('spec = "0.1"\n')).toThrow("[releases.ascribe]");
});

test("the code sources are read from docs/ascribe.toml, each up to its first wildcard", () => {
  expect(
    codeSources(
      'spec = "0.1"\n[sources.code]\npath = ".."\ninclude = ["examples/**", "packages/astro/starter/**", "README.md", "**/*.ts"]\n',
    ),
  ).toEqual(["examples", "packages/astro/starter", "README.md"]);
  expect(codeSources()).toContain("packages/astro/starter");
});
