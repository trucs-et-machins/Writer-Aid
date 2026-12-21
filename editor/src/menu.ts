import type { EditorView } from "@codemirror/view";
import { visibleSpace } from "./tip/space";

/** One entry of the editor's own context menu: its label, what it does, its shortcut. */
export type MenuItem = [label: string, run: () => void, hint?: string];

/** A menu line: an item, or `null` for a separator. */
export type MenuEntry = MenuItem | null;

/** The open menu of each editor and the listener that closes it from outside. */
const open = new WeakMap<EditorView, { menu: HTMLElement; away: (event: Event) => void }>();

/** Closes the editor's context menu, if open. */
export function closeMenu(view: EditorView): void {
  const shown = open.get(view);
  if (!shown) {
    return;
  }
  open.delete(view);
  shown.menu.remove();
  document.removeEventListener("pointerdown", shown.away, true);
  document.removeEventListener("keydown", shown.away, true);
  view.scrollDOM.removeEventListener("scroll", shown.away);
}

function item([label, , hint]: MenuItem, run: () => void, quiet: boolean): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = quiet ? "cm-wa-linkmenu-item cm-wa-menu-quiet" : "cm-wa-linkmenu-item";
  button.setAttribute("role", "menuitem");
  button.textContent = label;
  if (hint) {
    const keys = document.createElement("span");
    keys.className = "cm-wa-menu-keys";
    keys.textContent = hint;
    button.append(keys);
  }
  button.addEventListener("pointerdown", (event) => event.preventDefault());
  button.addEventListener("click", run);
  return button;
}

function separator(): HTMLElement {
  const line = document.createElement("div");
  line.className = "cm-wa-menu-sep";
  line.setAttribute("role", "separator");
  return line;
}

/** Keeps the menu inside the editor and the window: left of or above the pointer if needed. */
function fit(view: EditorView, menu: HTMLElement, x: number, y: number): void {
  menu.style.left = "0px";
  menu.style.top = "0px";
  const box = view.dom.getBoundingClientRect();
  const space = visibleSpace(view);
  const right = Math.min(box.right, space.right);
  const left = Math.max(box.left, Math.min(x, right - menu.offsetWidth)) - box.left;
  const down = y + menu.offsetHeight <= space.bottom;
  const top = down ? y : Math.max(space.top, y - menu.offsetHeight);
  menu.style.left = `${left}px`;
  menu.style.top = `${top - box.top}px`;
}

/**
 * Shows `items` at the pointer (`x`, `y`); a scroll, Escape or a tap elsewhere closes it.
 * Items from `quietFrom` on are drawn as secondary actions; `head` (a row of buttons) goes first.
 */
export function showMenu(
  view: EditorView,
  items: readonly MenuEntry[],
  x: number,
  y: number,
  quietFrom = items.length,
  head?: HTMLElement,
): void {
  closeMenu(view);
  const menu = document.createElement("div");
  menu.className = "cm-wa-linkmenu";
  menu.setAttribute("role", "menu");
  if (head) {
    menu.append(head);
  }
  items.forEach((entry, index) => {
    if (entry === null) {
      menu.append(separator());
      return;
    }
    const action = (): void => {
      closeMenu(view);
      entry[1]();
    };
    menu.append(item(entry, action, index >= quietFrom));
  });
  const away = (event: Event): void => {
    const inside = event.target instanceof Node && menu.contains(event.target);
    const escaped = event instanceof KeyboardEvent && event.key === "Escape";
    if (event.type === "scroll" || escaped || (event.type === "pointerdown" && !inside)) {
      closeMenu(view);
    }
  };
  open.set(view, { menu, away });
  view.dom.append(menu);
  fit(view, menu, x, y);
  document.addEventListener("pointerdown", away, true);
  document.addEventListener("keydown", away, true);
  view.scrollDOM.addEventListener("scroll", away);
}
