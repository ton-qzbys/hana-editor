/** The window around the app: which system it is, and the caption buttons (minimize, maximize, close) of the custom title bar.
 *  In a plain browser (the mock, the e2e runs) every call does nothing, so the screens still work there. */
export type Os = "windows" | "mac" | "linux";

export const inTauri = (): boolean => typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/** `?os=mac` shows the Mac layout in the mock; a plain browser otherwise shows the Windows one (the main target). */
export function detectOs(): Os {
  if (typeof window === "undefined") return "windows";
  const q = new URLSearchParams(window.location.search).get("os");
  if (q === "mac" || q === "windows" || q === "linux") return q;
  if (!inTauri()) return "windows";
  const ua = navigator.userAgent;
  return /Mac/.test(ua) ? "mac" : /Windows/.test(ua) ? "windows" : "linux";
}

async function win() {
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  return getCurrentWindow();
}

export const minimize = async (): Promise<void> => { if (inTauri()) await (await win()).minimize(); };
export const toggleMaximize = async (): Promise<void> => { if (inTauri()) await (await win()).toggleMaximize(); };
export const closeWindow = async (): Promise<void> => { if (inTauri()) await (await win()).close(); };
export const isMaximized = async (): Promise<boolean> => (inTauri() ? (await win()).isMaximized() : false);
/** Calls `cb` with the new state whenever the window is resized (maximize and restore included); returns the stop function. */
export async function watchMaximized(cb: (maximized: boolean) => void): Promise<() => void> {
  if (!inTauri()) return () => {};
  const w = await win();
  cb(await w.isMaximized());
  return w.onResized(async () => cb(await w.isMaximized()));
}
