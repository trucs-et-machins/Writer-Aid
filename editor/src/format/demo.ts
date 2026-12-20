import type { EditorView } from "@codemirror/view";
import { LINE_PREFIX } from "./lines";

/** Three words in the middle of the first plain line of at least eight words. */
function pickWords(view: EditorView): [number, number] | null {
  const { doc } = view.state;
  for (let n = 1; n <= Math.min(doc.lines, 60); n++) {
    const line = doc.line(n);
    if (LINE_PREFIX.test(line.text) || line.text.includes("[[")) {
      continue;
    }
    const words = [...line.text.matchAll(/[\p{L}’']+/gu)];
    const first = words[3];
    const last = words[5];
    if (words.length >= 8 && first && last) {
      return [line.from + first.index, line.from + last.index + last[0].length];
    }
  }
  return null;
}

/**
 * For screenshots: selects a few words and shows the selection toolbar (`format`) or the
 * formatting menu (`formatmenu`, as a right-click there would). False when there is no suitable text yet.
 */
export function showFormatDemo(view: EditorView, which: string): boolean {
  const words = pickWords(view);
  if (!words) {
    return false;
  }
  view.focus();
  view.dispatch({ selection: { anchor: words[0], head: words[1] }, scrollIntoView: true });
  if (which === "formatmenu") {
    requestAnimationFrame(() => {
      const at = view.coordsAtPos(words[1]);
      if (at) {
        const init = { bubbles: true, cancelable: true, clientX: at.right, clientY: at.bottom };
        view.contentDOM.dispatchEvent(new MouseEvent("contextmenu", init));
      }
    });
  }
  return true;
}
