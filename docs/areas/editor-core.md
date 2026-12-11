# L1 Editor core

**STUB: written by the lane that builds it** (plan: `docs/plan.md`). The lane replaces this file with what / where / how tested / NOT tried.

## Scope (from the plan)
Open folder (tree with `notify` watcher, .gitignore aware), tabs, split, CodeMirror modes (Java, TS/TSX, JS/JSX, HTML, CSS, JSON, YAML, `.properties`, `.env`, Markdown), 15 themes (12 dark + 3 light, Hana Dark default, colours only the code area), brackets/auto-close/indent, encodings + line endings, big files (5 MB or more read-only plain view), undo history per tab, save all, recent projects. Commands: `open_folder`, `close_folder`, `recent_projects`, `forget_recent`, `list_dir`, `read_file`, `save_file`, `create_entry`, `rename_entry`, `delete_entry`, `undo_delete`; event `file_changed`. Scaffold already has: the tree from `list_dir`, tabs, one CodeMirror view per file with the languages loaded eagerly (lazy loading is L1's job).
