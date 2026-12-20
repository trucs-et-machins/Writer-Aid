import type { EditorState } from "@codemirror/state";

/** A text size other than the body's: `<big>…</big>` or `<small>…</small>`. */
export type Size = "big" | "small";

/** One sized span: its tags and the text between them. */
export interface SizeSpan {
  size: Size;
  /** `[from, to)` of the opening tag. */
  open: [number, number];
  /** `[from, to)` of the closing tag. */
  close: [number, number];
}

const OPEN = /<(big|small)>/g;

/**
 * Every sized span of `text`, offsets shifted by `base`. A tag pairs with the
 * first unused closing tag of its name later on the same line; a lone tag is plain text.
 * Same rule as `wa_domain::sizes` ([ADR 0021](../../../docs/adr/0021-rendered-markdown.md)).
 */
export function findSizes(text: string, base = 0): SizeSpan[] {
  const spans: SizeSpan[] = [];
  const used = new Set<number>();
  for (const match of text.matchAll(OPEN)) {
    const size = match[1] as Size;
    const closing = `</${size}>`;
    const openTo = match.index + match[0].length;
    let at = text.indexOf(closing, openTo);
    while (at >= 0 && used.has(at)) {
      at = text.indexOf(closing, at + 1);
    }
    const lineEnd = text.indexOf("\n", openTo);
    if (at < 0 || (lineEnd >= 0 && at > lineEnd)) {
      continue;
    }
    used.add(at);
    spans.push({
      size,
      open: [base + match.index, base + openTo],
      close: [base + at, base + at + closing.length],
    });
  }
  return spans;
}

/** Every sized span on the lines between `from` and `to`. */
export function sizeSpans(state: EditorState, from = 0, to = state.doc.length): SizeSpan[] {
  const spans: SizeSpan[] = [];
  for (let pos = from; pos <= to; ) {
    const line = state.doc.lineAt(pos);
    spans.push(...findSizes(line.text, line.from));
    pos = line.to + 1;
  }
  return spans;
}
