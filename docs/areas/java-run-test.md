# L4 Java, Gradle, Run, Test

## What
- **One Java per project** (done): `crates/editor-core/src/jdk.rs` finds JDKs (JAVA_HOME, PATH, `~/.jdks`, `~/.gradle/jdks`, `~/.sdkman`, scoop, Program Files vendor folders, `/usr/lib/jvm`, macOS JVM folder) by reading each folder's `release` file; reads what the Gradle build asks for (`JavaLanguageVersion.of(n)`, `jvmToolchain(n)`, `sourceCompatibility`); picks the project's Java (the user's own choice, else the same major, else the next one up) and checks `java -version` on PATH for the "terminal outside the app" row.
- State and the two Java commands are in `l4.rs` (`L4`: project root, event sink, choices saved as `java-projects.json` in the data folder). `Core::set_project_root` must be called by lane L1's `open_folder`; `Core::set_event_sink` by the shell.
- UI: status bar chip (`status-java`, dot green when every place agrees, amber when not) opens `JavaCard.svelte` (screen 3): the four places that use a Java, the outside-terminal warning with "open the terminal in the app", the Javas found, and "change the project's Java". State: `ui/src/lib/java.svelte.ts`.

- **Services and Run** (done): `services.rs` finds Spring Boot services (modules of `settings.gradle`, else the root, else boot folders one level down), `server.port`, profiles (`application-<p>.properties|yml` + `.env.<p>`) and the env a run gets from `.env` + `.env.<profile>`. `run.rs` starts one process per run (`gradlew :module:bootRun --console=plain`, in the Gradle root, wrapper or `gradle` from PATH, project JAVA_HOME + PATH, `SPRING_PROFILES_ACTIVE`), keeps the log (levels error/warn/info/debug, colour codes removed, 20,000 lines max, `run_log` offsets), reads the port from "started on port N", stops the whole process tree (`taskkill /T /F` on Windows, process group on Unix) and emits `run_output` (bursts, final event with `exited`). The chosen profiles are remembered per service in `run-choices.json`. Running the same service twice answers `engine.alreadyRunning`; a Gradle wish with no matching JDK answers `engine.javaMissing`.
- UI: sidebar Run view = `ServiceList` (dot, name, port, profile popover with checkboxes, Run/Stop), bottom Run tab = `RunLog` (header, coloured lines, Stop/Run), status bar chip per running service (`name :port`). State `ui/src/lib/run.svelte.ts`.

## Where
`crates/editor-core/src/{jdk,l4,services,run}.rs`, `ui/src/organisms/JavaCard.svelte`, `ui/src/lib/{java,run}.svelte.ts`, `ui/src/organisms/{ServiceList,RunLog}.svelte`, mock in `ui/src/lib/mock/index.ts`.

## How tested
Rust unit tests: services/profiles/ports/env on fake projects, log levels and ports, and (Unix) a fake `gradlew` script run end to end: lines, profiles env, JAVA_HOME, port, stop, exit event. Java: unit tests with fake JDK folders (discovery without duplicates, every Gradle wish style, overview and mismatch, choice remembered per project). Playwright on the mock (Run: list, profile pick, run, log, status chip, stop; screenshot `4-run-1280-dark.png`). Java: chip, card, outside warning, change Java, Esc closes (screenshot `e2e/screens/3-java-card-1280-dark.png`).

## NOT tried
A real Gradle/Spring Boot run (the ignored real-run test with a sample project comes with the tests PR), Windows process-tree kill and `gradlew.bat`, `Core::set_project_root` is called by L1 (until then the real app answers `engine.noProject` for services), the shell event sink (compiled only where the Tauri libraries exist), ports in `.yml` with profiles.
Windows (Program Files vendor folders, scoop, `java.exe`), a real Gradle toolchain download, a JDK without a `release` file (skipped), the in-app terminal's JAVA_HOME (lane L5 reads `L4::project_java`).

## Still to come in this lane
Tests (`gradlew test --tests`, JUnit XML, gutter icons, Test tab, rerun failed).
