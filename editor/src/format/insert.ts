import { startCompletion } from "@codemirror/autocomplete";
import type { EditorView } from "@codemirror/view";
import { cleanTitle } from "../links";

/** The scene break the editor inserts: a Markdown rule. */
const SCENE_BREAK = "* * *";

/** Link to page…: `[[` plus the selected text, then the page suggestions. */
export function startLink(view: EditorView): boolean {
  const { from, to } = view.state.selection.main;
  const text = `[[${cleanTitle(view.state.sliceDoc(from, to))}`;
  view.dispatch({
    changes: { from, to, insert: text },
    selection: { anchor: from + text.length },
    scrollIntoView: true,
    userEvent: "input.type",
  });
  view.focus();
  startCompletion(view);
  return true;
}

function newlinesAtEnd(text: string): number {
  return text.length - text.replace(/\n+$/, "").length;
}

function newlinesAtStart(text: string): number {
  return text.length - text.replace(/^\n+/, "").length;
}

/** `* * *` on its own paragraph, replacing the selection. */
export function sceneBreak(view: EditorView): boolean {
  const { state } = view;
  const { from, to } = state.selection.main;
  const before = state.sliceDoc(Math.max(0, from - 2), from);
  const after = state.sliceDoc(to, to + 2);
  const lead = from === 0 ? "" : "\n\n".slice(newlinesAtEnd(before));
  const insert = `${lead}${SCENE_BREAK}${"\n\n".slice(newlinesAtStart(after))}`;
  view.dispatch({
    changes: { from, to, insert },
    selection: { anchor: from + insert.length + newlinesAtStart(after) },
    scrollIntoView: true,
    userEvent: "input",
  });
  return true;
}
