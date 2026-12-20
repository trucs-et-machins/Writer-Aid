import { EditorView } from "@codemirror/view";
import {
  FONTS,
  onPrimaryContainer,
  onSurface,
  onSurfaceVariant,
  outlineVariant,
  primaryContainer,
  surfaceHigh,
} from "../colors";

const hover = { backgroundColor: primaryContainer, color: onPrimaryContainer, outline: "none" };

/* The selection toolbar, its docked form on touch screens, and the formatting menu's extras. */
export const formatTheme = EditorView.theme({
  ".cm-wa-formatbar": {
    position: "fixed",
    top: "0",
    left: "0",
    zIndex: "300",
    display: "flex",
    gap: "2px",
    padding: "4px",
    border: `1px solid ${outlineVariant}`,
    borderRadius: "12px",
    backgroundColor: surfaceHigh,
    boxShadow: "0 2px 6px rgb(0 0 0 / 0.16), 0 8px 22px rgb(0 0 0 / 0.12)",
    fontFamily: FONTS.sans,
  },
  ".cm-wa-formatbar.cm-wa-formatbar-off": { visibility: "hidden", pointerEvents: "none" },
  ".cm-wa-formatbar.cm-wa-formatbar-docked": {
    top: "auto",
    right: "0",
    bottom: "var(--wa-formatbar-bottom, 0px)",
    justifyContent: "safe center",
    overflowX: "auto",
    scrollbarWidth: "none",
    border: "none",
    borderTop: `1px solid ${outlineVariant}`,
    borderRadius: "0",
    boxShadow: "none",
  },
  ".cm-wa-glyph": {
    flex: "none",
    minWidth: "32px",
    height: "32px",
    padding: "0 6px",
    border: "none",
    borderRadius: "8px",
    backgroundColor: "transparent",
    color: onSurface,
    font: `600 15px/1 ${FONTS.sans}`,
    cursor: "pointer",
    WebkitTapHighlightColor: "transparent",
  },
  ".cm-wa-glyph:hover, .cm-wa-glyph:focus-visible": hover,
  ".cm-wa-glyph-bold": { fontWeight: "800" },
  ".cm-wa-glyph-italic": { fontStyle: "italic", fontFamily: FONTS.serif, fontSize: "17px" },
  ".cm-wa-glyph-strike": { textDecoration: "line-through" },
  ".cm-wa-glyph-big": { fontSize: "19px" },
  ".cm-wa-glyph-small": { fontSize: "12px" },
  ".cm-wa-glyph-h1, .cm-wa-glyph-h2, .cm-wa-glyph-h3, .cm-wa-glyph-link, .cm-wa-glyph-clear": {
    fontSize: "13px",
  },
  ".cm-wa-glyph-quote": { fontFamily: FONTS.serif, fontSize: "22px", paddingTop: "6px" },
  ".cm-wa-menu-row": {
    display: "flex",
    gap: "2px",
    padding: "0 8px 6px",
    marginBottom: "6px",
    borderBottom: `1px solid ${outlineVariant}`,
  },
  ".cm-wa-linkmenu:has(.cm-wa-menu-row)": { width: "max-content", maxWidth: "100%" },
  ".cm-wa-menu-sep": { height: "1px", margin: "6px 0", backgroundColor: outlineVariant },
  ".cm-wa-linkmenu:has(.cm-wa-menu-row) .cm-wa-linkmenu-item": {
    display: "flex",
    alignItems: "center",
    gap: "32px",
    minHeight: "34px",
  },
  ".cm-wa-menu-keys": {
    marginInlineStart: "auto",
    color: onSurfaceVariant,
    fontSize: "13px",
  },
  "@media (pointer: coarse)": {
    ".cm-wa-glyph": { minWidth: "44px", height: "44px" },
  },
});
