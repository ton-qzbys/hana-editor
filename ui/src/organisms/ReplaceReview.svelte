<script lang="ts">
  import Modal from "../hana-ui/molecules/Modal.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import Checkbox from "../hana-ui/atoms/Checkbox.svelte";
  import { app } from "../lib/state.svelte";
  import { search } from "../lib/search.svelte";
  import { t } from "../lib/i18n";

  /** The review of a project replace: every change of every file, before anything is written. A file can be left out; a file with
   *  typing in the editor that is not saved yet is left out for you and says why (the replace works on what is on disk). */
  const preview = $derived(search.preview);
  const dirty = (path: string) => { const f = app.openFiles.find((x) => x.path === path); return !!f && app.isDirty(f); };
  let off = $state<Set<string>>(new Set());
  const files = $derived(preview?.files ?? []);
  const kept = $derived(files.filter((f) => !off.has(f.path) && !dirty(f.path)));
  const changes = $derived(kept.reduce((n, f) => n + f.changes.length, 0));
  const total = $derived(files.reduce((n, f) => n + f.changes.length, 0));
  function toggle(path: string, on: boolean) { const next = new Set(off); if (on) next.delete(path); else next.add(path); off = next; }
</script>

{#if preview}
  <Modal title={t("replace.title")} onclose={() => (search.preview = null)} testid="replace-review">
    <p class="sum" data-testid="replace-summary">{files.length ? t("replace.summary", { n: total, f: files.length }) : t("replace.nothing")}</p>
    <div class="list">
      {#each files as f (f.path)}
        {@const unsaved = dirty(f.path)}
        <section class="file" data-testid="replace-file-{f.path}">
          <Checkbox checked={!off.has(f.path) && !unsaved} disabled={unsaved} disabledReason={t("replace.unsaved")} onchange={(v) => toggle(f.path, v)} testid="replace-keep-{f.path}">
            <span class="path">{f.path}</span> <span class="n">{t("replace.fileCount", { n: f.changes.length })}</span>
          </Checkbox>
          {#if unsaved}<p class="why">{t("replace.unsaved")}</p>{/if}
          {#each f.changes as c (c.line)}
            <div class="chg" class:off={off.has(f.path) || unsaved}>
              <span class="ln">{c.line}</span>
              <span class="before">{c.before}</span>
              <span class="after">{c.after}</span>
            </div>
          {/each}
        </section>
      {/each}
    </div>
    {#snippet actions()}
      <Button variant="ghost" onclick={() => (search.preview = null)} testid="replace-cancel">{t("replace.cancel")}</Button>
      <Button variant="primary" disabled={!changes} disabledReason={t("replace.nothingKept")} testid="replace-apply" onclick={() => search.apply(kept.map((f) => f.path))}>{t("replace.apply", { n: changes })}</Button>
    {/snippet}
  </Modal>
{/if}

<style>
  .sum { margin: 0; color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-prose); }
  .list { display: flex; flex-direction: column; gap: var(--space-4); max-height: calc(var(--vh) * 55); overflow-y: auto; min-width: min(var(--w-review), 100%); }
  .file { display: flex; flex-direction: column; gap: var(--space-1); }
  .path { font-weight: var(--fw-medium); overflow-wrap: anywhere; }
  .n { color: var(--c-text-muted); font-size: var(--fs-13); }
  .why { margin: 0; color: var(--c-warning-text); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .chg { display: grid; grid-template-columns: var(--space-8) 1fr; column-gap: var(--space-2); font-family: var(--font-mono); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .chg.off { opacity: 0.5; }
  .ln { grid-row: span 2; text-align: right; color: var(--c-text-faint); padding-right: var(--space-1); }
  /* a removed line is a red background only (no strikethrough); an added line is green */
  .before { background: var(--c-danger-soft); white-space: pre-wrap; overflow-wrap: anywhere; padding: 0 var(--space-1); }
  .after { background: var(--c-success-soft); white-space: pre-wrap; overflow-wrap: anywhere; padding: 0 var(--space-1); }
</style>
