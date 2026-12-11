import { app } from "./state.svelte";
import { layout } from "./layout";
import { keymap } from "./keymap/keymap.svelte";
import { comboLabel } from "../hana-ui/lib/keys";

/** A combo as shown to the person: "Shift Shift" for the double press, "Ctrl P" / "⌘P" otherwise; "" when the command has no key. */
export const keyLabel = (combo: string): string => (!combo ? "" : combo === "DoubleShift" ? "Shift Shift" : comboLabel(combo));

/** What each command of the palette's list (`list_commands`) does. The core owns the ids and default keys, the UI owns the actions;
 *  commands of other lanes (save, close tab ...) join here as their lanes land. */
export function runCommand(id: string): void {
  switch (id) {
    case "open_file": app.palette = "files"; break;
    case "search_everywhere": app.palette = "all"; break;
    case "go_to_symbol": app.palette = "symbols"; break;
    case "command_palette": app.palette = "commands"; break;
    case "search_text": app.showSearch(false); break;
    case "replace_in_project": app.showSearch(true); break;
    case "replace_in_file": app.openFind("replace"); break;
    case "close_tab": if (app.active) app.closeFile(app.active); break;
    case "toggle_sidebar": layout.toggleSidebar(); break;
    case "toggle_bottom_panel": app.bottom = app.bottom ? null : "problems"; break;
    case "open_settings": app.page = "settings"; break;
    case "show_files": app.side = "explorer"; app.page = "editor"; break;
    default: break;
  }
}

/** The keymap command (lib/keymap/commands.ts) that has the key of each palette command, so the palette shows the key now in use. */
export const KEYMAP_ID: Record<string, string> = {
  open_file: "file.quickOpen", search_everywhere: "search.everywhere", search_text: "search.inFiles", go_to_symbol: "go.symbol", command_palette: "palette.commands",
  replace_in_file: "replace.inFile", replace_in_project: "replace.inFiles", save: "file.save", close_tab: "tab.close", toggle_sidebar: "view.sidebar",
  toggle_bottom_panel: "view.bottomPanel", open_settings: "app.settings",
};
