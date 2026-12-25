// Keeps an escaped `-` out of smart punctuation in Astro's `unified()`
// processor. remark-smartypants runs right after remark-parse, before any
// plugin of the user's, and turns `--` in a text node into a dash. By then
// `\--` is the text `--`, the escape gone, so the site output's `\--out` would
// render as `—out`, where comrak and Sätteri keep `--out`.
//
// remark-smartypants replaces dashes within one text node at a time, so a
// parser extension puts each escaped `-` in a text node of its own: the
// characters before and after it can't make a dash with it. The parser reads
// its extensions when it parses, so a plugin anywhere in the pipeline can add
// one, as `rehypeAscribeAttributes` does.

/** Where an escaped `-` was appended to a text node: offsets into its value. */
const ESCAPED = "ascribeEscapedDashes";

interface Point {
  line: number;
  column: number;
  offset?: number;
}

interface TextNode {
  type: "text";
  value: string;
  position?: { start: Point; end: Point };
  data?: Record<string, unknown>;
}

interface MdastNode {
  type: string;
  value?: string;
  children?: MdastNode[];
  position?: { start: Point; end: Point };
  data?: Record<string, unknown>;
}

interface Token {
  start: Point;
  end: Point;
}

interface CompileContext {
  stack: MdastNode[];
  sliceSerialize(token: Token): string;
}

/** The part of mdast-util-from-markdown's `Extension` this file uses. */
export interface FromMarkdownExtension {
  exit: Record<string, (this: CompileContext, token: Token) => void>;
  transforms: ((tree: MdastNode) => void)[];
}

/**
 * The mdast extension: records each escaped `-` as it's parsed, then splits
 * the text nodes holding one so that each escaped `-` stands alone.
 */
export function escapedDashes(): FromMarkdownExtension {
  return {
    exit: {
      // The default handler (`onexitdata`), plus the record of an escaped `-`.
      characterEscapeValue(token) {
        const tail = this.stack.pop() as TextNode;
        const value = this.sliceSerialize(token);
        if (value === "-") {
          const data = (tail.data ??= {});
          const offsets = (data[ESCAPED] as number[] | undefined) ?? [];
          offsets.push(tail.value.length);
          data[ESCAPED] = offsets;
        }
        tail.value += value;
        if (tail.position !== undefined) tail.position.end = { ...token.end };
      },
    },
    transforms: [splitEscapedDashes],
  };
}

function splitEscapedDashes(node: MdastNode): void {
  if (node.children === undefined) return;
  node.children = node.children.flatMap((child) => {
    splitEscapedDashes(child);
    return child.type === "text" ? split(child as TextNode) : [child];
  });
}

// The text node as nodes whose every escaped `-` is one of its own. The parts
// keep no position of their own: the source of an escape is two characters,
// so no offset in the value says where in the source it is.
function split(node: TextNode): TextNode[] {
  const offsets = node.data?.[ESCAPED] as number[] | undefined;
  if (offsets === undefined) return [node];
  delete node.data?.[ESCAPED];
  const parts: TextNode[] = [];
  let from = 0;
  for (const at of offsets) {
    if (at > from) parts.push({ type: "text", value: node.value.slice(from, at) });
    parts.push({ type: "text", value: "-" });
    from = at + 1;
  }
  if (from < node.value.length) parts.push({ type: "text", value: node.value.slice(from) });
  return parts;
}

/** Adds the extension to a unified processor's parser, once. */
export function addEscapedDashes(processor: unknown): void {
  const data = (processor as { data?: (key?: string) => unknown } | undefined)?.data;
  if (typeof data !== "function") return;
  const all = data.call(processor) as Record<string, unknown>;
  const list = (all.fromMarkdownExtensions ??= []) as unknown[];
  if (!list.some((entry) => (entry as { [ESCAPED]?: true })[ESCAPED])) {
    list.push({ ...escapedDashes(), [ESCAPED]: true });
  }
}
