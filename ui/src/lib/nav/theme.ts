import { EditorView } from "@codemirror/view";

/** The look of the navigation parts inside the code area (link underline, hover card, peek). Tokens only. */
export const navTheme = EditorView.baseTheme({
  ".cm-nav-link": { textDecoration: "underline", textUnderlineOffset: "3px", color: "var(--c-accent-text)" },
  "&.cm-ctrl-held .cm-nav-link, &.cm-ctrl-held .cm-nav-link *": { cursor: "pointer" },
  ".cm-tooltip.cm-tooltip-hover": { border: "var(--border-w) solid var(--c-border)", borderRadius: "var(--radius-md)", background: "var(--c-surface)", color: "var(--c-text)", boxShadow: "var(--shadow-raised)", maxWidth: "min(640px, 90vw)" },
  ".cm-hover-card": { display: "flex", flexDirection: "column", gap: "var(--space-2)", padding: "var(--space-3)", fontSize: "var(--fs-13)", lineHeight: "var(--lh-ui)", fontFamily: "var(--font-ui)" },
  ".cm-hover-card pre": { margin: 0, padding: "var(--space-2) var(--space-3)", background: "var(--c-surface-sunken)", borderRadius: "var(--radius-sm)", fontFamily: "var(--font-term)", fontSize: "var(--fs-13)", whiteSpace: "pre-wrap", overflowWrap: "anywhere" },
  ".cm-hover-card p": { margin: 0, overflowWrap: "anywhere" },
  ".cm-hover-card code": { fontFamily: "var(--font-term)", background: "var(--c-surface-sunken)", borderRadius: "var(--radius-sm)", padding: "0 var(--space-1)" },
  ".cm-hover-card .cm-hover-actions": { display: "flex", gap: "var(--space-2)", flexWrap: "wrap", borderTop: "var(--border-w) solid var(--c-border)", paddingTop: "var(--space-2)" },
  ".cm-hover-card button": { font: "inherit", fontSize: "var(--fs-12)", border: 0, borderRadius: "var(--radius-sm)", background: "transparent", color: "var(--c-text)", padding: "var(--space-1) var(--space-2)", cursor: "pointer" },
  ".cm-hover-card button:hover": { background: "var(--c-surface-sunken)" },
  ".cm-hover-card kbd": { marginInlineStart: "var(--space-1)", fontFamily: "var(--font-term)", color: "var(--c-text-muted)" },

  ".cm-peek": { margin: "var(--space-1) var(--space-3)", border: "var(--border-w) solid var(--c-border)", borderRadius: "var(--radius-md)", background: "var(--c-surface)", color: "var(--c-text)", fontFamily: "var(--font-ui)", fontSize: "var(--fs-13)", overflow: "hidden" },
  ".cm-peek-head": { display: "flex", alignItems: "center", gap: "var(--space-3)", padding: "var(--space-1) var(--space-3)", borderBottom: "var(--border-w) solid var(--c-border)", background: "var(--c-surface-sunken)" },
  ".cm-peek-title": { flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" },
  ".cm-peek-hint": { color: "var(--c-text-muted)", fontSize: "var(--fs-12)" },
  ".cm-peek-head button": { font: "inherit", fontSize: "var(--fs-12)", border: 0, borderRadius: "var(--radius-sm)", background: "transparent", color: "var(--c-text)", padding: "var(--space-1) var(--space-2)", cursor: "pointer" },
  ".cm-peek-head button:hover": { background: "var(--c-surface)" },
  ".cm-peek-body": { display: "grid", gridTemplateColumns: "minmax(0, 2fr) minmax(0, 3fr)", height: "calc(var(--space-8) * 7)" },
  ".cm-peek-list": { overflow: "auto", borderInlineEnd: "var(--border-w) solid var(--c-border)", padding: "var(--space-1)" },
  ".cm-peek-file": { color: "var(--c-text-muted)", fontSize: "var(--fs-12)", padding: "var(--space-1) var(--space-2) 0", overflowWrap: "anywhere" },
  ".cm-peek-row": { display: "flex", gap: "var(--space-2)", width: "100%", textAlign: "left", font: "inherit", border: 0, borderRadius: "var(--radius-sm)", background: "transparent", color: "var(--c-text)", padding: "var(--space-1) var(--space-2)", cursor: "pointer" },
  ".cm-peek-row:hover": { background: "var(--c-surface-sunken)" },
  ".cm-peek-row.sel": { background: "var(--c-accent-soft)" },
  ".cm-peek-row .no, .cm-peek-line .no": { flex: "none", minWidth: "var(--space-8)", textAlign: "right", color: "var(--c-text-faint)" },
  ".cm-peek-row .text": { flex: 1, minWidth: 0, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap", fontFamily: "var(--font-term)" },
  ".cm-peek-preview": { overflow: "auto", padding: "var(--space-1) 0", fontFamily: "var(--font-term)", fontSize: "var(--fs-13)" },
  ".cm-peek-line": { display: "flex", gap: "var(--space-3)", whiteSpace: "pre", padding: "0 var(--space-2)" },
  ".cm-peek-line.hit": { background: "var(--c-code-match)" },
});
