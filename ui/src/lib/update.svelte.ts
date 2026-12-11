import type { Api, UpdateInfo } from "./contract";

export type UpdateState =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "latest" }
  | { kind: "offer"; version: string; notes: string | null }
  | { kind: "installing"; percent: number | null }
  | { kind: "error"; detail: string }
  /** The quiet installer ran but the app came back on the old version. */
  | { kind: "failed"; version: string };

/** Hana Base update flow: check the site once at start (quietly), the chip in the status bar shows only an offer
 *  or a failed install; Settings has the card with Check / Install. Install is always the user's button press. */
class UpdateController {
  state = $state<UpdateState>({ kind: "idle" });
  private api: Api | null = null;
  private started = false;

  /** At start: a failed last install first (asked once; the shell forgets it after answering), else a quiet check. */
  async start(api: Api) {
    if (this.started) return;
    this.started = true;
    this.api = api;
    try {
      const version = await api.updateLastFailure();
      if (version) { this.state = { kind: "failed", version }; return; }
    } catch { /* no answer: carry on with the check */ }
    await this.check(true);
  }

  /** `quiet`: an error at start (offline, site down) leaves the chip hidden instead of showing an error. */
  async check(quiet = false) {
    if (!this.api || this.state.kind === "checking" || this.state.kind === "installing") return;
    const before = this.state;
    this.state = { kind: "checking" };
    try {
      this.state = describe(await this.api.checkUpdate());
    } catch (e) {
      this.state = quiet ? (before.kind === "failed" ? before : { kind: "idle" }) : { kind: "error", detail: String(e) };
    }
  }

  async install() {
    if (!this.api || this.state.kind !== "offer") return;
    this.state = { kind: "installing", percent: null };
    const stop = await this.api.onUpdateProgress((p) => {
      if (this.state.kind !== "installing") return;
      this.state = { kind: "installing", percent: p.total ? Math.min(100, Math.round((p.downloaded / p.total) * 100)) : null };
    });
    try {
      await this.api.installUpdate(); // the app restarts before this returns; the browser preview just finishes
    } catch (e) {
      this.state = { kind: "error", detail: String(e) };
    } finally {
      stop();
    }
  }
}

export function describe(i: UpdateInfo): UpdateState {
  return i.available && i.version ? { kind: "offer", version: i.version, notes: i.notes } : { kind: "latest" };
}

/** Whether the status bar shows the chip: only when there is something to do or to know. */
export function chipShown(s: UpdateState): boolean {
  return s.kind === "offer" || s.kind === "installing" || s.kind === "failed";
}

export const updates = new UpdateController();
