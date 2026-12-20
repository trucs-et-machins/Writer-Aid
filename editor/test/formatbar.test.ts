import assert from "node:assert/strict";
import { test } from "node:test";
import { ensureSyntaxTree } from "@codemirror/language";
import { EditorState } from "@codemirror/state";
import { formatKeys, keyLabel } from "../src/format/actions";
import { docksOn, placeBar } from "../src/format/place";
import { findSizes } from "../src/format/sizes";
import { proseMarkdown } from "../src/language";
import { findRendering } from "../src/render/find";

const space = { top: 100, bottom: 700, left: 0, right: 1000 };
const size = { width: 300, height: 40 };

test("the toolbar sits centred above a selection", () => {
  const spot = placeBar({ top: 300, bottom: 320, left: 400, right: 500 }, space, size);
  assert.deepEqual(spot, { top: 252, left: 300 });
});

test("no room above puts it below; edges keep it on screen", () => {
  const below = placeBar({ top: 110, bottom: 130, left: 0, right: 20 }, space, size);
  assert.deepEqual(below, { top: 138, left: 0 });
  const right = placeBar({ top: 300, bottom: 320, left: 980, right: 990 }, space, size);
  assert.equal(right?.left, 700);
  assert.equal(placeBar({ top: 20, bottom: 40, left: 0, right: 9 }, space, size), null);
});

test("touch screens and narrow windows dock the bar", () => {
  assert.equal(docksOn(true, 1200), true);
  assert.equal(docksOn(false, 375), true);
  assert.equal(docksOn(false, 1200), false);
});

test("shortcuts are the expected ones and leave the app's own alone", () => {
  const keys = formatKeys.map((binding) => binding.key);
  for (const key of ["Mod-b", "Mod-i", "Mod-Shift-x", "Mod-1", "Mod-2", "Mod-3", "Mod-k"]) {
    assert.ok(keys.includes(key), key);
  }
  for (const taken of ["Mod-Shift-h", "Mod-Shift-e", "Mod-Shift-d"]) {
    assert.ok(!keys.includes(taken), taken);
  }
  assert.equal(keyLabel("Mod-Shift-x", false), "Ctrl+Shift+X");
  assert.equal(keyLabel("Mod-1", true), "⌘1");
});

test("size tags pair on one line; a lone tag is text", () => {
  const spans = findSizes("<big>a</big> <small>b <big>c</big></small> <big>d");
  assert.deepEqual(
    spans.map((s) => [s.size, s.open[0], s.close[0]]),
    [
      ["big", 0, 6],
      ["small", 13, 34],
      ["big", 22, 28],
    ],
  );
  assert.deepEqual(findSizes("<big>a\nb</big>"), [], "never across lines");
});

test("rendered Markdown hides size tags and sizes the text", () => {
  const doc = "A <big>loud</big> and <small>quiet</small> word.\n\nEnd.";
  const state = EditorState.create({
    doc,
    selection: { anchor: doc.length },
    extensions: proseMarkdown,
  });
  ensureSyntaxTree(state, doc.length, 5000);
  const found = findRendering(state);
  assert.deepEqual(
    found.markup.map(([from, to]) => doc.slice(from, to)),
    ["<big>", "</big>", "<small>", "</small>"],
  );
  assert.deepEqual(
    found.sizes.map(([from, to, which]) => [doc.slice(from, to), which]),
    [
      ["loud", "big"],
      ["quiet", "small"],
    ],
  );
});
