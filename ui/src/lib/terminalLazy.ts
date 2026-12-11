/** xterm and the shell state load only when the Terminal tab is first shown (the first paint stays under its script budget). */
type Mod = typeof import("./terminal.svelte");
let mod: Mod | null = null;

export async function loadTerminal(): Promise<Mod> {
  mod ??= await import("./terminal.svelte");
  return mod;
}

/** The module if it has been loaded, else null (nothing to publish yet). */
export const loadedTerminal = (): Mod | null => mod;
