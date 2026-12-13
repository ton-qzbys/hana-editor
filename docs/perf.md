# Speed and memory: what was measured, what was not

Plan budgets (`docs/plan.md`): cold open < 1 s; idle app < 150 MB with no language server; Ctrl P < 20 ms on 1,000 files; project text search < 300 ms on 1,000 files; keystroke to paint < 16 ms; Java helper ready < 20 s on a 1,000-file Gradle project.

## Measured in the cloud (Linux container, release build of the core, files in a temp folder on a fast disk)
Run: `cargo test -p editor-core --release --test perf_report -- --ignored --nocapture` (it prints, it does not guard; the guards are `ctrl_p_on_1000_files_is_under_20_ms` and `text_search_on_1000_files_is_under_300_ms` in `search/tests.rs`, which run in every `cargo test`).

| What | Number | Budget |
|---|---|---|
| `open_folder` on a generated 1,000-file project | 0.1 ms (the index is built in the background) | n/a |
| First Ctrl P (builds nothing more once the index is ready) | 4.9 ms | < 20 ms |
| Later Ctrl P queries | 1.2 to 2.3 ms | < 20 ms |
| Project text search, 1,000 files x 100 lines, match case | 2 to 4 ms | < 300 ms |
| Core memory before opening a project / after open + index + searches | 5.9 MB / 9.9 MB | n/a |
| `--selftest` of the debug shell (reads settings, no window): resident memory at start | about 45 MB | < 150 MB for the whole app |

First-paint script (Playwright test `editor-core.spec.ts`): budget 430 kB since Debug (B5, 2026-12-14: its keys, the `engine.debug.*` words both languages and the contract lines are about 10 kB; the Debug store, toolbar, gutter, panel, console, Breakpoint box and their words load on demand through `lib/debugLite.svelte.ts`); it was 420 kB again on 2026-12-13. The test does not count the browser mock chunk (`mock-*.js`, the real app never loads it) and the palettes of the named editor themes are a lazy part (`editorThemeData.ts`). History: 440 kB after code navigation (B1) and 460 kB for a moment after B2 were both mostly the mock chunk (29 kB) being counted. Report a problem (2026-12-12) came to about 418 kB; the dialog and its outbox load 4 s after the start; the chip, the first-run page, Settings, the AI chat, CodeMirror, the terminal and each language mode load on demand.
