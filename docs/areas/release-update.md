# T9 Release and update

Copied from Hana Base's flow (`hana-base` `scripts/release.ps1`, `release-lib.mjs`, `update_marker.rs`), with `base` → `editor`.

## Release (`scripts/release.ps1 -Version x.y.z [-DryRun]`, Windows, run on Queenziiez)
- Gates, in order: clean tree on `release/v0.1.0` (or `HANA_RELEASE_BRANCH`); the version in `Cargo.toml` (`workspace.package.version`, what the app shows), `src-tauri/tauri.conf.json` and `ui/package.json` all equal `-Version` (`release-lib.mjs versions`); `release-notes/NEXT.md` has bullet lines, no PR numbers at the end of a line and an `approved: YYYY-MM-DD` line (added only after ต้นอ่อน said OK; a dry run skips this one); `editor/builds.json` on the site has no same or newer Windows build; `cargo test -p editor-core` + UI tests; `tauri build` (NSIS, per user, `createUpdaterArtifacts`); `hana-editor.exe --selftest` must say `ok: true` and the same version as `-Version`.
- **Dry run needs no key**: it skips the version-on-site check and the key, builds with `bundle.createUpdaterArtifacts=false` (unsigned installer), runs the selftest and uploads nothing.
- Signing: the shared updater key of Monitor, Lens, Base and Draw (key id FAABEC1DE790C084), read from Windows Credential Manager `hana-apps-updater` / `private-key` + `password`. The public key is in `tauri.conf.json` `plugins.updater.pubkey` (private half never in this repo).
- Upload: `editor/files/<v>/HanaEditor-<v>-setup.exe` (+ `.sig`), feeds `editor/builds.json` (download page, 5 versions kept) and `editor/latest.json` + `editor/latest-windows-x86_64.json` (updater), merged by `release-lib.mjs` (`node --test scripts/*.test.mjs` checks it). Uploading needs ต้นอ่อน's explicit OK each time; the version stays `0.1.0` until they say otherwise.
- **Helper mirror** (`Sync-Helpers` in `release.ps1`): the app asks its own `--helpers-manifest` for the 46 pinned helper archives (jdtls, Temurin JRE, Node, npm tarballs). For each one (Windows + platform-independent; `-HelpersAllPlatforms` adds Linux/Mac) it does a HEAD on `<site>/editor/helpers-<file>` (flat names, one folder deep). Missing ones are downloaded from the original host, the pinned hash is checked (SHA-256 or sha512 SRI), then uploaded with the same atomic `RemotePut`. A hash mismatch or a failed download stops with the host named and uploads nothing. Dry run only lists what it would upload. The real upload runs before the installer upload, so it needs the same typed OK. Run it once per new pin; later releases find everything present. Details and sizes: language-helpers.md.
- Download page: hana-site `site/editor/` (`?app=editor`), see the hana-site repo.

## In-app update
- Shell: `src-tauri/src/update.rs`. The core has no Tauri, so the shell's `call` answers `check_update` → `UpdateInfo {available, version, notes}`, `install_update` (`update_progress` events, quiet NSIS install, restart) and `update_last_failure` before the core is asked (the core answers `not_built` for them). Endpoints `editor/latest-{{target}}-{{arch}}.json`, then `editor/latest.json` (`tauri.conf.json`).
- A quiet install that did not take: `editor_core::update_marker` writes a marker (`update-installing.json` in the data folder) before installing; at the next start a still-old version = failed, said once (`update_last_failure`).
- UI: `lib/update.svelte.ts` (one quiet check, offline leaves no chip); `organisms/UpdateChip.svelte` is loaded 3 s after the first paint (keeps the first-paint script under 400 kB and the start quiet) and shows a status-bar chip only for an offer, an install running or a failed install; it opens Settings › General at `organisms/UpdateCard.svelte` (version, Check, notes, Install and restart, progress). Install is always a button press. Mock: `?update=offer|failed`.
- `hanaeditor://` is registered by the deep-link plugin config (`tauri.conf.json` `plugins.deep-link`); a second start forwards its link to the running window (`tauri-plugin-single-instance` with `deep-link`, Windows).

## Tested
- `node --test scripts/*.test.mjs` (feeds, notes gate, version rules), `cargo test -p editor-core` (`update_marker`), vitest `update.test.ts`, Playwright `e2e/update.spec.ts` (mock: no chip when current, offer → card → install progress, failed install), `cargo clippy` of the shell, `--selftest`.

## NOT tried
- `release.ps1` itself and its helper-mirror step (no PowerShell in the cloud: not even parsed; dry-run it on Queenziiez first), a real signed build, a real upload, a real update from the site (the site has no `editor/` feed until the first upload), the quiet installer and restart on Windows, the failed-install marker on a real machine, the `hanaeditor://` registration by the installer and the second-start forwarding on Windows.

## App icon
- `assets/icon.svg` is the source (owner's pick A, 2026-12-12: code brackets + sakura). `src-tauri/icons/` is made from it with `npx tauri icon <1024 png> -o src-tauri/icons` (delete the android/ios folders it adds). The NSIS installer uses `icons/icon.ico` (`installerIcon`); the in-app mark `ui/src/atoms/EditorMark.svelte` draws the same shape at 32. The site copy is `site/assets/editor-icon.png` in hana-site (256 px).
