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
