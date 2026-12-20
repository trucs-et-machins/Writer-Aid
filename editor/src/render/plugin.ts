import { syntaxTree } from "@codemirror/language";
import { type Range, RangeSet } from "@codemirror/state";
import {
  type Decoration,
  type DecorationSet,
  EditorView,
  ViewPlugin,
  type ViewUpdate,
} from "@codemirror/view";
import { onSurfaceVariant, outlineVariant, primary } from "../colors";
import { renderDecorations, type Symbols } from "./decorate";

function build(view: EditorView, symbols: Symbols): DecorationSet {
  const ranges: Array<Range<Decoration>> = [];
  for (const visible of view.visibleRanges) {
    ranges.push(...renderDecorations(view.state, symbols, visible.from, visible.to, view.hasFocus));
  }
  return RangeSet.of(ranges, true);
}

function renderPlugin(symbols: Symbols) {
  return ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;

      constructor(view: EditorView) {
        this.decorations = build(view, symbols);
      }

      update(update: ViewUpdate): void {
        const reparsed = syntaxTree(update.startState) !== syntaxTree(update.state);
        const moved = symbols === "hidden" && (update.selectionSet || update.focusChanged);
        if (update.docChanged || update.viewportChanged || moved || reparsed) {
          this.decorations = build(update.view, symbols);
        }
      }
    },
    { decorations: (plugin) => plugin.decorations },
  );
}

const renderTheme = EditorView.theme({
  ".cm-line.cm-wa-quote": {
    borderLeft: `3px solid ${outlineVariant}`,
    paddingLeft: "0.9em",
    color: onSurfaceVariant,
  },
  ".cm-wa-big": { fontSize: "1.25em" },
  ".cm-wa-small": { fontSize: "0.82em" },
  ".cm-wa-mdlink": { color: primary, textDecoration: "underline", textUnderlineOffset: "0.2em" },
  ".cm-wa-mdsym": { color: onSurfaceVariant, opacity: "0.6" },
});

const hiddenSymbols = [renderPlugin("hidden"), renderTheme];
const symbolsEverywhere = [renderPlugin("everywhere"), renderTheme];

/**
 * Rendered Markdown (live preview): styled text with `*`, `_`, `**`, `~~`, `#`, `>`, link
 * brackets and size tags either hidden except on the lines a selection touches while focused, or
 * dimmed on every line. Decorations only: the text stays as written, and other layers (pills,
 * rules, lens, spelling, marks) stack on top. `<big>`/`<small>` text shows larger or smaller,
 * tags shown or not.
 */
export function renderedMarkdown(symbols: Symbols) {
  return symbols === "hidden" ? hiddenSymbols : symbolsEverywhere;
}
