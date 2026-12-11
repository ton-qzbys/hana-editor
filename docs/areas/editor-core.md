# L1 Editor core

## What
Files and the open folder (core, this PR), then the editor UI parts (lazy languages, 15 themes, save, encodings, split; next PRs of lane L1, this file grows with them).

### Core (`crates/editor-core`)
- `project.rs`: `Project` = the open folder (canonical root). **Every path is checked**: `resolve` takes a project-relative path (`/`) or an absolute path inside the project, refuses `..`, other drives and links that lead out of the project (`engine.outsideProject`). `list_dir` is one level, folders first, `.git` never shown, entries matched by `.gitignore` (every `.gitignore` from the root down + `.git/info/exclude`) come back with `ignored: true` (the UI dims them; a `.env` is usually ignored and still opened). `create_entry` / `rename_entry` never overwrite (`engine.alreadyExists`). `delete_entry` moves the entry into `<data>/trash/<id>/` (not the Windows recycle bin, so undo works the same on every drive and platform; entries older than 7 days are purged on the next delete); `undo_delete(token)` puts it back where it was. Recent projects: `<data>/recent.json`, 20 newest first, folders that are gone are dropped, `opened_at` in Bangkok time.
- `textio.rs`: `decode` / `encode`. Encodings UTF-8, UTF-8 BOM, UTF-16 LE/BE (BOM), windows-1252, windows-874 (old Thai files, told apart from Western ones by runs of high bytes). The editor always gets LF text; `line_ending` ("LF" | "CRLF", the majority wins) is put back on save, so saving never restyles a file. A file with NUL bytes is refused (`engine.binaryFile`); 5 MB or more opens `read_only`; over 64 MB is refused. Writes go to a temp file beside it, then rename.
- `watch.rs`: `notify` on every folder that no `.gitignore` leaves out (walk with `ignore`, max 4,000 folders, new folders join), events grouped for 150 ms, sent as `file_changed {path, kind: created|modified|removed|renamed}` through the emitter the shell gives with `Core::set_emitter` (no emitter, no watcher). Starts with `open_folder`, stops with `close_folder` or the next `open_folder`. Our own saves also produce an event; the UI compares text before it reloads.
- `handlers.rs`: the L1 arms; no folder open answers `engine.noProject`. `src-tauri/src/main.rs` turns core events into Tauri events.
- Words: `engine.alreadyExists`, `isFolder`, `fileTooBig`, `binaryFile`, `noRight`, `fileFailed` (both catalogs).
- Shape change: `FileNode.ignored` (bool, both contract files).

### UI (`ui/src`)
- `lib/editorLang.ts`: every CodeMirror language is its own chunk, loaded the first time a file of that kind opens (`loadLanguage`, cached). `CodeEditor.svelte` gives each open file a `Compartment` for its language, so the mode arrives without losing the text, cursor or undo. `EditorPage.svelte` imports `CodeEditor` itself on demand: CodeMirror (~340 kB) is not in the first paint. Main bundle 790 kB → 150 kB; the first paint ships under 400 kB (e2e measures it).
- `lib/editorThemes.ts`: the 15 palettes (12 dark: Hana Dark, One Dark, Dracula, Tokyo Night, Catppuccin Mocha, IntelliJ Darcula, GitHub Dark, Nord, Gruvbox Dark, Rosé Pine, Monokai, Solarized Dark; 3 light: Hana Light, GitHub Light, Solarized Light) + `themeStyle(id)` = inline custom properties on the code host only. Hana Dark / Light have no values and follow `app-tokens.css`. Lane L8's theme grid imports this file (palettes exist once). The setting is `editor_theme`; font size comes from `font_size`.

## How tested
`cargo test -p editor-core`: path escapes (`..`, absolute, symlink), tree order + `.gitignore` marks (root and nested), create / rename / delete / undo, recent list, Bangkok time, every encoding round trip (UTF-8, CRLF, BOM, UTF-16, Thai and Western old files), big and binary files, the watcher (real files, an ignored folder stays quiet), one end-to-end handler test.

UI: vitest `editorThemes.test.ts` (12 + 3, unique ids, same variables, contrast: text 4.5:1 and every syntax colour 3:1 on each palette's background); e2e `editor-core.spec.ts` (first-paint script < 400 kB and no CodeMirror before a file opens, Java mode arrives lazily and colours the text, a theme colours only the code area, four themes' backgrounds).

## NOT tried
- Windows: backslash paths, `\\?\` prefix removal, `notify` on NTFS, a file open in another program (save error text), a real 1,000-file folder.
- The watcher on a folder with huge ignored trees was only reasoned (they are skipped), not measured.
- Timing tests for `list_dir` on big folders; save / save all, encoding + line-ending picker, reload on `file_changed`, tree rename / delete menu, recent-projects screen, split view and tab menu come in the next L1 PRs.
- A real WebView2 / WebKit render of the themes (only Chromium on the mock).
