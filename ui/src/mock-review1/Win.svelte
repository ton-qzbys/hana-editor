<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import EditorMark from "../atoms/EditorMark.svelte";
  import Logo from "../hana-ui/atoms/Logo.svelte";
  interface Props { theme?: string; rail?: "files" | "search" | "git" | "run"; project?: string; side?: Snippet; sideWide?: boolean; main: Snippet; right?: Snippet; status?: Snippet; gitBadge?: number }
  let { theme = "theme-onedark", rail = "files", project = "order-service", side, sideWide = false, main, right, status, gitBadge = 3 }: Props = $props();
  const ITEMS = [["files", "file"], ["search", "search"], ["git", "branch"], ["run", "play"]] as const;
</script>

<div class="win {theme}">
  <header class="tb">
    <Logo size="sm">{#snippet mark()}<EditorMark />{/snippet}</Logo>
    <Icon name="sidebar" size="sm" />
    <span class="name">Hana Editor</span><span class="name">/</span><span class="proj">{project}</span>
    <div class="find"><Icon name="search" size="sm" /><span>ค้นหาไฟล์ ข้อความ หรือคำสั่ง</span><kbd>Ctrl K</kbd></div>
    <span class="sp"></span>
    <div class="ctl"><Icon name="flag" size="sm" /><Icon name="minus" size="sm" /><Icon name="square" size="sm" /><Icon name="x" size="sm" /></div>
  </header>
  <div class="shell">
    <nav class="rail">
      {#each ITEMS as [k, ic]}
        <div class="ri" class:on={rail === k}><Icon name={ic} />{#if k === "git" && gitBadge}<span class="n">{gitBadge}</span>{/if}</div>
      {/each}
      <span class="gap"></span>
      <div class="ri"><Icon name="spark" /></div>
      <div class="ri"><Icon name="gear" /></div>
    </nav>
    {#if side}<aside class="side" class:wide={sideWide}>{@render side()}</aside>{/if}
    <main class="main">{@render main()}</main>
    {#if right}{@render right()}{/if}
  </div>
  <footer class="status">
    {#if status}{@render status()}{:else}
      <span class="it"><Icon name="branch" size="sm" />feature/ORD-412-create-order</span><span class="it">↑1 ↓0</span>
      <span class="it"><span class="dot"></span>ตัวช่วย Java พร้อม</span><span class="it"><span class="dot warn"></span>Java 17 (Temurin)</span>
      <span class="sp"></span><span class="it">บรรทัด 22, คอลัมน์ 31</span><span class="it">UTF-8</span><span class="it">LF</span><span class="it">Java</span>
    {/if}
  </footer>
</div>
