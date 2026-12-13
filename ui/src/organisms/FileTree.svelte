<script lang="ts">
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import FileIcon from "../atoms/FileIcon.svelte";
  import { onMount, tick, untrack } from "svelte";
  import { addMenuSource } from "../hana-ui/lib/contextMenu";
  import { tip } from "../hana-ui/lib/tooltip";
  import { app } from "../lib/state.svelte";
  import { ops } from "../lib/fileOps.svelte";
  import { git } from "../lib/git.svelte";
  import { lsp } from "../lib/lsp.svelte";
  import { t } from "../lib/i18n";
  import { baseName, dirName } from "../lib/files";
  import type { FileNode } from "../lib/contract";

  /** The file tree of the open project. Folders open on click and keep their children loaded; a folder that holds only one folder is
   *  shown as one row (`src/main/java`), like the way people say the path. Names take the Git colour (changed, new, deleted), a red
   *  count shows the errors the language helpers found in a file or under a folder, and a quiet line joins the levels. Keyboard: arrows,
   *  Enter, F2, Delete, Ctrl C / X / V, and typing a few letters jumps to a name. Drag a row onto a folder to move it (Undo in the notice line). */
  interface Row { node: FileNode; depth: number; label: string[] }
  const rows = $derived(flatten("", 0));

  /** Git status per path: files from `git status`, and every folder above them (a dot, no letter). */
  const gitOf = $derived.by(() => {
    const own = new Map<string, string>(), dirs = new Set<string>();
    for (const f of git.status?.files ?? []) {
      own.set(f.path, f.status === "?" ? "U" : f.status);
      for (let d = dirName(f.path); d; d = dirName(d)) dirs.add(d);
    }
    return { own, dirs };
  });
  /** Errors per file and per folder above it. */
  const errors = $derived.by(() => {
    const m = new Map<string, number>();
    for (const p of lsp.problems) {
      if (p.severity !== "error") continue;
      m.set(p.path, (m.get(p.path) ?? 0) + 1);
      for (let d = dirName(p.path); d; d = dirName(d)) m.set(d, (m.get(d) ?? 0) + 1);
    }
    return m;
  });
  const markOf = (n: FileNode): string | null => (n.is_dir ? null : (gitOf.own.get(n.path) ?? (n.git ? (n.git === "?" ? "U" : n.git) : null)));
  const markWords = (m: string) => t(`tree.git.${m}` as never);

  onMount(() => { void lsp.refreshProblems(); });
  const graph = { openHistory: (p: string) => import("../lib/gitGraph.svelte").then((m) => m.graph.openHistory(p)) };
  $effect(() => { void lsp.servers; untrack(() => void lsp.refreshProblems()); });

  /** Right-click in the tree: New file / New folder (inside the folder clicked, or beside the file clicked), Rename, Delete (undo in the notice line). */
  onMount(() => addMenuSource(({ el }) => {
    const tree = el?.closest('[data-testid="file-tree"]');
    if (!tree) return null;
    const row = el?.closest<HTMLElement>("[data-path]");
    const path = row?.dataset.path ?? "";
    const isDir = row?.dataset.dir === "true";
    const parent = !row ? "" : isDir ? path : dirName(path);
    const out = [
      { id: "new-file", label: t("file.newFile"), run: () => { ops.entry = { kind: "new-file", parent }; } },
      { id: "new-folder", label: t("file.newFolder"), run: () => { ops.entry = { kind: "new-folder", parent }; } },
    ];
    if (row && !isDir) out.push({ id: "history", label: t("git.h.menuFile"), run: () => void graph.openHistory(path), separatorBefore: true } as never);
    if (row) out.push(
      { id: "rename", label: t("file.rename"), run: () => { ops.entry = { kind: "rename", path }; }, separatorBefore: true } as never,
      { id: "copy", label: t("tree.copy"), run: () => ops.setClip(path, false) },
      { id: "cut", label: t("tree.cutItem"), run: () => ops.setClip(path, true) },
      { id: "delete", label: t("file.delete"), run: () => ops.remove(path) },
    );
    out.push({ id: "paste", label: t("tree.paste"), run: () => void ops.paste(row ? (isDir ? path : dirName(path)) : ""), separatorBefore: true } as never);
    return out;
  }));

  function flatten(dir: string, depth: number): Row[] {
    const out: Row[] = [];
    for (const first of app.tree[dir] ?? []) {
      let node = first;
      const label = [node.name];
      while (node.is_dir && app.tree[node.path]?.length === 1 && app.tree[node.path][0].is_dir) { node = app.tree[node.path][0]; label.push(node.name); }
      out.push({ node, depth, label });
      if (node.is_dir && app.tree[node.path]) out.push(...flatten(node.path, depth + 1));
    }
    return out;
  }

  /** Open a folder; one that holds only one folder opens through, so a long Java package is one click. */
  async function toggle(node: FileNode) {
    const wasOpen = !!app.tree[node.path];
    await app.toggleDir(node.path);
    if (wasOpen) return;
    for (let cur = node, i = 0; i < 12; i++) {
      const kids = app.tree[cur.path];
      if (kids?.length === 1 && kids[0].is_dir && !app.tree[kids[0].path]) { await app.toggleDir(kids[0].path); cur = kids[0]; } else break;
    }
  }
  const activate = (node: FileNode) => (node.is_dir ? toggle(node) : app.openFile(node.path));

  // ---- keyboard
  let host: HTMLElement | undefined = $state();
  let typed = "", typedAt = 0;
  const buttons = () => [...(host?.querySelectorAll<HTMLButtonElement>("button.row") ?? [])];
  async function focusPath(path: string) { await tick(); host?.querySelector<HTMLButtonElement>(`button.row[data-path="${CSS.escape(path)}"]`)?.focus(); }
  function onkeydown(e: KeyboardEvent) {
    const el = (e.target as HTMLElement).closest<HTMLButtonElement>("button.row");
    if (!el) return;
    const path = el.dataset.path!, isDir = el.dataset.dir === "true", open = el.getAttribute("aria-expanded") === "true";
    const list = buttons(), i = list.indexOf(el);
    const mod = e.ctrlKey || e.metaKey;
    const eat = () => { e.preventDefault(); e.stopPropagation(); };
    if (e.key === "ArrowDown") { eat(); list[Math.min(i + 1, list.length - 1)]?.focus(); }
    else if (e.key === "ArrowUp") { eat(); list[Math.max(i - 1, 0)]?.focus(); }
    else if (e.key === "Home") { eat(); list[0]?.focus(); }
    else if (e.key === "End") { eat(); list[list.length - 1]?.focus(); }
    else if (e.key === "ArrowRight") { eat(); if (isDir && !open) void toggle(rows.find((r) => r.node.path === path)!.node); else if (isDir) list[i + 1]?.focus(); }
    else if (e.key === "ArrowLeft") { eat(); if (isDir && open) void app.toggleDir(path); else { const up = dirName(path); const parent = list.find((b) => b.dataset.path === up) ?? [...list.slice(0, i)].reverse().find((b) => b.dataset.dir === "true" && path.startsWith(b.dataset.path + "/")); parent?.focus(); } }
    else if (e.key === "F2") { eat(); ops.entry = { kind: "rename", path }; }
    else if (e.key === "Delete") { eat(); void ops.remove(path); }
    else if (mod && e.key.toLowerCase() === "c") { eat(); ops.setClip(path, false); }
    else if (mod && e.key.toLowerCase() === "x") { eat(); ops.setClip(path, true); }
    else if (mod && e.key.toLowerCase() === "v") { eat(); void ops.paste(isDir ? path : dirName(path)); }
    else if (!mod && !e.altKey && e.key.length === 1 && e.key !== " ") {
      eat();
      const now = Date.now();
      typed = now - typedAt > 800 ? e.key.toLowerCase() : typed + e.key.toLowerCase();
      typedAt = now;
      const from = typed.length === 1 ? i + 1 : i;
      const order = [...list.slice(from), ...list.slice(0, from)];
      order.find((b) => (b.dataset.name ?? "").toLowerCase().startsWith(typed))?.focus();
    }
  }

  // ---- drag and drop
  /** The row whose name is cut by a narrow sidebar: only then does hovering show the whole path. */
  let cut = $state<string | null>(null);
  let dragging = $state<string | null>(null);
  let over = $state<string | null>(null);
  const dropDir = (n: FileNode) => (n.is_dir ? n.path : dirName(n.path));
  function ondragover(e: DragEvent, n: FileNode) {
    if (!dragging) return;
    const target = dropDir(n);
    if (target === dragging || target.startsWith(dragging + "/")) return;
    e.preventDefault();
    over = target;
  }
  async function ondrop(e: DragEvent, n: FileNode) {
    e.preventDefault();
    const from = dragging; const to = dropDir(n);
    dragging = over = null;
    if (from) await ops.move(from, to);
  }
</script>

<div class="tree" role="tree" tabindex="-1" aria-label={app.project?.name} data-testid="file-tree" bind:this={host} {onkeydown}
  ondragover={(e) => { if (dragging) { e.preventDefault(); over = ""; } }} ondrop={(e) => { e.preventDefault(); const from = dragging; dragging = over = null; if (from) void ops.move(from, ""); }}>
  {#each rows as { node, depth, label } (node.path)}
    {@const open = node.is_dir && !!app.tree[node.path]}
    {@const mark = markOf(node)}
    {@const tone = mark ?? (node.is_dir && gitOf.dirs.has(node.path) ? "dir" : null)}
    {@const errs = errors.get(node.path) ?? 0}
    <button type="button" class="row" class:on={app.active === node.path} class:ignored={node.ignored} class:drop={over === (node.is_dir ? node.path : dirName(node.path)) && dragging !== null}
      class:cut={ops.clip?.cut && ops.clip.path === node.path} role="treeitem" aria-selected={app.active === node.path} aria-expanded={node.is_dir ? open : undefined}
      data-path={node.path} data-dir={node.is_dir} data-name={baseName(node.path)} data-git={tone ?? undefined} style:--depth={depth} data-testid="tree-{node.path}"
      draggable="true" ondragstart={(e) => { dragging = node.path; e.dataTransfer?.setData("text/plain", node.path); if (e.dataTransfer) e.dataTransfer.effectAllowed = "move"; }}
      ondragend={() => (dragging = over = null)} ondragover={(e) => ondragover(e, node)} ondrop={(e) => ondrop(e, node)}
      onpointerenter={(e) => { const el = e.currentTarget.querySelector<HTMLElement>(".name"); cut = el && el.scrollWidth > el.clientWidth ? node.path : null; }}
      onclick={() => void activate(node)}>
      {#each { length: depth } as _, g}<span class="guide" style:--lvl={g} aria-hidden="true"></span>{/each}
      {#if node.is_dir}<span class="chev" aria-hidden="true"><Icon name={open ? "chevron-down" : "chevron-right"} size="sm" /></span>{:else}<span class="chev"></span>{/if}
      <FileIcon name={node.name} path={node.path} dir={node.is_dir} {open} />
      <span class="name" use:tip={cut === node.path ? node.path : ""}>{#each label as part, k}{#if k}<span class="sep">/</span>{/if}{part}{/each}</span>
      {#if errs || mark || tone === "dir"}<span class="marks">
        {#if errs}<span class="err" use:tip={t("tree.errors", { n: errs })} data-testid="tree-errors-{node.path}">{errs}</span>{/if}
        {#if mark}<span class="git" data-mark={mark} use:tip={markWords(mark)} aria-label={markWords(mark)}>{mark}</span>{:else if tone === "dir"}<span class="dot" aria-hidden="true"></span>{/if}
      </span>{/if}
    </button>
  {/each}
</div>

<style>
  .tree { display: flex; flex-direction: column; padding: var(--space-1) var(--space-2) var(--space-4); }
  .row { position: relative; display: flex; align-items: center; gap: var(--space-1); width: 100%; min-height: var(--h-control-sm); padding: 0 var(--space-2) 0 calc(var(--space-1) + var(--depth) * var(--w-tree-indent)); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-14); line-height: var(--lh-ui); text-align: left; cursor: pointer; }
  .row:hover { background: var(--c-surface-sunken); }
  .row.on { background: var(--c-accent-soft); color: var(--c-accent-text); }
  .row:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); outline-offset: calc(var(--border-w) * -1); }
  .row.ignored:not(.on) { color: var(--c-text-faint); }
  .row.cut { opacity: 0.55; }
  .row.drop { background: var(--c-accent-soft); outline: var(--border-w) dashed var(--c-accent); outline-offset: calc(var(--border-w) * -1); }
  /* a quiet line under each level, so the eye can follow a deep tree */
  .guide { position: absolute; top: 0; bottom: 0; left: calc(var(--space-1) + var(--lvl) * var(--w-tree-indent) + var(--space-2)); width: var(--border-w); background: color-mix(in srgb, var(--c-border) 70%, transparent); pointer-events: none; }
  .chev { flex: none; display: inline-grid; place-items: center; width: var(--space-4); color: var(--c-text-faint); }
  .name { flex: 1; margin-left: var(--space-1); min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sep { color: var(--c-text-faint); }
  .marks { flex: none; display: inline-flex; align-items: center; gap: var(--space-1); }
  .err { flex: none; min-width: var(--space-4); padding: 0 var(--space-1); border-radius: var(--radius-full); background: color-mix(in srgb, var(--wb-err) 22%, transparent); color: var(--wb-err); font-size: var(--fs-12); line-height: var(--lh-ui); text-align: center; }
  .git { flex: none; width: var(--space-3); font-size: var(--fs-12); font-weight: var(--fw-medium); text-align: center; }
  .dot { flex: none; width: var(--space-2); height: var(--space-2); margin-inline: var(--space-1); border-radius: var(--radius-full); background: var(--c-syn-type); opacity: 0.8; }
  /* a name takes the colour of its Git state: changed, new, deleted */
  .row[data-git="M"]:not(.on) .name, .row[data-git="R"]:not(.on) .name, .row[data-git="dir"]:not(.on) .name { color: var(--c-syn-type); }
  .row[data-git="U"]:not(.on) .name, .row[data-git="A"]:not(.on) .name { color: var(--c-syn-string); }
  .row[data-git="D"]:not(.on) .name { color: var(--wb-err); }
  .git[data-mark="M"], .git[data-mark="R"] { color: var(--c-syn-type); }
  .git[data-mark="U"], .git[data-mark="A"] { color: var(--c-syn-string); }
  .git[data-mark="D"] { color: var(--wb-err); }
</style>
