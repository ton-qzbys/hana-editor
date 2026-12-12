/** The outbox of "Report a problem": a report that could not be sent is kept on this computer (IndexedDB, at most 10) and sent
 *  again when the app starts and every 10 minutes. hana-ui never sends anything itself: the app passes `send` (its own http path).
 *  A report has an `id` made by the app, so a retry that reaches the server twice is still one report there. */

export interface ReportForm {
  /** uuid made on the first try; a retry sends the same one. */
  id: string;
  text: string;
  /** Only the facts the person left ticked: name → value. */
  facts: Record<string, string>;
  lang: string;
  /** RFC 3339. */
  sentAt: string;
  /** The app window as a PNG, cover boxes already burned in. Left out = text only. */
  picture?: Blob;
}

/** 'ok' = the server has it. `error` = it does not; `permanent` = sending again cannot help (the server said the shape or size is wrong), so it is not kept. */
export type SendResult = "ok" | { error: string; permanent?: boolean };
export type SendFn = (form: ReportForm) => Promise<SendResult>;

export interface OutboxStore {
  all(): Promise<ReportForm[]>;
  put(form: ReportForm): Promise<void>;
  del(id: string): Promise<void>;
}

export const MAX_KEPT = 10;
export const RETRY_EVERY_MS = 10 * 60 * 1000;

/** What `add` did: `sent` (server has it), `kept` (on this computer, will be tried again), `rejected` (the server said no for good; `error` says why). */
export type AddResult = { state: "sent" } | { state: "kept" } | { state: "rejected"; error: string };

export class Outbox {
  private listeners = new Set<() => void>();
  private busy = false;
  constructor(private store: OutboxStore, private send: SendFn) {}

  /** Try to send now; keep it when that fails. */
  async add(form: ReportForm): Promise<AddResult> {
    const r = await this.try(form);
    if (r === "ok") return { state: "sent" };
    if (r.permanent) return { state: "rejected", error: r.error };
    await this.store.put(form);
    await this.trim();
    this.emit();
    return { state: "kept" };
  }

  async list(): Promise<ReportForm[]> {
    return (await this.store.all()).sort((a, b) => a.sentAt.localeCompare(b.sentAt));
  }

  async remove(id: string): Promise<void> {
    await this.store.del(id);
    this.emit();
  }

  /** Send everything that is kept, oldest first; stop at the first failure (no internet: the rest would fail too). */
  async retry(): Promise<{ sent: number; left: number }> {
    if (this.busy) return { sent: 0, left: (await this.store.all()).length };
    this.busy = true;
    let sent = 0;
    try {
      for (const f of await this.list()) {
        const r = await this.try(f);
        if (r === "ok" || r.permanent) { await this.store.del(f.id); if (r === "ok") sent++; }
        else break;
      }
    } finally { this.busy = false; }
    this.emit();
    return { sent, left: (await this.store.all()).length };
  }

  /** Retry now (the app has just started) and every 10 minutes. Returns the stop function. */
  start(everyMs = RETRY_EVERY_MS): () => void {
    void this.retry();
    const t = setInterval(() => void this.retry(), everyMs);
    return () => clearInterval(t);
  }

  subscribe(fn: () => void): () => void {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  private async try(form: ReportForm): Promise<SendResult> {
    try { return await this.send(form); } catch (e) { return { error: e instanceof Error ? e.message : String(e) }; }
  }
  private async trim() {
    const all = await this.list();
    for (const old of all.slice(0, Math.max(0, all.length - MAX_KEPT))) await this.store.del(old.id);
  }
  private emit() { for (const fn of this.listeners) fn(); }
}

/** A store that lives only in memory (tests, and an app window where IndexedDB is not there). */
export function memoryStore(): OutboxStore {
  const m = new Map<string, ReportForm>();
  return { all: async () => [...m.values()], put: async (f) => void m.set(f.id, f), del: async (id) => void m.delete(id) };
}

/** The real one: IndexedDB `hana-report-outbox`. Falls back to memory when IndexedDB cannot open. */
export function indexedDbStore(name = "hana-report-outbox"): OutboxStore {
  let db: Promise<IDBDatabase> | null = null;
  const open = () => (db ??= new Promise<IDBDatabase>((resolve, reject) => {
    const req = indexedDB.open(name, 1);
    req.onupgradeneeded = () => req.result.createObjectStore("reports", { keyPath: "id" });
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  }));
  const run = async <T>(mode: IDBTransactionMode, f: (s: IDBObjectStore) => IDBRequest<T>): Promise<T> => {
    const d = await open();
    return new Promise<T>((resolve, reject) => {
      const req = f(d.transaction("reports", mode).objectStore("reports"));
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => reject(req.error);
    });
  };
  if (typeof indexedDB === "undefined") return memoryStore();
  return {
    all: () => run("readonly", (s) => s.getAll() as IDBRequest<ReportForm[]>),
    put: async (f) => void (await run("readwrite", (s) => s.put(f))),
    del: async (id) => void (await run("readwrite", (s) => s.delete(id))),
  };
}
