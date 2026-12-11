<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import { edits } from "../lib/harnessEdits.svelte";
  import { app } from "../lib/state.svelte";
  import { t } from "../lib/i18n";
  import { words } from "../lib/words";
  import { baseName } from "../lib/files";

  /** The Harness edits list (picture 6): the thread that works on this folder, its files, and each hunk with take / refuse / ask why. */
</script>

<div class="edits" data-testid="harness-edits">
  {#if !edits.thread}
    <p class="none" data-testid="edits-empty">{t("edits.empty")}</p>
  {:else}
    <header>
      <strong>{edits.changes?.thread_title ?? edits.thread.title}</strong>
      <Button variant="ghost" size="sm" testid="edits-open-harness" onclick={() => edits.review()}>{t("edits.openHarness")}</Button>
    </header>
    {#if edits.error}<p class="err" role="alert" data-testid="edits-error">{t("edits.failed", { why: words(edits.error, "error.harness") })}</p>{/if}
    {#each edits.files as f (f.path)}
      <section>
        <button type="button" class="file" data-testid="edits-file-{baseName(f.path)}" onclick={() => app.openAt(f.path, f.hunks[0]?.hunk.new_start ?? 1)}>
          <span>{baseName(f.path)}</span>
          <em>{f.status === "A" ? t("edits.new") : t("edits.hunks", { n: f.hunks.length })}</em>
        </button>
        {#each f.hunks as h (h.id)}
          <div class="hunk" data-testid="edits-hunk">
            <pre>{#each h.hunk.lines as l, i (i)}<span class={l.kind}>{l.kind === "add" ? "+" : l.kind === "remove" ? "-" : " "} {l.text}
</span>{/each}</pre>
            <div class="row">
              <Button variant="primary" size="sm" testid="hunk-accept" onclick={() => edits.decide(h, true)}>{t("edits.accept")}</Button>
              <Button variant="ghost" size="sm" testid="hunk-reject" onclick={() => edits.decide(h, false)}>{t("edits.reject")}</Button>
              <Button variant="ghost" size="sm" testid="hunk-why" onclick={() => edits.askWhy(h, t("edits.whyDraft", { file: baseName(h.path) }))}>{t("edits.why")}</Button>
            </div>
          </div>
        {/each}
      </section>
    {/each}
    {#if !edits.open.length}<p class="none" data-testid="edits-done">{t("edits.allDecided")}</p>{/if}
    <p class="hint">{t("edits.hint")}</p>
  {/if}
</div>

<style>
  .edits { flex: 1; min-height: 0; overflow: auto; padding: var(--space-3) var(--space-4); display: flex; flex-direction: column; gap: var(--space-3); }
  header { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); font-size: var(--fs-14); line-height: var(--lh-ui); }
  .file { width: 100%; display: flex; justify-content: space-between; gap: var(--space-2); background: none; border: 0; padding: var(--space-1) 0; color: var(--c-text); font: inherit; font-size: var(--fs-14); cursor: pointer; text-align: start; }
  .file em { font-style: normal; color: var(--c-text-muted); font-size: var(--fs-13); }
  .hunk { border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); padding: var(--space-2); margin-bottom: var(--space-2); }
  pre { margin: 0 0 var(--space-2); overflow: auto; font-family: var(--font-mono); font-size: var(--fs-12); line-height: var(--lh-code, 1.6); }
  pre span { display: block; white-space: pre; }
  .add { color: var(--c-success-text); }
  .remove { color: var(--c-danger); }
  .row { display: flex; gap: var(--space-1); flex-wrap: wrap; }
  .none, .hint { margin: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .err { margin: 0; color: var(--c-danger); font-size: var(--fs-13); }
</style>
