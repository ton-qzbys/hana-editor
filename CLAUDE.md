# Rules for working in this repo

Hana Editor: a light, fast code editor for ต้นอ่อน's Windows work PC that replaces VS Code for daily work (Java Spring Boot + Gradle microservices, TypeScript/React/Next, HTML, CSS, `.env`, Spring `.properties`). Plan: `docs/plan.md`, decisions: `docs/decisions.md`. Same conventions as hana-base, hana-lens and hana-monitor. Each feature's notes (what, where, how tested, NOT tried) are in `docs/areas/`: read the file of every area you touch and update it in the same PR; a new area = a new file + ONE line in the index below.

- Language: Thai in chat with ต้นอ่อน, English in code, commits and PRs.
- Never commit to `main`: branch, PR into `release/v0.1.0`, checks green (run locally while the GitHub Actions budget is out), review of touched parts, then merge (hana-dev-workflow). No release, upload, version bump or tag without ต้นอ่อน's typed OK.
- Never commit secrets. The MCP key (`hek_`) lives only in the OS credential store; `settings.json` never holds a key. The Editor keeps no AI key: AI goes through Hana Harness (decision fork B).
- **Idle is the product**: speed budgets in `docs/plan.md` (cold open < 1 s, idle < 150 MB with no language server, Ctrl P < 20 ms on 1,000 files, text search < 300 ms, keystroke to paint < 16 ms). A language server starts only when a file of its language opens and stops after 10 idle minutes; a feature that is off does no work.
- **Never touch files outside the open folder** (and the data folder): every path a command gets is checked against the project root (`engine.outsideProject`).
- **Shared UI is hana-ui**: `ui/src/hana-ui/` is an exact copy of one hana-ui commit (`ui/hana-ui.lock`: version + full commit; `hanaUiLock.test.ts` fails on any edit). No git tags. Change hana-ui, merge, then `node scripts/hana-ui-sync.mjs release/v0.1.0` (newest commit) or `<commit>` (or `--from ../hana-ui`). The Editor's own sizes and colours go in `ui/src/app-tokens.css`.
- **UI**: atomic design (tokens → atoms → molecules → organisms → pages). All colour, size, spacing and font values come from tokens; `npm run lint:css` fails on raw hex, rgb(), px spacing and raw font sizes. Type scale 12/13/14/16/20/24, Thai line-height ≥ 1.6, fonts bundled. Dark is the default theme. Full names in UI text (no shorthand). Greyed buttons say why. Popups close on Esc + outside click (`hana-ui/lib/dismiss.ts`). Own controls only (no `<select>`, native tick box or `title=`; `noNative.test.ts`). Editor themes colour only the code area; the app frame keeps Hana's tokens. A look change starts with a dark mock for ต้นอ่อน.
- **Language**: every user-visible string lives in `ui/src/i18n/{th,en}.ts` (a vitest checks the keys and `{names}` match); words the core says itself live in `crates/editor-core/src/words.rs` (`engine.*` keys, also in both catalogs with the same English, a vitest checks). Errors and events carry a key, never a sentence. Tech terms (Java, Gradle, Git, Spring Boot, JDK, Lombok) stay English in Thai text. English counts use `{n} {n#file|files}`.
- **Contract**: `crates/editor-core/src/contract.rs` (+ `error.rs`) and `ui/src/lib/contract.ts` mirror each other (a vitest checks commands, events, settings fields, error kinds, one argument list per command); `docs/contract.md` has one line per command. Change all in the same PR. A command whose lane has not landed answers `not_built` (`handlers.rs`); the browser mock answers it the same way.
- **Core**: no Tauri dependency in `editor-core` (the MCP server uses it too). `crates/hana-term` (the terminal engine) is vendored from hana-ui like `ui/src/hana-ui`: never edit it here (`scripts/hana-term-lock.test.mjs`); update with `node scripts/hana-ui-sync.mjs <commit> --term crates`. The shell has one Tauri command, `call`, that hands a contract command and its camelCase arguments to `Core::handle`.
- **Integration with the other Hana apps** (MCP 47645 `hek_`, `editor.json`, `hanaeditor://open?v=1`, hand-off v1 `kind: editor`, Harness apps API 47655 `hhk_`): the source of truth is hana-ui `docs/integration.md`; this repo's side is in [docs/areas/integration.md](docs/areas/integration.md).
- Times shown to ต้นอ่อน are Bangkok time (UTC+7).
- Windows: never open windows or popups on ต้นอ่อน's screen when testing; use `--selftest`. Data folder `%APPDATA%\Hana Editor`; installer NSIS per user. Mac later, like the other apps.
- Downloads: same site as hana-harness (`?app=editor`). Uploading needs ต้นอ่อน's explicit OK each time.

## Checks before a PR
`cargo fmt --all --check && cargo clippy -p editor-core -p hana-editor --all-targets -- -D warnings && cargo test -p editor-core -p hana-editor` · `cargo build -p hana-editor && ./target/debug/hana-editor --selftest` · `cd ui && npm run check && npm run lint:css && npm test && npm run build && npm run e2e`
In the cloud: `apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev`, `mkdir -p ui/dist && touch ui/dist/index.html` before `cargo build`, and `PW_CHROMIUM=/opt/pw-browsers/chromium npm run e2e`. A look change updates the screenshots in the same PR (e2e screenshots: dark 1280).

## Areas
- [App frame](docs/areas/app-frame.md): title bar, activity rail, sidebar tree, tabs, CodeMirror area, bottom + right panels, status bar, Settings frame, th/en, dark default
- [Contract and browser mock](docs/areas/contract.md): commands/events per lane, `docs/contract.md`, `ui/src/lib/mock/` demo project (order-service), generated lists
- [Integration with the Hana apps](docs/areas/integration.md): ports, keys, status file, link, hand-off, Harness apps API (Editor's side)
- [L1 Editor core](docs/areas/editor-core.md): STUB: folder tree + watcher, tabs/split, languages, 15 themes, encodings, big files
- [L2 Search and replace](docs/areas/search.md): file index, Ctrl P fuzzy, text search with toggles, replace with preview + undo, light symbols, palette commands
- [L3 Language helpers](docs/areas/language-helpers.md): LSP client + manager (`lsp/`), TypeScript/HTML/CSS servers, idle stop, jdtls download + launch, Spring `.properties` completion, fake-server tests; Problems UI follows
- [L4 Java, Gradle, Run, Test](docs/areas/java-run-test.md): JDK discovery, one Java chip + card, services + profiles + Run, tests (JUnit XML, Test tab, gutter): built; real Gradle run not tried
- [L5 Git and terminal](docs/areas/git-terminal.md): system git (status, diff, stage, commit, push, pull, branches, blame, log), Git view, diff tab, gutter marks, shared hana-ui terminal
- [L6 AI and Harness link](docs/areas/ai-harness.md): apps-API client, side chat, ghost text, hand-off, Harness edits live, `hanaeditor://` receiver
- [L7 MCP and status file](docs/areas/mcp-status.md): HTTP MCP 47645 `hek_`, 9 tools, `publish_state`, `editor.json`, Monitor + Harness presets
- [L8 First run, settings, keymaps](docs/areas/first-run-settings.md): onboarding, read-only VS Code import, keymap (VS Code / IntelliJ / own keys, `keymap.on`), theme grid, Settings pages, empty states
- [T9 Release and update](docs/areas/release-update.md): STUB: `release.ps1`, updater, site page, NEXT.md, perf + UX play
