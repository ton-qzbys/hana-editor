<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import { dismiss } from "../hana-ui/lib/dismiss";
  import { debug } from "../lib/debug.svelte";
  import { dt } from "../lib/debugWords";
  import { baseName } from "../lib/files";
  import { composing } from "../hana-ui/lib/keys";

  /** The box that opens on a right click in the gutter: a condition (stop only when true) or a log message (a Logpoint: prints, does not stop). */
  const at = $derived(debug.editing);
  const existing = $derived(at ? debug.bpsOf(at.path).find((b) => b.line === at.line) : undefined);
  let condition = $state("");
  let log = $state("");
  $effect(() => { condition = existing?.condition ?? ""; log = existing?.log_message ?? ""; });
  const left = $derived(at ? Math.max(8, Math.min(at.x, (typeof window === "undefined" ? 1280 : window.innerWidth) - 340)) : 0);
  async function save() {
    if (!at) return;
    await debug.setBreakpoint(at.path, { line: at.line, condition: condition.trim() || null, log_message: log.trim() || null });
    debug.editing = null;
  }
  async function remove() {
    if (!at) return;
    await debug.removeBreakpoint(at.path, at.line);
    debug.editing = null;
  }
</script>

{#if at}
  <div class="pop" role="dialog" tabindex="-1" onkeydown={(e) => { if (e.key === "Enter" && !composing(e)) { e.preventDefault(); void save(); } }} style="left: {left}px; top: {at.y}px" use:dismiss={() => (debug.editing = null)} aria-label={dt("debug.bp.title", { line: at.line })} data-testid="bp-editor">
    <p class="title">{dt("debug.bp.title", { line: at.line })} <span class="file">{baseName(at.path)}</span></p>
    <label><span>{dt("debug.bp.condition")}</span><Input bind:value={condition} mono autofocus placeholder={dt("debug.bp.conditionHint")} label={dt("debug.bp.condition")} testid="bp-condition" /></label>
    <label><span>{dt("debug.bp.log")}</span><Input bind:value={log} mono placeholder={dt("debug.bp.logHint")} label={dt("debug.bp.log")} testid="bp-log" /></label>
    <div class="acts">
      {#if existing}<Button variant="ghost" size="sm" onclick={remove} testid="bp-remove">{dt("debug.bp.remove")}</Button>{/if}
      <Button variant="primary" size="sm" onclick={save} testid="bp-save">{dt("debug.bp.save")}</Button>
    </div>
  </div>
{/if}

<style>
  .pop { position: fixed; z-index: var(--z-overlay); width: var(--w-debug-pop); padding: var(--space-3); display: flex; flex-direction: column; gap: var(--space-2); background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); box-shadow: var(--shadow-raised); }
  .title { margin: 0; font-size: var(--fs-13); font-weight: var(--fw-medium); color: var(--c-text); }
  .file { margin-inline-start: var(--space-2); font-weight: var(--fw-regular); color: var(--c-text-muted); }
  label { display: flex; flex-direction: column; gap: var(--space-1); font-size: var(--fs-12); color: var(--c-text-muted); line-height: var(--lh-ui); }
  .acts { display: flex; justify-content: flex-end; gap: var(--space-2); }
</style>
