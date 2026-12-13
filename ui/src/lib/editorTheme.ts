import { EditorView } from "@codemirror/view";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { tags as t } from "@lezer/highlight";
import type { Extension } from "@codemirror/state";

/** Hana Dark / Hana Light: the code area only, coloured by tokens (`--c-*`, `--c-syn-*`) so the theme follows the app's theme. The
 *  15 named themes of lane L1 replace the `--c-syn-*` values; the frame never changes. */
export const hanaTheme: Extension = [
  EditorView.theme({
    "&": { height: "100%", backgroundColor: "var(--c-bg)", color: "var(--c-text)", fontSize: "var(--editor-font-size, var(--fs-14))" },
    ".cm-scroller": { fontFamily: "var(--editor-font-family, var(--font-term))", lineHeight: "1.7" },
    ".cm-content": { caretColor: "var(--c-accent)" },
    ".cm-cursor": { borderLeftColor: "var(--c-accent)" },
    ".cm-gutters": { backgroundColor: "var(--c-bg)", color: "var(--c-text-faint)", border: "none" },
    ".cm-activeLine": { backgroundColor: "var(--c-code-line)" },
    ".cm-activeLineGutter": { backgroundColor: "transparent", color: "var(--c-text)" },
    // CodeMirror's base theme paints the focused selection with `&light.cm-focused > .cm-scroller > .cm-selectionLayer ...` (pale
    // lavender), more specific than a plain `.cm-selectionBackground` rule: the focused rule must have the same shape (review 1, bug 1).
    ".cm-selectionBackground": { backgroundColor: "var(--c-code-selection)" },
    "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground": { backgroundColor: "var(--c-code-selection)" },
    "&.cm-focused": { outline: "none" },
    ".cm-matchingBracket": { backgroundColor: "var(--c-code-match)", outline: "none" },
    ".cm-ghost": { color: "var(--c-code-ghost)", fontStyle: "italic" },
  }),
  syntaxHighlighting(
    HighlightStyle.define([
      { tag: [t.keyword, t.modifier, t.controlKeyword, t.definitionKeyword], color: "var(--c-syn-keyword)" },
      { tag: [t.string, t.special(t.string)], color: "var(--c-syn-string)" },
      { tag: [t.number, t.bool, t.null], color: "var(--c-syn-number)" },
      { tag: [t.comment, t.lineComment, t.blockComment], color: "var(--c-syn-comment)", fontStyle: "italic" },
      { tag: [t.typeName, t.className], color: "var(--c-syn-type)" },
      { tag: [t.function(t.variableName), t.function(t.propertyName)], color: "var(--c-syn-function)" },
      { tag: [t.annotation, t.meta], color: "var(--c-syn-annotation)" },
      { tag: [t.propertyName, t.attributeName], color: "var(--c-syn-property)" },
    ]),
  ),
];
