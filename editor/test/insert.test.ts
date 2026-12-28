import assert from "node:assert/strict";
import { test } from "node:test";
import { history, isolateHistory, redo, undo } from "@codemirror/commands";
import { EditorState, type Transaction, type TransactionSpec } from "@codemirror/state";
import { insertSpec } from "../src/insert";
import { utf8Length } from "../src/offsets";
import { smartTypography } from "../src/smart";

/** A stand-in for the view: the state, and how to change it. */
function editing(doc: string) {
  const target = {
    state: EditorState.create({ doc, extensions: [history(), smartTypography] }),
    dispatch(change: Transaction | TransactionSpec): void {
      this.state = "state" in change ? change.state : this.state.update(change).state;
    },
  };
  target.dispatch = target.dispatch.bind(target);
  return target;
}

test("the passage goes in at the byte offset, word for word, and is selected", () => {
  const before = "Élan — “first”.\n\n";
  const passage = 'She said "wait"...\n\nIt\'s -- 🌊.';
  const page = editing(`${before}Last.`);
  page.dispatch(insertSpec(page.state, utf8Length(before), passage));
  assert.equal(page.state.doc.toString(), `${before}${passage}Last.`);
  const { from, to } = page.state.selection.main;
  assert.equal(page.state.sliceDoc(from, to), passage);
});

test("it is a user edit with an undo step of its own", () => {
  const page = editing("One. Two.");
  page.dispatch({ changes: { from: 9, insert: " Three." }, userEvent: "input.type" });
  const tr = page.state.update(insertSpec(page.state, 5, "Between. "));
  assert.ok(tr.isUserEvent("input"));
  assert.ok(!tr.isUserEvent("input.type"));
  assert.equal(tr.annotation(isolateHistory), "full");
  page.dispatch(tr);
  page.dispatch({ changes: { from: 0, insert: "Zero. " }, userEvent: "input.type" });
  undo(page);
  assert.equal(page.state.doc.toString(), "One. Between. Two. Three.");
  undo(page);
  assert.equal(page.state.doc.toString(), "One. Two. Three.");
  redo(page);
  assert.equal(page.state.doc.toString(), "One. Between. Two. Three.");
});

test("an offset past the end adds at the end, and Windows line ends count once", () => {
  const page = editing("End");
  page.dispatch(insertSpec(page.state, 999, "\r\n\r\nMore"));
  assert.equal(page.state.doc.toString(), "End\n\nMore");
  assert.equal(page.state.selection.main.to, 9);
});
