<script lang="ts">
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { onMount } from "svelte";
  import { addMenuSource } from "../hana-ui/lib/contextMenu";
  import { app } from "../lib/state.svelte";
  import { ops } from "../lib/fileOps.svelte";
  import { t } from "../lib/i18n";
  import { badgeOf } from "../lib/files";
  import type { FileNode } from "../lib/contract";

  /** The file tree of the open project: folders open on click and keep their children loaded; a file opens in a tab. Git marks
   *  (M, A, ?) come with the node. Lane L1 adds the watcher, .gitignore dimming, rename, delete with Undo and the right-click menu. */
  const rows = $derived(flatten("", 0));

  /** Right-click in the tree: New file / New folder (inside the folder clicked, or beside the file clicked), Rename, Delete (undo in the notice line). */
  onMount(() => addMenuSource(({ el }) => {
    const tree = el?.closest('[data-testid="file-tree"]');
    if (!tree) return null;
    const row = el?.closest<HTMLElement>("[data-path]");
    const path = row?.dataset.path ?? "";
    const isDir = row?.dataset.dir === "true";
    const parent = !row ? "" : isDir ? path : path.split("/").slice(0, -1).join("/");
    const out = [
      { id: "new-file", label: t("file.newFile"), run: () => { ops.entry = { kind: "new-file", parent }; } },
      { id: "new-folder", label: t("file.newFolder"), run: () => { ops.entry = { kind: "new-folder", parent }; } },
    ];
    if (row) out.push({ id: "rename", label: t("file.rename"), run: () => { ops.entry = { kind: "rename", path }; }, separatorBefore: true } as never, { id: "delete", label: t("file.delete"), run: () => ops.remove(path) });
    return out;
  }));
  function flatten(dir: string, depth: number): { node: FileNode; depth: number }[] {
    const out: { node: FileNode; depth: number }[] = [];
    for (const node of app.tree[dir] ?? []) {
      out.push({ node, depth });
      if (node.is_dir && app.tree[node.path]) out.push(...flatten(node.path, depth + 1));
    }
    return out;
  }
</script>

<div class="tree" role="tree" aria-label={app.project?.name} data-testid="file-tree">
  {#each rows as { node, depth } (node.path)}
    {@const open = node.is_dir && !!app.tree[node.path]}
    <button type="button" class="row" class:on={app.active === node.path} role="treeitem" aria-selected={app.active === node.path} aria-expanded={node.is_dir ? open : undefined}
      class:ignored={node.ignored} data-path={node.path} data-dir={node.is_dir} style:--depth={depth} data-testid="tree-{node.path}" onclick={() => (node.is_dir ? app.toggleDir(node.path) : app.openFile(node.path))}>
      {#if node.is_dir}<Icon name={open ? "chevron-down" : "chevron-right"} size="sm" />{:else}<span class="badge" aria-hidden="true">{badgeOf(node.name)}</span>{/if}
      <span class="name">{node.name}</span>
      {#if node.git}<span class="git" data-mark={node.git} aria-hidden="true">{node.git}</span>{/if}
    </button>
  {/each}
</div>

<style>
  .tree { display: flex; flex-direction: column; gap: var(--space-1); padding: var(--space-1) var(--space-2) var(--space-4); }
  .row { display: flex; align-items: center; gap: var(--space-2); width: 100%; min-height: var(--h-control-sm); padding: 0 var(--space-2) 0 calc(var(--space-2) + var(--depth) * var(--w-tree-indent)); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-14); line-height: var(--lh-ui); text-align: left; cursor: pointer; }
  .row:hover { background: var(--c-surface-sunken); }
  .row.on { background: var(--c-accent-soft); color: var(--c-accent-text); }
  .row:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: calc(var(--border-w) * -1); }
  .row.ignored:not(.on) { color: var(--c-text-faint); }
  .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .badge { flex: none; display: inline-grid; place-items: center; width: var(--space-4); font-size: var(--fs-12); font-weight: var(--fw-medium); color: var(--c-text-muted); }
  .git { flex: none; font-size: var(--fs-12); color: var(--c-warning-text); }
  .git[data-mark="A"], .git[data-mark="?"] { color: var(--c-success-text); }
</style>
