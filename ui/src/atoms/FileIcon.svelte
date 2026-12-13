<script lang="ts">
  import { iconKind, isTestFile, folderRole, MARK, TONE, FOLDER_TONE } from "../lib/fileIcons";

  /** The icon of one explorer row: an open or closed folder in the colour of its role (source, test, resources, build output), or a file
   *  tile with its kind's mark, in the colour the theme gives that kind. A test file carries a small check. Decorative: the name is beside it. */
  let { name, path = name, dir = false, open = false }: { name: string; path?: string; dir?: boolean; open?: boolean } = $props();
  const kind = $derived(dir ? "folder" : iconKind(name));
  const role = $derived(dir ? folderRole(name) : "plain");
  const tone = $derived(dir ? FOLDER_TONE[role] : TONE[kind]);
  const test = $derived(!dir && isTestFile(path));
</script>

{#if dir}
  <svg class="ic" viewBox="0 0 16 16" aria-hidden="true" data-kind="folder" data-role={role} data-open={open} style:color={tone}>
    {#if open}<path d="M1.5 4.5a1 1 0 0 1 1-1H6l1.5 1.5h6a1 1 0 0 1 1 1v.5H4.2a1 1 0 0 0-.96.72L1.5 12.5zM3.6 7.5h11.2a.6.6 0 0 1 .58.76l-1.4 4.6a1 1 0 0 1-.96.7H2.2z" fill="currentColor" />
    {:else}<path d="M1.5 4.5a1 1 0 0 1 1-1H6l1.5 1.5h6a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1z" fill="currentColor" />{/if}
  </svg>
{:else}
  <span class="tile" class:plain={kind === "text"} data-kind={kind} data-test={test || undefined} aria-hidden="true" style:color={tone}>{MARK[kind]}{#if test}<i class="chk"></i>{/if}</span>
{/if}

<style>
  .ic { flex: none; width: var(--space-4); height: var(--space-4); }
  .tile { position: relative; flex: none; display: inline-grid; place-items: center; width: var(--space-5); height: var(--space-4); border-radius: var(--radius-sm); background: color-mix(in srgb, currentColor 16%, transparent); font-size: var(--fs-12); font-weight: var(--fw-medium); line-height: var(--lh-ui); letter-spacing: -0.02em; }
  .tile.plain::after { content: ""; width: var(--space-1); height: var(--space-1); border-radius: var(--radius-full); background: currentColor; }
  .chk { position: absolute; right: calc(var(--space-1) * -0.5); bottom: calc(var(--space-1) * -0.5); width: var(--space-2); height: var(--space-2); border-radius: var(--radius-full); background: var(--wb-git-ok, var(--c-syn-string)); box-shadow: 0 0 0 var(--border-w) var(--wb-sidebar); }
</style>
