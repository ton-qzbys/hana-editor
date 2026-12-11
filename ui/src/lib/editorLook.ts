import { Compartment, EditorState, type Extension } from "@codemirror/state";
import { indentUnit } from "@codemirror/language";
import type { Settings } from "./contract";
import { themeStyle } from "./editorThemes";

/** What the saved settings change in the code area, in one place (main area and second area both use it): the theme's colours, the
 *  font size and family (custom properties on the code host) and the tab size (a shared compartment, so a change reaches open files). */
export function codeStyle(s: Pick<Settings, "editor_theme" | "font_size" | "font_family">): string {
  const family = s.font_family.trim().replace(/[;{}<>]/g, "");
  return [themeStyle(s.editor_theme), `--editor-font-size:${s.font_size}px`, family ? `--editor-font-family:${family}, var(--font-term)` : ""].filter(Boolean).join(";");
}

export const tabCompartment = new Compartment();
export const tabExtension = (size: number): Extension => [indentUnit.of(" ".repeat(size)), EditorState.tabSize.of(size)];
