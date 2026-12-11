//! Hana Editor shell: a thin Tauri layer over `editor-core`. One command, `call`, takes the contract's command name and its
//! arguments (camelCase keys, `ui/src/lib/contract.ts` `ARGS`) and hands them to `Core::handle`; events go the other way as
//! Tauri events with the contract's names. `--selftest` reads the settings and prints a JSON line without opening a window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use editor_core::error::EditorError;
use editor_core::handlers::Core;
use editor_core::{selftest, settings};
use serde_json::Value;
use std::sync::Arc;
use tauri::Emitter;

struct State(Arc<Core>);

#[tauri::command]
fn call(state: tauri::State<'_, State>, command: String, args: Option<Value>) -> Result<Value, EditorError> {
    state.0.handle(&command, &args.unwrap_or(Value::Null))
}

fn main() {
    let core = Arc::new(Core::new(settings::data_dir()));
    if std::env::args().any(|a| a == "--selftest") {
        let report = selftest::run(&core);
        println!("{report}");
        std::process::exit(if report["ok"] == true { 0 } else { 1 });
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup({
            let core = core.clone();
            move |app| {
                // events of the core (run output, test results) go to the window under the contract's names
                let handle = app.handle().clone();
                core.set_event_sink(Arc::new(move |name, payload| {
                    let _ = handle.emit(name, payload);
                }));
                Ok(())
            }
        })
        .manage(State(core))
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("Hana Editor could not start");
}
