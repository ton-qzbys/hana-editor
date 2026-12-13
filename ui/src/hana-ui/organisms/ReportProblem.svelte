<script lang="ts" module>
  import type { CoverBox } from "../lib/reportCapture";
  /** One fact that can go with the report: `key` is its name in the report, `label` the words the person reads, `value` what is sent.
   *  The app builds them already through its own scrub (no key, token or password in a value). */
  export interface ReportFact { key: string; label: string; value: string }
  /** What the dialog hands to its host when Send is pressed. `boxes` = null: no picture is sent. */
  export interface ReportSubmit { text: string; facts: Record<string, string>; boxes: CoverBox[] | null }
</script>

<script lang="ts">
  import { tx } from "../lib/uiText";
  import { boxFromDrag } from "../lib/reportCapture";
  import Modal from "../molecules/Modal.svelte";
  import Button from "../atoms/Button.svelte";
  import Checkbox from "../atoms/Checkbox.svelte";
  import Input from "../atoms/Input.svelte";
  import Switch from "../atoms/Switch.svelte";

  /** The "Report a problem" dialog. Left: the picture of the app window with a hand cover tool (drag black boxes, undo, clear) and the
   *  switch to send text only. Right: what happened + the facts that go with it, each with a tick. Nothing leaves until Send.
   *  Esc or a click outside asks before it throws away what was typed or covered. */
  interface Props {
    /** The app window as taken by `captureApp`; null = it could not be taken (text only). */
    picture: Blob | null;
    captureFailed?: boolean;
    facts: ReportFact[];
    /** Sends; the dialog stays (greyed, "Sending…") until this resolves, the host closes it. */
    onsend: (r: ReportSubmit) => Promise<void> | void;
    onclose: () => void;
  }
  let { picture, captureFailed = false, facts, onsend, onclose }: Props = $props();

  // svelte-ignore state_referenced_locally
  let sendPicture = $state(picture !== null);
  let cover = $state(false);
  let boxes = $state<CoverBox[]>([]);
  let draft = $state<CoverBox | null>(null);
  let text = $state("");
  let off = $state<Set<string>>(new Set());
  let sending = $state(false);
  let confirming = $state(false);
  let overlay: HTMLDivElement | undefined = $state();
  let start: { x: number; y: number } | null = null;

  // The picture is shown as a `data:` URL, not a `blob:` one: the apps' CSP is `img-src 'self' data:` and a blob: picture was a broken
  // image in five apps (review 1). FileReader keeps it inside the CSP with nothing to revoke.
  let url = $state("");
  $effect(() => {
    url = "";
    if (!picture) return;
    let dead = false;
    const reader = new FileReader();
    reader.onload = () => { if (!dead && typeof reader.result === "string") url = reader.result; };
    reader.readAsDataURL(picture);
    return () => { dead = true; };
  });

  const dirty = $derived(text.trim() !== "" || boxes.length > 0);
  const why = $derived(sending ? tx("ui.report.whySending") : text.trim() === "" ? tx("ui.report.whyNoText") : sendPicture ? tx("ui.report.checkPicture") : tx("ui.report.readyTextOnly"));

  function ask() { if (sending) return; if (confirming) { confirming = false; return; } if (dirty) confirming = true; else onclose(); }

  const at = (e: PointerEvent) => {
    const r = overlay!.getBoundingClientRect();
    return { x: (e.clientX - r.left) / r.width, y: (e.clientY - r.top) / r.height };
  };
  function down(e: PointerEvent) {
    if (!cover || e.button !== 0) return;
    e.preventDefault();
    overlay?.setPointerCapture(e.pointerId);
    start = at(e);
    draft = { x: start.x, y: start.y, w: 0, h: 0 };
  }
  function move(e: PointerEvent) { if (start) { const p = at(e); draft = boxFromDrag(start.x, start.y, p.x, p.y); } }
  function up(e: PointerEvent) {
    if (!start) return;
    const p = at(e);
    const b = boxFromDrag(start.x, start.y, p.x, p.y);
    start = null; draft = null;
    // a click without a drag is not a box
    if (b.w > 0.01 && b.h > 0.01) boxes = [...boxes, b];
  }
  const pct = (v: number) => `${(v * 100).toFixed(3)}%`;
  const style = (b: CoverBox) => `left:${pct(b.x)};top:${pct(b.y)};width:${pct(b.w)};height:${pct(b.h)}`;

  async function send() {
    if (sending || !text.trim()) return;
    sending = true;
    const f: Record<string, string> = {};
    for (const x of facts) if (!off.has(x.key)) f[x.key] = x.value;
    try { await onsend({ text: text.trim(), facts: f, boxes: sendPicture && picture ? boxes : null }); }
    finally { sending = false; }
  }
  function tick(key: string, on: boolean) { const n = new Set(off); if (on) n.delete(key); else n.add(key); off = n; }
</script>

<div data-report-ignore>
<Modal title={tx("ui.report.title")} onclose={ask} wide busy={sending} testid="report">
  <p class="lead">{tx("ui.report.lead")}</p>
  <div class="cols">
    <section class="pic" aria-label={tx("ui.report.picture")}>
      {#if picture}
        <div class="tools">
          <span class="sw"><Switch checked={sendPicture} label={tx("ui.report.sendPicture")} onchange={(v) => { sendPicture = v; if (!v) cover = false; }} testid="report-picture-switch" /><span>{tx("ui.report.sendPicture")}</span></span>
          {#if sendPicture}
            <Button icon="square" pressed={cover} onclick={() => (cover = !cover)} testid="report-cover">{tx("ui.report.cover")}</Button>
            <Button icon="undo" disabled={boxes.length === 0} disabledReason={tx("ui.report.boxesNone")} quietReason onclick={() => (boxes = boxes.slice(0, -1))} testid="report-undo">{tx("ui.report.undo")}</Button>
            <Button icon="trash" disabled={boxes.length === 0} disabledReason={tx("ui.report.boxesNone")} quietReason onclick={() => (boxes = [])} testid="report-clear">{tx("ui.report.clear")}</Button>
          {/if}
        </div>
        {#if sendPicture}
          <div class="shot" class:drawing={cover}>
            <img src={url || undefined} alt={tx("ui.report.picture")} draggable="false" data-testid="report-picture" />
            <div class="over" bind:this={overlay} role="presentation" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={() => { start = null; draft = null; }} data-testid="report-overlay">
              {#each boxes as b, i (i)}
                <button type="button" class="box" style={style(b)} aria-label={tx("ui.report.removeBox", { n: i + 1 })} onpointerdown={(e) => e.stopPropagation()} onclick={() => (boxes = boxes.filter((_, j) => j !== i))} data-testid="report-box"></button>
              {/each}
              {#if draft}<span class="box draft" style={style(draft)}></span>{/if}
            </div>
          </div>
          <p class="note" data-testid="report-note">{#if boxes.length}{tx("ui.report.boxes", { n: boxes.length })}<strong>{tx("ui.report.boxesSent")}</strong>{:else}{tx("ui.report.boxesNone")}{/if}</p>
        {:else}
          <p class="note off" data-testid="report-note">{tx("ui.report.textOnly")}</p>
        {/if}
      {:else}
        <p class="note off" role="status" data-testid="report-note">{captureFailed ? tx("ui.report.captureFailed") : tx("ui.report.textOnly")}</p>
      {/if}
    </section>
    <section class="form">
      <label class="what" for="report-text">{tx("ui.report.what")}</label>
      <Input id="report-text" multiline grow bind:value={text} placeholder={tx("ui.report.placeholder")} label={tx("ui.report.what")} testid="report-text" />
      <p class="hint">{tx("ui.report.hint")}</p>
      <h3 class="what">{tx("ui.report.facts")} <span class="faint">{tx("ui.report.factsNote")}</span></h3>
      <ul class="facts" data-testid="report-facts">
        {#each facts as f (f.key)}
          <li><Checkbox checked={!off.has(f.key)} onchange={(v) => tick(f.key, v)} testid="report-fact-{f.key}"><span class="fl">{f.label}</span><span class="fv">{f.value}</span></Checkbox></li>
        {/each}
      </ul>
    </section>
  </div>
  {#snippet actions()}
    {#if confirming}
      <span class="foot" role="alertdialog" aria-label={tx("ui.report.discard")}>{tx("ui.report.discard")}</span>
      <Button variant="ghost" onclick={() => (confirming = false)} testid="report-keep">{tx("ui.report.discardNo")}</Button>
      <Button variant="primary" onclick={onclose} testid="report-discard">{tx("ui.report.discardYes")}</Button>
    {:else}
      <span class="foot" data-testid="report-why">{why}</span>
      <Button variant="ghost" onclick={ask} testid="report-cancel">{tx("ui.report.cancel")}</Button>
      <Button variant="primary" disabled={sending || !text.trim()} disabledReason={why} quietReason onclick={send} testid="report-send">{sending ? tx("ui.report.sending") : tx("ui.report.send")}</Button>
    {/if}
  {/snippet}
</Modal>
</div>

<style>
  .lead { margin: 0; color: var(--c-text-muted); font-size: var(--fs-14); line-height: var(--lh-prose); }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: var(--space-6); align-items: start; padding-top: var(--space-3); border-top: var(--border-w) solid var(--c-border); }
  /* a narrow window (Hana Monitor's 404 px panel): one column, the picture first */
  @media (max-width: 40rem) { .cols { grid-template-columns: minmax(0, 1fr); gap: var(--space-4); } }
  .pic, .form { display: flex; flex-direction: column; gap: var(--space-3); min-width: 0; }
  .tools { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); }
  .sw { display: inline-flex; align-items: center; font-size: var(--fs-14); }
  .shot { position: relative; border: var(--border-w) solid var(--c-border-strong); border-radius: var(--radius-md); overflow: hidden; background: var(--c-surface-sunken); line-height: 0; }
  .shot img { width: 100%; height: auto; display: block; user-select: none; }
  .over { position: absolute; inset: 0; touch-action: none; }
  .drawing .over { cursor: crosshair; }
  .box { position: absolute; padding: 0; border: 0; border-radius: 0; background: var(--c-cover); }
  .drawing .box { pointer-events: none; }
  .box:not(.draft):hover { outline: var(--border-w-focus) solid var(--c-danger); }
  .box:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); }
  .box.draft { background: transparent; border: var(--border-w-focus) dashed var(--c-accent); }
  .note { margin: 0; font-size: var(--fs-13); line-height: var(--lh-prose); color: var(--c-text-muted); }
  .note strong { color: var(--c-text); font-weight: var(--fw-semibold); }
  .note.off { padding: var(--space-4); border: var(--border-w) dashed var(--c-border-strong); border-radius: var(--radius-md); }
  .what { margin: 0; font-size: var(--fs-14); font-weight: var(--fw-medium); line-height: var(--lh-prose); }
  .faint { font-weight: var(--fw-regular); color: var(--c-text-muted); }
  .hint { margin: 0; font-size: var(--fs-13); line-height: var(--lh-prose); color: var(--c-text-muted); }
  .facts { list-style: none; margin: 0; padding: 0; border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); background: var(--c-surface); }
  .facts li + li { border-top: var(--border-w) solid var(--c-border); }
  .facts li { padding: var(--space-2) var(--space-3); }
  .fl, .fv { display: block; overflow-wrap: anywhere; }
  .fl { font-size: var(--fs-14); font-weight: var(--fw-medium); }
  .fv { font-size: var(--fs-14); color: var(--c-text-muted); }
  .foot { flex: 1; min-width: 0; align-self: center; font-size: var(--fs-13); line-height: var(--lh-prose); color: var(--c-text-muted); text-align: left; }
</style>
