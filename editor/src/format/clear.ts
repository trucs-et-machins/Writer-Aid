import { syntaxTree } from "@codemirror/language";
import type { EditorState, TransactionSpec } from "@codemirror/state";
import { formatLines, LINE_PREFIX } from "./lines";
import { sizeSpans } from "./sizes";

type Span = [number, number];

const STYLED = new Set(["Emphasis", "StrongEmphasis", "Strikethrough"]);
const MARKS = new Set(["EmphasisMark", "StrikethroughMark"]);

/** What a range clears: itself, or the whole line under a bare cursor. */
function scopes(state: EditorState): Span[] {
  return state.selection.ranges.map((range) => {
    if (!range.empty) {
      return [range.from, range.to];
    }
    const line = state.doc.lineAt(range.head);
    return [line.from, line.to];
  });
}

function overlaps(scope: Span, from: number, to: number): boolean {
  return from < scope[1] && to > scope[0];
}

/** Emphasis and strike markers of every styled span overlapping a scope. */
function inlineMarks(state: EditorState, scope: Span, into: Span[]): void {
  syntaxTree(state).iterate({
    from: scope[0],
    to: scope[1],
    enter: (node) => {
      if (!STYLED.has(node.name) || !overlaps(scope, node.from, node.to)) {
        return;
      }
      for (let child = node.node.firstChild; child; child = child.nextSibling) {
        if (MARKS.has(child.name)) {
          into.push([child.from, child.to]);
        }
      }
    },
  });
  const first = state.doc.lineAt(scope[0]).from;
  for (const span of sizeSpans(state, first, scope[1])) {
    if (overlaps(scope, span.open[0], span.close[1])) {
      into.push(span.open, span.close);
    }
  }
}

/** Sorted, without duplicates or overlaps. */
function merged(spans: Span[]): Span[] {
  const sorted = [...spans].sort((a, b) => a[0] - b[0]);
  const out: Span[] = [];
  for (const span of sorted) {
    const last = out.at(-1);
    if (last && span[0] <= last[1]) {
      last[1] = Math.max(last[1], span[1]);
    } else {
      out.push([span[0], span[1]]);
    }
  }
  return out;
}

/**
 * Clear formatting: takes away bold, italic, strike and size markers around the selection
 * (the whole line under a bare cursor) and the block markers of the lines it touches.
 * Links, TK and comments stay.
 */
export function clearFormatting(state: EditorState): TransactionSpec | null {
  const spans: Span[] = [];
  for (const scope of scopes(state)) {
    inlineMarks(state, scope, spans);
  }
  for (const line of formatLines(state)) {
    const prefix = LINE_PREFIX.exec(line.text)?.[0].length ?? 0;
    if (prefix > 0) {
      spans.push([line.from, line.from + prefix]);
    }
  }
  if (spans.length === 0) {
    return null;
  }
  const set = state.changes(merged(spans).map(([from, to]) => ({ from, to })));
  return {
    changes: set,
    selection: state.selection.map(set),
    scrollIntoView: true,
    userEvent: "delete",
  };
}
