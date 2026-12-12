import type { ReportFact } from "../hana-ui/organisms/ReportProblem.svelte";
import type { ReportForm, SendResult } from "../hana-ui/lib/reportOutbox";

/** What each app gives the shared "Report a problem" parts (wire format v1, plans/report-problem-2026-12-12/build-brief.md).
 *  hana-ui draws the dialog and keeps the outbox; this file is the app's side: the facts (scrubbed), the post, the key. */
export const REPORT_URL = "https://hana-harness.cortexboxai.com/api/report";

export interface ReportSetup {
  /** "harness" | "lens" | "base" | "draw" | "monitor" | "editor" */
  app: string;
  /** The app's version, read when the dialog opens or a report is sent (the app asks its core at start and keeps it; "" until then). */
  version: () => string;
  /** The page the person is on, in words (already full names). */
  page: () => string;
  /** The words of the facts list, from the app's own catalogs (`report.fact*`), so they follow the chosen language. */
  /** The errors on screen when the app knows them better than the collector (Lens: the error kinds the pages show, never names). */
  errors?: () => string[];
  labels: () => { app: string; version: string; os: string; page: string; errors: string };
}

const errors: string[] = [];
/** The last 5 errors the person saw (a red note, an uncaught error). Text only; scrubbed again when the dialog opens. */
export function noteError(text: string): void {
  const s = String(text ?? "").trim();
  if (!s) return;
  errors.push(s.slice(0, 300));
  while (errors.length > 5) errors.shift();
}
export const lastErrors = (): string[] => [...errors];
export const clearErrors = (): void => { errors.length = 0; };

let installed = false;
/** Collects uncaught errors for the facts. Call once at start. */
export function installErrorCollector(w: Window = window): void {
  if (installed) return;
  installed = true;
  w.addEventListener("error", (e) => noteError(e.message || "error"));
  w.addEventListener("unhandledrejection", (e) => noteError(e.reason instanceof Error ? e.reason.message : String(e.reason)));
}

/** Takes private things out of one line before it can leave the computer: user folders, mail addresses, passwords and keys in
 *  `name=value` / `"name":"value"` shapes, `Bearer` tokens, passwords inside `scheme://user:pass@host`, long token-like strings. */
export function scrub(input: string): string {
  let s = String(input ?? "");
  s = s.replace(/([a-z][a-z0-9+.-]*:\/\/)[^\s/@:]+:[^\s/@]+@/gi, "$1***@");
  s = s.replace(/\bBearer\s+[A-Za-z0-9._~+/=-]{8,}/gi, "Bearer ***");
  s = s.replace(/("?(?:password|passwd|pwd|secret|token|api[_-]?key|apikey|access[_-]?key|authorization|auth|key|credential)s?"?\s*[:=]\s*)("[^"]*"|'[^']*'|[^\s,;&]+)/gi, "$1***");
  s = s.replace(/[A-Za-z]:\\Users\\[^\\\s"']+/g, "C:\\Users\\~");
  s = s.replace(/\/(?:Users|home)\/[^/\s"']+/g, "/~");
  s = s.replace(/[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}/g, "***@***");
  s = s.replace(/\b[A-Za-z0-9_-]{32,}\b/g, "***");
  return s;
}

export function osName(nav: Pick<Navigator, "userAgent"> = navigator): string {
  const u = nav.userAgent;
  return /Windows/i.test(u) ? "Windows" : /Mac OS X|Macintosh/i.test(u) ? "macOS" : /Linux/i.test(u) ? "Linux" : "unknown";
}

/** The facts list of the dialog: name, label, value; the person ticks which go. Words are hana-ui's `ui.report.fact*`. */
export function makeFacts(setup: ReportSetup): () => ReportFact[] {
  return () => {
    const L = setup.labels();
    const out: ReportFact[] = [
      { key: "app", label: L.app, value: setup.app },
      { key: "version", label: L.version, value: setup.version() },
      { key: "os", label: L.os, value: osName() },
      { key: "page", label: L.page, value: scrub(setup.page()) },
    ];
    const errs = setup.errors ? setup.errors() : lastErrors();
    if (errs.length) out.push({ key: "errors", label: L.errors, value: errs.map(scrub).join("\n") });
    return out;
  };
}

/** What the Rust side answers (`report_send`): it posts (the key is compiled in there, never in this bundle) and says how it went. */
export interface SendOutcome { ok: boolean; error?: string; permanent?: boolean }
export type Transport = (report: string, picture: string | null) => Promise<SendOutcome>;

const toBase64 = async (b: Blob): Promise<string> => {
  const bytes = new Uint8Array(await b.arrayBuffer());
  let bin = "";
  for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return btoa(bin);
};

/** The real transport: the `report_send` command of the shell. */
export const tauriTransport: Transport = async (report, picture) => {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<SendOutcome>("report_send", { report, picture });
};
/** The browser mock's transport: a plain POST (the e2e tests answer it with a fake endpoint). Never used in the real app. */
export const mockTransport: Transport = async (report, picture) => {
  const body = new FormData();
  body.append("report", new Blob([report], { type: "application/json" }), "report.json");
  if (picture) body.append("picture", new Blob([Uint8Array.from(atob(picture), (c) => c.charCodeAt(0))], { type: "image/png" }), "picture.png");
  const res = await fetch(REPORT_URL, { method: "POST", headers: { "X-Hana-Report-Key": "mock" }, body });
  return res.status === 201 ? { ok: true } : { ok: false, error: String(res.status), permanent: res.status === 400 || res.status === 413 };
};

/** Whether this build can report at all: the shell knows if a key was compiled in (`report_ready`); the mock always can. */
export async function reportReady(inTauri: boolean): Promise<boolean> {
  if (!inTauri) return true;
  try { const { invoke } = await import("@tauri-apps/api/core"); return (await invoke<boolean>("report_ready")) === true; } catch { return false; }
}

/** The post: wire format v1 JSON + optional picture, handed to the transport. permanent = the server said the shape or size is wrong (400/413). */
export function makeSend(setup: ReportSetup, transport: Transport): (f: ReportForm) => Promise<SendResult> {
  return async (f) => {
    const report = JSON.stringify({ v: 1, id: f.id, app: setup.app, version: setup.version(), os: osName(), page: scrub(setup.page()), text: f.text.slice(0, 4000), facts: f.facts, lang: f.lang, sentAt: f.sentAt });
    try {
      const r = await transport(report, f.picture ? await toBase64(f.picture) : null);
      return r.ok ? "ok" : { error: r.error ?? "network", permanent: r.permanent === true };
    } catch (e) {
      return { error: e instanceof Error ? e.message : "network" };
    }
  };
}
