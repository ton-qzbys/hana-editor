<script lang="ts">
  import Tabs from "../hana-ui/molecules/Tabs.svelte";
  import Dropdown from "../hana-ui/atoms/Dropdown.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import Input from "../hana-ui/atoms/Input.svelte";
  import Pill from "../hana-ui/atoms/Pill.svelte";
  import { tip } from "../hana-ui/lib/tooltip";
  import { app } from "../lib/state.svelte";
  import { run } from "../lib/run.svelte";
  import { tools, type ToolsTab } from "../lib/tools.svelte";
  import { t } from "../lib/i18n";
  import { tt } from "../lib/toolsWords";

  /** The sidebar of the project tools (lane B6): Spring endpoints, `.http` requests, Gradle tasks. A tab reads what it shows when it
   *  is opened, never at start-up. */
  let filter = $state("");
  $effect(() => { void run.services.length; void tools.open(tools.tab); });

  const tone = (m: string) => ({ GET: "info", POST: "success", PUT: "warning", PATCH: "warning", DELETE: "danger" } as Record<string, "info" | "success" | "warning" | "danger">)[m] ?? "neutral";
  const shown = $derived(tools.endpoints.filter((e) => !filter.trim() || `${e.method} ${e.path} ${e.handler} ${e.service_name}`.toLowerCase().includes(filter.trim().toLowerCase())));
  const groups = $derived.by(() => {
    const by = new Map<string, typeof shown>();
    for (const e of shown) by.set(e.service_name, [...(by.get(e.service_name) ?? []), e]);
    return [...by.entries()];
  });
  const taskGroups = $derived.by(() => {
    const by = new Map<string, typeof tools.tasks>();
    for (const x of tools.tasks) by.set(x.group, [...(by.get(x.group) ?? []), x]);
    return [...by.entries()];
  });
  const serviceOptions = $derived(run.services.map((s) => ({ value: s.id, label: s.name })));
  const tabs = $derived([
    { id: "endpoints", label: tt("tools.tab.endpoints") },
    { id: "requests", label: tt("tools.tab.requests") },
    { id: "gradle", label: tt("tools.tab.gradle") },
  ]);
  async function sendSaved(path: string, r: { index: number; name: string; method: string; url: string; line: number }) {
    tools.openRequest(path, r);
    await tools.send();
  }
  function newRequest() {
    tools.draft = "### \nGET {{baseUrl}}/\nAccept: application/json\n";
    tools.source = null; tools.response = null; tools.sendError = ""; tools.saved = "";
    app.requestTab = true;
    app.bottom = "request";
  }
  function pickService(id: string) {
    tools.service = id;
    if (tools.tab === "gradle") void tools.loadTasks();
  }
</script>

<div class="tools" data-testid="tools-view">
  <div class="tabs"><Tabs {tabs} value={tools.tab} label={tt("tools.label")} onpick={(id) => void tools.open(id as ToolsTab)} /></div>

  {#if !app.project}
    <p class="note">{t("search.noProject")}</p>
  {:else if tools.tab === "endpoints"}
    <div class="pad"><Input bind:value={filter} placeholder={tt("tools.filter")} label={tt("tools.filter")} testid="endpoint-filter" /></div>
    {#if tools.endpointsError}<p class="note err" data-testid="endpoints-error">{tools.endpointsError}</p>
    {:else if !tools.endpointsLoaded}<p class="note">{tt("tools.reading")}</p>
    {:else if !tools.endpoints.length}<p class="note" data-testid="endpoints-empty">{run.services.length ? tt("tools.epNone") : tt("tools.noServices")}</p>
    {:else}
      <p class="note" data-testid="endpoints-count">{tt("tools.epCount", { n: shown.length, s: groups.length })}</p>
      {#each groups as [name, list] (name)}
        <h3>{name}</h3>
        <ul>
          {#each list as e (e.method + e.path + e.line + e.file)}
            <li data-testid="endpoint-row">
              <button type="button" class="row" onclick={() => void app.openAt(e.file, e.line)} use:tip={tt("tools.epOpen", { file: e.file, line: e.line })}>
                <Pill tone={tone(e.method)}>{e.method}</Pill>
                <span class="path dw-ellipsis">{e.path}</span>
              </button>
              <Button variant="ghost" size="sm" icon="play" label={tt("tools.try", { method: e.method, path: e.path })} onclick={() => tools.try(e)} testid="endpoint-try" />
            </li>
          {/each}
        </ul>
      {/each}
    {/if}
  {:else if tools.tab === "requests"}
    <div class="pad actions">
      <Button variant="secondary" size="sm" icon="plus" onclick={newRequest} testid="request-new">{tt("tools.rqNew")}</Button>
      <Button variant="ghost" size="sm" icon="refresh" label={tt("tools.refresh")} onclick={() => void tools.open("requests", true)} />
    </div>
    {#if tools.filesError}<p class="note err">{tools.filesError}</p>
    {:else if !tools.filesLoaded}<p class="note">{tt("tools.reading")}</p>
    {:else if !tools.files.length}<p class="note" data-testid="requests-empty">{tt("tools.rqNone")}</p>
    {:else}
      {#each tools.files as f (f.path)}
        <h3 class="dw-ellipsis">{f.path}</h3>
        <ul>
          {#each f.requests as r (r.index)}
            <li data-testid="request-row">
              <button type="button" class="row" onclick={() => void app.openAt(f.path, r.line)} use:tip={tt("tools.epOpen", { file: f.path, line: r.line })}>
                <Pill tone={tone(r.method)}>{r.method}</Pill>
                <span class="path dw-ellipsis">{r.name}</span>
              </button>
              <Button variant="ghost" size="sm" icon="play" label={tt("tools.rqSend", { name: r.name })} onclick={() => void sendSaved(f.path, r)} testid="request-send-row" />
            </li>
          {/each}
        </ul>
      {/each}
    {/if}
  {:else}
    <div class="pad actions">
      {#if serviceOptions.length}<Dropdown value={tools.current?.id ?? ""} options={serviceOptions} label={tt("tools.service")} onchange={pickService} fill testid="tools-service" />{/if}
      <Button variant="ghost" size="sm" icon="refresh" label={tt("tools.refresh")} onclick={() => void tools.open("gradle", true)} testid="tasks-refresh" />
    </div>
    {#if !run.services.length}<p class="note">{tt("tools.noServices")}</p>
    {:else if tools.tasksBusy}<p class="note" data-testid="tasks-busy">{tt("tools.gradleBusy")}</p>
    {:else if tools.tasksError}<p class="note err" data-testid="tasks-error">{tools.tasksError}</p>
    {:else if !tools.tasks.length}<p class="note">{tt("tools.gradleNone")}</p>
    {:else}
      {#each taskGroups as [group, list] (group)}
        <h3>{group}</h3>
        <ul>
          {#each list as x (x.name)}
            <li data-testid="task-row">
              <span class="row static" use:tip={x.description || x.name}><span class="path dw-ellipsis">{x.name}</span></span>
              <Button variant="ghost" size="sm" icon="play" label={tt("tools.taskRun", { task: x.name })} onclick={() => void tools.runTask(x.name)} testid="task-run-{x.name}" />
            </li>
          {/each}
        </ul>
      {/each}
    {/if}
  {/if}
  <div class="pad foot"><Button variant="ghost" size="sm" icon="shield" onclick={() => (app.bottom = "health")} testid="open-health">{tt("tools.openHealth")}</Button></div>
</div>

<style>
  .tools { display: flex; flex-direction: column; min-height: 0; }
  .tabs { margin-bottom: var(--space-2); }
  .tabs :global(.tabs) { padding: 0 var(--space-3); gap: 0; }
  .tabs :global(.tab) { padding: var(--space-2) var(--space-2); font-size: var(--fs-13); }
  .pad { padding: 0 var(--space-3) var(--space-2); }
  .actions { display: flex; align-items: center; gap: var(--space-2); }
  .foot { margin-top: var(--space-3); }
  .note { margin: 0; padding: var(--space-2) var(--space-4); color: var(--c-text-muted); font-size: var(--fs-13); line-height: var(--lh-ui); overflow-wrap: anywhere; }
  .note.err { color: var(--c-danger); }
  h3 { margin: var(--space-2) 0 var(--space-1); padding: 0 var(--space-4); font-size: var(--fs-12); font-weight: var(--fw-medium); color: var(--c-text-muted); }
  ul { list-style: none; margin: 0; padding: 0 var(--space-2); }
  li { display: flex; align-items: center; gap: var(--space-1); min-width: 0; }
  .row { flex: 1; min-width: 0; display: flex; align-items: center; gap: var(--space-2); padding: var(--space-1) var(--space-2); border: 0; border-radius: var(--radius-sm); background: none; color: var(--c-text); font: inherit; font-size: var(--fs-13); line-height: var(--lh-ui); text-align: left; cursor: pointer; }
  .row:hover { background: var(--c-surface-sunken); }
  .row.static { cursor: default; }
  .path { min-width: 0; font-family: var(--font-mono); font-size: var(--fs-13); }
</style>
