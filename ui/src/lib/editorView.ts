import type { EditorView } from "@codemirror/view";
/** The code area's live view, for the parts that act on it (the find bar, "go to line"). Set by `CodeEditor.svelte`. */
export const editorRef: { view: EditorView | undefined } = { view: undefined };
