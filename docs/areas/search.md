# L2 Search and replace

What: the part that finds things. Two parts: the core (PR 1) and the screens (PR 2, below).

Core in `crates/editor-core/src/search.rs` (tests in `search/tests.rs`), commands `search_files`, `search_text`, `cancel_search`, `replace_preview`, `replace_apply`, `undo_replace`, `search_symbols`, `list_commands`, event `index_progress`.

## How it works
- **File index**: built on the first search from the open folder with the `ignore` crate: `.gitignore` is honoured even without a `.git` folder, dot files such as `.env` are shown, `.git`, `node_modules` and `.hana-worktrees` (Harness worktrees) are never entered. Kept in memory; dropped by `Core::set_root` (L1's `open_folder` / `close_folder` call it) and `Core::files_changed` (L1's watcher calls it on create / delete / rename); a safety rebuild after 10 s. All paths are relative to the folder with `/`.
- **Ctrl P** (`search_files`): subsequence match with a small scoring DP (run of letters, word start, camel hump, file name over folder, exact file name, shorter path); returns the matched character positions for the highlight.
- **Text search** (`search_text`): `grep-regex` + `grep-searcher` over the index files on up to 8 threads; Match case / Whole word / Regex; `include` / `exclude` comma globs (`*.java`, `src/**`, `web/`); files over 5 MB and binary files are skipped; one hit per matching line, `col` is 1-based in UTF-16 units (what CodeMirror counts); default limit 1,000 hits. A bad expression answers `bad_pattern` before any file is read. `cancel_search(searchId)` stops it (`cancelled`). `index_progress` is emitted at start, every 200 files, and at the end.
- **Replace**: one regex source (`build_pattern`) for search and replace so they never disagree. `replace_preview` lists every changed line (before / after) per file and writes nothing. `replace_apply` works line by line (line endings kept; an expression cannot cross lines), only on the files in `paths` (all matching files when absent), only on UTF-8 text; each file is written through a temp file + rename; if one file fails, the ones already written are put back. Regex mode expands `$1` / `${1}`; plain mode takes the replacement literally. One `UndoToken` undoes the whole project replace; a file changed after the replace is left alone and the call answers `file` + `engine.replaceFileChanged`. The undo store is in memory (gone when the app quits).
- **Symbols** (`search_symbols`): light outline without a language server (regex, comments skipped): Java class / interface / enum / record / method, TypeScript / JavaScript class / interface / enum / type / function / exported arrow functions. Fuzzy by name. When L3's language server is ready it can answer instead; this is the fallback and the light-mode answer.
- **Commands** (`list_commands`): ids + default VS Code keys; `label` is the catalog key `command.<id>`. L8's keymaps replace the keys.
- Never touches a path outside the folder (`inside()` refuses `..` and absolute paths); the commands answer `engine.noProject` before a folder is open.

## Tested
`cargo test -p editor-core`: gitignore / skip rules, fuzzy ranking, Ctrl P on 1,000 files (budget 20 ms; 100 ms allowed in a debug build), text search toggles + Thai columns + include / exclude + limit + binary + cancel, text search on 1,000 files × 100 lines (budget 300 ms; 1,500 ms in a debug build), replace preview / groups / CRLF / chosen paths / undo / undo after a later edit, symbols, path guard, core handler round trip.

## NOT tried
- Windows (path separators are turned into `/`; long paths, locked files and antivirus on a rename are untried); a real Spring project with thousands of files (timing is measured on a synthetic 1,000-file folder in a debug build).
- Replace on a file that is also open and changed in the editor: the UI part (next PR in this lane) leaves such files out of the replace and says why.
- Non-UTF-8 files are skipped by replace (L1 owns encodings).
- Symbols: methods in TypeScript classes, Java constructors and annotation-heavy signatures spanning lines are not in the light outline.

## Screens (UI, `ui/src/organisms/`)
- **Keys** go through L8's keymap (`lib/keymap/commands.ts`, handlers registered with `keymap.on` in `App.svelte`): `search.everywhere` (Shift Shift is IntelliJ's preset only), `file.quickOpen`, `go.symbol` (new, Ctrl T), `palette.commands`, `search.inFiles`, `replace.inFiles`, `editor.find`, `replace.inFile`. Ctrl K (the hint hana-ui's title box shows) also opens the box. The palette and its tab chips show the key now in use (`keyLabel`), including the person's own keys.
- **Search everywhere** (`SearchEverywhere.svelte`, on hana-ui's `CommandPalette`): the title bar box and Ctrl K open the "all" tab; Ctrl P = files, Ctrl T = classes and methods, Ctrl Shift P = commands (a leading `>` turns any tab into commands). Files and symbols answer at once, text in the project follows after 150 ms; the matched letters are highlighted. `lib/commands.ts` is what each command id does (the core owns ids and default keys, `command.<id>` catalog keys are the labels).
- **Search view** (`SearchView.svelte`, Ctrl Shift F; state in `lib/search.svelte.ts`): Match case / Whole word / Regular expression (Alt C / W / R, also inside the find bar), include / leave-out globs, results by file, a click opens the file at the line (`app.openAt`). Ctrl Shift H opens the replace row; **Review before replacing** opens `ReplaceReview.svelte` (every change, red before / green after, no strikethrough, per-file tick, a file with unsaved typing is left out and says why); Replace writes, one **Undo** puts the whole replace back; open files that were not edited by hand are read again (`app.reloadFiles`).
- **Find bar in the file** (`FindBar.svelte`, Ctrl F find, Ctrl H find + replace): our own bar over CodeMirror's `SearchQuery` (CodeMirror keeps the query and paints matches in a panel that has no size; its own panel and key map are off). Enter / Shift Enter next / previous, Replace, Replace all, Esc closes.
- Browser mock: `ui/src/lib/mock/search.ts` answers the same commands over the demo project (simpler fuzzy scorer, same toggles and replace rules; replace changes the mock's files, so Undo works).

## Tested (UI)
`npm test` (`searchLogic.test.ts`, catalogs, contract mirror), `e2e/search.spec.ts` (Ctrl P, Shift Shift, title box, Ctrl T, Ctrl Shift P, Search view with toggles and a bad expression, project replace + Undo, unsaved file left out, find bar replace all, English words, axe on the box and the view); screenshots `e2e/screens/l2-*.png` (dark 1280).

## NOT tried (UI)
- Windows / real WebView2: Ctrl P / Ctrl T / Ctrl H are taken by the page in Chromium tests; a real webview and a Thai keyboard layout are untried (hana-ui `matches` falls back to the physical key). Shift Shift is read by the keymap on key up (L8).
- The real core behind the screens (the mock answers in the browser tests; the Tauri build compiles but is not driven).
- Multi-line regex (the replace works line by line, so a pattern with `\n` never matches); split view "open beside" (L1).
- hana-ui's `CommandPalette` puts its "nothing found" line inside the listbox; axe flags that (`aria-required-children`). To fix in hana-ui, not here (the copy is exact).
- Text size / page zoom at 130% and the 1024 px layout were not looked at.

## Search view redesign (review 1, lane B4)
- `SearchView.svelte`: Match case / Whole word / Regular expression are labelled pills ("Aa ตัวพิมพ์", "ab ทั้งคำ", ".* Regex"): on = filled accent, off = outline, `aria-pressed`, the tooltip names the full option and says "เปิดอยู่" / "ปิดอยู่ กดเพื่อเปิด" (Alt C / W / R as before). A one-line summary under the pills says how it searches ("ไม่สนตัวพิมพ์เล็กใหญ่ · ตรงส่วนหนึ่งของคำก็ได้ · ทั้งโปรเจกต์"). The replace row is folded under a "แทนที่" chevron. Results: the match is marked (`hitParts` in `searchLogic.ts`: typed length, or the regex match at that column); the list never scrolls sideways (`overflow-x: hidden`, `min-width: 0` all the way down, long names and folders end with an ellipsis).
- Tested: `e2e/search.spec.ts` (pill colour changes, summary words, marked match, no sideways scroll at the narrowest side width). NOT tried: a real project with thousands of hits, Windows.

## Review 1 fix (2026-12-13)
The Search results list scrolled sideways and paths started mid-word: the view and its group were flex children with no `min-width: 0`, so a long path widened the column, and the sidebar scrolled. Now every level has `min-width: 0`, the list has `overflow-x: hidden`, the file name and the folder shrink with an ellipsis on the right. Test: `e2e/search.spec.ts` "fit the narrowest sidebar" (sidebar 200 px; fails on the old CSS).
