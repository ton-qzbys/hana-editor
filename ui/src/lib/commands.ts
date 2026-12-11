import { app } from "./state.svelte";
import { layout } from "./layout";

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
