import { type Extension, StateEffect } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  type PluginValue,
  ViewPlugin,
  type ViewUpdate,
} from "@codemirror/view";
import { error, onSurfaceVariant, outlineVariant } from "../colors";
import { titlesField } from "../state";
import { EMPTY_TITLES } from "../titles";
import { loadDictionaries, type SpellLanguage } from "./load";
import { type Names, namesFor } from "./names";
import { Speller } from "./speller";
import { suggest } from "./suggest";
import { type Word, wordAt, wordsToCheck } from "./words";

/** How an editor checks spelling. */
export interface SpellSettings {
  language: SpellLanguage;
  /** Words the writer added on this device. */
  words: readonly string[];
  /** Where the dictionary files are served, ending with `/`. */
  base: string;
}

/** A misspelled word and what could replace it. */
export interface Misspelling extends Word {
  suggestions: string[];
}

const recheck = StateEffect.define<null>();
const misspelt = Decoration.mark({ class: "cm-wa-misspelt" });
/** Quiet time after typing or scrolling before checking again, in ms. */
const DELAY = 300;
/** Text checked on each side of the visible part, in characters. */
const MARGIN = 2000;

/** The spell checker of each editor, for the context menu. */
const checkers = new WeakMap<EditorView, SpellView>();

class SpellView implements PluginValue {
  decorations: DecorationSet = Decoration.none;
  speller: Speller | null = null;
  readonly language: SpellLanguage;
  private readonly view: EditorView;
  private names: Names;
  private readonly verdicts = new Map<string, boolean>();
  private timer: ReturnType<typeof setTimeout> | undefined;
  private gone = false;

  constructor(view: EditorView, settings: SpellSettings) {
    this.view = view;
    this.language = settings.language;
    this.names = namesFor(view.state.field(titlesField, false) ?? EMPTY_TITLES);
    checkers.set(view, this);
    loadDictionaries(settings.base, settings.language)
      .then((dictionaries) => {
        if (!this.gone && dictionaries.length > 0) {
          this.speller = new Speller(dictionaries, settings.words);
          this.speller.useNames(this.names);
          this.view.dispatch({ effects: recheck.of(null) });
        }
      })
      .catch(() => undefined);
  }

  update(update: ViewUpdate): void {
    if (update.docChanged) {
      this.decorations = this.decorations.map(update.changes);
    }
    const asked = update.transactions.some((tr) => tr.effects.some((e) => e.is(recheck)));
    if (this.renamed(update) || asked) {
      this.decorations = this.build();
    } else if (update.docChanged || update.viewportChanged || update.selectionSet) {
      clearTimeout(this.timer);
      this.timer = setTimeout(() => this.view.dispatch({ effects: recheck.of(null) }), DELAY);
    }
  }

  destroy(): void {
    this.gone = true;
    clearTimeout(this.timer);
    checkers.delete(this.view);
  }

  /** Accepts `word` from now on and checks again at once. */
  addWord(word: string): void {
    this.speller?.addWord(word);
    this.verdicts.clear();
    this.view.dispatch({ effects: recheck.of(null) });
  }

  /** Whether `word`, where it stands, is spelled right. */
  correct(word: Word): boolean {
    if (this.spelled(word.text)) {
      return true;
    }
    const line = this.view.state.doc.lineAt(word.from);
    return this.names.inName(line.text, word.from - line.from, word.to - line.from);
  }

  /** Takes up changed page names; false when the set of names is the same. */
  private renamed(update: ViewUpdate): boolean {
    const titles = update.state.field(titlesField, false);
    if (!titles || titles === update.startState.field(titlesField, false)) {
      return false;
    }
    const names = namesFor(titles);
    if (names.key === this.names.key) {
      return false;
    }
    this.names = names;
    this.speller?.useNames(names);
    this.verdicts.clear();
    return true;
  }

  private spelled(text: string): boolean {
    const speller = this.speller;
    if (!speller) {
      return true;
    }
    let verdict = this.verdicts.get(text);
    if (verdict === undefined) {
      if (this.verdicts.size > 50_000) {
        this.verdicts.clear();
      }
      verdict = speller.correct(text);
      this.verdicts.set(text, verdict);
    }
    return verdict;
  }

  private build(): DecorationSet {
    if (!this.speller) {
      return Decoration.none;
    }
    const { state, viewport } = this.view;
    const from = Math.max(0, viewport.from - MARGIN);
    const to = Math.min(state.doc.length, viewport.to + MARGIN);
    const head = this.view.hasFocus ? state.selection.main.head : -1;
    const marks = wordsToCheck(state, from, to)
      .filter((word) => head !== word.to && !this.correct(word))
      .map((word) => misspelt.range(word.from, word.to));
    return Decoration.set(marks);
  }
}

/** The misspelled word at `pos` with its suggestions, or null. */
export function misspellingAt(view: EditorView, pos: number): Misspelling | null {
  const checker = checkers.get(view);
  const word = wordAt(view.state, pos);
  if (!checker?.speller || !word || checker.correct(word)) {
    return null;
  }
  return { ...word, suggestions: suggest(word.text, checker.speller) };
}

/** The dictionaries this editor checks with, while they are loaded. */
export function spellLanguage(view: EditorView): SpellLanguage | null {
  const checker = checkers.get(view);
  return checker?.speller ? checker.language : null;
}

/** Accepts `word` in this editor at once (the app keeps it for next time). */
export function acceptWord(view: EditorView, word: string): void {
  checkers.get(view)?.addWord(word);
}

const spellTheme = EditorView.theme({
  ".cm-wa-misspelt": {
    textDecoration: `underline wavy ${error}`,
    textDecorationSkipInk: "none",
    textUnderlineOffset: "0.22em",
    textDecorationThickness: "1px",
  },
  ".cm-wa-menu-quiet": { color: onSurfaceVariant },
  ".cm-wa-linkmenu-item:not(.cm-wa-menu-quiet) + .cm-wa-menu-quiet": {
    borderTop: `1px solid ${outlineVariant}`,
  },
});

/** Offline spelling: wavy underlines from bundled dictionaries; never the WebView's checker. */
export function spelling(settings: SpellSettings): Extension {
  if (settings.language === "off") {
    return EditorView.contentAttributes.of({ spellcheck: "true" });
  }
  return [
    ViewPlugin.define((view) => new SpellView(view, settings), {
      decorations: (checker) => checker.decorations,
    }),
    spellTheme,
    EditorView.contentAttributes.of({ spellcheck: "false" }),
  ];
}
