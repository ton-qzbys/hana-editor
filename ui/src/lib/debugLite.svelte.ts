import type { DebugStatus } from "./contract";

/** The little of Debug the first paint needs: whether a session is open, the words for the status bar, and whether the Breakpoint box is open.
 *  The store (`debug.svelte.ts`, with the Debug words) loads on demand and keeps this in step. */
export const debugLite = $state<{ status: DebugStatus; headline: string; consoleLabel: string; editing: { path: string; line: number; x: number; y: number } | null }>({ status: "off", headline: "", consoleLabel: "Debug console", editing: null });
export const debugActive = () => debugLite.status === "starting" || debugLite.status === "running" || debugLite.status === "paused";
/** The store, loaded when first needed (a key, a click on Debug, the code area). */
export const loadDebug = async () => { const m = await import("./debug.svelte"); await m.debug.init(); return m.debug; };
