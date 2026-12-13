# Workbench theme and Explorer (review 1, lane B2)

## What
- **Workbench theme.** `ui/src/lib/editorThemes.ts`: each of the 13 named themes has `bench` (`--wb-*`), hand-set for One Dark, Dracula, IntelliJ Darcula and GitHub Dark, otherwise mixed from the palette (`workbench()`). `workbenchStyle(id)` is an inline style on `.frame` in `App.svelte` (also `color-scheme` and the `--c-syn-*` colours the file icons borrow). `app-tokens.css` defines the Hana defaults and `.wb-themed`, which maps hana-ui's `--c-*` tokens to `--wb-*` inside two boxes only: `.shell` (rail, sidebar, tabs, main, panels) and `.statuswrap`. The title bar and everything that opens over the window stay on Hana tokens. Hana Dark / Hana Light: no `.wb-themed`, looks as before.
- **Explorer** (`organisms/FileTree.svelte`, `atoms/FileIcon.svelte`, `lib/fileIcons.ts`): own icon set (a coloured tile with a two-character mark per kind: Java, TS, TSX, JS, JSX, JSON, YAML, Markdown, Gradle, properties, .env, Docker, XML, SQL, HTML, CSS, SVG, image; a check on test files), open/closed folder icons coloured by role (source, test, resources, build output dimmed). Name colour + letter from Git (M changed, U new, A added, D deleted, R renamed; folders above get a dot), red error count from `lsp.problems` per file and per folder, indent guides, compact single-child folders (`java/com/acme/order`; opening a folder opens through single-child folders), keys: arrows, Home/End, Enter, F2, Delete, Ctrl C/X/V, type-to-find; drag a row onto a folder moves it, the notice line offers Undo.
- **Core**: new command `copy_entry(from, to)` (`project.rs`, never overwrites, `engine.copyIntoItself`), mirrored in both contract files, mock and `docs/contract.md`.

## Review follow-up (planner, same day)
- Names are never cut at the default width: sidebar default 340 px (`--w-side-editor`, `SIDEBAR_W`), indent 12 px per level; right marks are one small group (error count + Git letter; the dot only shows on a folder without a letter). A narrower sidebar (dragged by the user) may cut names; hovering a cut name shows the whole path (our tooltip, only when cut).
- Status bar shows the branch icon + name, no word "สาขา" (th) / "Branch" (en).
- Palettes of the 13 named themes are a lazy part (`editorThemeData.ts`, `loadThemes()` from `App.svelte` when the saved theme needs them; `themeReady.n` makes views draw again). Hana Dark / Hana Light need none. The mock is its own chunk (`vite.config.ts`) and the first-paint test does not count it (the real app never loads it). Budget is back to 420 kB.
- Selection test (lane F) now runs for all 13 named themes, light ones included.

## How tested
- vitest `editorThemes.test.ts` (workbench set for every named theme, text 4.5:1 / muted 3:1 on every surface, selected row, error colour), `fileIcons.test.ts`. Rust: `copy_entry` tests in `project.rs`.
- e2e `workbench.spec.ts`: sidebar colour per theme (One Dark, Dracula, Hana Dark unchanged), icons, compact folder, Git letter, guides, keys, drag-and-drop move + Undo, screenshots (dark 1280) of Hana Dark, One Dark, Dracula in `e2e/screens/`.

## NOT tried
- A real window on Windows (WebView2 drag and drop of rows, key handling in the tree); a real project's error counts (needs a running language helper); 1024 px width.
- Light themes only checked by contrast numbers, not by eye. Status bar items from hana-ui read `--c-*` so they follow; dialogs and popups were not checked on a themed workbench by eye.
- Selection colours per theme with the `dark` flag belong to lane F's fix (not in this branch yet): re-check when it lands.
