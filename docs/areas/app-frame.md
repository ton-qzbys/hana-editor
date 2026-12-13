# App frame (T0)

## What
The window of Hana Editor on hana-ui: custom title bar (logo tile with the Editor mark, sidebar fold, project name as crumb), the activity rail (Files, Search, Git, Run; AI panel and Settings at the bottom), the hana-ui `Sidebar` (fold with Ctrl B, drag edge) holding the file tree, the main column (open-file tabs, file breadcrumb, CodeMirror area, optional bottom panel), the optional right panel, and the status bar (branch, Java chip, Hana Harness dot, AI completion, line/column, encoding, line ending, zoom chip). Settings is a page with a list of sections; General is real (language, theme, text size, version, data folder), the other nine arrive with their lanes. Dark is the default theme, Thai the first-start language.

## Where
- `ui/src/App.svelte` (frame + app-wide keys: Ctrl B, Ctrl J bottom panel, Ctrl , Settings, Ctrl W close tab, zoom keys), `ui/src/pages/{EditorPage,SettingsPage}.svelte`, `ui/src/organisms/{ActivityRail,SideView,FileTree,EditorTabs,CodeEditor,BottomPanel,RightPanel}.svelte`, `ui/src/atoms/EditorMark.svelte`.
- State: `ui/src/lib/state.svelte.ts` (api, settings, project, tree, open files, active file, panels). Language modes: `lib/editorLang.ts` (Java, TS/TSX, JS/JSX, HTML, CSS, JSON, YAML, Markdown, `.properties` + `.env`, Gradle as Groovy). Code colours: `lib/editorTheme.ts` reads `--c-syn-*` from `app-tokens.css` (Hana Dark / Hana Light follow the app theme).
- Each open file keeps its own CodeMirror state (undo history, cursor) while another tab is in front.
- Look = the proposal pictures (`hana-editor/proposal/` in the project files), dark first.

## How tested
- `ui/e2e/frame.spec.ts` on the browser mock (`npm run mock` = vite build + preview on 4185): frame, tree, Java file, unsaved dot, panels, Settings language switch, axe (contrast and CodeMirror's own scroller excluded, with the reason in the spec), window never scrolls. Screenshots (dark, 1280) go to `ui/e2e/screens/` (gitignored); they are not baselines yet.
- `cargo build -p hana-editor && ./target/debug/hana-editor --selftest` (no window).

## NOT tried
- A real window on Windows or the Mac; WebView2 typing latency; the real window state plugin.
- No command palette, search box in the title bar, split view, themes, keymaps, completion or ghost text yet (lanes L1, L2, L3, L6, L8). The title bar has no search box until L2.
- 1024 px width not drawn or checked; the main bundle is ~790 kB (all CodeMirror languages): lane L1 loads languages on demand.

## UX review before 0.1.3 (2026-12-14)
- Opening the right panel (AI chat) in a window where sidebar + chat would leave the code under 440 px folds the sidebar (`App.svelte`, Ctrl B brings it back). The Harness bar stays one line (message cut with an ellipsis, full text in the tooltip; the buttons wrap under it only when the code column is very narrow).
- Git graph: the message column is what the list is for. The hash column, then the author column, hide by container width (60rem / 45rem); the detail pane is at most 36% of the graph width; branch chips are capped at 8em.
- An untitled chat session is called "ยังไม่ตั้งชื่อ" / "Untitled chat" so it no longer reads like the "+ แชทใหม่" button beside it.
- Git graph toolbar is one row at every width (graph container query): wide = words; under 60rem Rebase, Stash and Cherry-pick move into a "More" menu; under 45rem the buttons are icons only (words stay for screen readers, the tooltip has the full name). The status-bar blame line shrinks first and ends in an ellipsis, its whole text is in the tooltip. The right tab is "งานจาก Harness".
