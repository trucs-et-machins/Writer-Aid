import type { EditorState, Line, TransactionSpec } from "@codemirror/state";

/** The block marker at the start of a line: heading, quote, bullet or number, with its space. */
export const LINE_PREFIX = /^(?:#{1,6}[ \t]+|>[ \t]?|[-*+][ \t]+|\d{1,9}[.)][ \t]+)/;

/** A horizontal rule (`---`, `***`, `* * *`): never given a line format. */
const RULE = /^ {0,3}([-*_])(?:[ \t]*\1){2,}[ \t]*$/;

/** A line format: how to recognise it and the marker the `index`-th line gets. */
export interface LineFormat {
  test: RegExp;
  marker: (index: number) => string;
}

/** `#`, `##` or `###`. */
export function headingFormat(level: number): LineFormat {
  return { test: new RegExp(`^#{${level}}[ \\t]+`), marker: () => `${"#".repeat(level)} ` };
}

/** `> ` */
export const quoteFormat: LineFormat = { test: /^>[ \t]?/, marker: () => "> " };

/** `- ` */
export const bulletFormat: LineFormat = { test: /^[-*+][ \t]+/, marker: () => "- " };

/** `1. `, `2. `… */
export const numberFormat: LineFormat = {
  test: /^\d{1,9}[.)][ \t]+/,
  marker: (index) => `${index + 1}. `,
};

/** Whether `text` is a horizontal rule. */
export function isRule(text: string): boolean {
  return RULE.test(text);
}

/** The lines a selection touches that can take a format: not blank, not rules. */
export function formatLines(state: EditorState): Line[] {
  const seen = new Map<number, Line>();
  for (const range of state.selection.ranges) {
    const last = state.doc.lineAt(range.to).number;
    for (let n = state.doc.lineAt(range.from).number; n <= last; n++) {
      const line = state.doc.line(n);
      if (line.text.trim() !== "" && !isRule(line.text)) {
        seen.set(n, line);
      }
    }
  }
  if (seen.size === 0) {
    const line = state.doc.lineAt(state.selection.main.head);
    return isRule(line.text) ? [] : [line];
  }
  return [...seen.values()].sort((a, b) => a.number - b.number);
}

/**
 * Turns `format` on for every touched line, replacing any other block marker; when every
 * line has it already, takes it off.
 */
export function toggleLines(state: EditorState, format: LineFormat): TransactionSpec | null {
  const lines = formatLines(state);
  if (lines.length === 0) {
    return null;
  }
  const on = lines.every((line) => format.test.test(line.text));
  const changes = lines.map((line, index) => {
    const old = (on ? format.test : LINE_PREFIX).exec(line.text)?.[0] ?? "";
    return { from: line.from, to: line.from + old.length, insert: on ? "" : format.marker(index) };
  });
  const set = state.changes(changes);
  return {
    changes: set,
    selection: state.selection.map(set, 1),
    scrollIntoView: true,
    userEvent: "input",
  };
}
