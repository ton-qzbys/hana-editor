/** Every command that has a key: its id, the group it is shown under, its words and the key it has in each preset ("" = none).
 *  THE one list for shortcuts: a lane that adds a feature adds its line here and registers the handler with `keymap.on(id, fn)`
 *  (lib/keymap/keymap.svelte.ts). Combos are hana-ui's ("Mod+P" = Ctrl on Windows, ⌘ on a Mac; "DoubleShift" = Shift pressed twice).
 *  `core.firstrun::VSCODE_COMMANDS` maps VS Code's own command ids to these ids (a vitest checks every target is here). */
import type { MsgKey } from "../i18n";

export type KeyGroup = "go" | "search" | "file" | "view" | "edit" | "run" | "ai";
export interface CommandDef { id: string; group: KeyGroup; word: MsgKey; vscode: string; intellij: string }

const c = (id: string, group: KeyGroup, word: MsgKey, vscode: string, intellij: string): CommandDef => ({ id, group, word, vscode, intellij });

export const COMMANDS: CommandDef[] = [
  c("file.quickOpen", "go", "cmd.file.quickOpen", "Mod+P", "Mod+Shift+N"),
  c("go.symbol", "go", "cmd.go.symbol", "Mod+T", "Mod+Alt+Shift+N"),
  c("palette.commands", "go", "cmd.palette.commands", "Mod+Shift+P", "Mod+Shift+A"),
  c("search.everywhere", "go", "cmd.search.everywhere", "", "DoubleShift"),
  c("editor.goToDefinition", "go", "cmd.editor.goToDefinition", "F12", "Mod+B"),
  c("editor.findUsages", "go", "cmd.editor.findUsages", "Shift+F12", "Alt+F7"),
  c("editor.goToImplementation", "go", "cmd.editor.goToImplementation", "Mod+F12", "Mod+Alt+B"),
  c("editor.quickFix", "edit", "cmd.editor.quickFix", "Mod+.", "Alt+Enter"),
  c("editor.callHierarchy", "go", "cmd.editor.callHierarchy", "Shift+Alt+H", "Mod+Alt+H"),
  c("editor.typeHierarchy", "go", "cmd.editor.typeHierarchy", "", "Mod+H"),
  c("editor.goToLine", "go", "cmd.editor.goToLine", "Ctrl+G", "Mod+G"),
  c("search.inFiles", "search", "cmd.search.inFiles", "Mod+Shift+F", "Mod+Shift+F"),
  c("editor.find", "search", "cmd.editor.find", "Mod+F", "Mod+F"),
  c("replace.inFile", "search", "cmd.replace.inFile", "Mod+H", "Mod+R"),
  c("replace.inFiles", "search", "cmd.replace.inFiles", "Mod+Shift+H", "Mod+Shift+R"),
  c("file.save", "file", "cmd.file.save", "Mod+S", "Mod+S"),
  c("file.saveAll", "file", "cmd.file.saveAll", "Mod+Alt+S", ""),
  c("tab.close", "file", "cmd.tab.close", "Mod+W", "Mod+F4"),
  c("app.settings", "view", "cmd.app.settings", "Mod+,", "Mod+Alt+S"),
  c("view.sidebar", "view", "cmd.view.sidebar", "Mod+B", "Alt+1"),
  c("view.bottomPanel", "view", "cmd.view.bottomPanel", "Mod+J", "Alt+9"),
  c("view.terminal", "view", "cmd.view.terminal", "Ctrl+`", "Alt+F12"),
  c("editor.commentLine", "edit", "cmd.editor.commentLine", "Mod+/", "Mod+/"),
  c("editor.duplicateLine", "edit", "cmd.editor.duplicateLine", "Shift+Alt+ArrowDown", "Mod+D"),
  c("editor.deleteLine", "edit", "cmd.editor.deleteLine", "Mod+Shift+K", "Mod+Y"),
  c("editor.moveLineUp", "edit", "cmd.editor.moveLineUp", "Alt+ArrowUp", "Alt+Shift+ArrowUp"),
  c("editor.moveLineDown", "edit", "cmd.editor.moveLineDown", "Alt+ArrowDown", "Alt+Shift+ArrowDown"),
  c("editor.selectNext", "edit", "cmd.editor.selectNext", "Mod+D", "Alt+J"),
  c("editor.rename", "edit", "cmd.editor.rename", "F2", "Shift+F6"),
  c("editor.format", "edit", "cmd.editor.format", "Shift+Alt+F", "Mod+Alt+L"),
  c("run.start", "run", "cmd.run.start", "Mod+F5", "Shift+F10"),
  c("run.stop", "run", "cmd.run.stop", "Shift+F5", "Mod+F2"),
  c("debug.start", "run", "cmd.debug.start", "F5", "Shift+F9"),
  c("debug.continue", "run", "cmd.debug.continue", "", "F9"),
  c("debug.stepOver", "run", "cmd.debug.stepOver", "F10", "F8"),
  c("debug.stepInto", "run", "cmd.debug.stepInto", "F11", "F7"),
  c("debug.stepOut", "run", "cmd.debug.stepOut", "Shift+F11", "Shift+F8"),
  c("debug.restart", "run", "cmd.debug.restart", "Mod+Shift+F5", "Mod+F5"),
  c("debug.pause", "run", "cmd.debug.pause", "F6", ""),
  c("debug.toggleBreakpoint", "run", "cmd.debug.toggleBreakpoint", "F9", "Mod+F8"),
  c("ai.selection", "ai", "cmd.ai.selection", "Mod+L", "Mod+L"),
  c("ai.chat", "ai", "cmd.ai.chat", "Mod+Shift+L", "Mod+Shift+L"),
];

export const GROUPS: { id: KeyGroup; word: MsgKey }[] = [
  { id: "go", word: "keys.group.go" }, { id: "search", word: "keys.group.search" }, { id: "file", word: "keys.group.file" },
  { id: "view", word: "keys.group.view" }, { id: "edit", word: "keys.group.edit" }, { id: "run", word: "keys.group.run" }, { id: "ai", word: "keys.group.ai" },
];
