import { isolateHistory } from "@codemirror/commands";
import { type EditorState, Text, type TransactionSpec } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { indexAtByte } from "./offsets";

/** How much of the text above an inserted passage stays in sight, in pixels. */
const ABOVE = 96;

/**
 * Inserts `text` at the UTF-8 byte `offset` as an edit of the writer's own: one undo step, the
 * passage selected and its start in sight. Nothing is replaced; no typing rule sees it.
 */
export function insertSpec(state: EditorState, offset: number, text: string): TransactionSpec {
  const from = indexAtByte(state.doc.toString(), Number.isFinite(offset) ? offset : 0);
  const insert = Text.of(text.split(/\r\n?|\n/));
  return {
    changes: { from, insert },
    selection: { anchor: from, head: from + insert.length },
    effects: EditorView.scrollIntoView(from, { y: "start", yMargin: ABOVE }),
    annotations: isolateHistory.of("full"),
    userEvent: "input",
  };
}
