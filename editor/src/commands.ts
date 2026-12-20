import { redo, undo } from "@codemirror/commands";
import { EditorSelection } from "@codemirror/state";
import type { EditorView } from "@codemirror/view";
import { type Command, formatAction } from "./format/actions";

const WORD = /[\p{L}\p{N}]/u;

function insertText(text: string): Command {
  return (view) => {
    view.dispatch(view.state.replaceSelection(text), { scrollIntoView: true, userEvent: "input" });
    return true;
  };
}

function wrapQuotes(view: EditorView): boolean {
  const spec = view.state.changeByRange((range) => ({
    changes: [
      { from: range.from, insert: "“" },
      { from: range.to, insert: "”" },
    ],
    range: EditorSelection.range(range.anchor + 1, range.head + 1),
  }));
  view.dispatch(spec, { scrollIntoView: true, userEvent: "input" });
  return true;
}

function insertTk(view: EditorView): boolean {
  const { state } = view;
  const { from, to } = state.selection.main;
  const before = WORD.test(state.sliceDoc(Math.max(0, from - 1), from)) ? " " : "";
  const after = WORD.test(state.sliceDoc(to, to + 1)) ? " " : "";
  return insertText(`${before}TK${after}`)(view);
}

function cycleHeading(view: EditorView): boolean {
  const { state } = view;
  const head = state.selection.main.head;
  const line = state.doc.lineAt(head);
  const prefix = /^(#{1,6})[ \t]+/.exec(line.text);
  const level = prefix?.[1]?.length ?? 0;
  const removed = prefix?.[0].length ?? 0;
  const insert = level >= 3 ? "" : `${"#".repeat(level + 1)} `;
  view.dispatch({
    changes: { from: line.from, to: line.from + removed, insert },
    selection: { anchor: Math.max(line.from + insert.length, head + insert.length - removed) },
    scrollIntoView: true,
    userEvent: "input",
  });
  return true;
}

const COMMANDS = new Map<string, Command>([
  ["undo", undo],
  ["redo", redo],
  ["emDash", insertText("—")],
  ["quotes", wrapQuotes],
  ["tk", insertTk],
  ["heading", cycleHeading],
]);

/**
 * Runs a named editing command (thumb bar): the ones above, or any formatting action
 * (`format/actions.ts`); false when the name is unknown or nothing changed.
 */
export function runCommand(view: EditorView, name: string): boolean {
  const command = COMMANDS.get(name) ?? formatAction(name)?.run;
  return command ? command(view) : false;
}
