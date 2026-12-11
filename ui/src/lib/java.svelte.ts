import type { JavaOverview, Jdk } from "./contract";
import { app } from "./state.svelte";

/** `17.0.11` → 17, `1.8.0_392` → 8 (mirrors `jdk::major` in the core). */
export function major(version: string): number | null {
  const parts = version.split(/[^0-9]+/).filter(Boolean);
  if (!parts.length) return null;
  const first = Number(parts[0]);
  return first === 1 ? (parts[1] ? Number(parts[1]) : null) : first;
}

/** One Java in words: "Java 17 (Temurin)". */
export const javaLabel = (j: Pick<Jdk, "version" | "vendor">): string => `${major(j.version) ?? j.version} (${j.vendor})`;

/** L4's one Java per project: the overview (JDKs found, the project's Java, where it is used) and the chip + card that show it. */
class JavaState {
  overview = $state<JavaOverview | null>(null);
  open = $state(false);
  error = $state(false);

  async refresh() {
    try { this.overview = await app.api.javaOverview(); this.error = false; } catch { this.overview = null; this.error = true; }
  }
  async choose(path: string) {
    this.overview = await app.api.setProjectJava(path);
  }
  get project(): Jdk | null { return this.overview?.jdks.find((j) => j.path === this.overview?.project_java) ?? null; }
  /** Any place that does not use the project's Java (or no Java at all): the chip warns. */
  get allOk(): boolean { return !!this.project && (this.overview?.uses.every((u) => u.ok) ?? false); }
}
export const java = new JavaState();
