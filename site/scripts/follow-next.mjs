// Moves the Ascribe packages to the newest canary, without saving: the one
// step production's build takes beyond `npm ci`, so the site follows `main`.
//
// The lockfile pins the canary that was current when it was written, which is
// what a user wants: they pin a release and move on purpose. This site is
// meant to follow `main`, so after `npm ci` its build installs the canary
// that `next` names now, and everything else stays as the lockfile has it.
//
// Just after a release, `latest` is newer than `next` until the night's canary
// publishes, and `main` may already use what the release added. Then the
// release is installed instead: whichever of `next` and `latest` is newer.
//
// All three packages are installed at the version the tag names for
// @ascribed/astro, which pins @ascribed/cli, @ascribed/elements, and
// @ascribed/review to its own version, so they're always one version even
// while the tags are being moved.
import { execFileSync } from "node:child_process";

const PACKAGES = ["@ascribed/astro", "@ascribed/cli", "@ascribed/elements"];
const npm = process.platform === "win32" ? "npm.cmd" : "npm";
const shell = process.platform === "win32";

// `--prefer-online`: npm otherwise answers from its cache for some minutes, and
// a build started just after a canary would get the one before it.
function tagged(tag) {
  return execFileSync(npm, ["view", `@ascribed/astro@${tag}`, "version", "--prefer-online"], {
    encoding: "utf8",
    shell,
  }).trim();
}

const next = tagged("next");
if (!/^\d+\.\d+\.\d+-/.test(next)) {
  throw new Error(`@ascribed/astro@next is ${JSON.stringify(next)}, not a canary`);
}
const latest = tagged("latest");
if (!/^\d+\.\d+\.\d+$/.test(latest)) {
  throw new Error(`@ascribed/astro@latest is ${JSON.stringify(latest)}, not a release`);
}

/**
 * Compares two versions as semver orders them, for the two shapes the tags
 * hold: a release, `1.2.3`, and a canary, `1.2.3-next.4`. A release comes
 * after a canary of the same `1.2.3`.
 */
function compare(a, b) {
  const parse = (version) => {
    const [core, pre] = version.split("-", 2);
    return {
      core: core.split(".").map(Number),
      pre: pre ? Number(pre.split(".").at(-1)) : Infinity,
    };
  };
  const [x, y] = [parse(a), parse(b)];
  for (let i = 0; i < 3; i++) {
    if (x.core[i] !== y.core[i]) return x.core[i] - y.core[i];
  }
  return x.pre === y.pre ? 0 : x.pre < y.pre ? -1 : 1;
}

let version;
if (compare(latest, next) > 0) {
  version = latest;
  console.log(`Installing the release ${latest}, newer than the canary ${next}, without saving`);
} else {
  version = next;
  console.log(`Installing the canary ${next}, without saving`);
}
execFileSync(npm, ["install", "--no-save", ...PACKAGES.map((name) => `${name}@${version}`)], {
  stdio: "inherit",
  shell,
});
