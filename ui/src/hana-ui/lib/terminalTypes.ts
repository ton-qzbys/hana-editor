/** The terminal's wire shapes (the JSON of `crates/hana-term/src/types.rs`) and what a screen needs from its app: `TerminalApi`.
 *  An app wires `TerminalApi` to its IPC (Tauri commands, or a browser mock). */
export type TermId = string;
export type StartLevel = "full" | "rcfile" | "none";
export interface TerminalProfileSetting { id: string; path: string | null; level: StartLevel; rcfile: string | null }
export interface TerminalSettings {
  profile: string;
  profiles: TerminalProfileSetting[];
  preStart: boolean;
  copyRule: boolean;
  startInProject: boolean;
  textSize: number;
  colors: "theme" | "dark";
}
export interface TerminalProfile { id: string; name: string; available: boolean; path: string | null; reason: string | null; level: StartLevel; rcfile: string | null }
export interface TerminalInfo { id: TermId; profile: string; name: string; cwd: string; prestarted: boolean }
export interface TerminalCommandState { id: TermId; running: boolean; exitCode: number | null }
export interface TerminalAttach { backlog: string; exitCode: number | null; startMs: number | null; command?: TerminalCommandState | null }
export type TerminalEvent =
  | { type: "output"; data: { id: TermId; data: string } }
  | { type: "exit"; data: { id: TermId; code: number | null } }
  | { type: "command"; data: TerminalCommandState };

/** The calls a terminal screen makes. `projectId` is the app's own key for "which folder": the app decides where the shell starts. */
export interface TerminalApi {
  terminalProfiles(): Promise<TerminalProfile[]>;
  terminalPrestart(projectId: string | null, cols: number, rows: number): Promise<void>;
  terminalOpen(projectId: string | null, profile: string | null, cols: number, rows: number): Promise<TerminalInfo>;
  terminalAttach(id: TermId): Promise<TerminalAttach>;
  terminalWrite(id: TermId, data: string): Promise<void>;
  terminalResize(id: TermId, cols: number, rows: number): Promise<void>;
  terminalClose(id: TermId): Promise<void>;
  /** Optional: an app with "ask for help" gives the new thing it made (any value) back. */
  terminalAskHelp?(id: TermId, projectId: string): Promise<unknown>;
  onTerminal(cb: (e: TerminalEvent) => void): () => void;
}
