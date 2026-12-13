import type { Api, CommitFile, ConflictState, GraphCommit, GraphRef, MergePreview, StashInfo } from "../contract";

const fail = (kind: string, detail?: string) => Promise.reject({ kind, detail });
const full = (short: string) => (short + "f0e1d2c3b4a5968778695a4b3c2d1e0f9a8b7c6d").slice(0, 40);
const T = (day: number, h: number, m: number) => Date.UTC(2026, 11, day, h - 7, m) / 1000;
const bkk = (at: number) => new Date((at + 7 * 3600) * 1000).toISOString().slice(0, 16).replace("T", " ");

interface Seed { short: string; parents: string[]; refs?: [string, GraphRef["kind"]][]; author: string; at: number; summary: string; files?: CommitFile[] }
const SEED: Seed[] = [
  { short: "a41c9e2", parents: ["7be03d1"], refs: [["feature/ORD-412-create-order", "branch"]], author: "ต้นอ่อน", at: T(13, 22, 41), summary: "ORD-412: reject orders with an empty basket" },
  { short: "7be03d1", parents: ["e08b214"], author: "ต้นอ่อน", at: T(13, 20, 15), summary: "ORD-412: create order endpoint",
    files: [{ path: "src/main/java/com/acme/order/api/OrderController.java", status: "M", added: 18, removed: 2 }, { path: "src/main/java/com/acme/order/OrderService.java", status: "M", added: 24, removed: 6 }, { path: "src/main/java/com/acme/order/api/CreateOrderRequest.java", status: "A", added: 9, removed: 0 }] },
  { short: "c52f8a0", parents: ["19d7e63"], refs: [["feature/payment", "branch"], ["origin/feature/payment", "remote"]], author: "มีนา", at: T(13, 17, 52), summary: "Add payment retry with backoff",
    files: [{ path: "src/main/java/com/acme/order/OrderService.java", status: "M", added: 7, removed: 1 }] },
  { short: "19d7e63", parents: ["e08b214"], author: "มีนา", at: T(13, 14, 8), summary: "Add PaymentClient authorize call" },
  { short: "e08b214", parents: ["3fa91c7"], refs: [["main", "branch"], ["origin/main", "remote"]], author: "ภูมิ", at: T(12, 16, 30), summary: "Merge pull request: inventory reservation" },
  { short: "3fa91c7", parents: ["b6d4025"], author: "ภูมิ", at: T(11, 11, 2), summary: "Bump Spring Boot to 3.3.5" },
  { short: "b6d4025", parents: ["d7a3b50"], refs: [["v0.4.0", "tag"]], author: "ต้นอ่อน", at: T(10, 19, 47), summary: "Add OrderRepository tests" },
  { short: "5c1e8f9", parents: ["d7a3b50"], refs: [["fix/null-customer", "branch"]], author: "นภา", at: T(10, 15, 20), summary: "Fix null customer id on create" },
  { short: "d7a3b50", parents: ["0e92c6a"], author: "ต้นอ่อน", at: T(8, 10, 11), summary: "Initial order model" },
  { short: "0e92c6a", parents: [], author: "ต้นอ่อน", at: T(8, 9, 30), summary: "Set up Gradle multi-module build" },
];
const DEFAULT_FILES: CommitFile[] = [{ path: "src/main/java/com/acme/order/OrderService.java", status: "M", added: 4, removed: 1 }];
const CONFLICT_FILE = "src/main/java/com/acme/order/OrderService.java";

/** The Git graph of the browser mock: the sample repository's history in memory, with actions that change it (and an Undo that
 *  restores the last picture). `feature/payment` is the branch that conflicts when it is merged. */
export function gitGraphMock(cur: { get: () => string; set: (b: string) => void }): Partial<Api> {
  let commits: GraphCommit[] = SEED.map((s) => ({
    id: full(s.short), short: s.short, parents: s.parents.map(full), refs: (s.refs ?? []).map(([name, kind]) => ({ name, kind, current: false })),
    author: s.author, at: s.at, when: bkk(s.at), summary: s.summary,
  }));
  const files = new Map(SEED.map((s) => [full(s.short), s.files ?? DEFAULT_FILES]));
  let stashes: StashInfo[] = [];
  let op: ConflictState | null = null;
  let serial = 0;
  const snaps: { head: string; commits: GraphCommit[]; branch: string }[] = [];

  const withCurrent = (): GraphCommit[] => commits.map((c) => ({ ...c, refs: c.refs.map((r) => ({ ...r, current: r.kind === "branch" && r.name === cur.get() })) }));
  const tipOf = (name: string) => commits.find((c) => c.refs.some((r) => r.name === name && r.kind !== "tag"));
  const head = () => tipOf(cur.get()) ?? commits[0];
  const moveRef = (name: string, to: GraphCommit) => {
    commits = commits.map((c) => ({ ...c, refs: c.refs.filter((r) => !(r.name === name && r.kind === "branch")) }));
    commits = commits.map((c) => (c.id === to.id ? { ...c, refs: [...c.refs, { name, kind: "branch" as const, current: false }] } : c));
  };
  const add = (c: Omit<GraphCommit, "when" | "short" | "refs" | "id"> & { refs?: GraphRef[] }) => {
    const id = full(`e${(++serial).toString(16).padStart(6, "0")}`);
    const made: GraphCommit = { ...c, id, short: id.slice(0, 7), refs: [], when: bkk(c.at) };
    commits = [made, ...commits];
    return made;
  };
  const NOW = T(14, 0, 5);

  const preview = (source: string, target: string): MergePreview => {
    const s = tipOf(source), t = tipOf(target);
    if (!s || !t) throw { kind: "git", detail: "engine.gitBadName" };
    if (source === target || source === "main" && target === "feature/ORD-412-create-order") return { source, target, up_to_date: true, fast_forward: false, commits: [], files: [], conflicts: [] };
    const incoming = source.includes("payment") ? commits.filter((c) => ["c52f8a0", "19d7e63"].includes(c.short)) : [s];
    return {
      source, target, up_to_date: false, fast_forward: !source.includes("payment") && target === "main" && source === "feature/ORD-412-create-order",
      commits: incoming, files: files.get(s.id) ?? DEFAULT_FILES,
      conflicts: source.includes("payment") && target !== "feature/payment" ? [CONFLICT_FILE] : [],
    };
  };

  const act: Api["gitAction"] = async (action, a) => {
    const before = head().id;
    const ok = (output = "") => ({ ok: true, conflicts: false, before, output });
    if (["merge", "rebase", "cherry_pick", "revert", "reset"].includes(action)) snaps.push({ head: before, commits: structuredClone(commits), branch: cur.get() });
    const name = String(a.name ?? "");
    switch (action) {
      case "pull": if (a.mode === "ff" && typeof location !== "undefined" && location.search.includes("diverged")) return fail("git", "engine.gitDiverged"); return ok();
      case "fetch": case "push": return ok();
      case "branch_create": {
        const from = commits.find((c) => c.id === a.from) ?? head();
        commits = commits.map((c) => (c.id === from.id ? { ...c, refs: [...c.refs, { name, kind: "branch", current: false }] } : c));
        if (a.checkout !== false) cur.set(name);
        return ok();
      }
      case "branch_rename": commits = commits.map((c) => ({ ...c, refs: c.refs.map((r) => (r.name === a.from ? { ...r, name: String(a.to) } : r)) })); if (cur.get() === a.from) cur.set(String(a.to)); return ok();
      case "branch_delete":
        if (a.force !== true && !a.remote && name === "feature/payment") return fail("git", "error: the branch 'feature/payment' is not fully merged.");
        commits = commits.map((c) => ({ ...c, refs: c.refs.filter((r) => r.name !== name) }));
        return ok();
      case "tag": commits = commits.map((c) => (c.id === (a.id || head().id) ? { ...c, refs: [...c.refs, { name, kind: "tag" as const, current: false }] } : c)); return ok();
      case "tag_delete": commits = commits.map((c) => ({ ...c, refs: c.refs.filter((r) => !(r.kind === "tag" && r.name === name)) })); return ok();
      case "merge": {
        if (a.into) cur.set(String(a.into));
        const src = tipOf(String(a.branch));
        if (!src) return fail("git", "engine.gitBadName");
        if (String(a.branch).includes("payment") && cur.get() !== "feature/payment") {
          op = { operation: "merge", label: String(a.branch), files: [CONFLICT_FILE] };
          return { ok: false, conflicts: true, before, output: "CONFLICT (content)" };
        }
        const m = add({ parents: [head().id, src.id], author: "ต้นอ่อน", at: NOW, summary: `Merge branch '${a.branch}' into ${cur.get()}` });
        moveRef(cur.get(), m);
        files.set(m.id, files.get(src.id) ?? DEFAULT_FILES);
        return ok();
      }
      case "cherry_pick": case "revert": {
        const src = commits.find((c) => c.id === a.id)!;
        const m = add({ parents: [head().id], author: "ต้นอ่อน", at: NOW, summary: action === "revert" ? `Revert "${src.summary}"` : src.summary });
        moveRef(cur.get(), m);
        files.set(m.id, files.get(src.id) ?? DEFAULT_FILES);
        return ok();
      }
      case "rebase": return ok();
      case "reset": { const t = commits.find((c) => c.id === a.target); if (t) moveRef(cur.get(), t); return ok(); }
      case "undo": {
        let i = -1; snaps.forEach((s, k) => { if (s.head === a.to) i = k; });
        if (i >= 0) { commits = snaps[i].commits; cur.set(snaps[i].branch); snaps.length = i; }
        return ok();
      }
      case "stash_push": stashes = [{ index: 0, message: `On ${cur.get()}: ${a.message || "WIP"}`, when: bkk(NOW) }, ...stashes].map((s, i) => ({ ...s, index: i })); return ok();
      case "stash_apply": return ok();
      case "stash_pop": case "stash_drop": stashes = stashes.filter((s) => s.index !== a.index).map((s, i) => ({ ...s, index: i })); return ok();
      case "merge_abort": case "rebase_abort": case "cherry_pick_abort": case "revert_abort": op = null; return ok();
      case "resolve_side": if (op) op = { ...op, files: op.files.filter((f) => f !== a.path) }; return ok();
      case "merge_continue": case "rebase_continue": case "cherry_pick_continue": case "revert_continue": {
        if (op?.operation === "merge") {
          const src = tipOf(op.label)!;
          const m = add({ parents: [head().id, src.id], author: "ต้นอ่อน", at: NOW, summary: `Merge branch '${op.label}' into ${cur.get()}` });
          moveRef(cur.get(), m);
        }
        op = null;
        return ok();
      }
      default: return ok();
    }
  };

  return {
    gitGraph: async (limit, f) => {
      let list = withCurrent();
      if (f?.branch) {
        const tip = list.find((c) => c.refs.some((r) => r.name === f.branch));
        const keep = new Set<string>();
        const walk = (id: string) => { const c = list.find((x) => x.id === id); if (c && !keep.has(id)) { keep.add(id); c.parents.forEach(walk); } };
        if (tip) walk(tip.id);
        list = list.filter((c) => keep.has(c.id));
      }
      if (f?.author) list = list.filter((c) => c.author.toLowerCase().includes(f.author!.toLowerCase()));
      if (f?.text) list = list.filter((c) => c.summary.toLowerCase().includes(f.text!.toLowerCase()));
      return { commits: list.slice(0, limit), more: list.length > limit };
    },
    gitCommitFiles: async (id) => files.get(id) ?? DEFAULT_FILES,
    gitCommitDiff: async (_id, path) => ({ path, hunks: [{ old_start: 36, new_start: 36, lines: [
      { kind: "context", text: "    @PostMapping" },
      { kind: "context", text: "    public ResponseEntity<OrderDto> create(" },
      { kind: "remove", text: "            @RequestBody Order order) {" },
      { kind: "add", text: "            @Valid @RequestBody CreateOrderRequest request) {" },
      { kind: "add", text: "        Order order = orderService.create(request.toCommand());" },
      { kind: "context", text: "        return ResponseEntity.ok(OrderDto.from(order));" },
      { kind: "context", text: "    }" },
    ] }] }),
    gitHistory: async () => commits.slice(0, 4),
    gitStashes: async () => stashes.map((s) => ({ ...s })),
    gitMergePreview: async (s, t) => preview(s, t),
    gitConflicts: async () => op ?? { operation: "", label: "", files: [] },
    gitConflictFile: async (path) => ({
      path, ours_label: "main", theirs_label: "feature/payment",
      blocks: [
        { kind: "same", lines: ["package com.acme.order;", "", "import java.util.List;", "", "@Service", "public class OrderService {", "    private final PaymentClient payments;", "", "    public Order create(CreateOrderRequest request) {", "        Order order = new Order(request.customerId());"], ours: [], theirs: [], base: [] },
        { kind: "conflict", lines: [], theirs: ["        payments.authorize(order.total(), request.card());"], ours: ["        payments.authorize(order.total());"], base: [] },
        { kind: "conflict", lines: [], theirs: ["        return retry.run(() -> repository.save(order));"], ours: ['        audit.record("order.created", order.id());', "        return repository.save(order);"], base: [] },
        { kind: "same", lines: ["    }", "", "    public void cancel(String id) {", "        repository.deleteById(id);", "    }", "}"], ours: [], theirs: [], base: [] },
      ],
    }),
    gitResolve: async (path) => { if (op) op = { ...op, files: op.files.filter((f) => f !== path) }; },
    gitAction: act,
  };
}
