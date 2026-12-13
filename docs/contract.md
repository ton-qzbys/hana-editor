# Commands and events

One line per command, grouped by lane (the contract vitest checks that every command of `contract.rs` is listed). Shapes are in `crates/editor-core/src/contract.rs`; the TypeScript mirror is `ui/src/lib/contract.ts`. Until a lane lands its handler, the command answers `not_built`.

## app
- `app_info()` → `AppInfo`: Name, version, data folder.
- `get_settings()` → `Settings`: The saved settings (defaults when no file).
- `save_settings(settings)` → `Settings`: Replace the settings; unknown fields are kept.

## L1
- `open_folder(path)` → `ProjectInfo`: Open a folder as the project (adds it to recent); builds the tree root and starts the watcher.
- `close_folder()` → `void`: Close the project and stop its watcher.
- `recent_projects()` → `RecentProject[]`: Recent folders, newest first.
- `forget_recent(path)` → `void`: Remove one folder from the recent list.
- `list_dir(path)` → `FileNode[]`: One level of the tree, .gitignore aware, folders first.
- `read_file(path)` → `FileContent`: Text with encoding and line ending; 5 MB or more comes back read-only.
- `save_file(path, text, encoding, line_ending)` → `void`: Write a file in its own encoding and line ending.
- `create_entry(path, is_dir)` → `void`: New file or folder.
- `rename_entry(from, to)` → `void`: Rename or move inside the project.
- `copy_entry(from, to)` → `void`: Copy a file or folder inside the project; never overwrites.
- `delete_entry(path)` → `UndoToken`: Move to the recycle bin; the token undoes it.
- `undo_delete(token)` → `void`: Bring a deleted entry back.

## L2
- `search_files(query, limit)` → `FileHit[]`: Fuzzy file names from the in-memory index (Ctrl P); paths are relative to the open folder, `matched` = character positions to highlight.
- `search_text(request)` → `TextHit[]`: Text in project with Match case / Whole word / Regex, `include` / `exclude` comma globs; one hit per matching line, `col` 1-based in UTF-16 units; a bad expression answers `bad_pattern`; streams `index_progress`.
- `cancel_search(searchId)` → `void`: Stop a running text search.
- `replace_preview(request)` → `ReplacePreview`: Every change per file, before anything is written.
- `replace_apply(request)` → `UndoToken`: Write the replacements (line by line, line endings kept, `paths` = the files the person kept ticked); one token undoes the whole project replace; all or nothing.
- `undo_replace(token)` → `void`: Undo a project replace; a file changed since is left alone and the call answers `file` with `engine.replaceFileChanged`.
- `search_symbols(query, limit)` → `SymbolHit[]`: Class and method names (language helper, or the light index).
- `list_commands()` → `CommandInfo[]`: Every command for the palette (Ctrl Shift P); `label` is the catalog key `command.<id>`, `keys` the default VS Code combos (hana-ui notation).

## L3
- `lsp_install(language, archive, acceptDifferent)` → `void`: "Choose a zip": install the Java helper (Eclipse JDT LS, `.tar.gz` or `.zip`) from a file the user downloaded, when the download is blocked. A file whose SHA-256 is not the pinned one answers `language_helper` / `engine.lsp.hashDiffers` until `acceptDifferent` is true.
- `lsp_status()` → `LspServerState[]`: Each language helper: running or not, RAM, idle time.
- `lsp_start(language)` → `void`: Start a language helper now.
- `lsp_stop(language)` → `void`: Stop one (frees its RAM).
- `lsp_complete(path, line, col)` → `CompletionItem[]`: Completion list with kind, type and doc line.
- `lsp_hover(path, line, col)` → `HoverInfo | null`: Hover text.
- `lsp_definition(path, line, col)` → `Location[]`: Go to definition (F12).
- `lsp_references(path, line, col)` → `Location[]`: Find usages.
- `lsp_rename(path, line, col, newName)` → `TextEdits`: Rename symbol across files.
- `lsp_format(path)` → `TextEdits`: Format the file.
- `lsp_sync(path, text)` → `void`: Tell the helper the current (unsaved) text of an open file; later answers use it. Lines and columns in L3 commands are 0-based, columns in UTF-16 units.
- `lsp_symbols(path)` → `DocSymbol[]`: The symbols of a file in reading order with depth, name place and whole range (breadcrumbs, sticky headers, code lens).
- `lsp_implementation(path, line, col)` → `Location[]`: Go to implementation (interface method → the classes that implement it).
- `lsp_code_actions(path, line, col, endLine, endCol, only?)` → `CodeAction[]`: Quick fixes at a place (import, create method…); `only` = an action kind such as `source.organizeImports` (the save step); only actions that carry an edit; the UI applies `edits`.
- `lsp_hierarchy(path, line, col, direction)` → `HierarchyItem[]`: One level of calls (`incoming` / `outgoing`) or types (`supertypes` / `subtypes`); ask again at an item's place for the next level.
- `list_problems()` → `Problem[]`: Diagnostics of every open file (Problems tab).

## L4
- `java_overview()` → `JavaOverview`: JDKs found, the project's Java, helper/Run/Gradle/terminal agreement, outside terminal check.
- `set_project_java(jdkPath)` → `JavaOverview`: Choose the one Java for this project.
- `list_services()` → `Service[]`: Spring Boot services found from Gradle and opened folders, with profiles.
- `run_service(serviceId, profiles)` → `RunInfo`: gradlew bootRun with the chosen profiles; streams `run_output`.
- `stop_service(runId)` → `void`: Stop a run.
- `run_log(runId, from)` → `RunLogChunk`: Log lines from an offset, with levels.
- `run_tests(request)` → `TestRunInfo`: gradlew test --tests; streams `test_result`.
- `test_results(runId)` → `TestResult[]`: Results read from the JUnit XML.
- `rerun_failed(runId)` → `TestRunInfo`: Run only the tests that failed.

## L5
- `git_status()` → `GitStatus`: Branch, ahead/behind and changed files.
- `git_diff(path, staged)` → `FileDiff`: Diff against HEAD (or the index).
- `git_stage(paths)` → `void`: Stage files.
- `git_unstage(paths)` → `void`: Unstage files.
- `git_commit(message)` → `void`: Commit the staged files.
- `git_push()` → `void`: Push with the machine's own git sign-in.
- `git_pull()` → `void`: Pull.
- `git_branches()` → `BranchInfo[]`: Local and remote branches.
- `git_switch(branch)` → `void`: Switch branch.
- `git_blame(path, line)` → `BlameLine`: Who changed this line.
- `git_log(limit)` → `CommitInfo[]`: Recent commits.
- `git_graph(limit, filter)` → `GraphPage`: Commits of all branches (or `filter.branch`), newest first, with parents + branch/tag labels; filter by author and message text.
- `git_commit_files(id)` → `CommitFile[]`: The files a commit changed (against its first parent), with +/- counts.
- `git_commit_diff(id, path)` → `FileDiff`: One file of a commit.
- `git_action(action, args)` → `GitActionResult`: Fetch, pull (merge/rebase/fast-forward), push, branch create/rename/delete, merge, rebase, cherry-pick, revert, stash, reset, tag, resolve side, undo; stops on conflicts without an error.
- `git_stashes()` → `StashInfo[]`: The stash list.
- `git_merge_preview(source, target)` → `MergePreview`: Commits, files and predicted conflicts of a merge, without touching anything.
- `git_conflicts()` → `ConflictState`: The merge/rebase/cherry-pick/revert in progress and its conflicted files.
- `git_conflict_file(path)` → `ConflictFile`: A conflicted file split into same / conflict blocks.
- `git_resolve(path, text)` → `void`: Write the chosen result and mark the file resolved.
- `git_history(path, startLine, endLine, limit)` → `GraphCommit[]`: History of a file, or of a line range.
- `terminal_profiles()` → `TerminalProfile[]`: The shells this computer has (a missing one is greyed with its reason).
- `terminal_prestart(cwd, cols, rows)` → `void`: Start the next shell in the background so the panel opens at once.
- `terminal_open(profile, cwd, cols, rows)` → `TerminalInfo`: A shell in the project folder with the project's JAVA_HOME; then `terminal_attach`.
- `terminal_attach(terminalId)` → `TerminalAttach`: What the shell printed so far; from now on it streams `terminal`.
- `terminal_write(terminalId, data)` → `void`: Keys to the shell.
- `terminal_resize(terminalId, cols, rows)` → `void`: Resize the pty.
- `terminal_close(terminalId)` → `void`: Close the shell.

## L6
- `harness_status()` → `HarnessStatus`: Is Hana Harness running with our key (`reason` = words key why not), its version, and `models` (the models it offers for a chat).
- `harness_pair_request(user)` → `HarnessPairing`: Pairing v1: ask Hana Harness for its key; the user clicks Allow in Harness; the key goes to the credential store. `user: false` asks only once per run; `true` (the button "ขออีกครั้ง") always asks. Event `harness_pair`.
- `harness_pair_cancel()` → `HarnessPairing`: Stop waiting (a late answer is dropped).
- `harness_pair_state()` → `HarnessPairing`: `idle | waiting | allowed | denied | expired | unreachable | no_harness`.
- `harness_set_key(key)` → `HarnessStatus`: Save the pasted `hhk_` key in the credential store (never in settings), then check it.
- `harness_forget_key()` → `void`: Remove the saved Harness key.
- `open_in_harness(link)` → `void`: Let the system open a `hanaharness://open?v=1...` link (nothing else is accepted).
- `harness_threads(path)` → `HarnessThread[]`: Harness threads whose project folder or worktree holds the path (`threads_for_folder`).
- `ai_chat_send(request)` → `void`: Send a chat turn through Harness (`ai_chat`); `request.model` (one of `HarnessStatus.models`, or null = Harness's main-chat model) is sent as the chat's model; the answer arrives as `ai_chat_chunk` events.
- `ai_chat_cancel(sessionId)` → `void`: Stop a chat answer.
- `ai_complete(request)` → `AiCompletion | null`: Ghost text for the cursor (`ai_complete`), cancellable.
- `hand_off_to_harness(request)` → `HandOffResult`: Editor hand-off v1 to Harness (`create_task`).
- `harness_changes(threadId)` → `HarnessChanges`: A thread's worktree path, files and hunks.
- `decide_hunk(threadId, hunkId, accept)` → `void`: Accept = mark seen; reject = revert that hunk in the thread's worktree.
- `take_open_links()` → `OpenLink[]`: Links received while the app was starting (`hanaeditor://`).

## L7
- `mcp_status()` → `McpStatus`: Switch, port, address, whether it listens.
- `mcp_set_enabled(enabled)` → `McpStatus`: Switch the local MCP server.
- `mcp_new_key()` → `string`: A new `hek_` key, shown once.
- `mcp_read_log(days)` → `McpLogLine[]`: The newest 50 reads, Bangkok time.
- `publish_state(state)` → `void`: The window tells the core what it shows (project, tabs, unsaved, latest run ids, terminal tail) for `editor_state` and `editor.json`.

## L8
- `import_vscode(what)` → `ImportResult`: Read (never write) the VS Code user folder: settings, own keys that map to our commands, recent folders, theme match, extension count; `found: false` when VS Code is not there.
- `list_themes()` → `ThemeInfo[]`: Editor themes (12 dark, 3 light).
- `check_update()` → `UpdateInfo`: Look at the download site once (answered by the shell, `src-tauri/src/update.rs`; the core says `not_built`).
- `install_update()` → `void`: Download, check the signature, install quietly and restart (shell; progress as `update_progress`).
- `update_last_failure()` → `string | null`: The version whose quiet install did not take, once (shell).

## B5
- `debug_start(request)` → `DebugState`: Start a debug session: `kind` "service" (Gradle `bootRun` of `service_id` with the JDWP agent), "test" (Gradle test, `filter` = class or method), "attach_java" (a JVM listening on `port`), "node" (project-relative `script`) or "attach_node" (`--inspect` on `port`). Answers at once with `starting`; progress and the stop arrive as `debug_state` events. One session at a time (`engine.debug.alreadyRunning`).
- `debug_control(action)` → `DebugState`: `continue`, `next` (step over), `step_in`, `step_out`, `pause`, `stop`, `restart`. Stepping while the program runs answers `engine.debug.notPaused`.
- `debug_state()` → `DebugState`: The current state (status, stop reason, stack frames, scopes of the selected frame).
- `debug_set_breakpoints(path, breakpoints)` → `DebugBreakpoint[]`: Replace the breakpoints of one file (1-based lines, optional `condition` / `log_message` = logpoint). Kept per folder on disk; a live session gets them at once and says which could not be placed (`verified` false + `message`).
- `debug_breakpoints()` → `DebugFileBreakpoints[]`: Every breakpoint of the open folder.
- `debug_variables(reference)` → `DebugVariable[]`: The children of a scope or a value with `reference` > 0.
- `debug_select_frame(frameId)` → `DebugState`: Show another frame of the stopped stack (its scopes replace the old ones).
- `debug_evaluate(expression, context)` → `DebugEvaluation`: Evaluate in the selected frame (`watch` | `hover` | `repl`); an expression that does not compile comes back with `error`, not as a failure.
## B6
- `list_endpoints()` → `Endpoint[]`: Spring endpoints read from the source of every service (method, path with the class path joined, file, line, handler), no Java helper needed.
- `http_files()` → `HttpFile[]`: `.http` / `.rest` files of the folder with their requests.
- `http_send(request)` → `HttpResponse`: send one request of a file or a draft; `{{variables}}` come from the file, then the chosen service profile; a missing variable answers `engine.httpVars:<names>`.
- `gradle_tasks(serviceId, refresh)` → `GradleTask[]`: tasks of a service from Gradle, cached until a build file changes.
- `run_gradle_task(serviceId, task)` → `RunInfo`: run one task; the output streams as `run_output` of a run named `task:<service>:<task>`.

## Events
- `file_changed`: A file or folder changed on disk (watcher).
- `index_progress`: File index or text search progress.
- `lsp_state`: A language helper started, stopped or failed.
- `run_output`: New log lines of a run.
- `test_result`: A test finished.
- `terminal`: A `TerminalEvent` (`output` base64 bytes, `exit`, `command` start/end marks) of one terminal.
- `harness_changes`: Hana Harness changed files in a worktree that belongs to this project.
- `link_open`: A `hanaeditor://` link was opened.
- `ai_chat_chunk`: A piece of a chat answer from Hana Harness.
- `update_progress`: Bytes downloaded of the update (`downloaded`, `total`).
- `debug_state`: `DebugState` on every change of a debug session (start, stop at a breakpoint, step, end).
- `debug_output`: `DebugOutput` a line for the Debug console (the program's own output and the adapter's messages).

## Error kinds
`not_built`, `not_found`, `file`, `settings`, `language_helper`, `java`, `git`, `harness`, `bad_pattern`, `cancelled`, `internal` (`error.rs`).
