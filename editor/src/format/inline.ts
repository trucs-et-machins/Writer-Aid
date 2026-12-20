import {
  type ChangeSet,
  type ChangeSpec,
  EditorSelection,
  type EditorState,
  type SelectionRange,
  type TransactionSpec,
} from "@codemirror/state";
import { LINE_PREFIX } from "./lines";

type Span = [number, number];

/** Where a mark already wraps a span: the markers to take away. */
export interface Found {
  open: Span;
  close: Span;
}

/** An inline format: the markers it adds and how to find it around a span. */
export interface InlineFormat {
  open: string;
  close: string;
  find: (state: EditorState, from: number, to: number) => Found | null;
}

function starRun(state: EditorState, pos: number, step: -1 | 1): number {
  let count = 0;
  while (count < 3) {
    const at = step < 0 ? pos - count - 1 : pos + count;
    if (at < 0 || state.sliceDoc(at, at + 1) !== "*") {
      break;
    }
    count++;
  }
  return count;
}

/** `open`/`close` just outside the span, else just inside it. */
function wrapped(state: EditorState, from: number, to: number, open: string, close: string) {
  if (
    state.sliceDoc(from - open.length, from) === open &&
    state.sliceDoc(to, to + close.length) === close
  ) {
    return { open: [from - open.length, from], close: [to, to + close.length] } as Found;
  }
  const inside = to - from >= open.length + close.length;
  if (
    inside &&
    state.sliceDoc(from, from + open.length) === open &&
    state.sliceDoc(to - close.length, to) === close
  ) {
    return { open: [from, from + open.length], close: [to - close.length, to] } as Found;
  }
  return null;
}

/** `*` (italic, also `_`) or `**` (bold); `***` counts as both. */
function stars(size: 1 | 2): InlineFormat {
  const has = (run: number): boolean => (size === 1 ? run % 2 === 1 : run >= 2);
  const find = (state: EditorState, from: number, to: number): Found | null => {
    const out = Math.min(starRun(state, from, -1), starRun(state, to, 1));
    if (has(out)) {
      return { open: [from - size, from], close: [to, to + size] };
    }
    const cap = Math.floor((to - from) / 2);
    const inner = Math.min(starRun(state, from, 1), starRun(state, to, -1), cap);
    if (has(inner)) {
      return { open: [from, from + size], close: [to - size, to] };
    }
    const under = size === 1 ? wrapped(state, from, to, "_", "_") : null;
    const double =
      under &&
      (state.sliceDoc(under.open[0] - 1, under.open[0]) === "_" ||
        state.sliceDoc(under.open[1], under.open[1] + 1) === "_");
    return double ? null : under;
  };
  const mark = "*".repeat(size);
  return { open: mark, close: mark, find };
}

/** A format whose markers are fixed strings: `~~`, `<big>`, `<small>`. */
function tags(open: string, close: string): InlineFormat {
  return { open, close, find: (state, from, to) => wrapped(state, from, to, open, close) };
}

/** `*italic*` */
export const italic = stars(1);
/** `**bold**` */
export const bold = stars(2);
/** `~~struck~~` */
export const strike = tags("~~", "~~");
/** `<big>larger</big>` */
export const big = tags("<big>", "</big>");
/** `<small>smaller</small>` */
export const small = tags("<small>", "</small>");

/**
 * What a range formats: the word under a bare cursor, else each line's part of the range,
 * without surrounding spaces or the line's block marker.
 */
export function segments(state: EditorState, range: SelectionRange): Span[] {
  if (range.empty) {
    const word = state.wordAt(range.head);
    return word ? [[word.from, word.to]] : [];
  }
  const spans: Span[] = [];
  const last = state.doc.lineAt(range.to).number;
  for (let n = state.doc.lineAt(range.from).number; n <= last; n++) {
    const line = state.doc.line(n);
    const prefix = LINE_PREFIX.exec(line.text)?.[0].length ?? 0;
    let from = Math.max(line.from + prefix, range.from);
    let to = Math.min(line.to, range.to);
    const text = state.sliceDoc(from, to);
    from += text.length - text.trimStart().length;
    to -= text.length - text.trimEnd().length;
    if (to > from) {
      spans.push([from, to]);
    }
  }
  return spans;
}

type Mapper = (changes: ChangeSet) => SelectionRange;

function bareCursor(
  state: EditorState,
  pos: number,
  format: InlineFormat,
  into: ChangeSpec[],
): Mapper {
  const { open, close } = format;
  const between =
    state.sliceDoc(pos - open.length, pos) === open &&
    state.sliceDoc(pos, pos + close.length) === close;
  into.push(
    between
      ? { from: pos - open.length, to: pos + close.length }
      : { from: pos, insert: open + close },
  );
  return (changes) => EditorSelection.cursor(changes.mapPos(pos, -1) + (between ? 0 : open.length));
}

function formatSpans(
  state: EditorState,
  spans: Span[],
  format: InlineFormat,
  other: InlineFormat | null,
  into: ChangeSpec[],
): void {
  const found = spans.map(([from, to]) => format.find(state, from, to));
  const on = found.every((item) => item !== null);
  spans.forEach(([from, to], index) => {
    const mark = found[index];
    if (mark) {
      if (on) {
        into.push(
          { from: mark.open[0], to: mark.open[1] },
          { from: mark.close[0], to: mark.close[1] },
        );
      }
      return;
    }
    const swap = other?.find(state, from, to);
    if (swap) {
      into.push({ from: swap.open[0], to: swap.open[1], insert: format.open });
      into.push({ from: swap.close[0], to: swap.close[1], insert: format.close });
    } else {
      into.push({ from, insert: format.open }, { from: to, insert: format.close });
    }
  });
}

function keepRange(range: SelectionRange, spans: Span[]): Mapper {
  return (changes) => {
    if (range.empty) {
      const atEnd = range.head === spans[0]?.[1];
      return EditorSelection.cursor(changes.mapPos(range.head, atEnd ? -1 : 1));
    }
    const from = changes.mapPos(range.from, 1);
    const to = Math.max(from, changes.mapPos(range.to, -1));
    return range.anchor <= range.head
      ? EditorSelection.range(from, to)
      : EditorSelection.range(to, from);
  };
}

/**
 * Toggles `format` on every selection range: off when every part already has it, else on
 * for the parts without it. `other` (the other size) is swapped for `format`, not nested.
 */
export function toggleInline(
  state: EditorState,
  format: InlineFormat,
  other: InlineFormat | null = null,
): TransactionSpec {
  const changes: ChangeSpec[] = [];
  const mappers = state.selection.ranges.map((range) => {
    const spans = segments(state, range);
    if (spans.length === 0) {
      return bareCursor(state, range.head, format, changes);
    }
    formatSpans(state, spans, format, other, changes);
    return keepRange(range, spans);
  });
  const set = state.changes(changes);
  return {
    changes: set,
    selection: EditorSelection.create(
      mappers.map((map) => map(set)),
      state.selection.mainIndex,
    ),
    scrollIntoView: true,
    userEvent: "input",
  };
}
