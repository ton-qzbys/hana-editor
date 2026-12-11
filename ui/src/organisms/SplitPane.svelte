<script lang="ts">
  import { onDestroy } from "svelte";
  import { Compartment, EditorState } from "@codemirror/state";
  import { EditorView, keymap, lineNumbers, highlightActiveLine, drawSelection } from "@codemirror/view";
  import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
  import { bracketMatching, indentOnInput } from "@codemirror/language";
  import { closeBrackets, closeBracketsKeymap } from "@codemirror/autocomplete";
  import Icon from "../hana-ui/atoms/Icon.svelte";
  import { tip } from "../hana-ui/lib/tooltip";
  import { app } from "../lib/state.svelte";
  import { langOf } from "../lib/files";
  import { loadLanguage } from "../lib/editorLang";
  import { codeStyle, tabCompartment, tabExtension } from "../lib/editorLook";
  import { hanaTheme } from "../lib/editorTheme";
  import { t } from "../lib/i18n";

  /** The second code area, to the right of the main one (Open to the right in a tab's menu). It shows another open file, with its own
   *  cursor and undo; typing goes to the same open-file record, so the tab's unsaved dot and Save work as always. Find and the
   *  language helper belong to the main area. A file is never in both areas: opening the split's file in the main area closes the split. */
  const file = $derived(app.openFiles.find((f) => f.path === app.split) ?? null);
  let host: HTMLDivElement | undefined = $state();
  let view: EditorView | undefined;
  let shown = "";

  $effect(() => {
    const f = file;
    if (!host) return;
    if (!f) { view?.destroy(); view = undefined; shown = ""; return; }
    if (view && shown === f.path) return;
    view?.destroy();
    const slot = new Compartment();
    view = new EditorView({
      parent: host,
      state: EditorState.create({
        doc: f.text,
        extensions: [
          lineNumbers(), highlightActiveLine(), drawSelection(), history(), bracketMatching(), closeBrackets(), indentOnInput(),
          tabCompartment.of(tabExtension(app.settings.tab_size)), EditorState.readOnly.of(f.content.read_only),
          keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...historyKeymap, indentWithTab]), slot.of([]), hanaTheme,
          EditorView.contentAttributes.of({ "aria-label": `${t("editor.label")}: ${f.name}` }),
          EditorView.updateListener.of((u) => {
            const rec = app.openFiles.find((x) => x.path === f.path);
            if (u.docChanged && rec) rec.text = u.state.doc.toString();
          }),
        ],
      }),
    });
    shown = f.path;
    const v = view;
    void loadLanguage(langOf(f.name)).then((ext) => { if (view === v) v.dispatch({ effects: slot.reconfigure(ext) }); });
  });
  // the file was reloaded from disk (or its text changed elsewhere): the pane shows the new text
  $effect(() => {
    const text = file?.text;
    if (view && text !== undefined && view.state.doc.toString() !== text) view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text } });
  });
  $effect(() => { const n = app.settings.tab_size; view?.dispatch({ effects: tabCompartment.reconfigure(tabExtension(n)) }); });
  onDestroy(() => view?.destroy());
</script>

{#if file}
  <section class="split" aria-label={t("split.label", { name: file.name })} data-testid="split-pane">
    <header>
      <span class="name">{file.name}</span>
      <button type="button" class="x" aria-label={t("split.close")} use:tip={t("split.close")} onclick={() => (app.split = null)} data-testid="split-close"><Icon name="x" size="sm" /></button>
    </header>
    <div class="code" bind:this={host} data-testid="split-editor" style={codeStyle(app.settings)}></div>
  </section>
{/if}

<style>
  .split { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; border-left: var(--border-w) solid var(--c-border); }
  header { flex: none; display: flex; align-items: center; gap: var(--space-2); height: var(--h-editor-tab); padding: 0 var(--space-2) 0 var(--space-4); border-bottom: var(--border-w) solid var(--c-border); font-size: var(--fs-14); }
  .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .x { display: grid; place-items: center; width: var(--h-control-sm); height: var(--h-control-sm); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text-faint); cursor: pointer; }
  .x:hover { background: var(--c-surface-sunken); color: var(--c-text); }
  .x:focus-visible { outline: var(--border-w-focus) solid var(--c-focus); }
  .code { flex: 1; min-height: 0; min-width: 0; overflow: hidden; background: var(--c-bg); }
  .code :global(.cm-editor) { height: 100%; }
</style>
