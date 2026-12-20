import { type EditorView, ViewPlugin, type ViewUpdate } from "@codemirror/view";
import { visibleSpace } from "../tip/space";
import { formatAction } from "./actions";
import { docksOn, placeBar, type Spot } from "./place";

/** The selection toolbar's buttons, in order. */
const BAR = [
  "bold",
  "italic",
  "strike",
  "big",
  "small",
  "h1",
  "h2",
  "h3",
  "quote",
  "bullets",
  "link",
  "clear",
];

/** Whether the main pointer is a finger (phones, tablets). */
export function coarsePointer(): boolean {
  return typeof matchMedia === "function" && matchMedia("(pointer: coarse)").matches;
}

/** Buttons for the named actions; they never take the focus, so the selection stays. */
export function glyphButtons(
  view: EditorView,
  names: readonly string[],
  after: () => void,
): HTMLElement[] {
  return names.flatMap((name) => {
    const action = formatAction(name);
    if (!action) {
      return [];
    }
    const button = document.createElement("button");
    button.type = "button";
    button.className = `cm-wa-glyph cm-wa-glyph-${name}`;
    button.setAttribute("aria-label", action.label);
    button.textContent = action.glyph;
    const keep = (event: Event): void => event.preventDefault();
    button.addEventListener("pointerdown", keep);
    button.addEventListener("mousedown", keep);
    button.addEventListener("click", () => {
      after();
      action.run(view);
      view.focus();
    });
    return [button];
  });
}

type Shown = Spot | "docked" | null;

class SelectionBar {
  private readonly holder = document.createElement("div");
  private readonly bar = document.createElement("div");
  private pressed = false;
  private hushed = false;

  constructor(private readonly view: EditorView) {
    this.bar.className = "cm-wa-formatbar";
    this.bar.setAttribute("role", "toolbar");
    this.bar.setAttribute("aria-label", "Formatting");
    this.bar.append(...glyphButtons(view, BAR, () => undefined));
    this.holder.className = view.themeClasses;
    this.holder.append(this.bar);
    document.body.append(this.holder);
    this.show(null);
    view.contentDOM.addEventListener("pointerdown", this.onPress);
    view.dom.addEventListener("contextmenu", this.onMenu);
    document.addEventListener("pointerup", this.onRelease, true);
    window.addEventListener("scroll", this.onScroll, true);
  }

  update(update: ViewUpdate): void {
    if (update.selectionSet) {
      this.hushed = false;
    }
    if (this.holder.className !== update.view.themeClasses) {
      this.holder.className = update.view.themeClasses;
    }
    const moved = update.geometryChanged || update.viewportChanged || update.focusChanged;
    if (update.selectionSet || update.docChanged || moved) {
      this.schedule();
    }
  }

  destroy(): void {
    this.view.contentDOM.removeEventListener("pointerdown", this.onPress);
    this.view.dom.removeEventListener("contextmenu", this.onMenu);
    document.removeEventListener("pointerup", this.onRelease, true);
    window.removeEventListener("scroll", this.onScroll, true);
    this.holder.remove();
  }

  private readonly onPress = (): void => {
    this.pressed = true;
    this.show(null);
  };

  private readonly onRelease = (): void => {
    if (this.pressed) {
      this.pressed = false;
      this.schedule();
    }
  };

  private readonly onMenu = (): void => {
    this.hushed = true;
    this.show(null);
  };

  private readonly onScroll = (): void => this.schedule();

  private schedule(): void {
    this.view.requestMeasure({ key: this, read: () => this.measure(), write: (s) => this.show(s) });
  }

  private measure(): Shown {
    const { view } = this;
    const range = view.state.selection.main;
    if (range.empty || !view.hasFocus || this.pressed || this.hushed) {
      return null;
    }
    if (docksOn(coarsePointer(), innerWidth)) {
      return "docked";
    }
    const start = view.coordsAtPos(range.from, 1);
    const end = view.coordsAtPos(range.to, -1);
    if (!(start && end)) {
      return null;
    }
    const oneLine = Math.abs(start.top - end.top) < 2;
    const box = oneLine
      ? { top: start.top, bottom: end.bottom, left: start.left, right: end.right }
      : { top: start.top, bottom: start.bottom, left: start.left, right: start.left };
    const size = { width: this.bar.offsetWidth, height: this.bar.offsetHeight };
    return placeBar(box, visibleSpace(view), size);
  }

  private show(shown: Shown): void {
    this.bar.classList.toggle("cm-wa-formatbar-docked", shown === "docked");
    this.bar.classList.toggle("cm-wa-formatbar-off", shown === null);
    const spot = typeof shown === "object" && shown !== null ? shown : null;
    this.bar.style.top = spot ? `${spot.top}px` : "";
    this.bar.style.left = spot ? `${spot.left}px` : "";
  }
}

/**
 * The selection toolbar: over a selection on desktop, docked at the bottom on touch screens
 * (above the thumb bar and keyboard: `--wa-formatbar-bottom`), never over the system's menu.
 */
export const selectionBar = ViewPlugin.fromClass(SelectionBar);
