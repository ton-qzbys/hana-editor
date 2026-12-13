import type { HierarchyDirection, HierarchyItem } from "../contract";
import { app } from "../state.svelte";
import { blockedWords, lspWords } from "./reason";

export interface HNode { item: HierarchyItem; children: HNode[] | null; open: boolean; loading: boolean; error: string }
const node = (item: HierarchyItem): HNode => ({ item, children: null, open: false, loading: false, error: "" });

/** The call hierarchy (who calls this / what it calls) and the type hierarchy (supertypes / subtypes) in the bottom panel: one level
 *  per question, the next level is asked when a row is opened. */
class Hierarchy {
  kind = $state<"calls" | "types">("calls");
  direction = $state<HierarchyDirection>("incoming");
  root = $state<HNode | null>(null);
  message = $state("");
  private origin: { path: string; line: number; col: number; name: string } | null = null;

  async show(kind: "calls" | "types", path: string, line: number, col: number, name: string, direction?: HierarchyDirection) {
    this.kind = kind;
    this.direction = direction ?? (kind === "calls" ? "incoming" : "supertypes");
    this.origin = { path, line, col, name };
    app.bottom = "hierarchy";
    await this.reload();
  }
  async setDirection(d: HierarchyDirection) { this.direction = d; await this.reload(); }

  private async reload() {
    const o = this.origin;
    if (!o) return;
    this.message = "";
    const why = blockedWords(o.path);
    if (why) { this.root = null; this.message = why; return; }
    const root = node({ name: o.name, detail: null, kind: "method", path: o.path, line: o.line, col: o.col });
    this.root = root;
    await this.load(root);
  }

  async load(n: HNode) {
    n.loading = true; n.error = "";
    try { n.children = (await app.api.lspHierarchy(n.item.path, n.item.line, n.item.col, this.direction)).map(node); n.open = true; }
    catch (e) { n.error = lspWords(e); }
    n.loading = false;
  }
  async toggle(n: HNode) {
    if (n.open) { n.open = false; return; }
    if (n.children === null) await this.load(n); else n.open = true;
  }
}
export const hierarchy = new Hierarchy();
