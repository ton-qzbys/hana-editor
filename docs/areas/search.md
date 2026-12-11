# L2 Search and replace

What: the part that finds things. Core in `crates/editor-core/src/search.rs` (tests in `search/tests.rs`), commands `search_files`, `search_text`, `cancel_search`, `replace_preview`, `replace_apply`, `undo_replace`, `search_symbols`, `list_commands`, event `index_progress`.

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
