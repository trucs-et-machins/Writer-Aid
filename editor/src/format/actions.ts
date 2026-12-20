import type { EditorState, TransactionSpec } from "@codemirror/state";
import type { EditorView, KeyBinding } from "@codemirror/view";
import { clearFormatting } from "./clear";
import { big, bold, italic, small, strike, toggleInline } from "./inline";
import { sceneBreak, startLink } from "./insert";
import { bulletFormat, headingFormat, numberFormat, quoteFormat, toggleLines } from "./lines";

/** An editing command on a view; true when it ran. */
export type Command = (view: EditorView) => boolean;

/** One formatting action: its command name, what menus say, its button face and key. */
export interface FormatAction {
  name: string;
  label: string;
  /** Text on the selection toolbar's button. */
  glyph: string;
  /** CodeMirror key, `Mod` = Ctrl (Cmd on a Mac). */
  key?: string;
  run: Command;
}

function apply(make: (state: EditorState) => TransactionSpec | null): Command {
  return (view) => {
    const spec = make(view.state);
    if (spec) {
      view.dispatch(spec);
    }
    return spec !== null;
  };
}

function action(
  name: string,
  label: string,
  glyph: string,
  run: Command,
  key?: string,
): FormatAction {
  return key ? { name, label, glyph, run, key } : { name, label, glyph, run };
}

const heading = (level: number): Command => apply((s) => toggleLines(s, headingFormat(level)));

/** Every formatting action, in menu order. */
export const FORMATS: readonly FormatAction[] = [
  action(
    "bold",
    "Bold",
    "B",
    apply((s) => toggleInline(s, bold)),
    "Mod-b",
  ),
  action(
    "italic",
    "Italic",
    "I",
    apply((s) => toggleInline(s, italic)),
    "Mod-i",
  ),
  action(
    "strike",
    "Strikethrough",
    "S",
    apply((s) => toggleInline(s, strike)),
    "Mod-Shift-x",
  ),
  action(
    "big",
    "Larger text",
    "A",
    apply((s) => toggleInline(s, big, small)),
  ),
  action(
    "small",
    "Smaller text",
    "a",
    apply((s) => toggleInline(s, small, big)),
  ),
  action("h1", "Heading 1", "H1", heading(1), "Mod-1"),
  action("h2", "Heading 2", "H2", heading(2), "Mod-2"),
  action("h3", "Heading 3", "H3", heading(3), "Mod-3"),
  action(
    "quote",
    "Quote",
    "“",
    apply((s) => toggleLines(s, quoteFormat)),
  ),
  action(
    "bullets",
    "Bulleted list",
    "•",
    apply((s) => toggleLines(s, bulletFormat)),
  ),
  action(
    "numbers",
    "Numbered list",
    "1.",
    apply((s) => toggleLines(s, numberFormat)),
  ),
  action("sceneBreak", "Scene break", "* *", sceneBreak),
  action("link", "Link to page…", "[[", startLink, "Mod-k"),
  action("clear", "Clear formatting", "Tx", apply(clearFormatting)),
];

/** The action called `name`. */
export function formatAction(name: string): FormatAction | undefined {
  return FORMATS.find((item) => item.name === name);
}

/** Keyboard shortcuts of the actions that have one. */
export const formatKeys: readonly KeyBinding[] = FORMATS.flatMap((item) =>
  item.key ? [{ key: item.key, run: item.run, preventDefault: true }] : [],
);

/** A key as the writer reads it: `Ctrl+Shift+X`, or `⌘⇧X` on a Mac. */
export function keyLabel(key: string, mac: boolean): string {
  const parts = key.split("-");
  const last = (parts.pop() ?? "").toUpperCase();
  if (mac) {
    return `${parts.map((p) => (p === "Shift" ? "⇧" : "⌘")).join("")}${last}`;
  }
  return [...parts.map((p) => (p === "Mod" ? "Ctrl" : p)), last].join("+");
}
