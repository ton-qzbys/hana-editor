# Report a problem

What: the flag in the title bar (and a Ctrl K row "Report a problem", no shortcut key) opens hana-ui's report dialog (picture of the app window with hand-drawn cover boxes, text, ticked facts). hana-ui draws it and keeps the outbox (max 10, retry on start + every 10 min); this app gives it the facts and the post. Wire format v1: `plans/report-problem-2026-12-12/build-brief.md`, server `hana-site/report-server`.

Where:
- `crates/editor-core/src/report.rs`: `post()` builds the multipart body by hand and POSTs with ureq 2 (blocking; the shell calls it with `spawn_blocking`; same TLS as the Java helper download). 201 = ok, 400/413 = permanent (not kept), anything else = kept. The key is `option_env!("HANA_REPORT_KEY")` (compiled in, never in the UI bundle); no key = `report_ready` is false and the flag + Ctrl K row are not shown. Never logs text or picture.
- `src-tauri/src/main.rs`: two plain commands `report_ready` and `report_send` (not in the contract list; the UI calls them directly from `lib/reportApp.ts`).
- `ui/src/lib/reportApp.ts` + `reportEditor.svelte.ts`: `makeFacts` (app, version, OS, page, last 5 on-screen errors; all through `scrub`), `makeSend`, `scrub` (user folders, mail, passwords/keys, bearer tokens, long tokens). The page is the page name only (never a project, file or branch name); errors are the uncaught ones of the window. Words `report.*` and `palette.report` in `i18n/{th,en}.ts`.
- `ui/src/App.svelte`: `onreport` on the title bar, `<ReportHost>` (lazy: loaded 4 s after the start or at the first click, to keep the first-paint script budget, `docs/perf.md`); `organisms/SearchEverywhere.svelte`: the Ctrl K row (lists "all" and "commands").
- `scripts/release.ps1`: sets `HANA_REPORT_KEY` from the `editor=<key>` line of `%USERPROFILE%\hana-report-keys.txt` (or `HANA_REPORT_KEYS_FILE`) before `tauri build`; warns when there is none.

Tests: `cargo test -p editor-core report` (fake server on 127.0.0.1: key header, picture part, status mapping), `ui/src/lib/reportApp.test.ts` (scrub, facts, wire JSON), `ui/e2e/report.spec.ts` (browser mock; the POST is answered by a fake endpoint, nothing leaves the machine).

NOT tried: a real POST to the live server from the Windows app, a real build with the key, the window picture on Windows WebView2 and on a Mac (capture is html-to-image of the app's own document), `scripts/release.ps1` key lines, the Tauri shell was type-checked only where the cloud could.

## Review 1 fix (2026-12-13)
The picture in the dialog was a broken image: hana-ui showed it with a `blob:` URL and the CSP is `img-src 'self' data:`. hana-ui 0.1.12 (hana-ui #17) reads it with `FileReader` into a `data:` URL; synced here. Same fix applies to every other app on the shared dialog (they need a hana-ui sync).
