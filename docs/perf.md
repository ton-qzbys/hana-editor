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

First-paint script (Playwright test `editor-core.spec.ts`): budget 440 kB since code navigation (B1: its words and keys, about 430 kB. NOTE the CodeMirror parts of it load with the code area; before it the budget was 420 kB since Report a problem (2026-12-12: its flag, words and Ctrl K row came to about 418 kB; before it was 399 kB under a 400 kB budget; the dialog and its outbox load 4 s after the start; the chip, the first-run page, Settings, the AI chat, CodeMirror, the terminal and each language mode load on demand).
The workbench themes + Explorer (2026-12-13) added about 9 kB (15 workbench palettes, file icons, tree keys, drag and drop): 427 kB measured before merging B1, within the 440 kB budget only barely: the next lane to add to first paint should move something to a lazy part first.

## NOT measured (needs the work PC, and ต้นอ่อน's OK to open windows there)
- Cold open to a drawn window, keystroke to paint, memory of the real WebView2 window with and without a project: none of it can be measured without a window on Windows.
- NTFS and antivirus effects on the index, the watcher and text search; a real project with `node_modules`/`build` folders beside the source.
- Java helper (jdtls) start time on the work PC: in the cloud, first completion took 2.9 s on a plain folder and 5.3 s (about 336 MB) on the Spring sample with warm Gradle caches; a cold Gradle cache and a real microservice were not tried.
- Comparison of RAM against VS Code on the same project (planned, needs ต้นอ่อน's OK).
