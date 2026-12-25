// The screenshots: the pictures of the editor and of review on the landing
// page and Why Ascribe, and the docs' scenes of the editor, the site, and the
// report, each in light and dark, and beside each its record. This retakes them, one
// name or every one:
//
//   node scripts/docs-site/screenshots.ts [review | editor | build-lens | ...]
//
// Each picture's own script takes it (the steps below), and this writes the
// record of each of its images, `<name>-<scheme>.png.taken.toml`, in the
// format docs/content/examples/pictures.md gives: the image's hash, the
// command that retakes it, and the current line of `[releases.ascribe]` in
// docs/ascribe.toml, the release the docs describe now. `ascribe check`
// reports `image-stale` when the picture changed since, or when that line is
// more lines behind the current one than `[checks.image-stale] limit` in
// docs/ascribe.toml allows; the docs and the site make it a warning, so CI
// fails until the picture is retaken. The review picture needs the site
// installed with the Ascribe to show (`npm run build:checkout` in site/); the
// editor's and the scenes need ASCRIBE_BIN, the status bar's scene a POSIX
// shell, and the site's and the report's scenes examples/astro-site installed. site/README.md has the rest.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { parse } from "smol-toml";

const ROOT = fileURLToPath(new URL("../..", import.meta.url));

/** Where the site's pictures and their records are, under home/'s content root. */
export const FOLDER = "site/home/content/screenshots";

/** Where the docs' scenes and their records are, under the docs' content root. */
export const SCENES = "docs/content/images";

/** A picture: its name, which its files start with, its folder, and the commands that take it. */
interface Picture {
  name: string;
  folder: string;
  steps: { cwd: string; command: string[] }[];
}

/** A picture of the editor, which packages/vscode/scripts/screenshot.ts takes by its name. */
const editor = (name: string, folder: string): Picture => ({
  name,
  folder,
  steps: [
    { cwd: "packages/vscode", command: ["node", "esbuild.mjs", "--scenes"] },
    {
      cwd: "packages/vscode",
      command: ["node", "scripts/screenshot.ts", path.join(ROOT, folder), name],
    },
  ],
});

/** A picture of review in the site, which site/scripts/screenshot.ts takes by its name. */
const site = (name: string, folder: string): Picture => ({
  name,
  folder,
  steps: [
    { cwd: "site", command: ["node", "scripts/screenshot.ts", path.join(ROOT, folder), name] },
  ],
});

/** A scene of an Astro site or the report, which examples/astro-site/scripts/screenshot.ts takes. */
const example = (name: string): Picture => ({
  name,
  folder: SCENES,
  steps: [
    {
      cwd: "examples/astro-site",
      command: ["node", "scripts/screenshot.ts", path.join(ROOT, SCENES), name],
    },
  ],
});

export const PICTURES: Picture[] = [
  site("review", FOLDER),
  editor("editor", FOLDER),
  editor("build-lens", SCENES),
  editor("actions-bar", SCENES),
  editor("review-view", SCENES),
  editor("status-bar", SCENES),
  editor("shown-in-pages", SCENES),
  editor("this-page", SCENES),
  editor("pages", SCENES),
  editor("project", SCENES),
  site("review-panel", SCENES),
  example("html-report"),
  example("elements"),
  example("starter-sidebar"),
  example("versions"),
];

export const SCHEMES = ["light", "dark"] as const;

/** The command that retakes the picture `name`. */
export const retake = (name: string): string => `node scripts/docs-site/screenshots.ts ${name}`;

/** The release target a record's `[release]` names. */
export const TARGET = "ascribe";

/** What a record's file name adds to its image's. */
export const RECORD_SUFFIX = ".taken.toml";

/** The images of the picture `name`, one per scheme, as file names. */
export const images = (name: string): string[] =>
  SCHEMES.map((scheme) => `${name}-${scheme}.png`);

/**
 * An image's hash, as a record's `image` is written: `sha256-lf:` and the
 * SHA-256 of the file's bytes, each CR LF read as LF.
 */
export function hash(bytes: Buffer): string {
  const text = bytes.toString("latin1").replaceAll("\r\n", "\n");
  return `sha256-lf:${createHash("sha256").update(text, "latin1").digest("hex")}`;
}

/**
 * The record of an image of the picture `name` whose bytes are `bytes`,
 * taken at `release`, as `ascribe_model::pictures::PictureRecord::to_toml`
 * writes it.
 */
export function record(name: string, bytes: Buffer, release: string): string {
  return [
    "version = 1",
    `image = ${JSON.stringify(hash(bytes))}`,
    `command = ${JSON.stringify(retake(name))}`,
    "",
    "[release]",
    `${TARGET} = ${JSON.stringify(release)}`,
    "",
  ].join("\n");
}

/**
 * What the docs take code examples from: each pattern of `[sources.code]
 * include` in docs/ascribe.toml, up to its first wildcard, as a path from the
 * repository's root. The review picture's copy of the repository holds these.
 */
export function codeSources(toml = readFileSync(path.join(ROOT, "docs/ascribe.toml"), "utf8")) {
  const include = (parse(toml) as { sources?: { code?: { include?: unknown } } }).sources?.code
    ?.include;
  const patterns = Array.isArray(include) ? include.filter((p) => typeof p === "string") : [];
  return patterns
    .map((pattern) => {
      const segments = pattern.split("/");
      const wild = segments.findIndex((segment) => /[*?[{]/.test(segment));
      return (wild === -1 ? segments : segments.slice(0, wild)).join("/");
    })
    .filter((source) => source !== "");
}

/**
 * The current line of `[releases.ascribe]` in docs/ascribe.toml, the newest
 * live one: the release the docs describe.
 */
export function currentRelease(toml = readFileSync(path.join(ROOT, "docs/ascribe.toml"), "utf8")) {
  const live = (parse(toml) as { releases?: { ascribe?: { live?: unknown } } }).releases?.ascribe
    ?.live;
  const lines = Array.isArray(live) ? live.filter((l) => typeof l === "string") : [];
  if (lines.length === 0)
    throw new Error("docs/ascribe.toml has no live line in [releases.ascribe]");
  return lines.reduce((newest, line) => (newer(line, newest) ? line : newest));
}

/** Whether version `a` is later than `b`, part by part, missing parts as 0. */
function newer(a: string, b: string): boolean {
  const pa = a.split(".").map(Number);
  const pb = b.split(".").map(Number);
  for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
    const d = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (d !== 0) return d > 0;
  }
  return false;
}

if (import.meta.main) {
  const names = process.argv.slice(2);
  const unknown = names.filter((name) => !PICTURES.some((p) => p.name === name));
  if (unknown.length > 0) {
    console.error(
      `No picture named ${unknown.join(", ")}: ${PICTURES.map((p) => p.name).join(", ")}`,
    );
    process.exit(2);
  }
  const release = currentRelease();
  for (const picture of PICTURES) {
    if (names.length > 0 && !names.includes(picture.name)) continue;
    for (const { cwd, command } of picture.steps) {
      const [program = "node", ...args] = command;
      execFileSync(program, args, { cwd: path.join(ROOT, cwd), stdio: "inherit" });
    }
    for (const image of images(picture.name)) {
      const file = path.join(picture.folder, `${image}${RECORD_SUFFIX}`);
      const bytes = readFileSync(path.join(ROOT, picture.folder, image));
      writeFileSync(path.join(ROOT, file), record(picture.name, bytes, release));
      console.log(`Wrote ${file}`);
    }
  }
}
