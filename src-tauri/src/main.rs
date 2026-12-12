//! Hana Editor shell: a thin Tauri layer over `editor-core`. One command, `call`, takes the contract's command name and its
//! arguments (camelCase keys, `ui/src/lib/contract.ts` `ARGS`) and hands them to `Core::handle`; events go the other way as
//! Tauri events with the contract's names. `--selftest` reads the settings and prints a JSON line without opening a window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use editor_core::error::EditorError;
use editor_core::handlers::Core;
use editor_core::{selftest, settings};
use serde_json::Value;
use std::sync::Arc;
use tauri::{Emitter, Manager};

mod mcp_shell;
mod update;

struct State(Arc<Core>);

/// Off the main thread: a command may wait (the AI server switching off waits for open calls).
/// Report a problem (not in the contract list: a plain command of the shell, docs/areas/report-problem.md).
#[tauri::command]
fn report_ready() -> bool {
    !editor_core::report::key().is_empty()
}

#[tauri::command]
async fn report_send(report: String, picture: Option<String>) -> editor_core::report::SendOutcome {
    tauri::async_runtime::spawn_blocking(move || {
        editor_core::report::post(editor_core::report::URL, editor_core::report::key(), &report, picture.as_deref())
    })
    .await
    .unwrap_or_else(|_| editor_core::report::SendOutcome { ok: false, error: Some("network".into()), permanent: false })
}

#[tauri::command]
async fn call(app: tauri::AppHandle, state: tauri::State<'_, State>, command: String, args: Option<Value>) -> Result<Value, EditorError> {
    // the updater is the shell's (the core has no Tauri): `check_update`, `install_update`, `update_last_failure`
    if let Some(answer) = update::handle(&app, &command).await {
        return answer;
    }
    let core = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || core.handle(&command, &args.unwrap_or(Value::Null)))
        .await
        .map_err(|e| EditorError::Internal(e.to_string()))?
}

/// Brings the window forward (a link or a second start).
fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// `hanaeditor://` links: into the core's inbox, window forward, the UI told (`link_open`).
fn receive_links(app: &tauri::AppHandle, urls: &[String]) {
    let core = app.state::<State>().0.clone();
    for u in urls {
        core.receive_link(u);
    }
    show_main(app);
}

/// The system's folder picker (the one place the shell asks for a path itself). `None` = the user cancelled. The UI keeps its path box
/// as a fallback, so a refused or missing dialog never blocks opening a folder.
#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = std::sync::mpsc::channel();
    app.dialog().file().pick_folder(move |p| {
        let _ = tx.send(p.map(|f| f.to_string()));
    });
    tauri::async_runtime::spawn_blocking(move || rx.recv().ok().flatten()).await.ok().flatten()
}

fn main() {
    // `--helpers-manifest` prints every pinned helper archive (for scripts/release.ps1 and the site mirror) and exits: no window, no data folder
    if std::env::args().any(|a| a == "--helpers-manifest") {
        println!("{}", editor_core::lsp::mirror::manifest());
        std::process::exit(0);
    }
    let is_selftest = std::env::args().any(|a| a == "--selftest");
    // `--selftest` never touches the credential store or opens a port
    let core = Arc::new(if is_selftest {
        Core::new(settings::data_dir())
    } else {
        Core::with_key_store(settings::data_dir(), Some(Arc::new(mcp_shell::CredentialKeyStore)))
    });
    if is_selftest {
        let report = selftest::run(&core);
        println!("{report}");
        std::process::exit(if report["ok"] == true { 0 } else { 1 });
    }
    let builder = tauri::Builder::default();
    // Windows: a second start shows the first one's window instead of a second app (the plugin forwards a link to open-url).
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)));
    builder
        .plugin(tauri_plugin_deep_link::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(State(core.clone()))
        .manage(update::Pending::default())
        .setup(move |app| {
            use tauri_plugin_deep_link::DeepLinkExt;
            // events go to the window under the contract's names (`lsp_state`, `ai_chat_chunk`, `link_open`, ...); the AI server starts if it is on
            let handle = app.handle().clone();
            core.set_event_sink(Arc::new(move |name, payload| {
                let _ = handle.emit(name, payload);
            }));
            core.attach();
            // a quiet install that did not take: still the old version -> say so once (the update chip)
            app.state::<update::Pending>()
                .set_failed(editor_core::update_marker::resolve(&update::marker_path(), &app.package_info().version.to_string()));
            if let Some(status) = mcp_shell::status_file(core.clone()) {
                app.manage(status);
            }
            let handle = app.handle().clone();
            app.deep_link().on_open_url(move |ev| {
                let urls: Vec<String> = ev.urls().iter().map(|u| u.to_string()).collect();
                receive_links(&handle, &urls);
            });
            // the link the app was started with (Windows / Linux: the command line; Mac: open-url, above)
            let mut first: Vec<String> =
                app.deep_link().get_current().ok().flatten().unwrap_or_default().iter().map(|u| u.to_string()).collect();
            if first.is_empty() {
                first = std::env::args().skip(1).collect();
            }
            for link in &first {
                core.receive_link(link);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call, pick_folder, report_ready, report_send])
        .build(tauri::generate_context!())
        .expect("Hana Editor could not start")
        .run(|app, event| {
            // a clean quit tells Hana Monitor "closed"
            if let tauri::RunEvent::Exit = event {
                // every terminal shell ends with the app
                app.state::<State>().0.shutdown();
                if let Some(status) = app.try_state::<editor_core::status_file::StatusFile>() {
                    status.closed();
                }
            }
        });
}
