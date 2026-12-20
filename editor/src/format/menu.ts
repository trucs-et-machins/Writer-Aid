import type { EditorView } from "@codemirror/view";
import { closeMenu, type MenuEntry, showMenu } from "../menu";
import { formatAction, keyLabel } from "./actions";
import { glyphButtons } from "./bar";

/** Formats in the menu's top row of buttons. */
const ROW = ["bold", "italic", "strike", "big", "small"];
/** Formats listed under it, with their shortcuts. */
const LIST = ["h1", "h2", "h3", "quote", "bullets", "numbers", "sceneBreak", "link", "clear"];

function isMac(): boolean {
  return /Mac|iPhone|iPad/.test(navigator.platform);
}

function copy(text: string): void {
  navigator.clipboard?.writeText(text).catch(() => undefined);
}

/** Cut, Copy (with a selection) and Paste: the WebView's own menu is replaced. */
function clipboardItems(view: EditorView, hint: (key: string) => string): MenuEntry[] {
  const { from, to } = view.state.selection.main;
  const text = view.state.sliceDoc(from, to);
  const items: MenuEntry[] = [];
  if (from < to) {
    items.push([
      "Cut",
      () => {
        copy(text);
        view.dispatch({ changes: { from, to }, userEvent: "delete.cut" });
      },
      hint("Mod-x"),
    ]);
    items.push(["Copy", () => copy(text), hint("Mod-c")]);
  }
  const paste = (): void => {
    navigator.clipboard
      ?.readText()
      .then((pasted) =>
        view.dispatch(view.state.replaceSelection(pasted), { userEvent: "input.paste" }),
      )
      .catch(() => undefined);
  };
  items.push(["Paste", paste, hint("Mod-v")]);
  return items;
}

/** The menu's entries: formats with shortcuts, a separator, then the clipboard. */
export function formatEntries(view: EditorView, mac = isMac()): MenuEntry[] {
  const hint = (key: string): string => keyLabel(key, mac);
  const formats: MenuEntry[] = LIST.flatMap((name) => {
    const action = formatAction(name);
    if (!action) {
      return [];
    }
    const run = (): void => {
      action.run(view);
      view.focus();
    };
    return [action.key ? [action.label, run, hint(action.key)] : [action.label, run]];
  });
  return [...formats, null, ...clipboardItems(view, hint)];
}

/**
 * The formatting menu at the pointer (desktop right-click). A click outside the selection
 * first moves the cursor there, so the format lands where the writer pointed.
 */
export function showFormatMenu(view: EditorView, x: number, y: number): void {
  const pos = view.posAtCoords({ x, y });
  const range = view.state.selection.main;
  if (pos !== null && (pos < range.from || pos > range.to)) {
    view.dispatch({ selection: { anchor: pos } });
  }
  const row = document.createElement("div");
  row.className = "cm-wa-menu-row";
  row.append(...glyphButtons(view, ROW, () => closeMenu(view)));
  const entries = formatEntries(view);
  showMenu(view, entries, x, y, entries.indexOf(null) + 1, row);
}
