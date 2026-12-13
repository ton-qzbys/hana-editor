# Hana Editor: decisions (copy of the planning file; the repo copy is the one to edit now)

- 2026-12-12 01:47 Bangkok, ต้นอ่อน: scope v1 OK (see memory hana-editor-app.md).
- 2026-12-12 02:33 Bangkok, ต้นอ่อน "โอเค" (cmsg_01TXah8YxzNBXNw9Wjhy55uWQdRq8uSAeNVxrfYE2ztuGL) = every ⭐ in plans/hana-editor-proposal.md plus the answers to their picture comments:
  - A. Java helper starts when a Java file opens, stops after 10 idle minutes; "always" and "light mode" stay as settings.
  - B. AI comes through Hana Harness (Editor keeps no key); "own settings" not built in v1.
  - C. Harness edits reviewed live in the editor per hunk.
  - Search: Match case / Whole word / Regex toggles; Replace in file + in project with preview, one undo.
  - Run: profile picker per service from application-*.properties, several at once, remembered.
  - Tests: gutter run icons, Test tab tree, expected vs actual, rerun failed, send to Harness.
  - Annotation processing: Lombok agent + Gradle annotationProcessor read by the Java helper; one quiet fix line when missing.
  - Diff: removed lines red background, no strikethrough.
  - Terminal: Harness's terminal moves into hana-ui and is shared by Harness and Editor.
  - Everything listed under "Decided from taste" in the proposal.
- No ⭐ overridden, so nothing for the taste profile.

## 2026-12-13: a theme drives the workbench (owner review 1, fork F1)
Replaces "editor themes colour only the code area". A theme now also sets `--wb-*` tokens (rail, sidebar, tab bar, active tab, editor, panel, status bar, border, accent, text levels, hover, selected row, active line, selection, focus, scrollbar, error). Title bar, dialogs, buttons and popups keep Hana tokens. Hana Dark / Hana Light set nothing: `--wb-*` default to Hana's tokens in `app-tokens.css`, so they look as before. Reason: the owner found the frame "too flat" next to the themed code. Contrast of every theme's workbench is a unit test.
