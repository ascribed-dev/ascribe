// Writes the archive's scripts into the Rust crate that embeds them
// (`crates/ascribe-emit/src/archive/`), which builds without Node:
//
//   pnpm --filter @ascribed/archive embed
//
// `search.js` is `src/index.ts` bundled, and every archive an Ascribe version
// writes carries it; `reload.js` is `src/reload.ts` bundled, and only
// `ascribe preview`'s pages load it; `images.js` is `src/images.ts` bundled,
// the element library's larger pictures, and every page of an archive, an
// export, and a preview loads it, unless the project turns it off. Run it
// after changing `src/`: `test/embedded.test.ts` fails while a crate's copy
// differs.
import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";

const here = (path: string): string => fileURLToPath(new URL(path, import.meta.url));

/** A script the crate embeds: where it's written from, and where to. */
export interface Script {
  /** Its entry point in `src/`. */
  entry: string;
  /** Where the crate keeps it. */
  target: string;
  /** What its header says it is. */
  what: string;
}

/** The search script, which every archive and every preview has. */
export const search: Script = {
  entry: here("src/index.ts"),
  target: here("../../crates/ascribe-emit/src/archive/search.js"),
  what: "The search script of an archive written by `ascribe versions export`",
};

/** The reload script, which only `ascribe preview`'s pages load. */
export const reload: Script = {
  entry: here("src/reload.ts"),
  target: here("../../crates/ascribe-emit/src/archive/reload.js"),
  what: "The reload script of the pages `ascribe preview` writes",
};

/** The larger pictures, which every archive, export, and preview has, unless the project turns them off. */
export const images: Script = {
  entry: here("src/images.ts"),
  target: here("../../crates/ascribe-emit/src/archive/images.js"),
  what: "The larger pictures of an archive's pages",
};

/** Every script the crate embeds. */
export const scripts: Script[] = [search, reload, images];

/** `script`, as the crate embeds it. */
export async function bundle(script: Script): Promise<string> {
  const result = await build({
    entryPoints: [script.entry],
    bundle: true,
    write: false,
    format: "iife",
    platform: "browser",
    target: "es2022",
    charset: "utf8",
    legalComments: "none",
    logLevel: "silent",
  });
  const js = result.outputFiles[0]?.text ?? "";
  return `/* ${script.what}, generated from\n   packages/archive by \`pnpm --filter @ascribed/archive embed\`. Don't edit it. */\n${js}`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  for (const script of scripts) {
    writeFileSync(script.target, await bundle(script));
    process.stdout.write(`wrote ${script.target}\n`);
  }
}
