import { app } from "./state.svelte";
import { run } from "./run.svelte";
import { debugLite, debugActive, loadDebug } from "./debugLite.svelte";

/** What a Debug key does (F5 and friends, Run / Stop that share them). Loaded on the first key press, so the first paint does not carry it. */
export async function debugKey(id: string) {
  const paused = debugLite.status === "paused";
  switch (id) {
    case "run.start": if (run.selected && !run.running(run.selected)) void run.start(run.selected); else app.side = "run"; return;
    case "run.stop": if (debugActive()) (await loadDebug()).control("stop"); else if (run.selected) void run.stop(run.selected); return;
    case "debug.start": (await loadDebug()).startOrContinue(); return;
    case "debug.toggleBreakpoint": if (app.current && !app.current.diff) (await loadDebug()).toggleBreakpoint(app.current.path, app.cursor.line); return;
    case "debug.continue": if (paused) (await loadDebug()).control("continue"); return;
    case "debug.stepOver": if (paused) (await loadDebug()).control("next"); return;
    case "debug.stepInto": if (paused) (await loadDebug()).control("step_in"); return;
    case "debug.stepOut": if (paused) (await loadDebug()).control("step_out"); return;
    case "debug.restart": if (debugActive()) (await loadDebug()).control("restart"); return;
    case "debug.pause": if (debugLite.status === "running") (await loadDebug()).control("pause"); return;
  }
}
