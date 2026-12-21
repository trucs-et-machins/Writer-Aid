# ADR 0021: Rendered Markdown is a decoration layer

- **Status:** accepted (2026-12-12)
- **Context:** Markup (`*`, `_`, `**`, `#`, `>`, `[text](url)`) breaks the reading flow. Writers
  asked for a live preview like Obsidian's, without giving up plain Markdown files. The editor
  already stacks several layers on the same text: pills for `[[links]]`, drawn rules, TK and
  comment markers, French typography, the edit lens, and soon reading marks and spelling.
- **Decision:** `editor/src/render/` is one more CodeMirror decoration layer, on by default and
  switched per device (`EditorPrefs.markup`, Settings → Writing).
  - It hides markup with empty replace decorations, except on every line a selection touches,
    so the markup is there to edit where the writer works. Styles (italic, bold, heading
    sizes, quotes) come from the existing syntax highlighting, plus a quote bar.
  - It never changes the text, never touches `[[wiki links]]` (pills own them) or rules
    (`hr.ts` owns them), and finds everything from the Lezer tree of the visible ranges.
  - Every layer is its own plugin or field with its own decorations; none reads another's.
    Mark decorations (italic, lens underlines, spelling, reading marks) nest freely; only
    replace decorations claim ranges, and each layer keeps to ranges no other layer replaces.
- **Consequences:**
  - Files stay plain Markdown: export, sync and other editors see exactly what was typed.
  - The cursor never enters hidden markup on other lines; on the current line it shows.
  - A new layer that hides or replaces text must document which ranges it claims here.
- **Addendum (2026-12-20): three choices.** Writers wanted the symbols visible on every line
  while keeping the styling. `EditorPrefs.markup` is now **Hidden** (the live preview above),
  **Shown everywhere** (the same ranges dimmed with mark decorations, nothing replaced) or
  **Plain** (no styling at all, as typed). The old switch's stored names stay, so files keep
  loading: `rendered` is Hidden, and `shown` is Shown everywhere, because the old "off" kept
  heading sizes and italics and already showed symbols on every line; nobody loses styling, and
  Plain is only ever an explicit new choice (stored as `plain`). Under a switch named "Rendered
  Markdown" few found that "off"; the page menu's "Show Markdown symbols" is one tap away.
- **Alternatives:** a rich-text model such as ProseMirror (a second format, ADR 0002 rejected
  it); hiding markup with CSS only (cannot reveal per line); rendering a read-only preview pane
  (two views to keep in sync, poor on phones).

## Addendum (2026-12-20): text size and formatting commands

- **Context:** writers asked for larger or smaller words inside a paragraph (a shout, a sign,
  a whisper) and for formatting without remembering Markdown (WB-51). The body must stay
  Markdown that older versions and other tools read.
- **Decision:** a sized span is inline HTML: `<big>…</big>` and `<small>…</small>`.
  - Every CommonMark tool (Obsidian, Pandoc, GitHub-style previews) already shows it, so the
    file means the same thing outside Writer Aid. No new parser rule: Lezer sees the tags.
  - Older versions show the tags as text and keep them untouched: no vault-format change.
  - Pairing: a tag closes with the first unused closing tag of its name on the same line; a
    lone tag is text. `editor/src/format/sizes.ts` and `wa_domain::strip_sizes` share it.
  - Rendered Markdown hides the tags like other markup (shown on the selection's lines) and
    claims those ranges; the text between gets a mark (1.25em, 0.82em), so the lens,
    spelling and reading marks still work inside. Spelling and the lens already skip HTML.
  - The Markdown export keeps the tags; the manuscript compile drops them and keeps the
    text; the DOCX sizes the text (14 pt, 10 pt); word counts skip them.
  - Formatting commands (`editor/src/format/`) only add or remove Markdown markers; one
    size replaces the other rather than nesting.
- **Alternatives:** `^^big^^` / `,,small,,` (unknown to every other tool, and `^^` is a
  common French smiley); headings for large text (a whole line only, and they change the
  outline); CSS classes or `{.big}` attributes (Pandoc only).

