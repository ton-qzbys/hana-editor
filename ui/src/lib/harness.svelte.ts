import type { Api, HarnessPairing, HarnessStatus } from "./contract";
import type { MsgKey } from "./i18n";
import { app } from "./state.svelte";

const EVERY_MS = 30_000;

/** Hana Harness as the Editor sees it: is it running with our key, and why not. Read at start, when the window comes forward and every
 *  30 s while it is visible; nothing is read while no key is saved (the status says so by itself). */
class HarnessState {
  status = $state<HarnessStatus | null>(null);
  /** Pairing v1: where the Editor's ask to Harness stands. */
  pairing = $state<HarnessPairing>({ state: "idle" });
  private timer: ReturnType<typeof setInterval> | undefined;

  get running(): boolean { return this.status?.running ?? false; }

  async refresh(api: Api = app.api): Promise<HarnessStatus | null> {
    this.status = await api.harnessStatus().catch(() => null);
    app.harnessRunning = this.running;
    // no working key (none saved, or Harness does not accept it): ask Harness to pair by itself, once per run (the core keeps the rule)
    const why = this.status?.reason;
    if (this.status && !this.status.running && (why === "engine.harnessNoKey" || why === "engine.harnessUnauthorized")) void this.askPair(false);
    return this.status;
  }

  /** "ขออีกครั้ง" (`user`) or the automatic first ask. */
  async askPair(user: boolean) {
    this.pairing = await app.api.harnessPairRequest(user).catch(() => this.pairing);
  }

  async cancelPair() {
    this.pairing = await app.api.harnessPairCancel().catch(() => this.pairing);
  }

  /** What to say about the link with Harness now: a title, one line why, and the action (`again` = ask again, `ask` = ask now, `cancel`). */
  get headline(): { title: MsgKey; body: MsgKey | null; reason: string | null; action: "again" | "ask" | "cancel" | null } {
    const why = this.status?.reason ?? null;
    switch (this.pairing.state) {
      case "waiting": return { title: "pair.waiting.title", body: "pair.waiting.body", reason: null, action: "cancel" };
      case "denied": return { title: "pair.denied.title", body: "pair.denied.body", reason: null, action: "again" };
      case "expired": return { title: "pair.expired.title", body: "pair.expired.body", reason: null, action: "again" };
      case "unreachable": return { title: "pair.unreachable.title", body: "pair.unreachable.body", reason: null, action: "again" };
      default: break;
    }
    if (why === "engine.harnessNoKey") return this.pairing.state === "no_harness" ? { title: "pair.notFound.title", body: "pair.notFound.body", reason: null, action: null } : { title: "pair.noKey.title", body: "pair.noKey.body", reason: null, action: "ask" };
    if (why === "engine.harnessUnauthorized") return { title: "pair.rejected.title", body: this.pairing.state === "no_harness" ? "pair.notFound.body" : "pair.noKey.body", reason: null, action: this.pairing.state === "no_harness" ? null : "ask" };
    if (why === "engine.harnessOff") return { title: "pair.off.title", body: null, reason: why, action: null };
    return { title: "pair.notRunning.title", body: null, reason: why, action: null };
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
    let offPair: (() => void) | undefined;
    let gone = false;
    void app.api.onHarnessPair((p) => { this.pairing = p; if (p.state === "allowed") void this.refresh(); }).then((o) => { if (gone) o(); else offPair = o; });
    void app.api.harnessPairState().then((p) => (this.pairing = p)).catch(() => undefined);
    void this.refresh();
    const tick = () => { if (document.visibilityState === "visible") void this.refresh(); };
    this.timer = setInterval(tick, EVERY_MS);
    document.addEventListener("visibilitychange", tick);
    return () => { gone = true; offPair?.(); clearInterval(this.timer); document.removeEventListener("visibilitychange", tick); };
  }
}

export const harness = new HarnessState();
