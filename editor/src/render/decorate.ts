import type { EditorState, Range } from "@codemirror/state";
import { Decoration } from "@codemirror/view";
import { findRendering } from "./find";

/** Where Markdown symbols show while styled: only on the lines being edited, or on every line. */
export type Symbols = "hidden" | "everywhere";

const hide = Decoration.replace({});
const dim = Decoration.mark({ class: "cm-wa-mdsym" });
const quoteLine = Decoration.line({ class: "cm-wa-quote" });
const linkText = Decoration.mark({ class: "cm-wa-mdlink" });
const sized = {
  big: Decoration.mark({ class: "cm-wa-big" }),
  small: Decoration.mark({ class: "cm-wa-small" }),
};

/**
 * Decorations of rendered Markdown between `from` and `to`. With `hidden` symbols, markup is
 * replaced by nothing except on the lines a selection touches while `focused`; with
 * `everywhere`, every symbol stays and is dimmed. Quote bars and link styling are the same.
 */
export function renderDecorations(
  state: EditorState,
  symbols: Symbols,
  from = 0,
  to = state.doc.length,
  focused = true,
): Array<Range<Decoration>> {
  const shownWhereEdited = symbols === "hidden" && focused;
  const found = findRendering(state, from, to, shownWhereEdited);
  const mark = symbols === "hidden" ? hide : dim;
  const ranges: Array<Range<Decoration>> = [];
  for (const [start, end] of found.markup) {
    if (end > start) {
      ranges.push(mark.range(start, end));
    }
  }
  for (const at of found.quoteLines) {
    ranges.push(quoteLine.range(at));
  }
  for (const [start, end] of found.linkTexts) {
    ranges.push(linkText.range(start, end));
  }
  for (const [start, end, size] of found.sizes) {
    if (end > start) {
      ranges.push(sized[size].range(start, end));
    }
  }
  return ranges;
}
