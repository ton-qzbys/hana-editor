# L3 Language helpers (LSP)

**STUB: written by the lane that builds it** (plan: `docs/plan.md`). The lane replaces this file with what / where / how tested / NOT tried.

## Scope (from the plan)
Rust LSP client over stdio; Eclipse JDT LS downloaded on first Java file (Lombok agent, Gradle import, `annotationProcessor`), typescript-language-server, HTML/CSS servers; start on demand, stop after 10 idle minutes, settings `language_helper_mode` on_open / always / light; completion, hover, definition, usages, rename, diagnostics + Problems tab, format; Spring `.properties` completion. Commands: `lsp_status`, `lsp_start`, `lsp_stop`, `lsp_complete`, `lsp_hover`, `lsp_definition`, `lsp_references`, `lsp_rename`, `lsp_format`, `list_problems`; event `lsp_state`. The Problems tab body in `BottomPanel.svelte` is its placeholder.
