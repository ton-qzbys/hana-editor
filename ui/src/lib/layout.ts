import { Layout } from "../hana-ui/lib/layout.svelte";
/** The sidebar fold of Hana Editor (hana-ui's): kept in localStorage `editor.sidebarCollapsed` / `editor.sidebarWidth`.
 *  280 = `--w-side-editor` in app-tokens.css. The editor beside it keeps at least 640 px. */
export const SIDEBAR_W = 280;
export const layout = new Layout({ prefix: "editor", sidebarW: SIDEBAR_W, sidebarMin: 200, sidebarMax: 520, mainMin: 640, narrow: 1024 });
