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

## How tested
`cargo test -p editor-core`: path escapes (`..`, absolute, symlink), tree order + `.gitignore` marks (root and nested), create / rename / delete / undo, recent list, Bangkok time, every encoding round trip (UTF-8, CRLF, BOM, UTF-16, Thai and Western old files), big and binary files, the watcher (real files, an ignored folder stays quiet), one end-to-end handler test.

## NOT tried
- Windows: backslash paths, `\\?\` prefix removal, `notify` on NTFS, a file open in another program (save error text), a real 1,000-file folder.
- The watcher on a folder with huge ignored trees was only reasoned (they are skipped), not measured.
- Timing tests for `list_dir` on big folders come with the UI PR.
