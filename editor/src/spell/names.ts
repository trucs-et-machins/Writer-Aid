import type { Titles } from "../titles";
import { bareName, capitalize, straighten } from "./speller";
import { WORD } from "./words";

/** The words of the wiki pages' names, which count as spelled right. */
export interface Names {
  /** Equal for two sets of the same names. */
  readonly key: string;
  /** Whether `word`, or its bare form, is a name word as cased. */
  has(word: string): boolean;
  /** Whether the word at `from`–`to` of `line` is a small word inside a full name there. */
  inName(line: string, from: number, to: number): boolean;
}

/** A full name holding a small word, and where in the name that word starts. */
interface Place {
  form: string;
  at: number;
}

/**
 * Page kinds whose titles are not names; every other kind's are. The same list as `is_name_kind`
 * in `crates/domain/src/kind.rs`.
 */
const NOT_NAMES = new Set(
  "book part chapter scene capture template note calendar dictionary".split(" "),
);
/**
 * Articles and linking words of titles: never right on their own because a title has them.
 * Words that are also first names (`May`, `Will`, `Sera`) stay out of the list.
 */
const SMALL = new Set(
  (
    "a an and as at by for from in into of on or the to with " +
    "à au aux chez d dans de des du en et l la le les ou par pour sans sous sur un une " +
    "da das dei del della den der di do dos du el las los van von y"
  ).split(" "),
);
const LETTER = /^[\p{L}\p{M}\p{N}]/u;
const LAST_LETTER = /[\p{L}\p{M}\p{N}]$/u;

const plain = (text: string): string => straighten(text.normalize("NFC"));

/** A name or word as it may be written: as is, capitalised if lowercase, in capitals. */
function forms(text: string): string[] {
  const first = text.charAt(0);
  const capital = first === first.toUpperCase() ? [] : [capitalize(text)];
  return [text, ...capital, text.toUpperCase()];
}

/** Adds a word of a name, its bare form and its hyphenated parts, but no small word. */
function addWord(token: string, words: Set<string>): void {
  const parts = token.includes("-") ? token.split("-") : [];
  for (const word of [token, bareName(token), ...parts]) {
    if (!SMALL.has(bareName(word).toLowerCase())) {
      for (const form of forms(word)) {
        words.add(form);
      }
    }
  }
}

/** Remembers where each small word of one name stands in it. */
function place(name: string, places: Map<string, Place[]>): void {
  for (const form of forms(name)) {
    for (const match of form.matchAll(WORD)) {
      if (SMALL.has(match[0].toLowerCase())) {
        const list = places.get(match[0]) ?? [];
        list.push({ form, at: match.index });
        places.set(match[0], list);
      }
    }
  }
}

/** Whether `form` stands as whole words at `start` of `text`. */
function standsAt(text: string, form: string, start: number): boolean {
  return (
    start >= 0 &&
    text.startsWith(form, start) &&
    !LAST_LETTER.test(text.slice(0, start)) &&
    !LETTER.test(text.slice(start + form.length))
  );
}

function build(list: readonly string[]): Names {
  const tokens = new Set<string>();
  const places = new Map<string, Place[]>();
  let longest = 0;
  for (const name of list) {
    let small = false;
    for (const token of name.match(WORD) ?? []) {
      tokens.add(token);
      small ||= SMALL.has(token.toLowerCase());
    }
    if (small) {
      place(name, places);
    }
    longest = Math.max(longest, name.length);
  }
  const words = new Set<string>();
  for (const token of tokens) {
    addWord(token, words);
  }
  const reach = 2 * longest;
  return {
    key: list.join("\n"),
    has: (word) => {
      const text = plain(word);
      return words.has(text) || words.has(bareName(text));
    },
    inName: (line, from, to) => {
      const word = plain(line.slice(from, to));
      const found = [word, bareName(word)].flatMap((part) =>
        (places.get(part) ?? []).map(({ form, at }) => ({ form, at: at - word.indexOf(part) })),
      );
      if (found.length === 0) {
        return false;
      }
      const before = plain(line.slice(Math.max(0, from - reach), from));
      const text = before + word + plain(line.slice(to, to + reach));
      return found.some(({ form, at }) => standsAt(text, form, before.length - at));
    },
  };
}

const built = new WeakMap<Titles, Names>();

/** The names of the wiki pages in `titles`, worked out once for each. */
export function namesFor(titles: Titles): Names {
  let names = built.get(titles);
  if (!names) {
    const list = titles.names
      .filter((name) => !NOT_NAMES.has(name.page.kind))
      .map((name) => plain(name.text).trim())
      .filter((name) => name !== "");
    names = build([...new Set(list)].sort());
    built.set(titles, names);
  }
  return names;
}
