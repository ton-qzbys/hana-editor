# L3 Language helpers (LSP)

## What
A generic LSP client in the core (`crates/editor-core/src/lsp/`): `rpc.rs` (Content-Length framing, request/response with timeout, diagnostics store, quiet answers to server requests), `convert.rs` (LSP JSON ⇄ contract types, URIs), `servers.rs` (program lookup, project root, spawn, RAM per process), `mod.rs` (the manager and the command arms). Commands: `lsp_status`, `lsp_start`, `lsp_stop`, `lsp_complete`, `lsp_hover`, `lsp_definition`, `lsp_references`, `lsp_rename`, `lsp_format`, `list_problems`, plus `lsp_sync(path, text)` (the UI pushes unsaved text). Event `lsp_state` goes out through `Core.lsp.set_event_sink` (the shell wires it to Tauri events).

## Rules
- Lines and columns are **0-based**, columns in **UTF-16 units** (same as CodeMirror and LSP).
- One server per (helper, project root); started by the first question about a file of its language, never at app start. Helpers: `java`, `typescript` (ts/tsx/js/jsx), `html`, `css` (css/scss/less).
- Project root = nearest ancestor with a marker (Gradle: the OUTERMOST `settings.gradle(.kts)`, one workspace for a multi-module build; others: `tsconfig.json` / `package.json` / `.git`).
- Idle stop after 10 minutes (`IDLE_STOP`) unless `language_helper_mode` is `always`; `light` never starts the Java helper. A watcher thread starts with the first server.
- A program that is not installed is a state (`missing` + a `words` key in `detail`), not a crash. TypeScript needs Node + `typescript-language-server` (project `node_modules/.bin` or PATH); HTML/CSS need `vscode-langservers-extracted`.
- Answers read the file from disk unless `lsp_sync` pushed newer text; changed text goes to the server as `didChange` with a version.
- The core never writes files for rename/format: it returns `TextEdits` and the UI applies them.

## How tested
`cargo test -p editor-core lsp`: a fake LSP server (in-memory pipes) covers completion/hover/definition/references/rename/format/diagnostics, one server for many questions, unsaved text → `didChange`, missing program → state, light mode, idle stop vs always, URI round trip with Thai + drive letters, root detection. `real_typescript_server_when_installed` runs against a real server and returns silently when none is installed.

## NOT tried
- Real typescript-language-server run on this PC (only if installed in the cloud), HTML/CSS servers, any Windows `.cmd` shim start, RAM per process on Windows (`tasklist` parse), jdtls (next PR), the 10-minute idle stop with a real server.
