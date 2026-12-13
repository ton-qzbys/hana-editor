<script lang="ts">
  import Button from "../hana-ui/atoms/Button.svelte";
  import Dot from "../hana-ui/atoms/Dot.svelte";
  import { app } from "../lib/state.svelte";
  import { java, javaLabel } from "../lib/java.svelte";
  import { lsp, detailText } from "../lib/lsp.svelte";
  import { git } from "../lib/git.svelte";
  import { harness } from "../lib/harness.svelte";
  import { run } from "../lib/run.svelte";
  import { t, type MsgKey } from "../lib/i18n";
  import { tt } from "../lib/toolsWords";

  /** Project health (lane B6): everything the Editor needs to work well on this folder, one row each: how it stands, why, and the button
   *  that fixes it. Nothing is read here that the status bar and Settings do not already know, so opening it costs nothing. */
  type Tone = "green" | "orange" | "pink" | "grey";
  interface Row { id: string; name: string; tone: Tone; why: string; fix?: { label: string; run: () => void } }

  $effect(() => { void lsp.init(); void lsp.refreshServers(); void java.refresh(); void harness.refresh(); });

  const settings = (section: string) => () => { app.settingsSection = section; app.page = "settings"; };
  const helperRow = (h: "java" | "typescript" | "html" | "css"): Row => {
    const s = lsp.stateOf(h);
    const st = s?.state ?? "off";
    const name = tt("health.helperOf", { name: t(`lsp.${h}` as MsgKey) });
    const detail = detailText(s?.detail);
    if (st === "ready") return { id: `helper-${h}`, name, tone: "green", why: tt("health.helperReady") };
    if (st === "starting") return { id: `helper-${h}`, name, tone: "orange", why: detail || t("lsp.state.starting") };
    if (st === "failed" || st === "missing") return { id: `helper-${h}`, name, tone: "pink", why: detail || t(`lsp.state.${st}` as MsgKey), fix: { label: tt("health.openHelpers"), run: settings("helpers") } };
    return { id: `helper-${h}`, name, tone: "grey", why: tt("health.helperOff"), fix: app.project ? { label: t("lsp.start"), run: () => void lsp.start(h) } : undefined };
  };
  const rows = $derived.by((): Row[] => {
    const out: Row[] = [];
    const pj = java.project;
    out.push(!pj
      ? { id: "java", name: "Java", tone: "pink", why: tt("health.javaNone"), fix: { label: tt("health.openJava"), run: () => (java.open = true) } }
      : java.allOk
        ? { id: "java", name: "Java", tone: "green", why: tt("health.javaOk", { java: javaLabel(pj) }) }
        : { id: "java", name: "Java", tone: "orange", why: tt("health.javaMismatch", { java: javaLabel(pj) }), fix: { label: tt("health.openJava"), run: () => (java.open = true) } });
    out.push(run.services.length
      ? { id: "gradle", name: "Gradle", tone: "green", why: tt("health.gradleOk", { n: run.services.length }) }
      : { id: "gradle", name: "Gradle", tone: "grey", why: tt("health.gradleNone") });
    for (const h of ["java", "typescript", "html", "css"] as const) out.push(helperRow(h));
    const ts = lsp.stateOf("typescript")?.state;
    out.push(ts === "missing" || ts === "failed"
      ? { id: "node", name: "Node", tone: "pink", why: tt("health.nodeMissing"), fix: { label: tt("health.openHelpers"), run: settings("helpers") } }
      : { id: "node", name: "Node", tone: ts === "ready" ? "green" : "grey", why: ts === "ready" ? tt("health.nodeOk") : tt("health.nodeIdle") });
    out.push(git.noRepo
      ? { id: "git", name: "Git", tone: "grey", why: t("git.noRepo") }
      : git.error
        ? { id: "git", name: "Git", tone: "pink", why: git.error, fix: { label: tt("health.openGit"), run: settings("git") } }
        : git.status
          ? { id: "git", name: "Git", tone: "green", why: tt("health.gitOk", { branch: git.status.branch }) }
          : { id: "git", name: "Git", tone: "grey", why: tt("health.gitWait") });
    const hs = harness.status;
    out.push(hs?.running
      ? { id: "harness", name: "Hana Harness", tone: "green", why: tt("health.harnessOk") }
      : { id: "harness", name: "Hana Harness", tone: hs?.key_set ? "orange" : "grey", why: hs?.reason ? t(hs.reason as MsgKey) : tt("health.harnessWait"), fix: { label: tt("health.openHarness"), run: settings("harness") } });
    return out;
  });
</script>

<div class="health" data-testid="health-panel">
  <p class="intro">{tt("health.intro")}</p>
  <ul>
    {#each rows as r (r.id)}
      <li data-testid="health-{r.id}" data-tone={r.tone}>
        <Dot tone={r.tone} />
        <span class="name">{r.name}</span>
        <span class="why">{r.why}</span>
        {#if r.fix}<Button variant="secondary" size="sm" onclick={r.fix.run} testid="health-fix-{r.id}">{r.fix.label}</Button>{/if}
      </li>
    {/each}
  </ul>
</div>

<style>
  .health { display: flex; flex-direction: column; gap: var(--space-2); }
  .intro { margin: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; }
  li { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-1) 0; min-width: 0; }
  .name { flex: 0 0 12rem; font-size: var(--fs-14); font-weight: var(--fw-medium); line-height: var(--lh-ui); }
  .why { flex: 1; min-width: 0; color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); overflow-wrap: anywhere; }
</style>
