import { TerminalStore } from "../hana-ui/lib/terminal.svelte";
import type { TerminalApi } from "../hana-ui/lib/terminalTypes";
import type { Api } from "./contract";
import { t, type MsgKey } from "./i18n";
import { gitWords } from "./git.svelte";
import { matches } from "../hana-ui/lib/keys";

/** The Editor's terminal: hana-ui's shared store with the Editor's words and its `Api` as the shell's calls. The shell starts in the
 *  open folder (the core knows it), so the app's "project key" is not used. */
export const terminalWords = (key: string, vars?: Record<string, unknown>): string => t(key as MsgKey, vars as Record<string, string | number>);

export function terminalApi(api: Api): TerminalApi {
  return {
    terminalProfiles: () => api.terminalProfiles(),
    terminalPrestart: (_p, cols, rows) => api.terminalPrestart(null, cols, rows),
    terminalOpen: (_p, profile, cols, rows) => api.terminalOpen(profile, null, cols, rows),
    terminalAttach: (id) => api.terminalAttach(id),
    terminalWrite: (id, data) => api.terminalWrite(id, data),
    terminalResize: (id, cols, rows) => api.terminalResize(id, cols, rows),
    terminalClose: (id) => api.terminalClose(id),
    // the Editor's events arrive through a promise: hand back a function that waits for it
    onTerminal: (cb) => {
      const off = api.onTerminal(cb);
      return () => void off.then((f) => f());
    },
  };
}

class EditorTerminal extends TerminalStore {
  /** The last lines of the shell in front, as plain text (the MCP tool `editor_terminal_tail` reads this through `publish_state`). */
  tail(lines = 200): string[] {
    const id = this.activeId;
    return id ? this.text(id).split("\n").slice(-lines) : [];
  }

  init(api: Api) {
    this.start({ api: terminalApi(api), settings: () => ({ profile: "", profiles: [], preStart: true, copyRule: true, startInProject: true, textSize: 13, colors: "theme" }), words: terminalWords, errorText: gitWords,
      // the open / close key of the Terminal tab is the window's, never typed into the shell
      appKey: (e) => matches(e, "Ctrl+`"), heightKey: "editor.terminalHeight" });
  }
}
export const terminal = new EditorTerminal();
