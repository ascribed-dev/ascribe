// What the actions bar lists for the cursor or selection: the quick fixes
// for problems there, then the registry's actions that apply, by group. No
// VS Code in this module, so the list is unit-tested as is; the controller
// shows it in a quick pick and runs what's chosen.

import type { ContextResult } from "../shapes.js";
import { ACTIONS, plain, type Action } from "./registry.js";

/** A code action VS Code offers at the cursor, as the bar needs it. */
export interface Fix {
  title: string;
  /** Its kind, such as `quickfix` or `quickfix.ascribe`. */
  kind: string | undefined;
  /** The message of the problem it fixes, when it names one. */
  problem: string | undefined;
  /** Whether its provider marked it as not applicable. */
  disabled: boolean;
  /** Whether it edits the text, rather than only running a command. */
  edits: boolean;
  /**
   * How many changes its edit makes. The action that applies a page's safe
   * fixes makes one or more for each fix; the problems it fixes don't come back
   * through `vscode.executeCodeActionProvider`, which drops a code action's
   * diagnostics.
   */
  fixes: number;
}

/** The kind of the server's action that applies a page's safe fixes (`FIX_ALL_KIND` in crates/ascribe-lsp/src/code_action.rs). */
export const FIX_ALL_KIND = "source.fixAll.ascribe";

/** One row of the bar. */
export type Entry<F extends Fix = Fix> =
  | { kind: "separator"; label: string }
  | { kind: "fix"; fix: F }
  | { kind: "action"; action: Action; preview: string | undefined }
  | { kind: "empty"; label: string };

/** The bar's groups, in its order, with their separators' labels. */
const GROUPS: [Action["group"], string][] = [
  ["fix", "Fix"],
  ["write", "Write"],
  ["structure", "Structure"],
  ["link", "Link"],
  ["media", "Media"],
  ["model", "Content model"],
  ["memo", "Memos"],
];

/** What the bar says when nothing applies. */
export const NOTHING =
  "Nothing here: select some text, or put the cursor on a heading, note, link, or image";

/**
 * Whether the bar lists a quick fix: one that edits the text, so not one
 * that only runs a command, such as asking a chat to fix or explain the
 * problem. The lightbulb's quick fixes from the registry come back as
 * `quickfix.ascribe`: the bar lists those actions in their groups instead.
 */
const listed = (fix: Fix): boolean => fix.edits && !fix.disabled && fix.kind !== "quickfix.ascribe";

/**
 * The bar's rows: the fixes, then each group of the registry's actions that
 * apply, each group under a separator. A row saying what to try when there's
 * nothing. The action that applies the page's safe fixes comes first among
 * the fixes when it makes two changes or more; for one, that problem's own
 * fix is the same edit.
 */
export function entries<F extends Fix>(
  context: ContextResult,
  fixes: F[],
  actions: Action[] = ACTIONS,
): Entry<F>[] {
  const out: Entry<F>[] = [];
  const applying = actions.filter((action) => action.applies(context));
  for (const [group, label] of GROUPS) {
    const rows: Entry<F>[] = [];
    if (group === "fix") {
      const all = fixes.filter((fix) => fix.kind === FIX_ALL_KIND);
      for (const fix of all) {
        if (listed(fix) && fix.fixes >= 2) rows.push({ kind: "fix", fix });
      }
      for (const fix of fixes) {
        if (listed(fix) && fix.kind !== FIX_ALL_KIND) rows.push({ kind: "fix", fix });
      }
    }
    for (const action of applying) {
      if (action.group === group) {
        rows.push({ kind: "action", action, preview: action.preview?.(context) });
      }
    }
    if (rows.length > 0) out.push({ kind: "separator", label }, ...rows);
  }
  if (out.length === 0) out.push({ kind: "empty", label: NOTHING });
  return out;
}

/** A row's label, description, and detail line, as the quick pick shows them. */
export function shown(entry: Entry): { label: string; description?: string; detail?: string } {
  switch (entry.kind) {
    case "separator":
    case "empty":
      return { label: entry.label };
    case "fix":
      return {
        label: entry.fix.title,
        ...(entry.fix.problem === undefined ? {} : { detail: entry.fix.problem }),
      };
    case "action":
      return {
        label: entry.action.title,
        description: plain(entry.action.description),
        ...(entry.preview === undefined ? {} : { detail: entry.preview }),
      };
  }
}

/**
 * The code actions VS Code offers, asked for until two answers in a row list
 * the same ones, at most `most` times. VS Code cancels a request for code
 * actions when a code action provider for the document is registered or
 * removed while it runs (#1512). Depending on timing, it then either answers,
 * without saying so, with only the actions that already came back, which
 * leaves out the language server's, a round trip away, or rejects with
 * `Canceled`. The light bulb asks again when the providers change; a bar that
 * asked once would show what it got. An ask that throws counts as cut short:
 * it agrees with nothing, so the next one is asked. A second answer like the
 * first means neither was cut short, but for two registrations in a row, each
 * as a request ran. Answers that never agree give the one with the most
 * actions, since a cut-short answer only leaves some out; when every ask
 * threw, there are none.
 */
export async function settled<A>(
  ask: () => Promise<A[]>,
  key: (action: A) => string,
  most = 4,
): Promise<A[]> {
  const keys = (answer: A[]): string => JSON.stringify(answer.map(key));
  let last: A[] | undefined;
  let fullest: A[] = [];
  for (let asked = 0; asked < most; asked++) {
    const next = await ask().catch(() => undefined);
    if (next !== undefined && last !== undefined && keys(next) === keys(last)) return next;
    if (next !== undefined && next.length >= fullest.length) fullest = next;
    last = next;
  }
  return fullest;
}
