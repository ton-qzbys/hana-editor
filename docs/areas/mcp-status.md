# L7 MCP and status file

**STUB: written by the lane that builds it** (plan: `docs/plan.md`). The lane replaces this file with what / where / how tested / NOT tried.

## Scope (from the plan)
HTTP MCP 47645 `hek_` (key in the credential store), read tools first: `editor_state`, `editor_problems`, `editor_open`, `editor_reveal`, `editor_run_log`, `editor_test_results`, `editor_terminal_tail`; action tools (`editor_run`, `editor_test`) behind `mcp_allow_actions`; the card "AI ผ่าน MCP"; `editor.json` writer; Monitor card + Harness `LOCAL_APPS` preset (small PRs in those repos). Commands: `mcp_status`, `mcp_set_enabled`, `mcp_new_key`, `mcp_read_log`.
