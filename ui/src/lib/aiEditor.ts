import { Prec, type Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { matches } from "../hana-ui/lib/keys";
import { keymap } from "./keymap/keymap.svelte";
import { app } from "./state.svelte";
import { ai } from "./ai.svelte";

/** The editor's own keys for the AI parts, ahead of CodeMirror's defaults (Ctrl L is "select line" there). The key is whatever the
 *  keymap says (VS Code / IntelliJ preset or the person's own key), read at each key press. */
export function aiKeys(): Extension {
  return Prec.highest(EditorView.domEventHandlers({
    keydown(e) {
      const ask = keymap.keyOf("ai.selection");
      if (ask && matches(e, ask)) { e.preventDefault(); ai.askAboutSelection(); return true; }
      const chat = keymap.keyOf("ai.chat");
      if (chat && matches(e, chat)) { e.preventDefault(); app.rightOpen = !app.rightOpen; if (app.rightOpen) ai.open(); return true; }
      return false;
    },
  }));
}
