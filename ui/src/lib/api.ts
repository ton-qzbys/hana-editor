import type { Api, Command, EditorError, EventName } from "./contract";
import { ARGS, COMMANDS, EVENTS } from "./contract";

export const inTauri = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** `save_settings` → `saveSettings`; `file_changed` → `onFileChanged`. */
export const methodOf = (command: string): string => command.replace(/_([a-z])/g, (_, c: string) => c.toUpperCase());
export const listenerOf = (event: EventName): string => "on" + methodOf(event).replace(/^./, (c) => c.toUpperCase());

/** The real shell: every command goes through the one Tauri command `call` (src-tauri/src/main.rs) with its camelCase arguments.
 *  A command whose lane has not landed answers `{ kind: "not_built" }`. */
export async function createTauriApi(): Promise<Api> {
  const { invoke } = await import("@tauri-apps/api/core");
  const { listen } = await import("@tauri-apps/api/event");
  const api: Record<string, unknown> = {};
  for (const c of COMMANDS) {
    const names = ARGS[c as Command];
    api[methodOf(c)] = (...values: unknown[]) => invoke("call", { command: c, args: Object.fromEntries(names.map((n, i) => [n, values[i] ?? null])) });
  }
  for (const e of EVENTS) {
    api[listenerOf(e)] = (handler: (payload: unknown) => void) => listen(e, (ev) => handler(ev.payload));
  }
  return api as unknown as Api;
}

/** A rejected command in plain words for the UI: the `error.<kind>` catalog line, or the `engine.*` key the core sent. */
export function errorKind(e: unknown): EditorError {
  if (e && typeof e === "object" && "kind" in e) return e as EditorError;
  return { kind: "internal", detail: String(e) };
}

/** The system's folder picker (shell command `pick_folder`); `null` = cancelled, or there is no shell (the browser mock answers from
 *  `window.__editorMock.pick`, set by a test). */
export async function pickFolder(): Promise<string | null> {
  if (inTauri()) {
    const { invoke } = await import("@tauri-apps/api/core");
    return (await invoke<string | null>("pick_folder").catch(() => null)) ?? null;
  }
  return (window as unknown as { __editorMock?: { pick?: string | null } }).__editorMock?.pick ?? null;
}
