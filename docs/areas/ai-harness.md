# L6 AI and Harness link

**STUB: written by the lane that builds it** (plan: `docs/plan.md`). The lane replaces this file with what / where / how tested / NOT tried.

## Scope (from the plan)
Side chat with session chips and context chips, AI ghost text (Tab accepts, Esc dismisses, off per language), selection float (Ctrl L / send / drag handle), `hanaeditor://` receiver, Harness edits live (a thread's worktree changes as hunks; accept = mark seen, reject = revert that hunk in the thread's worktree; merge stays in Harness), run/test failure to `create_task`. Needs lane H's apps API contract. Commands: `harness_status`, `ai_chat_send`, `ai_chat_cancel`, `ai_complete`, `hand_off_to_harness`, `harness_changes`, `decide_hunk`, `take_open_links`; events `harness_changes`, `link_open`, `ai_chat_chunk`. The right panel in `RightPanel.svelte` is its placeholder.
