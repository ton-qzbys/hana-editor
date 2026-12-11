/** "Own controls only" (taste: the OS draws native drop-downs, tick boxes and title tooltips, so the apps use their own).
 *  Node only: an app's vitest calls `nativeControls(srcDir)` and expects `[]` (templates/no-native.test.ts in hana-ui). */
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

function svelteFiles(dir: string): string[] {
  return readdirSync(dir).flatMap((n) => {
    if (n === "node_modules") return [];
    const p = join(dir, n);
    return statSync(p).isDirectory() ? svelteFiles(p) : p.endsWith(".svelte") ? [p] : [];
  });
}

/** Every native control in the .svelte files under `dir`, as "path: text". The Dropdown and Checkbox atoms are the only
 *  places allowed to hold a native one (they wrap it). An iframe keeps its title. */
export function nativeControls(dir: string): string[] {
  const out: string[] = [];
  for (const p of svelteFiles(dir)) {
    const rel = relative(dir, p).split("\\").join("/");
    const text = readFileSync(p, "utf8");
    const hit = (re: RegExp, allowed: boolean) => { if (!allowed) for (const m of text.matchAll(re)) out.push(`${rel}: ${m[0].slice(0, 60)}`); };
    hit(/<select[\s>]/g, rel.endsWith("atoms/Dropdown.svelte"));
    hit(/<input[^>]*type="checkbox"/g, rel.endsWith("atoms/Checkbox.svelte"));
    for (const m of text.matchAll(/<[a-z][a-z0-9]*\s[^<\n]*?\stitle=/g)) if (!m[0].includes("<iframe")) out.push(`${rel}: ${m[0].slice(0, 60)}`);
  }
  return out;
}
