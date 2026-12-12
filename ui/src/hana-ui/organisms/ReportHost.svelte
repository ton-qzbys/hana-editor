<script lang="ts">
  import { onMount } from "svelte";
  import { report } from "../lib/report.svelte";
  import { burnBoxes } from "../lib/reportCapture";
  import { Outbox, indexedDbStore, type ReportForm, type SendFn } from "../lib/reportOutbox";
  import { i18n } from "../lib/i18n";
  import ReportProblem, { type ReportFact, type ReportSubmit } from "./ReportProblem.svelte";
  import ReportToast, { type ReportToastState } from "./ReportToast.svelte";

  /** Mount once in the app (next to the title bar). It draws the dialog while `report.open()` is on, sends through the app's `send`
   *  (hana-ui never talks to a server), keeps what could not be sent in the outbox and tries again on start and every 10 minutes.
   *  `facts()` is asked each time the dialog opens, so "the page you are on" and "the last errors" are current; the app scrubs them. */
  interface Props {
    send: SendFn;
    facts: () => ReportFact[];
    /** Tests give their own; default: IndexedDB. */
    outbox?: Outbox;
    /** The app's own `uuid` source (default crypto.randomUUID). */
    newId?: () => string;
  }
  let { send, facts, outbox: given, newId = () => crypto.randomUUID() }: Props = $props();
  // svelte-ignore state_referenced_locally
  const outbox = given ?? new Outbox(indexedDbStore(), send);
  let toast = $state<ReportToastState | null>(null);
  let waiting = $state<ReportForm[]>([]);
  let retrying = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let shown = $state<ReportFact[]>([]);

  const refresh = async () => (waiting = await outbox.list());
  onMount(() => {
    const off = outbox.subscribe(() => void refresh());
    const stop = outbox.start();
    void refresh();
    return () => { stop(); off(); clearTimeout(timer); };
  });
  $effect(() => { if (report.phase === "open") shown = facts(); });

  function show(t: ReportToastState) {
    toast = t;
    clearTimeout(timer);
    if (t.kind === "sent") timer = setTimeout(() => (toast = null), 7000);
  }

  async function onsend(r: ReportSubmit) {
    let picture: Blob | undefined;
    if (r.boxes && report.picture) {
      try { picture = await burnBoxes(report.picture, r.boxes); } catch { picture = undefined; }
    }
    const form: ReportForm = { id: newId(), text: r.text, facts: r.facts, lang: i18n.resolved, sentAt: new Date().toISOString(), picture };
    const res = await outbox.add(form);
    report.close();
    await refresh();
    show(res.state === "sent" ? { kind: "sent" } : res.state === "kept" ? { kind: "kept" } : { kind: "rejected", error: res.error });
  }
  async function retry() { retrying = true; try { const r = await outbox.retry(); await refresh(); if (r.left === 0) show({ kind: "sent" }); } finally { retrying = false; } }
</script>

{#if report.phase === "open"}
  <ReportProblem picture={report.picture} captureFailed={report.captureFailed} facts={shown} {onsend} onclose={() => report.close()} />
{/if}
{#if toast}
  <ReportToast status={toast} {waiting} {retrying} onretry={retry} ondelete={(id) => void outbox.remove(id)} onclose={() => (toast = null)} />
{/if}
