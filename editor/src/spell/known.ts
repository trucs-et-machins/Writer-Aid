import type { Dictionary } from "./dictionary";
import { capitalize, straighten } from "./speller";

/** An ordinary word, or one that is only right with its capital. */
export type Known = "word" | "name";

type Lookup = Pick<Dictionary, "find">;

function knownWord(word: string, dictionaries: readonly Lookup[]): Known | null {
  const lower = word.toLowerCase();
  const found = (form: string): boolean => dictionaries.some((one) => one.find(form) !== "no");
  if (found(lower)) {
    return "word";
  }
  return found(word) || found(capitalize(lower)) ? "name" : null;
}

/**
 * What the dictionaries know of each of `words`, as written in a text; the unknown ones are
 * left out. Several words (`Port Ervel`) are ordinary only when every one is.
 */
export function knownAs(
  words: readonly string[],
  dictionaries: readonly Lookup[],
): Record<string, Known> {
  const answer: [string, Known][] = [];
  for (const text of words) {
    const parts = straighten(text.normalize("NFC")).split(/\s+/).filter(Boolean);
    const each = parts.map((part) => knownWord(part, dictionaries));
    if (each.length > 0 && !each.includes(null)) {
      answer.push([text, each.every((known) => known === "word") ? "word" : "name"]);
    }
  }
  return Object.fromEntries(answer);
}
