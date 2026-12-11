# Contract and browser mock (T0)

## What
Every command, event, error kind and type the lanes L1-L8 need is in the contract now, so the UI lanes and the core lanes run in parallel. 72 commands (`app`, L1-L8), 9 events (`file_changed`, `index_progress`, `lsp_state`, `run_output`, `test_result`, `terminal`, `harness_changes`, `link_open`, `ai_chat_chunk`), 10 error kinds. Until a lane lands its handler the command answers `not_built` with the words key `engine.notBuilt`; only `app_info`, `get_settings` and `save_settings` answer in T0.

## Where
- Rust: `crates/editor-core/src/contract.rs` (lists + types + `lane_of`), `error.rs` (`EditorError`, serde tag `kind`/`detail`), `handlers.rs` (`Core::handle`, the one command table), `settings.rs` (`settings.json`, unknown fields kept, atomic write), `words.rs` (`engine.*` keys + English), `selftest.rs`.
- TypeScript mirror: `ui/src/lib/contract.ts` (lists, `ARGS` = argument names per command, types, `Api` interface, `DEFAULT_SETTINGS`). `ui/src/lib/api.ts` turns every command into an `Api` method through the one Tauri command `call` (`src-tauri/src/main.rs`).
- `docs/contract.md`: one line per command.
- Mock: `ui/src/lib/mock/index.ts` answers the same `Api` from the demo project in `mock/demo.ts` (order-service: Java controller + service + test, `application*.properties`, `build.gradle`, `.env`, a small web folder; git marks M/A on three files; Java 17 chip; Harness running). A command the mock does not know answers `not_built` too.
- A lane adds its commands' real handlers in `handlers.rs` (own module), its mock answers in `mock/`, and changes the area file in the same PR. A new command goes into BOTH contract files + `docs/contract.md` + `ARGS`.

## How tested
- `cargo test -p editor-core` (every command has a lane and none repeats, settings keep unknown fields, handlers, settings round trip, words).
- vitest `contract.test.ts` (command list, event list, settings fields, error kinds, one `ARGS` entry per command, `docs/contract.md` one line per command, integration strings), `i18n.test.ts` (catalog keys and `{names}`, `engine.*` words match `words.rs`, an `error.<kind>` line per kind), `api.test.ts`.

## NOT tried
- The real Tauri `call` path with arguments from a real window (only `--selftest` and the Rust handler tests ran). Events are declared, nothing emits them yet.
- The type shapes are a first cut: a lane may change its own shapes in its own PR (both files).
