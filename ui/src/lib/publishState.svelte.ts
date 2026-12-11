import { app } from "./state.svelte";
import { loadedTerminal } from "./terminalLazy";

/** Tells the core what the window shows (`publish_state`), so the AI's `editor_state` and `editor.json` have it: the open
 *  folder and the tabs (path, unsaved, active). Sent 300 ms after the last change; errors are ignored (the core may not know it). */
export function startPublishingState(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let tail: string[] = [];
  let last = "";
  let send = () => {};
  const stop = $effect.root(() => {
    $effect(() => {
      const state = {
        project: app.project?.path ?? null,
        openFiles: app.openFiles.map((f) => ({ path: f.path, unsaved: app.isDirty(f), active: f.path === app.active })),
      };
      send = () => {
        clearTimeout(timer);
        timer = setTimeout(() => void app.api?.publishState({ ...state, terminalTail: tail }).catch(() => {}), 300);
      };
      send();
    });
  });
  // the shell's last lines are not reactive state: look every 2 s, and publish only when they changed
  const poll = setInterval(() => {
    const now = loadedTerminal()?.terminal.tail() ?? [];
    const key = now.join("\n");
    if (key !== last) { last = key; tail = now; send(); }
  }, 2000);
  return () => { clearTimeout(timer); clearInterval(poll); stop(); };
}
