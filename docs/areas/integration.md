# Integration with the Hana apps: Editor's side (T0)

## What
The source of truth is hana-ui `docs/integration.md` (merged in hana-ui #10): Hana Editor takes **MCP 47645, key prefix `hek_`, Harness id `hana_editor`**, the status file `%LOCALAPPDATA%\Hana\status\editor.json` (`counts: { openFiles, unsaved, languageServers }` + `mcp.port` while it listens), the link `hanaeditor://open?v=1&path=&line=&col=` (bare = bring the window forward; the path must be inside a folder the Editor already knows), and **hand-off v1 `kind: editor`** (header `=== Hana Editor hand-off v1 ===`, project name, relative file, lines, branch, Java, link, text, optional problems). The Editor keeps no AI key: it calls the **Harness apps API** (127.0.0.1:47655, `Authorization: Bearer hhk_...`, key pasted once like the other apps): `ai_chat`, `ai_complete`, `create_task`, `threads_for_folder`, `thread_changes` and a change stream. That API is lane H in the hana-harness repo (its own contract file `plans/hana-editor/apps-api-contract.md`).

## Where
L6 core is built (`harness.rs`, `links.rs`, `handoff.rs`, see [ai-harness.md](ai-harness.md)): client of the apps API, receiver of `hanaeditor://`, hand-off builder. Not built yet: L7 (MCP server, `editor.json` writer, "AI ผ่าน MCP" card with the same words as Lens/Base/Draw). The contract commands are `harness_status`, `ai_chat_send`, `ai_complete`, `hand_off_to_harness`, `harness_changes`, `decide_hunk`, `take_open_links`, `mcp_*`.

## How tested
Only the strings: `contract.test.ts` checks this file names 47645, `hek_` and `hanaeditor://open?v=1`.

## NOT tried
Everything on a real machine: ports on a locked-down work PC, deep-link registration, Harness side.
