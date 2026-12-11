# L3 Language helpers (LSP)

## What
A generic LSP client in the core (`crates/editor-core/src/lsp/`): `rpc.rs` (Content-Length framing, request/response with timeout, diagnostics store, quiet answers to server requests), `convert.rs` (LSP JSON ⇄ contract types, URIs), `servers.rs` (program lookup, project root, spawn, RAM per process), `mod.rs` (the manager and the command arms). Commands: `lsp_status`, `lsp_start`, `lsp_stop`, `lsp_complete`, `lsp_hover`, `lsp_definition`, `lsp_references`, `lsp_rename`, `lsp_format`, `list_problems`, plus `lsp_sync(path, text)` (the UI pushes unsaved text). Event `lsp_state` goes out through `Core.lsp.set_event_sink` (the shell wires it to Tauri events).

## Java helper (`lsp/java.rs`, `lsp/spring.rs`)
- Eclipse JDT LS is downloaded on the FIRST Java question (background thread, ~50 MB). **Pinned**, never "latest": milestone **1.64.0** (`JDTLS_URL` / `JDTLS_SHA256` in `java.rs`, the hash from the `.sha256` file beside it on download.eclipse.org; update both, the Settings line and this file together). The download is checked against the hash: a wrong hash deletes the file and the state is `failed` + `engine.lsp.hashMismatch` into `<data>/jdtls/`. While it runs the state is `starting` with detail `engine.lsp.downloading:<percent>` (key + percent: the UI splits at `:`); the question itself answers `engine.lsp.downloading`. A blocked or offline network ends as `failed` + `engine.lsp.downloadFailed`; **`lsp_install(language "java", archive)`** ("choose a zip") installs from a `.tar.gz` or `.zip` the owner downloaded; a wrong file is `engine.lsp.badArchive`; a file whose hash is not the pinned one is refused with `engine.lsp.hashDiffers` (the UI warns) and installs only when the call repeats with `acceptDifferent`.
- It runs with a Java ≥ 17: the project's Java (L4's saved choice in `java-projects.json`, else what the Gradle files ask for) when new enough, else the lowest installed 17+; none → `engine.lsp.javaTooOld`. Gradle itself imports with the project's Java (`java.import.gradle.java.home`).
- Lombok: when a `build.gradle(.kts)` (root or one level down) names it, the newest `lombok-*.jar` of the Gradle cache goes in as `-javaagent`; jdtls gets `lombokSupport` on, Gradle import on (annotationProcessor + generated sources come from that import). Settings: `-Xmx1g`, serial GC, one workspace folder per project under `<data>/jdtls-workspaces/`.
- While jdtls says `language/status Starting` (importing) the state is `starting`, then `ready`.
- Spring `.properties` (`application*`, `bootstrap*`) never starts a server: completion + hover come from `spring-configuration-metadata.json` of the project's build output and the newest `spring-boot*` jars of the Gradle cache (`spring.rs`, one index per project per process). Keys (prefix, then contains), values (boolean, `hints`, default).

## Rules
- Lines and columns are **0-based**, columns in **UTF-16 units** (same as CodeMirror and LSP).
- One server per (helper, project root); started by the first question about a file of its language, never at app start. Helpers: `java`, `typescript` (ts/tsx/js/jsx), `html`, `css` (css/scss/less).
- Project root = nearest ancestor with a marker (Gradle: the OUTERMOST `settings.gradle(.kts)`, one workspace for a multi-module build; others: `tsconfig.json` / `package.json` / `.git`).
- Idle stop after 10 minutes (`IDLE_STOP`) unless `language_helper_mode` is `always`; `light` never starts the Java helper. A watcher thread starts with the first server.
- A program that is not installed is a state (`missing` + a `words` key in `detail`), not a crash. TypeScript needs Node + `typescript-language-server` (project `node_modules/.bin` or PATH); HTML/CSS need `vscode-langservers-extracted`.
- Answers read the file from disk unless `lsp_sync` pushed newer text; changed text goes to the server as `didChange` with a version.
- The core never writes files for rename/format: it returns `TextEdits` and the UI applies them.

## How tested
`cargo test -p editor-core lsp`: a fake LSP server (in-memory pipes) covers completion/hover/definition/references/rename/format/diagnostics, one server for many questions, unsaved text → `didChange`, missing program → state, light mode, idle stop vs always, URI round trip with Thai + drive letters, root detection. jdtls: download progress + blocked network + "choose a zip" (local HTTP server, fake archives), launch line (Lombok, workspace, config), Lombok lookup, Spring index from a fake Gradle cache jar. `real_typescript_server_when_installed` runs against a real server and returns silently when none is installed.

## NOT tried
- Real typescript-language-server run on this PC (only if installed in the cloud), HTML/CSS servers, any Windows `.cmd` shim start, RAM per process on Windows (`tasklist` parse), the real jdtls (one `#[ignore]` test: `real_jdtls_gives_completion_in_a_gradle_project`, env vars in its comment), the real 60 MB download, Gradle import with annotationProcessor on a real Spring project, Java helper ready < 20 s, the 10-minute idle stop with a real server.
