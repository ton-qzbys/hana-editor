<script lang="ts">
  import type { DiffHunk } from "../lib/contract";
  import { t } from "../lib/i18n";

  /** The hunks of one file as plain rows: removed lines on a red background, added on green, never struck through. Read only,
   *  no editor inside (the commit detail of the Git graph and the merge preview use it). */
  interface Props { hunks: DiffHunk[]; testid?: string }
  let { hunks, testid }: Props = $props();
  const rows = $derived(
    hunks.flatMap((h, i) => {
      let o = h.old_start, n = h.new_start;
      const out: { kind: string; text: string; no: number | null }[] = [];
      if (i) out.push({ kind: "gap", text: t("git.diffGap"), no: null });
      for (const l of h.lines) {
        out.push({ kind: l.kind, text: l.text, no: l.kind === "remove" ? o : n });
        if (l.kind !== "add") o++;
        if (l.kind !== "remove") n++;
      }
      return out;
    }),
  );
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex (a scrolling region is reached with the keyboard) -->
<div class="diff" tabindex="0" role="region" aria-label={t("git.g.diffLabel")} data-testid={testid}>
  {#if !rows.length}<p class="none">{t("git.g.noTextDiff")}</p>{/if}
  {#each rows as r, i (i)}
    <div class="line {r.kind}"><span class="no" aria-hidden="true">{r.no ?? ""}</span><span class="sign" aria-hidden="true">{r.kind === "add" ? "+" : r.kind === "remove" ? "−" : ""}</span><code>{r.text}</code></div>
  {/each}
</div>

<style>
  .diff { font-family: var(--font-mono); font-size: var(--fs-13); line-height: var(--lh-ui); overflow: auto; min-height: 0; }
  .line { display: flex; min-width: max-content; }
  .line.add { background: var(--c-diff-add); }
  .line.remove { background: var(--c-diff-remove); }
  .line.gap { color: var(--c-text-muted); background: var(--c-surface-sunken); }
  .no { flex: none; width: var(--w-line-gutter); padding-right: var(--space-2); text-align: right; color: var(--c-text-muted); user-select: none; }
  .sign { flex: none; width: var(--space-4); color: var(--c-text-muted); user-select: none; }
  code { font: inherit; white-space: pre; padding-right: var(--space-4); }
  .none { margin: 0; padding: var(--space-4); color: var(--c-text-muted); font-family: var(--font-ui); font-size: var(--fs-13); }
</style>
