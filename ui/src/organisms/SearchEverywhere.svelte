<script lang="ts">
  import CommandPalette, { type PaletteItem } from "../hana-ui/organisms/CommandPalette.svelte";
  import Button from "../hana-ui/atoms/Button.svelte";
  import { app, type PaletteMode } from "../lib/state.svelte";
  import { t, type MsgKey } from "../lib/i18n";
  import { baseName } from "../lib/files";
  import { errorKind } from "../lib/api";
  import { folderOf, highlightParts, trimHit } from "../lib/searchLogic";
  import { runCommand, keyLabel, KEYMAP_ID } from "../lib/commands";
  import { keymap } from "../lib/keymap/keymap.svelte";
  import { reportRow, isReportRow } from "../hana-ui/lib/reportRow";
  import { reportOn } from "../lib/reportEditor.svelte";

  /** Search everywhere (Shift Shift, the title bar box) with the same box for Ctrl P (files), Ctrl T (classes and methods),
   *  Ctrl Shift P (commands). Files and symbols answer at once; text in the project follows after a short pause in typing.
   *  A pick opens the file at its line; "beside" is for the split view of lane L1. */
  let query = $state("");
  const mode = $derived<PaletteMode>(app.palette ?? "all");
  // a leading ">" turns any tab into the command list (the habit from VS Code)
  const asCommands = $derived(mode === "commands" || query.startsWith(">"));
  const text = $derived(query.startsWith(">") ? query.slice(1).trim() : query.trim());
  let rows = $state<PaletteItem[]>([]);
  let failed = $state("");
  let seq = 0;

  const TABS: { id: PaletteMode; word: MsgKey; cmd: string }[] = [
    { id: "all", word: "search.all", cmd: "search.everywhere" },
    { id: "files", word: "search.files", cmd: "file.quickOpen" },
    { id: "text", word: "search.text", cmd: "search.inFiles" },
    { id: "symbols", word: "search.symbols", cmd: "go.symbol" },
    { id: "commands", word: "search.commands", cmd: "palette.commands" },
  ];

  function fileRow(path: string, matched: number[]): PaletteItem {
    const name = baseName(path);
    const dir = folderOf(path);
    return { id: `f:${path}`, label: name, detail: dir, icon: "file", group: t("search.group.files"), parts: highlightParts(name, matched, path.length - name.length) };
  }

  $effect(() => {
    const q = text, m = mode, cmds = asCommands;
    const mine = ++seq;
    failed = "";
    void (async () => {
      try {
        const out: PaletteItem[] = [];
        const want = (k: PaletteMode) => !cmds && (m === "all" || m === k);
        if (cmds) {
          const list = await app.api.listCommands();
          for (const c of list) {
            const label = t(c.label as MsgKey);
            if (!q || label.toLowerCase().includes(q.toLowerCase())) out.push({ id: `c:${c.id}`, label, icon: "arrow-right", group: t("search.group.commands"), hint: keyLabel(KEYMAP_ID[c.id] ? keymap.keyOf(KEYMAP_ID[c.id]) : c.keys[0] ?? "") || undefined });
          }
        } else {
          const [files, syms] = await Promise.all([
            want("files") ? app.api.searchFiles(q, m === "files" ? 50 : 6) : Promise.resolve([]),
            want("symbols") && (q || m === "symbols") ? app.api.searchSymbols(q, m === "symbols" ? 50 : 5) : Promise.resolve([]),
          ]);
          for (const f of files) out.push(fileRow(f.path, f.matched));
          for (const s of syms) out.push({ id: `s:${s.path}:${s.line}:${s.name}`, label: s.name, detail: `${baseName(s.path)}:${s.line}`, hint: s.kind, icon: "braces", group: t("search.group.symbols") });
        }
        // Report a problem: one row in the "all" and "commands" lists (no shortcut key)
        if (reportOn.on && (m === "all" || cmds)) { const label = t("palette.report"); if (!q || label.toLowerCase().includes(q.toLowerCase())) out.push({ ...reportRow(), label, group: t("search.group.commands") }); }
        if (mine !== seq) return;
        rows = out;
        if (!cmds && want("text") && q.length >= (m === "text" ? 1 : 2)) {
          await new Promise((r) => setTimeout(r, 150));
          if (mine !== seq) return;
          const hits = await app.api.searchText({ search_id: `p${mine}`, query: q, match_case: false, whole_word: false, regex: false, include: null, exclude: null, limit: m === "text" ? 100 : 6 });
          if (mine !== seq) return;
          rows = [...out, ...hits.map((h): PaletteItem => { const tr = trimHit(h); return { id: `t:${h.path}:${h.line}:${h.col}`, label: tr.text, detail: `${h.path}:${h.line}`, icon: "search", group: t("search.group.text") }; })];
        }
      } catch (e) {
        if (mine !== seq) return;
        const err = errorKind(e);
        if (err.kind === "cancelled") return;
        rows = []; failed = err.detail ?? err.kind;
      }
    })();
  });

  function onpick(r: PaletteItem) {
    if (isReportRow(r)) { reportOn.open(); return; }
    const [kind, a, b, c] = r.id.split(":");
    if (kind === "f") void app.openFile(r.id.slice(2));
    else if (kind === "s") void app.openAt(a, Number(b));
    else if (kind === "t") void app.openAt(a, Number(b), Number(c));
    else if (kind === "c") runCommand(r.id.slice(2));
  }
  const foot = $derived(t("search.foot") + (keymap.keyOf("search.everywhere") ? " · " + t("search.footKey", { key: keyLabel(keymap.keyOf("search.everywhere")) }) : ""));
  const empty = $derived(failed ? (failed.startsWith("engine.") ? t(failed as MsgKey) : t("search.failed")) : !app.project ? t("search.noProject") : t("search.empty", { q: text }));
</script>

<CommandPalette bind:query {rows} {onpick} onclose={() => (app.palette = null)} label={t("search.tip")} placeholder={t("search.hint")} foot={foot} {empty}>
  {#snippet filters()}
    {#each TABS as tab (tab.id)}
      <Button size="sm" variant="ghost" pressed={mode === tab.id && !(asCommands && tab.id !== "commands")} testid="search-tab-{tab.id}" onclick={() => (app.palette = tab.id)}>{t(tab.word)}{keymap.keyOf(tab.cmd) ? ` · ${keyLabel(keymap.keyOf(tab.cmd))}` : ""}</Button>
    {/each}
  {/snippet}
</CommandPalette>
