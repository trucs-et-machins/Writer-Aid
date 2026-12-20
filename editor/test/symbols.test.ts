import assert from "node:assert/strict";
import { test } from "node:test";
import { ensureSyntaxTree } from "@codemirror/language";
import { Compartment, EditorSelection, EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { DEFAULT_CONFIG, parseConfig } from "../src/config";
import { baseExtensions, configExtensions } from "../src/extensions";
import { proseMarkdown } from "../src/language";
import { renderDecorations, type Symbols } from "../src/render/decorate";

const doc = "# Title\n\nShe *ran*, **fast**.\n\n> Quiet.";

function kinds(symbols: Symbols, focused: boolean): { hidden: string[]; dimmed: string[] } {
  const state = EditorState.create({
    doc,
    selection: EditorSelection.single(doc.length),
    extensions: proseMarkdown,
  });
  ensureSyntaxTree(state, doc.length, 5000);
  const found = { hidden: [] as string[], dimmed: [] as string[] };
  for (const range of renderDecorations(state, symbols, 0, doc.length, focused)) {
    const text = doc.slice(range.from, range.to);
    if (range.value.spec.class === "cm-wa-mdsym") {
      found.dimmed.push(text);
    } else if (range.to > range.from && range.value.spec.class === undefined) {
      found.hidden.push(text);
    }
  }
  return found;
}

test("hidden symbols show only on the line being edited", () => {
  assert.deepEqual(kinds("hidden", true).hidden, ["# ", "*", "*", "**", "**"]);
  assert.deepEqual(kinds("hidden", false).hidden, ["# ", "*", "*", "**", "**", "> "]);
});

test("shown everywhere, no symbol is hidden on any line, focused or not", () => {
  for (const focused of [true, false]) {
    const found = kinds("everywhere", focused);
    assert.deepEqual(found.hidden, [], "nothing hidden");
    assert.deepEqual(found.dimmed, ["# ", "*", "*", "**", "**", "> "], "every symbol dimmed");
  }
});

test("the old rendered switch becomes hidden or shown everywhere", () => {
  assert.equal(DEFAULT_CONFIG.markdown, "hidden");
  assert.equal(parseConfig('{"rendered":true}', DEFAULT_CONFIG).markdown, "hidden");
  assert.equal(parseConfig('{"rendered":false}', DEFAULT_CONFIG).markdown, "everywhere");
  assert.equal(parseConfig('{"markdown":"plain"}', DEFAULT_CONFIG).markdown, "plain");
  assert.equal(parseConfig('{"markdown":"everywhere"}', DEFAULT_CONFIG).markdown, "everywhere");
  assert.equal(parseConfig('{"markdown":"loud"}', DEFAULT_CONFIG).markdown, "hidden");
  const everywhere = parseConfig('{"markdown":"everywhere"}', DEFAULT_CONFIG);
  assert.equal(parseConfig('{"theme":"dark"}', everywhere).markdown, "everywhere", "kept");
});

function decorated(state: EditorState): number {
  return (
    state.facet(EditorView.decorations).length + state.facet(EditorView.contentAttributes).length
  );
}

test("Draft and Edit keep the Markdown choice; plain drops the styling", () => {
  const configured = new Compartment();
  const ignore = (): void => undefined;
  const edit = parseConfig('{"markdown":"everywhere"}', DEFAULT_CONFIG);
  const draft = parseConfig('{"draft":true}', edit);
  assert.equal(draft.markdown, "everywhere", "draft keeps it");
  assert.equal(parseConfig('{"draft":false}', draft).markdown, "everywhere", "edit too");
  const make = (extra: string): EditorState =>
    EditorState.create({
      doc,
      extensions: [
        baseExtensions(ignore, ignore),
        configured.of(configExtensions(parseConfig(extra, DEFAULT_CONFIG))),
      ],
    });
  assert.ok(decorated(make('{"markdown":"plain"}')) < decorated(make('{"markdown":"hidden"}')));
});
