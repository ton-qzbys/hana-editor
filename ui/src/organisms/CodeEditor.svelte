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
  import { git } from "../lib/git.svelte";
  import { gitGutter, setGitMarks } from "../lib/gitGutter";
  import { diffExtensions } from "../lib/diffView";

  /** The code area: one CodeMirror view for the file in front. Each open file keeps its own editor state (so its undo history and
   *  cursor stay while another tab is in front). Lanes add their extensions here: L1 themes + encodings, L3 completion + diagnostics
   *  from the language helper, L5 gutter marks, L6 ghost text and Harness hunks. */
  let host: HTMLDivElement | undefined = $state();
  let view: EditorView | undefined;
  const states = new Map<string, EditorState>();

  function extensions(file: OpenFile): Extension[] {
    return [
      ...(file.diff ? [diffExtensions(file.diff.kinds, file.diff.numbers)] : [lineNumbers(), highlightActiveLineGutter(), gitGutter({ add: t("git.gutter.add"), mod: t("git.gutter.mod"), del: t("git.gutter.del") })]),
      highlightActiveLine(), drawSelection(), history(), bracketMatching(), closeBrackets(), indentOnInput(),
      autocompletion(), indentUnit.of(" ".repeat(app.settings.tab_size)), EditorState.readOnly.of(file.content.read_only),
      keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...historyKeymap, ...searchKeymap, indentWithTab]),
      languageExtension(langOf(file.diff?.source ?? file.name)), hanaTheme, EditorView.contentAttributes.of({ "aria-label": `${t("editor.label")}: ${file.name}` }),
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
  // the git marks of the file in front (changed lines against HEAD), after the file or the status changed
  $effect(() => {
    const path = app.active;
    const marks = path ? git.marks[path] : undefined;
    if (view && path && path === currentPath) view.dispatch({ effects: setGitMarks.of(marks ?? new Map()) });
  });
  onDestroy(() => view?.destroy());
</script>

<div class="code" bind:this={host} role="region" aria-label={t("editor.label")} data-testid="code-editor"></div>

<style>
  .code { flex: 1; min-height: 0; min-width: 0; overflow: hidden; }
  .code :global(.cm-editor) { height: 100%; }
</style>
