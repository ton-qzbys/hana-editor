# L4 Java, Gradle, Run, Test

## What
- **One Java per project** (done): `crates/editor-core/src/jdk.rs` finds JDKs (JAVA_HOME, PATH, `~/.jdks`, `~/.gradle/jdks`, `~/.sdkman`, scoop, Program Files vendor folders, `/usr/lib/jvm`, macOS JVM folder) by reading each folder's `release` file; reads what the Gradle build asks for (`JavaLanguageVersion.of(n)`, `jvmToolchain(n)`, `sourceCompatibility`); picks the project's Java (the user's own choice, else the same major, else the next one up) and checks `java -version` on PATH for the "terminal outside the app" row.
- State and the two Java commands are in `l4.rs` (`L4`: project root, event sink, choices saved as `java-projects.json` in the data folder). `Core::set_project_root` must be called by lane L1's `open_folder`; `Core::set_event_sink` by the shell.
- UI: status bar chip (`status-java`, dot green when every place agrees, amber when not) opens `JavaCard.svelte` (screen 3): the four places that use a Java, the outside-terminal warning with "open the terminal in the app", the Javas found, and "change the project's Java". State: `ui/src/lib/java.svelte.ts`.

## Where
`crates/editor-core/src/{jdk,l4}.rs`, `ui/src/organisms/JavaCard.svelte`, `ui/src/lib/java.svelte.ts`, mock in `ui/src/lib/mock/index.ts`.

## How tested
Rust unit tests with fake JDK folders (discovery without duplicates, every Gradle wish style, overview and mismatch, choice remembered per project). Playwright on the mock: chip, card, outside warning, change Java, Esc closes (screenshot `e2e/screens/3-java-card-1280-dark.png`).

## NOT tried
Windows (Program Files vendor folders, scoop, `java.exe`), a real Gradle toolchain download, a JDK without a `release` file (skipped), the in-app terminal's JAVA_HOME (lane L5 reads `L4::project_java`).

## Still to come in this lane
Services + profiles + Run, tests (see the plan); this file grows with each PR.
