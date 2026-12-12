import { captureApp } from "./reportCapture";

/** The state of the report dialog, shared by the title bar flag, the Ctrl K row and the host that draws the dialog.
 *  `open()` first takes the picture (the dialog is not on screen yet, so it is not in it), then shows the dialog. */
class ReportState {
  phase = $state<"idle" | "capturing" | "open">("idle");
  picture = $state<Blob | null>(null);
  captureFailed = $state(false);
  async open(capture: () => Promise<Blob> = captureApp) {
    if (this.phase !== "idle") return;
    this.phase = "capturing";
    try { this.picture = await capture(); this.captureFailed = false; }
    catch { this.picture = null; this.captureFailed = true; }
    this.phase = "open";
  }
  close() { this.phase = "idle"; this.picture = null; this.captureFailed = false; }
}
export const report = new ReportState();
