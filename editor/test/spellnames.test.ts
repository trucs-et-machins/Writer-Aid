import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { affixEncoding } from "../src/spell/aff";
import { Dictionary } from "../src/spell/dictionary";
import { type Names, namesFor } from "../src/spell/names";
import { Speller } from "../src/spell/speller";
import { wordsIn } from "../src/spell/words";
import { indexTitles, type PageTitle } from "../src/titles";

function page(title: string, aliases: string[] = [], kind = "character"): PageTitle {
  return { id: title, title, kind, aliases };
}

function names(...pages: PageTitle[]): Names {
  return namesFor(indexTitles(pages));
}

function read(name: string, ext: string): string {
  const bytes = readFileSync(`../crates/ui/assets/dict/${name}.${ext}`);
  const encoding = affixEncoding(new TextDecoder("latin1").decode(bytes.subarray(0, 4096)));
  return new TextDecoder(encoding).decode(bytes);
}

const load = (name: string): Dictionary => new Dictionary(read(name, "aff"), read(name, "dic"));
const english = [load("en_US"), load("en_GB")];
const french = [load("fr")];

/** The words the editor would underline in `line`. */
function wrong(line: string, known: Names, dictionaries = english, own: string[] = []): string[] {
  const speller = new Speller(dictionaries, own);
  speller.useNames(known);
  return wordsIn(line, 0, [])
    .filter((word) => !speller.correct(word.text) && !known.inName(line, word.from, word.to))
    .map((word) => word.text);
}

const CAST = names(
  page("Vantongeren", ["Oyelaran", "McKay"]),
  page("Thessaly Quorve", [], "place"),
  page("O’Neill", ["zorblat"], "my-own-kind"),
  page("Éloïse Brandt-Qwyll"),
  page("Xanthe", [], "map"),
);

test("titles and aliases count, with possessives and elisions", () => {
  const right = "Vantongeren Oyelaran’s Quorve's Thessaly McKay Xanthe";
  assert.deepEqual(wrong(right, CAST), []);
  const elided = "l’Oyelaran d’Vantongeren qu’Éloïse jusqu’Éloïse lorsqu'Xanthe puisqu’Quorve";
  assert.deepEqual(wrong(elided, CAST, french), []);
  assert.deepEqual(wrong("Zorblat", names(page("la zorblat"))), []);
  assert.deepEqual(wrong("Vantongerens Oyelarans", CAST), ["Vantongerens", "Oyelarans"]);
});

test("capitals: as written, lowercase names capitalised, anything in all capitals", () => {
  assert.deepEqual(wrong("zorblat Zorblat ZORBLAT MCKAY THESSALY O'NEILL", CAST), []);
  assert.deepEqual(wrong("thessaly Mckay vantongeren", CAST), ["thessaly", "Mckay", "vantongeren"]);
});

test("hyphens, O’Neill and accents, composed or not", () => {
  const line = "O’Neill O'Neill Brandt-Qwyll Qwyll Éloïse Brandt-Vantongeren";
  assert.deepEqual(wrong(line, CAST), []);
  assert.deepEqual(wrong(line.normalize("NFD"), CAST), []);
  assert.deepEqual(wrong("Éloïse", names(page("Éloïse".normalize("NFD")))), []);
  assert.deepEqual(wrong("Brandt-Qwyl", CAST), ["Brandt-Qwyl"]);
});

test("a small word of a title is right only inside the full name", () => {
  const known = names(page("Tour de Sel"), page("la Vouivre des Orques"));
  const us = english.slice(0, 1);
  assert.deepEqual(wrong("de", known, us), ["de"]);
  assert.deepEqual(wrong("The Tour de Sel stood. Tour de Sel’s door", known, us), []);
  assert.deepEqual(wrong("TOUR DE SEL", known, us), []);
  assert.deepEqual(wrong("La Vouivre des Orques", known, us), []);
  assert.deepEqual(wrong("the Orques", known, us), []);
  assert.deepEqual(wrong("tour de Sel", known, us), ["de"]);
  assert.deepEqual(wrong("Tour de Selqz", known, us), ["de", "Selqz"]);
  assert.deepEqual(wrong("Tour de", known, us), ["de"]);
});

test("a first name that is also a common word elsewhere is right on its own", () => {
  const known = names(page("Sera Quorve"), page("Ceux de Vael"));
  assert.deepEqual(wrong("Sera’s lamp, and Ceux", known, english.slice(0, 1)), []);
  assert.deepEqual(wrong("sera", known, english.slice(0, 1)), ["sera"]);
  const vael = names(page("Hof der Vael"));
  assert.deepEqual(wrong("Vael, der", vael, english.slice(0, 1)), ["der"]);
});

test("a name that is a misspelling is accepted; added words still work", () => {
  assert.deepEqual(wrong("recieve", names()), ["recieve"]);
  assert.deepEqual(wrong("recieve", names(page("recieve"))), []);
  assert.deepEqual(wrong("Vantongeren Pellq", names(page("Pellq")), english, ["Vantongeren"]), []);
});

test("manuscript and other non-wiki kinds give no names", () => {
  const kinds = "book part chapter scene capture template note calendar dictionary".split(" ");
  const known = names(...kinds.map((kind, at) => page(`Zzkq${"x".repeat(at + 1)}`, [], kind)));
  assert.equal(known.key, "");
  assert.deepEqual(wrong("Zzkqx", known), ["Zzkqx"]);
});

test("renaming or trashing a page changes the key; other changes do not", () => {
  const before = names(page("Pellq"), page("Quorve"));
  assert.equal(names(page("Quorve", [], "place"), page("Pellq")).key, before.key);
  const renamed = names(page("Pellqa"), page("Quorve"));
  const trashed = names(page("Quorve"));
  assert.ok(renamed.key !== before.key);
  assert.ok(trashed.key !== before.key);
  assert.deepEqual(wrong("Pellq", renamed), ["Pellq"]);
  assert.deepEqual(wrong("Pellq", trashed), ["Pellq"]);
});

test("two thousand pages build quickly and once", () => {
  const titles = indexTitles(
    Array.from({ length: 2000 }, (_, at) =>
      page(`Name${at} of the Vale`, [`Alias${at}`, `Éloïse ${at}-Marr`]),
    ),
  );
  const start = performance.now();
  const built = namesFor(titles);
  assert.ok(performance.now() - start < 500);
  assert.equal(namesFor(titles), built);
});
