import type { Api, HarnessStatus } from "./contract";
import { app } from "./state.svelte";

const EVERY_MS = 30_000;

/** Hana Harness as the Editor sees it: is it running with our key, and why not. Read at start, when the window comes forward and every
 *  30 s while it is visible; nothing is read while no key is saved (the status says so by itself). */
class HarnessState {
  status = $state<HarnessStatus | null>(null);
  private timer: ReturnType<typeof setInterval> | undefined;

  get running(): boolean { return this.status?.running ?? false; }

  async refresh(api: Api = app.api): Promise<HarnessStatus | null> {
    this.status = await api.harnessStatus().catch(() => null);
    app.harnessRunning = this.running;
    return this.status;
  }

  /** Paste a key: saved in the credential store, then the status answers with it. Throws the core's error (a words key) when it is not a key. */
  async setKey(key: string): Promise<HarnessStatus> {
    this.status = await app.api.harnessSetKey(key);
    app.harnessRunning = this.running;
    return this.status;
  }

  async forgetKey() {
    await app.api.harnessForgetKey();
    await this.refresh();
  }

  /** Start watching (App.svelte calls this once); returns the stop function. */
  start(): () => void {
    void this.refresh();
    const tick = () => { if (document.visibilityState === "visible") void this.refresh(); };
    this.timer = setInterval(tick, EVERY_MS);
    document.addEventListener("visibilitychange", tick);
    return () => { clearInterval(this.timer); document.removeEventListener("visibilitychange", tick); };
  }
}

export const harness = new HarnessState();
