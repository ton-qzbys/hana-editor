<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { addMenuSource } from "../hana-ui/lib/contextMenu";
  import { Compartment, EditorSelection, EditorState, type Extension } from "@codemirror/state";
  import { EditorView, keymap, lineNumbers, highlightActiveLine, highlightActiveLineGutter, drawSelection } from "@codemirror/view";
  import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
  import { bracketMatching, indentOnInput } from "@codemirror/language";
  import { closeBrackets, closeBracketsKeymap, autocompletion } from "@codemirror/autocomplete";
  import { search as cmSearch, openSearchPanel } from "@codemirror/search";
  import { editorRef } from "../lib/editorView";
  import { app, type OpenFile } from "../lib/state.svelte";
  import { langOf } from "../lib/files";
  import { loadLanguage } from "../lib/editorLang";
  import { codeStyle, tabCompartment, tabExtension } from "../lib/editorLook";
  import { hanaTheme } from "../lib/editorTheme";
  import { t } from "../lib/i18n";
  import { git } from "../lib/git.svelte";
  import { gitGutter, setGitMarks } from "../lib/gitGutter";
  import { diffExtensions } from "../lib/diffView";
  import { tests } from "../lib/tests.svelte";
  import { testGutter, testsChanged, isTestFile } from "../lib/testGutter";
  import { aiKeys } from "../lib/aiEditor";
  import { ghostText } from "../lib/ghostText";
  import { harnessHunks, setHunks } from "../lib/harnessHunks";
  import { edits } from "../lib/harnessEdits.svelte";
  import { ai } from "../lib/ai.svelte";
  import { lspExtensions } from "../lib/lspExtensions";
  import { hasHelper, lsp } from "../lib/lsp.svelte";
  import { navNote } from "../lib/nav/note.svelte";
  import { debug } from "../lib/debug.svelte";
  import { dt } from "../lib/debugWords";
  import { debugGutter, debugChanged } from "../lib/debugGutter";
  import { navMenu } from "../lib/nav/menu.svelte";
  import { symbols } from "../lib/nav/symbols.svelte";
  import { lensSymbols } from "../lib/nav/codeLens";
  import { dismiss } from "../hana-ui/lib/dismiss";
  import type { DocSymbol } from "../lib/contract";

  /** The code area: one CodeMirror view for the file in front. Each open file keeps its own editor state (so its undo history and
   *  cursor stay while another tab is in front). Lanes add their extensions here: L1 themes + encodings, L3 completion + diagnostics
   *  from the language helper, L5 gutter marks, L6 ghost text and Harness hunks. */
  /** Where the float over a selection sits (screen coordinates), or null (no selection, or Harness not running). */
  let float: { x: number; y: number; max: number } | null = $state(null);
  let floatW = $state(0);
  let host: HTMLDivElement | undefined = $state();
  let view: EditorView | undefined;
  /** The state of each file we left, with the content object it was made from (a file read again after a project replace starts fresh). */
  const states = new Map<string, { state: EditorState; content: OpenFile["content"] }>();
  let currentContent: OpenFile["content"] | undefined;
  /** One compartment per open file: its language arrives later (lazy chunk) and is put in without losing the text, cursor or undo. */
  const langSlots = new Map<string, Compartment>();

  /** Load the language of `file` and switch it on in whichever state holds it (the view when it is in front, else the saved state). */
  function attachLanguage(file: OpenFile) {
    const slot = langSlots.get(file.path);
    if (!slot) return;
    void loadLanguage(langOf(file.diff?.source ?? file.name)).then((ext) => {
      if (langSlots.get(file.path) !== slot) return; // the state was made again meanwhile
      if (view && currentPath === file.path) view.dispatch({ effects: slot.reconfigure(ext) });
      else { const kept = states.get(file.path); if (kept) states.set(file.path, { ...kept, state: kept.state.update({ effects: slot.reconfigure(ext) }).state }); }
    });
  }

  /** The Harness hunks of the file in front are drawn in it (re-sent when they change or another file comes forward). */
  $effect(() => {
    const path = app.current?.path;
    const hs = path ? edits.hunksOf(path) : [];
    void app.active;
    queueMicrotask(() => { if (view && path === currentPath && !app.current?.diff) view.dispatch({ effects: setHunks.of(hs) }); });
  });

  /** B5: what the Breakpoint gutter, the stopped line and the values after the lines read for one file. */
  const debugSource = (file: OpenFile) => ({
    bps: () => debug.bpsOf(file.path),
    pausedLine: () => (debug.paused && debug.top && !debug.top.hidden && debug.top.path === file.path ? debug.top.line : null),
    locals: () => debug.locals,
    toggle: (line: number) => void debug.toggleBreakpoint(file.path, line),
    edit: (line: number, x: number, y: number) => { debug.editing = { path: file.path, line, x, y }; },
    hover: (expr: string) => debug.hover(expr),
    label: (kind: "add" | "remove" | "cond" | "log" | "paused", line: number) => (kind === "paused" ? dt("debug.paused") : dt(`debug.gutter.${kind}`, { line })),
    pausedWord: dt("debug.paused"),
  });

  function extensions(file: OpenFile): Extension[] {
    const slot = new Compartment();
    langSlots.set(file.path, slot);
    return [
      ...(file.diff ? [diffExtensions(file.diff.kinds, file.diff.numbers)] : [debugGutter(debugSource(file)), lineNumbers(), highlightActiveLineGutter(), gitGutter({ add: t("git.gutter.add"), mod: t("git.gutter.mod"), del: t("git.gutter.del") })]),
      highlightActiveLine(), drawSelection(), history(), bracketMatching(), closeBrackets(), indentOnInput(),
      ...(file.diff ? [] : [ghostText(file.path), harnessHunks()]), // before the list popup so Esc dismisses the faint text first
      hasHelper(file.path) && !file.diff ? lspExtensions(file.path) : autocompletion(),
      // the find bar is our own (FindBar.svelte); CodeMirror only keeps the query and paints the matches, in a panel that has no size
      cmSearch({ createPanel: () => ({ dom: document.createElement("div") }) }),
      tabCompartment.of(tabExtension(app.settings.tab_size)), EditorState.readOnly.of(file.content.read_only),
      ...(isTestFile(file.path) && !file.diff ? [testGutter({
        status: (cls, method) => tests.statusOf(cls, method),
        onRun: (cls, method) => void tests.start(tests.serviceFor(file.path), method ? `${cls}.${method}` : cls),
        label: (s) => (s.method ? t("tests.runOne", { name: s.method }) : t("tests.runClass", { name: s.cls.split(".").pop() ?? s.cls })),
      })] : []),
      aiKeys(),
      keymap.of([...closeBracketsKeymap, ...defaultKeymap, ...historyKeymap, indentWithTab]),
      EditorView.domEventHandlers({ scroll: () => { updateSticky(); return false; } }),
      slot.of([]), hanaTheme, EditorView.contentAttributes.of({ "aria-label": `${t("editor.label")}: ${file.name}` }),
      EditorView.updateListener.of((u) => {
        const f = app.openFiles.find((x) => x.path === file.path);
        if (u.docChanged && f) f.text = u.state.doc.toString();
        if (u.selectionSet || u.docChanged || u.viewportChanged) {
          const r = u.state.selection.main;
          if (r.empty || !app.harnessRunning) float = null;
          else u.view.requestMeasure({
            // beside the end of the text on the selection's last row, vertically centred on it: it never covers a line of code
            // (review 1: it sat above the selection and hid the line above). A row that runs to the right edge keeps it inside the area.
            read: (v) => {
              const c = v.coordsAtPos(r.head);
              const b = v.scrollDOM.getBoundingClientRect();
              if (!c || c.top < b.top || c.bottom > b.bottom) return null;
              const end = v.coordsAtPos(v.moveToLineBoundary(EditorSelection.cursor(r.head), true).head, -1);
              return { x: Math.max(end?.right ?? c.right, c.right) + 16, y: (c.top + c.bottom) / 2, max: b.right - 8 };
            },
            write: (pos) => { float = pos; },
          });
        }
        if (u.selectionSet || u.docChanged) {
          const head = u.state.selection.main.head;
          const line = u.state.doc.lineAt(head);
          app.cursor = { line: line.number, col: head - line.from + 1 };
          const m = u.state.selection.main;
          app.selLines = m.empty ? null : { path: file.path, from: u.state.doc.lineAt(m.from).number, to: u.state.doc.lineAt(m.to).number };
        }
      }),
    ];
  }

  /** Right-click in the code: "History of this file", and "History of these lines" when lines are selected. */
  onMount(() => addMenuSource(({ el }) => {
    if (!el?.closest(".cm-editor") || !app.current || app.current.view || app.current.diff) return null;
    const path = app.current.path;
    const open = (a?: number, b?: number) => void import("../lib/gitGraph.svelte").then((m) => m.graph.openHistory(path, a, b));
    const s = app.selLines?.path === path ? app.selLines : null;
    return [
      { id: "history-lines", label: t("git.h.menuLines"), run: () => open(s?.from, s?.to), disabledReason: s ? null : t("git.h.linesWhy") },
      { id: "history-file", label: t("git.h.menuFile"), run: () => open() },
    ];
  }));

  /** Sticky scroll: the class and method lines that have scrolled out above the first visible line stay at the top (3 at most). */
  let sticky = $state<{ sym: DocSymbol; text: string }[]>([]);
  function updateSticky() {
    const v = view, f = app.current;
    if (!v || !f || symbols.path !== f.path) { sticky = []; return; }
    const top = v.state.doc.lineAt(v.lineBlockAtHeight(v.scrollDOM.scrollTop).from).number - 1;
    const kinds = ["class", "interface", "enum", "method", "function"];
    sticky = symbols.list.filter((s) => kinds.includes(s.kind) && s.depth <= 2 && s.line < top && s.end_line >= top).slice(-3)
      .map((sym) => ({ sym, text: v.state.doc.line(Math.min(v.state.doc.lines, sym.line + 1)).text.trim() }));
  }
  // the symbols of the file in front go to the code lens and the sticky lines
  $effect(() => {
    const list = app.current && symbols.path === app.current.path ? symbols.list : [];
    void app.active;
    queueMicrotask(() => { view?.dispatch({ effects: lensSymbols.of(list) }); updateSticky(); });
  });

  /** The quick-fix menu: the first line has focus, arrows move, Enter picks. */
  function menuKeys(node: HTMLElement) {
    const items = () => [...node.querySelectorAll<HTMLElement>("button")];
    // keep the whole menu on screen: above the cursor when there is no room below
    const r = node.getBoundingClientRect();
    if (r.bottom > window.innerHeight) node.style.top = `${Math.max(8, window.innerHeight - r.height - 8)}px`;
    if (r.right > window.innerWidth) node.style.left = `${Math.max(8, window.innerWidth - r.width - 8)}px`;
    items()[0]?.focus();
    const key = (e: KeyboardEvent) => {
      const all = items(), i = all.indexOf(document.activeElement as HTMLElement);
      if (e.key === "ArrowDown") { all[(i + 1) % all.length]?.focus(); e.preventDefault(); }
      if (e.key === "ArrowUp") { all[(i - 1 + all.length) % all.length]?.focus(); e.preventDefault(); }
    };
    node.addEventListener("keydown", key);
    return { destroy() { node.removeEventListener("keydown", key); view?.focus(); } };
  }

  // the helper's problems are asked for every 2 s while a file with a helper is in front: the underlines and the quick-fix bulb need them
  const wantsProblems = $derived(!!app.current && !app.current.diff && hasHelper(app.current.path));
  $effect(() => { if (!wantsProblems) return; lsp.watch(true); return () => lsp.watch(false); });

  let currentPath = "";
  // the Breakpoints of the folder are read the first time a code area opens (not at first paint)
  $effect(() => { void app.project?.path; void debug.init(); });
  $effect(() => {
    const file = app.current;
    if (!host) return;
    // keep the editor state of the file we leave (undo history, cursor), then show the one in front
    if (view && currentPath && currentContent) states.set(currentPath, { state: view.state, content: currentContent });
    if (!file) { view?.destroy(); view = undefined; editorRef.view = undefined; currentPath = ""; return; }
    const kept = states.get(file.path);
    const fresh = !(kept && kept.content === file.content);
    const state = fresh ? EditorState.create({ doc: file.text, extensions: extensions(file) }) : kept!.state;
    if (!view) view = new EditorView({ state, parent: host });
    else view.setState(state);
    editorRef.view = view;
    view.dispatch({ effects: tabCompartment.reconfigure(tabExtension(app.settings.tab_size)) }); // a kept state may hold an older tab size
    openSearchPanel(view);
    currentPath = file.path;
    currentContent = file.content;
    if (fresh) attachLanguage(file);
  });
  // the tab size was changed in Settings: the file in front follows at once (kept files on their next turn in front)
  $effect(() => { const n = app.settings.tab_size; view?.dispatch({ effects: tabCompartment.reconfigure(tabExtension(n)) }); });
  // a file closed in the tab bar: drop its editor state (a reopened file starts from disk)
  $effect(() => {
    const open = new Set(app.openFiles.map((f) => f.path));
    for (const p of [...states.keys(), ...langSlots.keys()]) if (!open.has(p) && p !== currentPath) { states.delete(p); langSlots.delete(p); }
  });

  // "open at line": once the file is in front, the cursor goes to the line and the line scrolls to the middle
  let lastJump = 0;
  $effect(() => {
    const j = app.jump;
    if (!j || j.n === lastJump || !view || app.current?.path !== j.path || currentPath !== j.path) return;
    lastJump = j.n;
    const doc = view.state.doc;
    const line = doc.line(Math.max(1, Math.min(doc.lines, j.line)));
    const pos = Math.min(line.to, line.from + Math.max(0, j.col - 1));
    view.dispatch({ selection: { anchor: pos }, effects: EditorView.scrollIntoView(pos, { y: "center" }) });
    view.focus();
  });
  // the run marks follow the results; "go to the line" from the Test tab puts the cursor there
  $effect(() => {
    void tests.results.length; void tests.running;
    view?.dispatch({ effects: testsChanged.of(null) });
  });
  // Breakpoints or the stopped spot changed: the gutter, the line and the values draw again
  $effect(() => {
    void debug.version;
    view?.dispatch({ effects: debugChanged.of(null) });
  });
  // the git marks of the file in front (changed lines against HEAD), after the file or the status changed
  $effect(() => {
    const path = app.active;
    const marks = path ? git.marks[path] : undefined;
    if (view && path && path === currentPath) view.dispatch({ effects: setGitMarks.of(marks ?? new Map()) });
  });
  // right click on a test's run mark: Debug this test (B5)
  $effect(() => addMenuSource((target) => {
    const mark = target.el?.closest<HTMLElement>(".cm-test-mark");
    const path = app.current?.path;
    if (!mark || !path || !mark.dataset.cls) return null;
    const { cls, method } = mark.dataset;
    const name = method || (cls ?? "").split(".").pop() || "";
    const why = debug.active ? dt("debug.startBusy") : null;
    return [{ id: "debug-test", label: dt("debug.test", { name }), disabledReason: why, run: () => debug.start({ kind: "test", service_id: tests.serviceFor(path), filter: method ? `${cls}.${method}` : cls }) }];
  }));
  onDestroy(() => view?.destroy());
</script>

<div class="codewrap">
  <div class="code" bind:this={host} role="region" aria-label={t("editor.label")} data-testid="code-editor" data-editor-theme={app.settings.editor_theme} style={codeStyle(app.settings)}></div>
  {#if sticky.length}
    <div class="sticky" data-testid="sticky-scroll">
      {#each sticky as s (s.sym.start_line + s.sym.name)}
        <button type="button" onclick={() => app.current && void app.openAt(app.current.path, s.sym.line + 1, s.sym.col + 1)}>{s.text}</button>
      {/each}
    </div>
  {/if}
</div>
{#if navMenu.open}
  <div class="nav-menu" role="menu" style="left: {navMenu.open.x}px; top: {navMenu.open.y}px" use:dismiss={() => navMenu.hide()} use:menuKeys data-testid="nav-menu">
    {#each navMenu.open.items as it, i (i)}
      <button type="button" role="menuitem" data-testid="nav-menu-item" onclick={() => { navMenu.hide(); void it.run(); }}>{it.label}{#if it.hint}<span class="hint">{it.hint}</span>{/if}</button>
    {/each}
  </div>
{/if}
{#if navNote.note}
  <div class="nav-note" role="status" style="left: {navNote.note.x}px; top: {navNote.note.y}px" data-testid="nav-note">{navNote.note.text}</div>
{/if}
{#if float}
  <div class="ai-float" bind:clientWidth={floatW} style="left: {Math.max(0, Math.min(float.x, float.max - floatW))}px; top: {float.y}px" data-testid="ai-float">
    <button type="button" data-testid="ai-float-ask" onmousedown={(e) => e.preventDefault()} onclick={() => ai.askAboutSelection()}>{t("ai.float.ask")}</button>
    <button type="button" data-testid="ai-float-send" onmousedown={(e) => e.preventDefault()} onclick={() => void ai.sendSelectionToHarness()}>{t("ai.float.send")}</button>
  </div>
{/if}

<style>
  .codewrap { flex: 1; min-height: 0; min-width: 0; position: relative; display: flex; }
  .code { flex: 1; min-height: 0; min-width: 0; overflow: hidden; }
  .sticky { position: absolute; top: 0; left: 0; right: var(--space-4); z-index: var(--z-sticky); display: flex; flex-direction: column; background: var(--c-bg); border-bottom: var(--border-w) solid var(--c-border); }
  .sticky button { text-align: left; font: inherit; font-family: var(--font-term); font-size: var(--fs-13); border: 0; background: transparent; color: var(--c-text-muted); padding: var(--space-1) var(--space-4); padding-inline-start: calc(var(--space-8) * 2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; cursor: pointer; }
  .sticky button:hover { color: var(--c-text); background: var(--c-surface-sunken); }
  .nav-menu { position: fixed; z-index: var(--z-overlay); display: flex; flex-direction: column; min-width: 14rem; max-width: min(36rem, 90vw); padding: var(--space-1); background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); box-shadow: var(--shadow-raised); }
  .nav-menu button { display: flex; justify-content: space-between; gap: var(--space-3); text-align: left; font: inherit; font-size: var(--fs-13); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); padding: var(--space-1) var(--space-3); cursor: pointer; }
  .nav-menu button:hover, .nav-menu button:focus-visible { background: var(--c-surface-sunken); outline: none; }
  .nav-menu .hint { color: var(--c-text-muted); }
  .code :global(.cm-editor) { height: 100%; }
  .code :global(.cm-test-gutter) { width: var(--space-6); }
  .code :global(.cm-bp-gutter) { width: var(--w-debug-gutter); cursor: pointer; }
  .code :global(.cm-bp-gutter .cm-gutterElement) { display: flex; align-items: center; justify-content: center; }
  .code :global(.cm-bp-gutter .cm-gutterElement:hover:not(:has(.cm-bp))::after) { content: ""; width: var(--size-bp-dot); height: var(--size-bp-dot); border-radius: var(--radius-full); background: color-mix(in srgb, var(--c-debug-bp) 35%, transparent); }
  .code :global(.cm-bp) { display: block; width: var(--size-bp-dot); height: var(--size-bp-dot); border-radius: var(--radius-full); background: var(--c-debug-bp); }
  .code :global(.cm-bp.cond) { border-radius: var(--radius-sm); }
  .code :global(.cm-bp.log) { border-radius: var(--radius-sm); background: var(--c-info, var(--c-accent)); transform: rotate(45deg) scale(0.8); }
  .code :global(.cm-bp.unverified) { background: transparent; border: var(--border-w-focus) solid var(--c-debug-bp); box-sizing: border-box; }
  .code :global(.cm-bp.paused) { background: var(--c-warning); border-radius: var(--radius-sm); clip-path: polygon(0 20%, 55% 20%, 55% 0, 100% 50%, 55% 100%, 55% 80%, 0 80%); }
  .code :global(.cm-debug-line) { background: var(--c-debug-line); }
  .code :global(.cm-debug-inline) { color: var(--c-text-muted); font-style: italic; white-space: pre; pointer-events: none; }
  .code :global(.cm-debug-hover) { padding: var(--space-1) var(--space-2); font-family: var(--font-mono); font-size: var(--fs-13); color: var(--c-text); background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); white-space: pre; max-width: 40rem; overflow: hidden; text-overflow: ellipsis; }
  .code :global(.cm-ghost) { color: var(--c-text-faint); white-space: pre; pointer-events: none; }
  .code :global(.cm-hunk-add) { background: var(--c-success-soft); border-inline-start: var(--space-1) solid var(--c-success-text); }
  .code :global(.cm-hunk-block) { background: var(--c-danger-soft); }
  .code :global(.cm-hunk-removed) { padding: 0 var(--space-4); white-space: pre; font: inherit; }
  .code :global(.cm-hunk-actions) { display: flex; gap: var(--space-1); justify-content: flex-end; padding: var(--space-1) var(--space-3); font-size: var(--fs-12); }
  .code :global(.cm-hunk-actions button) { font: inherit; border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); padding: var(--space-1) var(--space-2); cursor: pointer; }
  .code :global(.cm-hunk-actions button:hover) { background: var(--c-surface-sunken); }
  .code :global(.cm-hunk-actions kbd) { margin-inline-start: var(--space-1); font-family: var(--font-mono); color: var(--c-text-muted); }
  .nav-note { position: fixed; transform: translate(var(--space-2), var(--space-2)); z-index: var(--z-overlay); max-width: min(30rem, 90vw); padding: var(--space-2) var(--space-3); background: var(--c-surface); color: var(--c-text); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); box-shadow: var(--shadow-raised); font-size: var(--fs-13); line-height: var(--lh-ui); }
  .ai-float { position: fixed; transform: translateY(-50%); z-index: var(--z-sticky); display: flex; gap: var(--space-1); padding: var(--space-1); background: var(--c-surface); border: var(--border-w) solid var(--c-border); border-radius: var(--radius-md); }
  .ai-float button { font: inherit; font-size: var(--fs-12); padding: var(--space-1) var(--space-2); border: 0; border-radius: var(--radius-sm); background: transparent; color: var(--c-text); cursor: pointer; }
  .ai-float button:hover { background: var(--c-surface-sunken); }
  .code :global(.cm-test-mark) { display: inline-block; width: 100%; text-align: center; cursor: pointer; font-size: var(--fs-12); color: var(--c-text-faint); }
  .code :global(.cm-test-mark.passed) { color: var(--c-success-text); }
  .code :global(.cm-test-mark.failed) { color: var(--c-danger); }
  .code :global(.cm-test-mark.run:hover) { color: var(--c-text); }
  /* the search panel CodeMirror keeps open to paint matches has no size and no border */
  .code :global(.cm-panels) { display: none; }
</style>
