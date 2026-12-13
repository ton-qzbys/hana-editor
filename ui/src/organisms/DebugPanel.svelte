<script lang="ts">
  import "../lib/debugIcons";
  import Button from "../hana-ui/atoms/Button.svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import VarTree from "../molecules/VarTree.svelte";
  import { debug } from "../lib/debug.svelte";
  import { dt } from "../lib/debugWords";
  import { app } from "../lib/state.svelte";
  import { baseName } from "../lib/files";
  import { composing } from "../hana-ui/lib/keys";
  import type { DebugFrame } from "../lib/contract";

  /** The Debug part of the sidebar (screen 6): Variables, Watch, Call stack and the Breakpoints of the folder; when no session is open,
   *  the two ways to Attach. Framework frames are folded into one line (the person wants their own code). */
  const s = $derived(debug.state);
  const session = $derived(s.status !== "off");
  let watchText = $state("");
  let showHidden = $state(false);
  let javaPort = $state("");
  let nodePort = $state("");
  let portError = $state(false);
  /** The JavaScript file in front can be started under the debugger as a Node script. */
  const script = $derived(app.current && !app.current.diff && /\.(?:c|m)?js$/.test(app.current.path) ? app.current.path : null);
  const files = $derived(Object.entries(debug.breakpoints).sort(([a], [b]) => a.localeCompare(b)));

  /** Frames in order with each run of framework frames made one entry. */
  const stack = $derived.by(() => {
    const out: ({ frame: DebugFrame } | { hidden: DebugFrame[] })[] = [];
    for (const f of s.frames) {
      const last = out[out.length - 1];
      if (f.hidden && !showHidden) { if (last && "hidden" in last) last.hidden.push(f); else out.push({ hidden: [f] }); }
      else out.push({ frame: f });
    }
    return out;
  });
  const total = $derived(s.frames.filter((f) => f.hidden).length);

  /** Enter in a one-line box (the Input atom only sends on change, which also fires when the box is left). */
  const onEnter = (fn: () => void) => (e: KeyboardEvent) => { if (e.key === "Enter" && !composing(e)) { e.preventDefault(); fn(); } };
  function addWatch() { void debug.addWatch(watchText); watchText = ""; }
  function attach(kind: "attach_java" | "attach_node", text: string) {
    const port = Number(text);
    if (!Number.isInteger(port) || port < 1 || port > 65535) { portError = true; return; }
    portError = false;
    void debug.start({ kind, port });
  }
  const where = (f: DebugFrame) => (f.path ? `${baseName(f.path)}:${f.line}` : "");
  void debug.init();
</script>

<div class="dbg" data-testid="debug-panel">
  {#if session}
    <header>
      <h3 data-testid="debug-title">{dt("debug.title", { name: s.name || dt("debug.titleIdle") })}</h3>
      <p class="head" data-testid="debug-headline" role="status">{debug.headline()}</p>
    </header>
    {#if debug.error}<p class="err" role="alert" data-testid="debug-error">{debug.errorWords()}</p>{/if}
    <section aria-labelledby="dbg-vars">
      <h4 id="dbg-vars">{dt("debug.variables")}</h4>
      {#if debug.paused && debug.locals.length}<VarTree items={debug.locals} />{:else}<p class="hint">{dt("debug.noVariables")}</p>{/if}
    </section>
    <section aria-labelledby="dbg-watch">
      <h4 id="dbg-watch">{dt("debug.watch")}</h4>
      <div class="add" role="presentation" onkeydown={onEnter(addWatch)}><Input bind:value={watchText} mono placeholder={dt("debug.watchPlaceholder")} label={dt("debug.watch")} testid="watch-input" /></div>
      <ul class="plain">
        {#each debug.watches as w, i (w.expr)}
          <li class="watch" data-testid="watch-{w.expr}">
            <span class="name">{w.expr}</span>
            <span class="val dw-ellipsis" class:bad={!!w.error}>{w.error ?? w.value ?? ""}</span>
            <Button variant="ghost" size="sm" icon="x" label={dt("debug.watchRemove", { name: w.expr })} onclick={() => debug.removeWatch(i)} />
          </li>
        {/each}
      </ul>
    </section>
    <section aria-labelledby="dbg-stack">
      <h4 id="dbg-stack">{dt("debug.callStack")}</h4>
      {#if stack.length}
        <ul class="plain" data-testid="call-stack">
          {#each stack as e, i (i)}
            {#if "frame" in e}
              <li><button type="button" class="frame" class:sel={e.frame.id === s.frame_id} class:dim={e.frame.hidden} onclick={() => debug.selectFrame(e.frame.id)} data-testid="frame-{e.frame.id}"><span class="fn dw-ellipsis">{e.frame.name}</span><span class="at">{where(e.frame)}</span></button></li>
            {:else}
              <li><button type="button" class="frame dim" onclick={() => (showHidden = true)} data-testid="frames-hidden">{dt("debug.hiddenFrames", { n: e.hidden.length })}</button></li>
            {/if}
          {/each}
        </ul>
        {#if showHidden && total}<button type="button" class="link" onclick={() => (showHidden = false)}>{dt("debug.hiddenFrames", { n: total })}</button>{/if}
      {:else}<p class="hint">{dt("debug.noFrames")}</p>{/if}
    </section>
  {:else}
    <header><h3>{dt("debug.titleIdle")}</h3></header>
    <section class="attach" aria-label={dt("debug.attachJava")}>
      <p class="label">{dt("debug.attachJava")}</p>
      <div class="row" role="presentation" onkeydown={onEnter(() => attach("attach_java", javaPort))}><Input bind:value={javaPort} type="number" mono placeholder={dt("debug.port")} label={dt("debug.port")} testid="attach-java-port" /><Button size="sm" onclick={() => attach("attach_java", javaPort)} testid="attach-java">{dt("debug.attach")}</Button></div>
      <p class="label">{dt("debug.attachNode")}</p>
      <div class="row" role="presentation" onkeydown={onEnter(() => attach("attach_node", nodePort))}><Input bind:value={nodePort} type="number" mono placeholder={dt("debug.port")} label={dt("debug.port")} testid="attach-node-port" /><Button size="sm" onclick={() => attach("attach_node", nodePort)} testid="attach-node">{dt("debug.attach")}</Button></div>
      {#if script}<Button size="sm" icon="bug" onclick={() => debug.start({ kind: "node", script })} testid="debug-script">{dt("debug.script", { name: baseName(script) })}</Button>{/if}
      <p class="hint">{portError ? dt("debug.badPort") : dt("debug.attachHint")}</p>
      {#if debug.error}<p class="err" role="alert" data-testid="debug-error">{debug.errorWords()}</p>{/if}
    </section>
  {/if}
  <section aria-labelledby="dbg-bps">
    <h4 id="dbg-bps">{dt("debug.breakpoints")}{#if debug.count} <span class="n">{debug.count}</span>{/if}
      {#if debug.count}<Button variant="ghost" size="sm" icon="trash" label={dt("debug.bpRemoveAll")} onclick={() => debug.clearBreakpoints()} testid="bp-clear" />{/if}</h4>
    {#if files.length}
      <ul class="plain" data-testid="bp-list">
        {#each files as [path, list] (path)}
          {#each list as b (b.line)}
            <li class="bp">
              <button type="button" class="frame" onclick={() => app.openAt(path, b.line)} data-testid="bp-{baseName(path)}-{b.line}">
                <span class="dot" class:off={b.verified === false}><Icon name="circle" size="sm" /></span>
                <span class="fn dw-ellipsis">{baseName(path)}:{b.line}</span>
                <span class="at dw-ellipsis">{b.verified === false ? dt("debug.bpUnverified", { text: b.message ?? "" }) : b.log_message ? dt("debug.bpLog", { text: b.log_message }) : b.condition ? dt("debug.bpCondition", { text: b.condition }) : ""}</span>
              </button>
              <Button variant="ghost" size="sm" icon="x" label={dt("debug.bpRemove", { line: b.line })} onclick={() => debug.removeBreakpoint(path, b.line)} />
            </li>
          {/each}
        {/each}
      </ul>
    {:else}<p class="hint" data-testid="bp-empty">{dt("debug.noBreakpoints")}</p>{/if}
  </section>
</div>

<style>
  .dbg { display: flex; flex-direction: column; gap: var(--space-3); padding: 0 var(--space-3) var(--space-3); min-width: 0; }
  header { padding: var(--space-1) var(--space-2) 0; }
  h3 { margin: 0; font-size: var(--fs-13); font-weight: var(--fw-medium); color: var(--c-text-muted); text-transform: none; }
  h4 { margin: 0 0 var(--space-1); padding: 0 var(--space-2); display: flex; align-items: center; gap: var(--space-2); font-size: var(--fs-13); font-weight: var(--fw-medium); color: var(--c-text-muted); }
  h4 .n { margin-inline-end: auto; padding: 0 var(--space-2); border-radius: var(--radius-full); background: var(--c-surface-sunken); font-size: var(--fs-12); }
  .head { margin: var(--space-1) 0 0; font-size: var(--fs-13); color: var(--c-text); line-height: var(--lh-ui); }
  .hint { margin: 0; padding: 0 var(--space-2); color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .err { margin: 0; padding: var(--space-2); border-radius: var(--radius-md); background: var(--c-danger-soft); color: var(--c-danger); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .plain { margin: 0; padding: 0; list-style: none; }
  .add { padding: 0 var(--space-2) var(--space-1); }
  .watch, .bp { display: flex; align-items: center; gap: var(--space-2); padding-inline-start: var(--space-2); min-width: 0; }
  .watch .name { flex: none; font-family: var(--font-mono); font-size: var(--fs-13); }
  .watch .val { flex: 1; min-width: 0; font-family: var(--font-mono); font-size: var(--fs-13); color: var(--c-text-muted); }
  .watch .val.bad { color: var(--c-danger); }
  .frame { flex: 1; min-width: 0; width: 100%; display: flex; align-items: baseline; gap: var(--space-2); padding: var(--space-1) var(--space-2); border: 0; background: transparent; color: var(--c-text); font: inherit; font-size: var(--fs-13); line-height: var(--lh-ui); text-align: left; cursor: pointer; }
  .frame:hover { background: var(--c-surface-sunken); }
  .frame.sel { background: var(--c-surface-sunken); border-inline-start: var(--space-1) solid var(--c-warning); }
  .frame.dim { color: var(--c-text-muted); }
  .fn { min-width: 0; flex: 0 1 auto; }
  .at { flex: 1; min-width: 0; color: var(--c-text-muted); font-size: var(--fs-12); text-align: right; }
  .dot { color: var(--c-debug-bp); display: inline-flex; }
  .dot.off { opacity: 0.5; }
  .link { border: 0; background: transparent; padding: var(--space-1) var(--space-2); color: var(--c-text-muted); font: inherit; font-size: var(--fs-12); cursor: pointer; text-align: left; }
  .attach { display: flex; flex-direction: column; gap: var(--space-2); padding: 0 var(--space-2); }
  .label { margin: 0; font-size: var(--fs-13); color: var(--c-text); }
  .row { display: flex; align-items: center; gap: var(--space-2); }
  .row :global(input) { min-width: 0; }
</style>
