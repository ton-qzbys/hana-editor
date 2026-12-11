import { app } from "./state.svelte";
import { lsp } from "./lsp.svelte";

/** Tells the core what the window shows (`publish_state`), so the AI's `editor_state` and `editor.json` have it: the open
 *  folder and the tabs (path, unsaved, active). Sent 300 ms after the last change; errors are ignored (the core may not know it). */
export function startPublishingState(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const stop = $effect.root(() => {
    $effect(() => {
      const state = {
        project: app.project?.path ?? null,
        openFiles: app.openFiles.map((f) => ({ path: f.path, unsaved: app.isDirty(f), active: f.path === app.active })),
        // language helpers running or starting now (`editor.json` and `editor_state` show the count)
        languageServers: lsp.servers.filter((x) => x.state === "ready" || x.state === "starting").length,
      };
      clearTimeout(timer);
      timer = setTimeout(() => void app.api?.publishState(state).catch(() => {}), 300);
    });
  });
  return () => { clearTimeout(timer); stop(); };
}
