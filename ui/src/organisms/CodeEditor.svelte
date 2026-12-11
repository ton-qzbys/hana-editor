<script lang="ts">
  import { onDestroy } from "svelte";
  import { EditorState, type Extension } from "@codemirror/state";
  import { EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter, drawSelection } from "@codemirror/view";
  import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
  import { bracketMatching, indentOnInput, indentUnit } from "@codemirror/language";
  import { closeBrackets, closeBracketsKeymap, autocompletion } from "@codemirror/autocomplete";
  import { searchKeymap } from "@codemirror/search";
  import { app, type OpenFile } from "../lib/state.svelte";
  import { langOf } from "../lib/files";
  import { languageExtension } from "../lib/editorLang";
  import { hanaTheme } from "../lib/editorTheme";
  import { t } from "../lib/i18n";
  import { tests } from "../lib/tests.svelte";
  import { testGutter, testsChanged, isTestFile } from "../lib/testGutter";

  /** The code area: one CodeMirror view for the file in front. Each open file keeps its own editor state (so its undo history and
   *  cursor stay while another tab is in front). Lanes add their extensions here: L1 themes + encodings, L3 completion + diagnostics
   *  from the language helper, L5 gutter marks, L6 ghost text and Harness hunks. */
  let host: HTMLDivElement | undefined = $state();
  let view: EditorView | undefined;
  const states = new Map<string, EditorState>();

  function extensions(file: OpenFile): Extension[] {
    return [
      lineNumbers(), highlightActiveLineGutter(), highlightActiveLine(), drawSelection(), history(), bracketMatching(), closeBrackets(), indentOnInput(),
      autocompletion(), indentUnit.of(" ".repeat(app.settings.tab_size)), EditorState.readOnly.of(file.content.read_only),
      keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...historyKeymap, ...searchKeymap, indentWithTab]),
      ...(isTestFile(file.path) ? [testGutter({
        status: (cls, method) => tests.statusOf(cls, method),
        onRun: (cls, method) => void tests.start(tests.serviceFor(file.path), method ? `${cls}.${method}` : cls),
        label: (s) => (s.method ? t("tests.runOne", { name: s.method }) : t("tests.runClass", { name: s.cls.split(".").pop() ?? s.cls })),
      })] : []),
      languageExtension(langOf(file.name)), hanaTheme, EditorView.contentAttributes.of({ "aria-label": `${t("editor.label")}: ${file.name}` }),
      EditorView.updateListener.of((u) => {
        const f = app.openFiles.find((x) => x.path === file.path);
        if (u.docChanged && f) f.text = u.state.doc.toString();
        if (u.selectionSet || u.docChanged) {
          const head = u.state.selection.main.head;
          const line = u.state.doc.lineAt(head);
          app.cursor = { line: line.number, col: head - line.from + 1 };
        }
      }),
    ];
  }

  let currentPath = "";
  $effect(() => {
    const file = app.current;
    if (!host) return;
    // keep the editor state of the file we leave (undo history, cursor), then show the one in front
    if (view && currentPath) states.set(currentPath, view.state);
    if (!file) { view?.destroy(); view = undefined; currentPath = ""; return; }
    const state = states.get(file.path) ?? EditorState.create({ doc: file.text, extensions: extensions(file) });
    if (!view) view = new EditorView({ state, parent: host });
    else view.setState(state);
    currentPath = file.path;
  });
  // the run marks follow the results; "go to the line" from the Test tab puts the cursor there
  $effect(() => {
    void tests.results.length; void tests.running;
    view?.dispatch({ effects: testsChanged.of(null) });
  });
  $effect(() => {
    const g = app.goto;
    if (!g || !view || app.active !== g.path || currentPath !== g.path) return;
    const line = view.state.doc.line(Math.min(Math.max(g.line, 1), view.state.doc.lines));
    view.dispatch({ selection: { anchor: line.from }, scrollIntoView: true });
    view.focus();
    app.goto = null;
  });
  onDestroy(() => view?.destroy());
</script>

<div class="code" bind:this={host} role="region" aria-label={t("editor.label")} data-testid="code-editor"></div>

<style>
  .code { flex: 1; min-height: 0; min-width: 0; overflow: hidden; }
  .code :global(.cm-editor) { height: 100%; }
  .code :global(.cm-test-gutter) { width: var(--space-6); }
  .code :global(.cm-test-mark) { display: inline-block; width: 100%; text-align: center; cursor: pointer; font-size: var(--fs-12); color: var(--c-text-faint); }
  .code :global(.cm-test-mark.passed) { color: var(--c-success-text); }
  .code :global(.cm-test-mark.failed) { color: var(--c-danger); }
  .code :global(.cm-test-mark.run:hover) { color: var(--c-text); }
</style>
