import assert from "node:assert/strict";
import { test } from "node:test";
import { ensureSyntaxTree } from "@codemirror/language";
import { EditorSelection, EditorState, type TransactionSpec } from "@codemirror/state";
import { clearFormatting } from "../src/format/clear";
import { big, bold, italic, small, strike, toggleInline } from "../src/format/inline";
import { headingFormat, numberFormat, quoteFormat, toggleLines } from "../src/format/lines";
import { proseMarkdown } from "../src/language";

/** `doc` with `{` and `}` marking the selection (`|` a bare cursor). */
function make(marked: string): EditorState {
  const cursor = marked.indexOf("|");
  const from = cursor >= 0 ? cursor : marked.indexOf("{");
  const to = cursor >= 0 ? cursor : marked.indexOf("}") - 1;
  const doc = marked.replace(/[{}|]/g, "");
  const state = EditorState.create({
    doc,
    selection: EditorSelection.single(from, to),
    extensions: proseMarkdown,
  });
  ensureSyntaxTree(state, doc.length, 5000);
  return state;
}

/** The text after `run`, with the selection marked the same way. */
function after(marked: string, run: (state: EditorState) => TransactionSpec | null): string {
  const state = make(marked);
  const spec = run(state);
  const next = spec ? state.update(spec).state : state;
  const { from, to } = next.selection.main;
  const doc = next.doc.toString();
  if (from === to) {
    return `${doc.slice(0, from)}|${doc.slice(from)}`;
  }
  return `${doc.slice(0, from)}{${doc.slice(from, to)}}${doc.slice(to)}`;
}

const inline =
  (format: typeof bold, other: typeof bold | null = null) =>
  (s: EditorState) =>
    toggleInline(s, format, other);

test("bold, italic and strike go on and come off", () => {
  assert.equal(after("She {ran} home.", inline(bold)), "She **{ran}** home.");
  assert.equal(after("She **{ran}** home.", inline(bold)), "She {ran} home.");
  assert.equal(
    after("She {**ran**} home.", inline(bold)),
    "She {ran} home.",
    "markers selected too",
  );
  assert.equal(after("She {ran} home.", inline(italic)), "She *{ran}* home.");
  assert.equal(after("She _{ran}_ home.", inline(italic)), "She {ran} home.", "underscores count");
  assert.equal(after("She {ran} home.", inline(strike)), "She ~~{ran}~~ home.");
  assert.equal(after("She ~~{ran}~~ home.", inline(strike)), "She {ran} home.");
});

test("italic nests with bold both ways", () => {
  assert.equal(after("**{ran}**", inline(italic)), "***{ran}***");
  assert.equal(after("***{ran}***", inline(italic)), "**{ran}**");
  assert.equal(after("***{ran}***", inline(bold)), "*{ran}*");
  assert.equal(after("*{ran}*", inline(bold)), "***{ran}***");
});

test("a bare cursor formats its word, or opens an empty pair", () => {
  assert.equal(after("She r|an home.", inline(bold)), "She **r|an** home.");
  assert.equal(after("She |", inline(italic)), "She *|*");
  assert.equal(after("She *|*", inline(italic)), "She |");
});

test("across lines each line is wrapped, without its block marker", () => {
  assert.equal(after("# {One\nTwo} three", inline(bold)), "# **{One**\n**Two}** three");
  assert.equal(after("{**One**\n**Two**}", inline(bold)), "{One\nTwo}", "all on: all off");
  assert.equal(
    after("{**One**\nTwo}", inline(bold)),
    "{**One**\n**Two}**",
    "mixed: all on, the text stays selected",
  );
});

test("size tags toggle, and one size replaces the other", () => {
  assert.equal(after("A {loud} word", inline(big, small)), "A <big>{loud}</big> word");
  assert.equal(after("A <big>{loud}</big> word", inline(big, small)), "A {loud} word");
  assert.equal(
    after("A <big>{loud}</big> word", inline(small, big)),
    "A <small>{loud}</small> word",
  );
  assert.equal(after("<small>{a}</small>", inline(italic)), "<small>*{a}*</small>", "nests");
  assert.equal(after("*{a}*", inline(big, small)), "*<big>{a}</big>*", "nests inside");
});

test("headings, quotes and lists toggle per line", () => {
  assert.equal(
    after("|Title", (s) => toggleLines(s, headingFormat(2))),
    "## |Title",
  );
  assert.equal(
    after("## |Title", (s) => toggleLines(s, headingFormat(2))),
    "|Title",
  );
  assert.equal(
    after("# |Title", (s) => toggleLines(s, headingFormat(3))),
    "### |Title",
  );
  assert.equal(
    after("> {a\n\nb}", (s) => toggleLines(s, quoteFormat)),
    "> {a\n\n> b}",
  );
  assert.equal(
    after("{a\nb}", (s) => toggleLines(s, numberFormat)),
    "1. {a\n2. b}",
  );
  assert.equal(
    after("* * *|", (s) => toggleLines(s, quoteFormat)),
    "* * *|",
    "rules stay",
  );
});

test("clear formatting takes markers away and keeps links", () => {
  const cleared = after("# **She** *ran* [[Port]] <big>far</big>|", clearFormatting);
  assert.equal(cleared, "She ran [[Port]] far|");
  assert.equal(after("a **b {c}** d", clearFormatting), "a b {c} d");
  assert.equal(after("plain|", clearFormatting), "plain|");
});
