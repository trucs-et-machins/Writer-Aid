import assert from "node:assert/strict";
import { test } from "node:test";
import { Dictionary } from "../src/spell/dictionary";
import { knownAs } from "../src/spell/known";

const AFF = "SET UTF-8\n";
const english = new Dictionary(AFF, "4\nmarket\nMarsh\nThessaly\nport\n");
const french = new Dictionary(AFF, "3\nThessalie\nmarin\nMarin\n");

test("an ordinary word is one whose lowercase form is known", () => {
  assert.deepEqual(knownAs(["Market", "Marin"], [english, french]), {
    Market: "word",
    Marin: "word",
  });
});

test("a word only right with its capital is a name; an unknown one is left out", () => {
  assert.deepEqual(knownAs(["Thessalie", "THESSALY", "Gullmare"], [english, french]), {
    Thessalie: "name",
    THESSALY: "name",
  });
});

test("several words are ordinary only when every one is", () => {
  const answer = knownAs(["Port Market", "Port Marsh", "Port Ervel"], [english]);
  assert.deepEqual(answer, { "Port Market": "word", "Port Marsh": "name" });
});

test("nothing is known without words", () => {
  assert.deepEqual(knownAs(["", "  "], [english]), {});
});
