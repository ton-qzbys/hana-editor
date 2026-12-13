<script lang="ts">
  import Modal from "../hana-ui/molecules/Modal.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import Checkbox from "../hana-ui/atoms/Checkbox.svelte";
  import Dropdown from "../hana-ui/atoms/Dropdown.svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import Segmented from "../hana-ui/atoms/Segmented.svelte";
  import { git, gitWords } from "../lib/git.svelte";
  import { graph } from "../lib/gitGraph.svelte";
  import { app } from "../lib/state.svelte";
  import { baseName } from "../lib/files";
  import { t } from "../lib/i18n";

  /** The questions of the Git graph. One dialog at a time: new branch, merge or rebase (with the preview of what it would do), stash,
   *  reset (says what is lost), tag, rename, delete. Anything that cannot be undone says so in words before its button. */
  const d = $derived(graph.dialog);
  const close = () => { graph.dialog = null; graph.preview = null; graph.previewError = ""; err = ""; };
  let err = $state("");
  let name = $state("");
  let text = $state("");
  let checkout = $state(true);
  let source = $state("");
  let how = $state<"merge" | "rebase">("merge");
  let armed = $state<number | null>(null);
  let lost = $state<{ commits: number; files: number } | null>(null);

  // each time another dialog opens, its fields start from what it was opened with
  let seen: unknown = null;
  $effect(() => {
    if (d === seen) return;
    seen = d;
    err = ""; name = ""; text = ""; armed = null; lost = null; checkout = true;
    if (d?.kind === "merge") { source = d.source; how = d.how; }
    if (d?.kind === "rename") name = d.name;
    if (d?.kind === "tag" || d?.kind === "branch") name = "";
    if (d?.kind === "reset" && d.mode === "hard") void countLost(d.id);
  });
  async function countLost(id: string) {
    try {
      const p = await app.api.gitMergePreview("HEAD", id);
      lost = { commits: p.commits.length, files: git.changedCount };
    } catch { lost = { commits: 0, files: git.changedCount }; }
  }
  $effect(() => { if (d?.kind === "merge" && source) void graph.previewMerge(source, d.target); else graph.preview = null; });

  const others = $derived(
    graph.refs.filter((r) => (r.kind === "branch" || r.kind === "remote") && r.name !== (d?.kind === "merge" ? d.target : "") && r.name !== "HEAD").map((r) => ({ value: r.name, label: r.name, detail: r.kind === "remote" ? t("git.remoteBranch") : undefined })),
  );
  const p = $derived(graph.preview);

  async function go(f: () => Promise<unknown>) {
    err = "";
    try { await f(); close(); } catch (e) { err = gitWords(e); }
  }
  /** Runs an action; a git error stays in the dialog, anything else (done, or stopped on conflicts) closes it. */
  async function act(action: Parameters<typeof graph.run>[0], args: Record<string, unknown>, label: string, undoable = false) {
    err = "";
    const res = await graph.run(action, args, label, undoable);
    if (res) close();
    else if (graph.failed) { err = graph.failed; graph.error = ""; }
  }
  const how2 = [{ id: "merge", label: t("git.g.merge") }, { id: "rebase", label: t("git.g.rebase") }];
</script>

{#if d?.kind === "branch"}
  <Modal title={t("git.g.dlg.branchTitle")} onclose={close} testid="dlg-branch">
    <p class="note">{t("git.g.dlg.branchFrom", { from: d.fromLabel })}</p>
    <Input bind:value={name} label={t("git.g.dlg.branchName")} mono onsubmit={() => name.trim() && act("branch_create", { name: name.trim(), from: d.from, checkout }, t("git.g.did.branch", { name: name.trim() }))} testid="dlg-branch-name" />
    <Checkbox checked={checkout} label={t("git.g.dlg.branchSwitch")} onchange={(v) => (checkout = v)} testid="dlg-branch-switch" />
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    {#snippet actions()}
      <Button variant="ghost" onclick={close}>{t("file.cancel")}</Button>
      <Button variant="primary" disabled={!name.trim()} disabledReason={t("git.g.dlg.nameFirst")} onclick={() => act("branch_create", { name: name.trim(), from: d.from, checkout }, t("git.g.did.branch", { name: name.trim() }))} testid="dlg-branch-ok">{t("git.g.dlg.branchOk")}</Button>
    {/snippet}
  </Modal>
{:else if d?.kind === "merge"}
  <Modal title={how === "merge" ? t("git.g.dlg.mergeTitle", { target: d.target }) : t("git.g.dlg.rebaseTitle", { target: d.target })} onclose={close} testid="dlg-merge" wide>
    <div class="row">
      <Segmented options={how2} value={how} onpick={(v) => (how = v as "merge" | "rebase")} label={t("git.g.dlg.how")} testid="dlg-how" />
      <div class="grow"><Dropdown bind:value={source} options={others} label={t("git.g.dlg.source")} placeholder={t("git.g.dlg.pickSource")} search={t("git.branchSearch")} fill testid="dlg-source" /></div>
    </div>
    <p class="note">{how === "merge" ? t("git.g.dlg.mergeAbout", { source: source || "…", target: d.target }) : t("git.g.dlg.rebaseAbout", { source: source || "…", target: d.target })}</p>
    {#if graph.previewError}<p class="err" role="alert">{graph.previewError}</p>
    {:else if p && source}
      <div class="pv" data-testid="merge-preview">
        {#if p.up_to_date}
          <p class="ok">{t("git.g.pv.upToDate", { source: p.source, target: p.target })}</p>
        {:else}
          {#if p.fast_forward && how === "merge"}<p class="ok">{t("git.g.pv.fastForward")}</p>{/if}
          <h4>{t("git.g.pv.commits", { n: p.commits.length })}</h4>
          <ul>{#each p.commits.slice(0, 5) as c (c.id)}<li><code>{c.short}</code> {c.summary}</li>{/each}{#if p.commits.length > 5}<li class="more">{t("git.g.pv.more", { n: p.commits.length - 5 })}</li>{/if}</ul>
          <h4>{t("git.g.pv.files", { n: p.files.length })}</h4>
          <ul>{#each p.files.slice(0, 8) as f (f.path)}<li><span class="s">{f.status}</span> {baseName(f.path)} <span class="num"><b class="a">{f.added ? `+${f.added}` : ""}</b> <b class="r">{f.removed ? `−${f.removed}` : ""}</b></span></li>{/each}{#if p.files.length > 8}<li class="more">{t("git.g.pv.more", { n: p.files.length - 8 })}</li>{/if}</ul>
          {#if p.conflicts.length}
            <h4 class="warn">{t("git.g.pv.conflicts", { n: p.conflicts.length })}</h4>
            <ul data-testid="merge-conflicts">{#each p.conflicts as f (f)}<li class="warn">{f}</li>{/each}</ul>
          {:else if !p.fast_forward}<p class="ok" data-testid="merge-clean">{t("git.g.pv.noConflicts")}</p>{/if}
        {/if}
      </div>
    {/if}
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    {#snippet actions()}
      <Button variant="ghost" onclick={close}>{t("file.cancel")}</Button>
      {#if how === "merge"}
        <Button variant="primary" disabled={!source || !p || p.up_to_date} disabledReason={!source ? t("git.g.dlg.pickSource") : t("git.g.pv.nothing")} onclick={() => act("merge", { branch: source, into: d.target }, t("git.g.did.merge", { source, target: d.target }), true)} testid="dlg-merge-ok">{t("git.g.dlg.mergeOk")}</Button>
      {:else}
        <Button variant="primary" disabled={!source || !p || p.up_to_date} disabledReason={!source ? t("git.g.dlg.pickSource") : t("git.g.pv.nothing")} onclick={() => act("rebase", { onto: source, branch: d.target }, t("git.g.did.rebase", { target: d.target, source }), true)} testid="dlg-rebase-ok">{t("git.g.dlg.rebaseOk")}</Button>
      {/if}
    {/snippet}
  </Modal>
{:else if d?.kind === "pull"}
  <Modal title={t("git.g.dlg.pullTitle")} onclose={close} testid="dlg-pull">
    <p class="note">{t("engine.gitDiverged")}</p>
    <p class="note">{t("git.g.pull.merge.about")}</p>
    <p class="note">{t("git.g.pull.rebase.about")}</p>
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    {#snippet actions()}
      <Button variant="ghost" onclick={close}>{t("file.cancel")}</Button>
      <Button onclick={() => act("pull", { mode: "rebase" }, t("git.done.pull"), true)} testid="dlg-pull-rebase">{t("git.g.pull.rebase")}</Button>
      <Button variant="primary" onclick={() => act("pull", { mode: "merge" }, t("git.done.pull"), true)} testid="dlg-pull-merge">{t("git.g.pull.merge")}</Button>
    {/snippet}
  </Modal>
{:else if d?.kind === "stash"}
  <Modal title={t("git.g.dlg.stashTitle")} onclose={close} testid="dlg-stash" wide>
    <p class="note">{t("git.g.dlg.stashAbout", { n: git.changedCount })}</p>
    <Input bind:value={text} label={t("git.g.dlg.stashMessage")} placeholder={t("git.g.dlg.stashPlaceholder")} onsubmit={() => act("stash_push", { message: text }, t("git.g.did.stash"))} testid="dlg-stash-msg" />
    {#if graph.stashes.length}
      <h4>{t("git.g.dlg.stashes")}</h4>
      <ul class="stashes" data-testid="stash-list">
        {#each graph.stashes as s (s.index)}
          <li><span class="sm">{s.message}<em>{s.when}</em></span>
            <Button size="sm" variant="ghost" onclick={() => act("stash_apply", { index: s.index }, t("git.g.did.stashApply"))}>{t("git.g.dlg.apply")}</Button>
            <Button size="sm" variant="ghost" onclick={() => act("stash_pop", { index: s.index }, t("git.g.did.stashPop"))}>{t("git.g.dlg.pop")}</Button>
            {#if armed === s.index}
              <Button size="sm" onclick={() => act("stash_drop", { index: s.index, confirm: true }, t("git.g.did.stashDrop"))} testid="stash-drop-confirm">{t("git.g.dlg.dropSure")}</Button>
            {:else}
              <Button size="sm" variant="ghost" onclick={() => (armed = s.index)} testid="stash-drop">{t("git.g.dlg.drop")}</Button>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    {#snippet actions()}
      <Button variant="ghost" onclick={close}>{t("git.g.dlg.close")}</Button>
      <Button variant="primary" disabled={!git.changedCount} disabledReason={t("git.g.dlg.stashNothing")} onclick={() => act("stash_push", { message: text }, t("git.g.did.stash"))} testid="dlg-stash-ok">{t("git.g.dlg.stashOk")}</Button>
    {/snippet}
  </Modal>
{:else if d?.kind === "reset"}
  <Modal title={t("git.g.dlg.resetTitle", { id: d.short })} onclose={close} testid="dlg-reset">
    <p class="note">{t(`git.g.dlg.reset.${d.mode}` as never, { branch: git.branch, id: d.short })}</p>
    {#if d.mode === "hard"}
      <p class="warnbox" role="alert" data-testid="reset-lost">{lost ? t("git.g.dlg.resetLost", { commits: lost.commits, files: lost.files }) : t("git.g.dlg.resetCounting")}</p>
    {/if}
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    {#snippet actions()}
      <Button variant="ghost" onclick={close}>{t("file.cancel")}</Button>
      <Button variant="primary" onclick={() => act("reset", { target: d.id, mode: d.mode, confirm: d.mode === "hard" }, t("git.g.did.reset", { id: d.short }), d.mode !== "hard")} testid="dlg-reset-ok">{t(`git.g.dlg.resetOk.${d.mode}` as never)}</Button>
    {/snippet}
  </Modal>
{:else if d?.kind === "tag"}
  <Modal title={t("git.g.dlg.tagTitle", { id: d.short })} onclose={close} testid="dlg-tag">
    <Input bind:value={name} label={t("git.g.dlg.tagName")} mono testid="dlg-tag-name" />
    <Input bind:value={text} label={t("git.g.dlg.tagMessage")} testid="dlg-tag-msg" />
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    {#snippet actions()}
      <Button variant="ghost" onclick={close}>{t("file.cancel")}</Button>
      <Button variant="primary" disabled={!name.trim()} disabledReason={t("git.g.dlg.nameFirst")} onclick={() => act("tag", { name: name.trim(), id: d.id, message: text }, t("git.g.did.tag", { name: name.trim() }))} testid="dlg-tag-ok">{t("git.g.dlg.tagOk")}</Button>
    {/snippet}
  </Modal>
{:else if d?.kind === "rename"}
  <Modal title={t("git.g.dlg.renameTitle", { name: d.name })} onclose={close} testid="dlg-rename">
    <Input bind:value={name} label={t("git.g.dlg.branchName")} mono onsubmit={() => name.trim() && act("branch_rename", { from: d.name, to: name.trim() }, t("git.g.did.rename", { name: name.trim() }))} testid="dlg-rename-name" />
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    {#snippet actions()}
      <Button variant="ghost" onclick={close}>{t("file.cancel")}</Button>
      <Button variant="primary" disabled={!name.trim() || name.trim() === d.name} disabledReason={t("git.g.dlg.nameFirst")} onclick={() => act("branch_rename", { from: d.name, to: name.trim() }, t("git.g.did.rename", { name: name.trim() }))} testid="dlg-rename-ok">{t("git.g.dlg.renameOk")}</Button>
    {/snippet}
  </Modal>
{:else if d?.kind === "delete"}
  <Modal title={t("git.g.dlg.deleteTitle", { name: d.name })} onclose={close} testid="dlg-delete">
    <p class="note">{d.remote ? t("git.g.dlg.deleteRemote", { name: d.name }) : t("git.g.dlg.deleteLocal", { name: d.name })}</p>
    {#if err}<p class="err" role="alert" data-testid="dlg-delete-err">{err}</p>{/if}
    {#snippet actions()}
      <Button variant="ghost" onclick={close}>{t("file.cancel")}</Button>
      {#if err && !d.remote}
        <Button onclick={() => act("branch_delete", { name: d.name, force: true, confirm: true }, t("git.g.did.deleted", { name: d.name }))} testid="dlg-delete-force">{t("git.g.dlg.deleteForce")}</Button>
      {/if}
      <Button variant="primary" onclick={() => act("branch_delete", { name: d.name, remote: d.remote, confirm: d.remote }, t("git.g.did.deleted", { name: d.name }))} testid="dlg-delete-ok">{t("git.g.dlg.deleteOk")}</Button>
    {/snippet}
  </Modal>
{/if}

<style>
  .note { margin: 0; color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-prose); }
  .err { margin: 0; color: var(--c-danger); font-size: var(--fs-13); overflow-wrap: anywhere; }
  .ok { margin: 0; color: var(--c-success-text); font-size: var(--fs-13); }
  .warnbox { margin: 0; padding: var(--space-3); border-radius: var(--radius-md); background: var(--c-danger-soft); color: var(--c-text); font-size: var(--fs-14); line-height: var(--lh-prose); }
  .row { display: flex; align-items: center; gap: var(--space-3); }
  .grow { flex: 1; min-width: 0; }
  .pv { display: flex; flex-direction: column; gap: var(--space-1); max-height: 50vh; overflow: auto; }
  h4 { margin: var(--space-2) 0 0; font-size: var(--fs-13); font-weight: var(--fw-medium); color: var(--c-text-muted); }
  h4.warn, li.warn { color: var(--c-warning-text); }
  ul { list-style: none; margin: 0; padding: 0; font-size: var(--fs-13); line-height: var(--lh-ui); }
  li code { font-family: var(--font-mono); color: var(--c-text-muted); }
  li.more { color: var(--c-text-muted); }
  .s { display: inline-block; width: var(--space-4); text-align: center; color: var(--c-text-muted); }
  .num { margin-left: var(--space-2); font-family: var(--font-mono); font-size: var(--fs-12); }
  .num .a { color: var(--c-success-text); font-weight: var(--fw-regular); }
  .num .r { color: var(--c-danger); font-weight: var(--fw-regular); }
  .stashes li { display: flex; align-items: center; gap: var(--space-1); padding: var(--space-1) 0; }
  .sm { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sm em { margin-left: var(--space-2); font-style: normal; color: var(--c-text-muted); font-size: var(--fs-12); }
</style>
