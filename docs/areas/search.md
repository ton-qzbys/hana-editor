# L2 Search and replace

**STUB: written by the lane that builds it** (plan: `docs/plan.md`). The lane replaces this file with what / where / how tested / NOT tried.

## Scope (from the plan)
In-memory file index (Rust `ignore`), Ctrl P fuzzy (< 20 ms on 1,000 files), text search (`grep` crates) with Match case / Whole word / Regex (Alt C/W/R), Replace in file (Ctrl H) and project (Ctrl Shift H) with per-file preview and one undo, symbols, command palette, Shift Shift = search everywhere (title bar search box). Commands: `search_files`, `search_text`, `cancel_search`, `replace_preview`, `replace_apply`, `undo_replace`, `search_symbols`, `list_commands`; event `index_progress`.
