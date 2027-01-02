import { DEFAULT_CONFIG, parseConfig } from "./config";
import { Instance } from "./instance";
import { knownAs } from "./spell/known";
import { loadDictionaries } from "./spell/load";
import type { Emit } from "./state";

const editors = new Map<number, Instance>();
let nextHandle = 1;

function guarded(onEvent: Emit): Emit {
  return (type, data) => {
    try {
      onEvent(type, data);
    } catch (problem) {
      reportError(problem);
    }
  };
}

/** Creates an editor in `el` and returns its handle. Events: see `AGENTS.md`. */
function mount(el: HTMLElement, configJson: string, onEvent: Emit): number {
  const handle = nextHandle;
  nextHandle += 1;
  editors.set(handle, new Instance(el, parseConfig(configJson, DEFAULT_CONFIG), guarded(onEvent)));
  return handle;
}

/** Replaces the text and starts a fresh undo history; the current text is a no-op. */
function setDoc(handle: number, doc: string): void {
  editors.get(handle)?.setDoc(doc);
}

/** Changes the text where it differs, keeping the cursor, scrolling and undo history. */
function updateDoc(handle: number, doc: string): void {
  editors.get(handle)?.updateDoc(doc);
}

/** The full text; empty for an unknown handle. */
function getDoc(handle: number): string {
  return editors.get(handle)?.getDoc() ?? "";
}

/** Merges a partial JSON config into the current one. */
function setConfig(handle: number, partialConfigJson: string): void {
  editors.get(handle)?.setConfig(partialConfigJson);
}

/** Replaces the known pages: a JSON array of `{id, title, kind, aliases}`. */
function setTitles(handle: number, titlesJson: string): void {
  editors.get(handle)?.setTitles(titlesJson);
}

/** Highlights reading marks: a JSON array of `{from, to, kind, note}`, UTF-8 byte offsets. */
function setMarks(handle: number, marksJson: string): void {
  editors.get(handle)?.setMarks(marksJson);
}

/** Answers a `peek` event: a JSON `{id, title, kind, trashed, summary, excerpt}` or `{id, gone}`. */
function setPeek(handle: number, peekJson: string): void {
  editors.get(handle)?.setPeek(peekJson);
}

/** Opens the first card of a source (`spell`, `mark`, `lens`, `link`) once it shows. */
function showTip(handle: number, source: string): void {
  editors.get(handle)?.showTip(source);
}

/** Runs a thumb-bar command by name; false when unknown. */
function exec(handle: number, command: string): boolean {
  return editors.get(handle)?.exec(command) ?? false;
}

/** Focuses the text. */
function focus(handle: number): void {
  editors.get(handle)?.focus();
}

/** Moves the cursor to a UTF-8 byte offset. */
function setCursor(handle: number, offset: number): void {
  editors.get(handle)?.setCursor(offset);
}

/** Inserts text at a UTF-8 byte offset, as an edit with an undo step of its own; selects it. */
function insertAt(handle: number, offset: number, text: string): void {
  editors.get(handle)?.insertAt(offset, text);
}

/** Where the cursor or selection starts, as a UTF-8 byte offset; -1 for an unknown handle. */
function getCursor(handle: number): number {
  return editors.get(handle)?.getCursor() ?? -1;
}

/** Removes the editor; its handle becomes invalid. */
function destroy(handle: number): void {
  editors.get(handle)?.destroy();
  editors.delete(handle);
}

/**
 * What the two bundled languages know of each word of a JSON array: a JSON object word →
 * `"word"` or `"name"`, unknown words left out. Rejects when no dictionary loads.
 */
async function knownWords(wordsJson: string, base: string): Promise<string> {
  const { dictionaries: path } = parseConfig(
    JSON.stringify({ dictionaries: base }),
    DEFAULT_CONFIG,
  );
  const dictionaries = await loadDictionaries(path, "both");
  if (dictionaries.length === 0) {
    throw new Error("dictionary missing");
  }
  const words: unknown = JSON.parse(wordsJson);
  const list = Array.isArray(words) ? words.filter((word) => typeof word === "string") : [];
  return JSON.stringify(knownAs(list, dictionaries));
}

/** The editor API, bound by the Rust UI with `#[wasm_bindgen(js_namespace = WaEditor)]`. */
export const WaEditor = Object.freeze({
  mount,
  setDoc,
  updateDoc,
  getDoc,
  setConfig,
  setTitles,
  setMarks,
  setPeek,
  showTip,
  exec,
  focus,
  setCursor,
  getCursor,
  insertAt,
  destroy,
  knownWords,
});

Object.assign(globalThis, { WaEditor });
