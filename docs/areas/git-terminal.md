# L5 Git and terminal

**STUB: written by the lane that builds it** (plan: `docs/plan.md`). The lane replaces this file with what / where / how tested / NOT tried.

## Scope (from the plan)
System `git` (same sign-in as Harness): changed files, diff vs HEAD (removed lines red background, no strikethrough), stage/commit/push/pull, branch switch, blame. Terminal: FIRST a hana-ui PR moving Harness's terminal (UI `TerminalPanel` + Rust pty `hana-term`) and a Harness PR switching to it, then the Editor uses it with the project's JAVA_HOME. Commands: `git_*`, `terminal_*`; event `terminal`.
