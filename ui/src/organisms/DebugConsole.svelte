<script lang="ts">
  import Input from "../hana-ui/atoms/Input.svelte";
  import { debug } from "../lib/debug.svelte";
  import { dt } from "../lib/debugWords";
  import { t } from "../lib/i18n";
  import { composing } from "../hana-ui/lib/keys";

  /** The Debug console (bottom tab): what the program prints, and a box to ask for the value of an expression while it is stopped. */
  let text = $state("");
  let list: HTMLDivElement | undefined = $state();
  $effect(() => { void debug.console.length; queueMicrotask(() => list?.scrollTo({ top: list.scrollHeight })); });
  function submit() {
    const e = text;
    text = "";
    void debug.evaluate(e);
  }
</script>

<div class="console" data-testid="debug-console">
  <!-- svelte-ignore a11y_no_noninteractive_tabindex: a scrolling log must be reachable with the keyboard -->
  <div class="lines" bind:this={list} role="log" tabindex="0" aria-label={t("debug.console")}>
    {#if !debug.console.length}<p class="empty">{dt("debug.consoleEmpty")}</p>{/if}
    {#each debug.console as l, i (i)}<div class="line {l.kind}" data-testid="console-line">{#if l.kind === "input"}<span class="prompt">&gt;</span>{/if}{l.text}</div>{/each}
  </div>
  <div class="in">
    {#if debug.paused}
      <div role="presentation" onkeydown={(e) => { if (e.key === "Enter" && !composing(e)) { e.preventDefault(); submit(); } }}><Input bind:value={text} mono placeholder={dt("debug.consolePlaceholder")} label={t("debug.console")} testid="console-input" /></div>
    {:else}
      <p class="off" data-testid="console-off">{dt("debug.consoleOff")}</p>
    {/if}
  </div>
</div>

<style>
  .console { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .lines { flex: 1; min-height: 0; overflow: auto; padding: var(--space-2) var(--space-4); font-family: var(--font-mono); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .line { white-space: pre-wrap; overflow-wrap: anywhere; color: var(--c-text); }
  .line.stderr, .line.error { color: var(--c-danger); }
  .line.input { color: var(--c-text-muted); }
  .line.result { color: var(--c-syn-string, var(--c-text)); }
  .line.console { color: var(--c-text-muted); }
  .prompt { margin-inline-end: var(--space-2); color: var(--c-text-faint); }
  .empty { margin: 0; color: var(--c-text-muted); font-family: inherit; font-size: var(--fs-13); }
  .in { flex: none; padding: var(--space-2) var(--space-4); border-top: var(--border-w) solid var(--c-border); }
  .off { margin: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
</style>
