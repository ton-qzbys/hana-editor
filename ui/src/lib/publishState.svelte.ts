import { app } from "./state.svelte";
import { lsp } from "./lsp.svelte";
import { run } from "./run.svelte";
import { tests } from "./tests.svelte";

/** Tells the core what the window shows (`publish_state`), so the AI's `editor_state` and `editor.json` have it: the open
 *  folder, the tabs (path, unsaved, active) and, from lane L4, the services and the newest run ids. Sent 300 ms after the last change; errors are ignored (the core may not know it). */
export function startPublishingState(): () => void {
  let timer: ReturnType<typeof setTimeout> | undefined;
  const stop = $effect.root(() => {
    $effect(() => {
      const state = {
        project: app.project?.path ?? null,
        openFiles: app.openFiles.map((f) => ({ path: f.path, unsaved: app.isDirty(f), active: f.path === app.active })),
        // language helpers running or starting now (`editor.json` and `editor_state` show the count)
        languageServers: lsp.servers.filter((x) => x.state === "ready" || x.state === "starting").length,
        services: run.services.map((s) => ({ id: s.id, name: s.name, port: s.port, profiles: s.chosen, running: run.running(s.id) })),
        lastRunId: run.lastRunId,
        lastTestRunId: tests.runId,
      };
      clearTimeout(timer);
      timer = setTimeout(() => void app.api?.publishState(state).catch(() => {}), 300);
    });
  });
  return () => { clearTimeout(timer); stop(); };
}
