<script lang="ts">
  import { onDestroy } from "svelte";
  import { Compartment, EditorState, type Extension } from "@codemirror/state";
  import { EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter, drawSelection } from "@codemirror/view";
  import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
  import { bracketMatching, indentOnInput, indentUnit } from "@codemirror/language";
  import { closeBrackets, closeBracketsKeymap, autocompletion } from "@codemirror/autocomplete";
  import { searchKeymap } from "@codemirror/search";
  import { app, type OpenFile } from "../lib/state.svelte";
  import { langOf } from "../lib/files";
  import { loadLanguage } from "../lib/editorLang";
  import { themeStyle } from "../lib/editorThemes";
  import { hanaTheme } from "../lib/editorTheme";
  import { t } from "../lib/i18n";

  /** The code area: one CodeMirror view for the file in front. Each open file keeps its own editor state (so its undo history and
   *  cursor stay while another tab is in front). Lanes add their extensions here: L1 themes + encodings, L3 completion + diagnostics
   *  from the language helper, L5 gutter marks, L6 ghost text and Harness hunks. */
  let host: HTMLDivElement | undefined = $state();
  let view: EditorView | undefined;
  const states = new Map<string, EditorState>();
  /** One compartment per open file: its language arrives later (lazy chunk) and is put in without losing the text, cursor or undo. */
  const langSlots = new Map<string, Compartment>();

  /** Load the language of `file` and switch it on in whichever state holds it (the view when it is in front, else the saved state). */
  function attachLanguage(file: OpenFile) {
    const slot = langSlots.get(file.path);
    if (!slot) return;
    void loadLanguage(langOf(file.name)).then((ext) => {
      if (langSlots.get(file.path) !== slot) return; // the file was closed meanwhile
      if (view && currentPath === file.path) view.dispatch({ effects: slot.reconfigure(ext) });
      else { const st = states.get(file.path); if (st) states.set(file.path, st.update({ effects: slot.reconfigure(ext) }).state); }
    });
  }

  /** A file closed: forget its state so a reopened file starts fresh from disk. */
  function forget(path: string) { states.delete(path); langSlots.delete(path); }

  function extensions(file: OpenFile): Extension[] {
    const slot = new Compartment();
    langSlots.set(file.path, slot);
    return [
      lineNumbers(), highlightActiveLineGutter(), highlightActiveLine(), drawSelection(), history(), bracketMatching(), closeBrackets(), indentOnInput(),
      autocompletion(), indentUnit.of(" ".repeat(app.settings.tab_size)), EditorState.readOnly.of(file.content.read_only),
      keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...historyKeymap, ...searchKeymap, indentWithTab]),
      slot.of([]), hanaTheme, EditorView.contentAttributes.of({ "aria-label": `${t("editor.label")}: ${file.name}` }),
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
    const fresh = !states.has(file.path);
    const state = states.get(file.path) ?? EditorState.create({ doc: file.text, extensions: extensions(file) });
    if (!view) view = new EditorView({ state, parent: host });
    else view.setState(state);
    currentPath = file.path;
    if (fresh) attachLanguage(file);
  });
  // a file closed in the tab bar: drop its editor state (a reopened file starts from disk)
  $effect(() => {
    const open = new Set(app.openFiles.map((f) => f.path));
    for (const p of [...states.keys(), ...langSlots.keys()]) if (!open.has(p) && p !== currentPath) forget(p);
  });
  onDestroy(() => view?.destroy());
</script>

<div class="code" bind:this={host} role="region" aria-label={t("editor.label")} data-testid="code-editor" data-editor-theme={app.settings.editor_theme} style={themeStyle(app.settings.editor_theme)} style:--editor-font-size="{app.settings.font_size}px"></div>

<style>
  .code { flex: 1; min-height: 0; min-width: 0; overflow: hidden; }
  .code :global(.cm-editor) { height: 100%; }
</style>
