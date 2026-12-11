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

struct State(Arc<Core>);

/// Off the main thread: a command may wait (the AI server switching off waits for open calls).
#[tauri::command]
async fn call(state: tauri::State<'_, State>, command: String, args: Option<Value>) -> Result<Value, EditorError> {
    let core = state.0.clone();
    tauri::async_runtime::spawn_blocking(move || core.handle(&command, &args.unwrap_or(Value::Null)))
        .await
        .map_err(|e| EditorError::Internal(e.to_string()))?
}

fn main() {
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
    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(State(core.clone()))
        .setup(move |app| {
            // events go to the window under the contract's names (`lsp_state`, `link_open`, ...); the AI server starts if it is on
            let handle = app.handle().clone();
            core.set_event_sink(Arc::new(move |name, payload| {
                let _ = handle.emit(name, payload);
            }));
            core.attach();
            if let Some(status) = mcp_shell::status_file(core.clone()) {
                app.manage(status);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call])
        .build(tauri::generate_context!())
        .expect("Hana Editor could not start")
        .run(|app, event| {
            // a clean quit tells Hana Monitor "closed"
            if let tauri::RunEvent::Exit = event {
                if let Some(status) = app.try_state::<editor_core::status_file::StatusFile>() {
                    status.closed();
                }
            }
        });
}
