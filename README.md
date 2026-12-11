# Hana Editor

A light, fast code editor for Windows (Mac later), part of the Hana apps family: Rust + Tauri 2 + Svelte 5 + hana-ui, CodeMirror 6.
Java (Spring Boot, Gradle), TypeScript / JavaScript, HTML, CSS, `.properties`, `.env`. Works with Hana Harness on the same machine.

Work happens on `release/v0.1.0`; `main` holds stable code only.

## Develop
- Rules and checks: [CLAUDE.md](CLAUDE.md). Plan: [docs/plan.md](docs/plan.md). Per-feature notes: `docs/areas/`.
- Browser mock (no Tauri): `cd ui && npm ci && npm run mock`, then open `http://127.0.0.1:4185/?theme=dark&lang=th`.
- Core: `cargo test -p editor-core`. Shell: `cargo build -p hana-editor && ./target/debug/hana-editor --selftest` (no window).
