import type { Dictionary, Found } from "./dictionary";
import type { Names } from "./names";

/** Straight apostrophes, as the dictionaries write them. */
export function straighten(word: string): string {
  return word.replace(/[’ʼ]/g, "'");
}

/** `word` with its first letter in upper case. */
export function capitalize(word: string): string {
  const [first = "", ...rest] = Array.from(word);
  return first.toUpperCase() + rest.join("");
}

/** How a word's letters are cased. */
export type Casing = "lower" | "title" | "upper" | "mixed";

/** The casing of `word`, looking at letters only. */
export function casing(word: string): Casing {
  const lower = word.toLowerCase();
  if (word === lower) {
    return "lower";
  }
  if (word === word.toUpperCase() && Array.from(word).length > 1) {
    return "upper";
  }
  return word === capitalize(lower) ? "title" : "mixed";
}

/** French elisions before a name, as in `wa-domain`'s mentions. */
const ELISION = /^(?:jusqu|lorsqu|puisqu|qu|[cdjlmnst])'/i;

/** A straightened word without its possessive or elision: `Iris's`, `d'Iris`, `jusqu'Iris`. */
export function bareName(word: string): string {
  return word.replace(/'s$/i, "").replace(ELISION, "");
}

/** Checks words against dictionaries, the writer's own words and the names of wiki pages. */
export class Speller {
  /** The dictionaries, most important first. */
  readonly dictionaries: readonly Dictionary[];
  private readonly own: Set<string>;
  private names: Names | null = null;

  /** A checker for these dictionaries and added words. */
  constructor(dictionaries: readonly Dictionary[], own: Iterable<string>) {
    this.dictionaries = dictionaries;
    this.own = new Set([...own].map(straighten));
  }

  /** Adds a word for the rest of this checker's life. */
  addWord(word: string): void {
    this.own.add(straighten(word));
  }

  /** Counts the words of these page names as right, replacing any earlier ones. */
  useNames(names: Names): void {
    this.names = names;
  }

  /** Whether `word` is spelled right: in a dictionary, added, or a name word. */
  correct(word: string): boolean {
    const plain = straighten(word);
    if (this.isOwn(plain) || this.names?.has(plain) || this.found(plain, false)) {
      return true;
    }
    if (plain.includes("-")) {
      const parts = plain.split("-").filter((part) => part !== "");
      return parts.length > 1 && parts.every((part) => this.correct(part));
    }
    return false;
  }

  /** Whether `word` may be offered as a suggestion: spelled right and not a taboo word. */
  suggestable(word: string): boolean {
    return this.found(straighten(word), true);
  }

  private isOwn(word: string): boolean {
    const bare = bareName(word);
    return [word, bare, word.toLowerCase(), bare.toLowerCase()].some((w) => this.own.has(w));
  }

  /** Tries the spelling as written, then as the dictionaries would write it lower-cased. */
  private found(word: string, strict: boolean): boolean {
    const ok = (found: Found): boolean => found === "yes" || (!strict && found === "hidden");
    const kind = casing(word);
    const lower = word.toLowerCase();
    const forms = [word];
    if (kind === "title" || kind === "upper") {
      forms.push(lower);
    }
    if (kind === "upper") {
      forms.push(capitalize(lower));
    }
    return this.dictionaries.some((dictionary) => forms.some((form) => ok(dictionary.find(form))));
  }
}
