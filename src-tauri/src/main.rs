//! Hana Editor shell: a thin Tauri layer over `editor-core`. One command, `call`, takes the contract's command name and its
//! arguments (camelCase keys, `ui/src/lib/contract.ts` `ARGS`) and hands them to `Core::handle`; events go the other way as
//! Tauri events with the contract's names. `--selftest` reads the settings and prints a JSON line without opening a window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use editor_core::error::EditorError;
use editor_core::handlers::Core;
use editor_core::{selftest, settings};
use serde_json::Value;
use std::sync::Arc;
use tauri::{Emitter, RunEvent};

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
    let for_exit = core.clone();
    let for_events = core.clone();
    tauri::Builder::default()
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .manage(State(core))
        .invoke_handler(tauri::generate_handler![call])
        .setup(move |app| {
            // events the core produces (the terminal's output) go to the window under the contract's names
            let handle = app.handle().clone();
            for_events.set_event_sink(Arc::new(move |name, payload| {
                let _ = handle.emit(name, payload);
            }));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Hana Editor could not start")
        .run(move |_, event| {
            // every shell ends with the app
            if let RunEvent::Exit = event {
                for_exit.shutdown();
            }
        });
}
