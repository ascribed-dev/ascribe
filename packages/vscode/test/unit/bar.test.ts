import { describe, expect, it } from "vitest";
import {
  entries,
  FIX_ALL_KIND,
  NOTHING,
  settled,
  shown,
  type Entry,
  type Fix,
} from "../../src/actions/bar.js";
import type { ContextNode, ContextResult, LspRange } from "../../src/shapes.js";

const r = (line: number): LspRange => ({
  start: { line, character: 0 },
  end: { line, character: 10 },
});

function context(at: ContextNode[], more: Partial<ContextResult> = {}): ContextResult {
  return {
    project: { root: "/quill", editorBuild: "site" },
    at,
    selection: null,
    token: null,
    insertable: false,
    ...more,
  };
}

const section: ContextNode = { kind: "section", range: r(1), headingId: "install" };
const paragraph: ContextNode = { kind: "paragraph", range: r(2) };
const note: ContextNode = { kind: "note", range: r(3), type: "tip", form: "block" };
const heading: ContextNode = {
  kind: "heading",
  range: r(1),
  level: 2,
  id: "install-cli",
  explicitId: false,
};
const numbered: ContextNode = { kind: "list", range: r(4), ordered: true, steps: false };

const fix = (title: string, more: Partial<Fix> = {}): Fix => ({
  title,
  kind: "quickfix",
  problem: undefined,
  disabled: false,
  edits: true,
  fixes: 1,
  ...more,
});

/** The rows as the bar shows them: a separator as `-- Label`, any other as its label. */
const rows = (list: Entry[]): string[] =>
  list.map((entry) => (entry.kind === "separator" ? `-- ${entry.label}` : shown(entry).label));

describe("the actions bar", () => {
  it("lists the actions that apply, by group, each group under a separator", () => {
    expect(rows(entries(context([paragraph, note, section]), []))).toEqual([
      "-- Write",
      "Insert a phrase",
      "-- Structure",
      "Wrap in a note",
      "Change the note's kind",
      "Remove the note, keeping its text",
      "Turn the note into collapsible details",
      "Wrap in collapsible details",
      "Mark where it's available",
      "Make the page one variant",
      "Set where the page is available",
      "-- Link",
      "Insert a link",
      "-- Content model",
      "Change a feature's availability",
      "Rename this phrase everywhere",
      "Rename a dimension value everywhere",
      "-- Memos",
      "Add a memo",
      "Add a personal memo",
    ]);
  });

  it("offers to make selected text a phrase or a glossary term, under Content model", () => {
    const list = rows(
      entries(
        context([paragraph, section], {
          selection: { kind: "prose", text: "the agent", inline: true },
        }),
        [],
      ),
    );
    expect(list.slice(list.indexOf("-- Content model"))).toEqual([
      "-- Content model",
      "Make this a phrase",
      "Add to the glossary",
      "Change a feature's availability",
      "Rename this phrase everywhere",
      "Rename a dimension value everywhere",
      "-- Memos",
      "Add a memo",
      "Add a personal memo",
    ]);
  });

  it("lists the fixes for problems at the cursor first, with the problem as the detail", () => {
    const list = entries(context([paragraph, section], { selection: null }), [
      fix("Declare phrase in ascribe.toml", { problem: "The phrase {flush} isn't declared." }),
      fix("Escape this phrase as literal text", { problem: "The phrase {flush} isn't declared." }),
    ]);
    expect(rows(list).slice(0, 4)).toEqual([
      "-- Fix",
      "Declare phrase in ascribe.toml",
      "Escape this phrase as literal text",
      "-- Write",
    ]);
    expect(shown(list[1] as Entry)).toEqual({
      label: "Declare phrase in ascribe.toml",
      detail: "The phrase {flush} isn't declared.",
    });
  });

  it("lists the page's safe fixes first among the fixes when there are two or more", () => {
    const all = (fixes: number) =>
      fix("Apply the safe fixes in this page", { kind: FIX_ALL_KIND, fixes });
    const colon = fix("Remove the stray colon", { problem: "A stray colon." });
    expect(rows(entries(context([paragraph, section]), [colon, all(2)])).slice(0, 4)).toEqual([
      "-- Fix",
      "Apply the safe fixes in this page",
      "Remove the stray colon",
      "-- Write",
    ]);
    // One safe fix is that problem's own fix.
    expect(rows(entries(context([paragraph, section]), [all(1), colon])).slice(0, 3)).toEqual([
      "-- Fix",
      "Remove the stray colon",
      "-- Write",
    ]);
  });

  it("lists an action once when the lightbulb offers it as a quick fix too", () => {
    const list = entries(context([paragraph, section]), [
      fix("Wrap in a note", { kind: "quickfix.ascribe" }),
      fix("Remove the stray colon"),
    ]);
    expect(rows(list).filter((label) => label === "Wrap in a note")).toHaveLength(1);
    expect(rows(list).slice(0, 2)).toEqual(["-- Fix", "Remove the stray colon"]);
    const titles = list.flatMap((entry) => (entry.kind === "action" ? [entry.action.id] : []));
    expect(new Set(titles).size).toBe(titles.length);
  });

  it("leaves out a fix that only runs a command, such as asking a chat", () => {
    const list = entries(context([paragraph, section]), [
      fix("Fix", { edits: false }),
      fix("Explain", { edits: false }),
      fix("Remove the stray colon"),
    ]);
    expect(rows(list).slice(0, 3)).toEqual(["-- Fix", "Remove the stray colon", "-- Write"]);
  });

  it("leaves out a fix its provider disabled", () => {
    const list = entries(context([paragraph, section]), [fix("Not here", { disabled: true })]);
    expect(rows(list)[0]).toBe("-- Write");
  });

  it("shows each action's description plainly, and what it writes when that's known", () => {
    const list = entries(context([heading, section]), []);
    const addId = list.find(
      (entry) => entry.kind === "action" && entry.action.id === "addHeadingId",
    );
    expect(shown(addId as Entry)).toEqual({
      label: "Give the heading a stable id",
      description: "Add @id: under the heading, so links to it survive rewording it",
      detail: "@id: install-cli",
    });
    const steps = entries(
      context([paragraph, { kind: "listItem", range: r(4) }, numbered, section]),
      [],
    );
    const makeSteps = steps.find(
      (entry) => entry.kind === "action" && entry.action.id === "makeSteps",
    );
    expect(shown(makeSteps as Entry).detail).toBe("@steps");
  });

  it("says what to try when nothing applies", () => {
    const outside: ContextResult = {
      project: null,
      at: [],
      selection: null,
      token: null,
      insertable: false,
    };
    expect(entries(outside, [])).toEqual([{ kind: "empty", label: NOTHING }]);
  });

  it("lists only the fixes when no action applies", () => {
    const outside: ContextResult = {
      project: null,
      at: [],
      selection: null,
      token: null,
      insertable: false,
    };
    expect(rows(entries(outside, [fix("Remove")]))).toEqual(["-- Fix", "Remove"]);
  });

  it("lists what a blank line takes, inserts first", () => {
    expect(rows(entries(context([section], { insertable: true }), []))).toEqual([
      "-- Write",
      "Insert a note",
      "Insert steps",
      "Insert collapsible details",
      "-- Structure",
      "Insert content that varies",
      "Make the page one variant",
      "Set where the page is available",
      "-- Media",
      "Insert an image",
      "Include a fragment",
      "Insert a code snippet",
      "Insert a widget",
      "-- Content model",
      "Change a feature's availability",
      "Rename this phrase everywhere",
      "Rename a dimension value everywhere",
      "-- Memos",
      "Add a memo",
      "Add a personal memo",
    ]);
  });
});

describe("settled", () => {
  /** An `ask` that gives these answers in turn, and how many times it was asked. */
  function answers(...each: (string[] | "throws")[]): {
    ask: () => Promise<string[]>;
    asked: () => number;
  } {
    let asked = 0;
    return {
      ask: () => {
        const answer = each[Math.min(asked++, each.length - 1)] ?? [];
        return answer === "throws"
          ? Promise.reject(new Error("Canceled"))
          : Promise.resolve(answer);
      },
      asked: () => asked,
    };
  }
  const key = (title: string): string => title;

  it("asks twice when the answers agree", async () => {
    const { ask, asked } = answers(["Remove", "Escape"], ["Remove", "Escape"]);
    expect(await settled(ask, key)).toEqual(["Remove", "Escape"]);
    expect(asked()).toBe(2);
  });

  it("asks twice when there's nothing to offer", async () => {
    const { ask, asked } = answers([]);
    expect(await settled(ask, key)).toEqual([]);
    expect(asked()).toBe(2);
  });

  it("asks again after an answer cut short by a provider registering", async () => {
    // The first answer left out the language server's fix.
    const { ask, asked } = answers(["Prompt agent"], ["Remove", "Prompt agent"]);
    expect(await settled(ask, key)).toEqual(["Remove", "Prompt agent"]);
    expect(asked()).toBe(3);
  });

  it("gives the fullest answer when they never agree, and stops asking", async () => {
    const { ask, asked } = answers(["A"], ["A", "B", "C"], [], ["B"], ["A", "B"]);
    expect(await settled(ask, key)).toEqual(["A", "B", "C"]);
    expect(asked()).toBe(4);
  });

  it("asks again after an ask that threw, cut short by a provider registering", async () => {
    const { ask, asked } = answers(
      "throws",
      ["Remove", "Prompt agent"],
      ["Remove", "Prompt agent"],
    );
    expect(await settled(ask, key)).toEqual(["Remove", "Prompt agent"]);
    expect(asked()).toBe(3);
  });

  it("doesn't let two asks that threw agree", async () => {
    const { ask, asked } = answers("throws", "throws", ["Remove"], ["Remove"]);
    expect(await settled(ask, key)).toEqual(["Remove"]);
    expect(asked()).toBe(4);
  });

  it("gives nothing when every ask threw", async () => {
    const { ask, asked } = answers("throws");
    expect(await settled(ask, key)).toEqual([]);
    expect(asked()).toBe(4);
  });
});
