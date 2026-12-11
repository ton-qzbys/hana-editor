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

struct State(Arc<Core>);

#[tauri::command]
fn call(state: tauri::State<'_, State>, command: String, args: Option<Value>) -> Result<Value, EditorError> {
    state.0.handle(&command, &args.unwrap_or(Value::Null))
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

fn main() {
    let core = Arc::new(Core::new(settings::data_dir()));
    if std::env::args().any(|a| a == "--selftest") {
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
        .manage(State(core.clone()))
        .setup(move |app| {
            use tauri_plugin_deep_link::DeepLinkExt;
            let handle = app.handle().clone();
            // events from the core (chat chunks, Harness changes, links) go out as Tauri events with the contract's names
            core.set_emitter(Arc::new(move |name, payload| {
                let _ = handle.emit(name, payload);
            }));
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
        .invoke_handler(tauri::generate_handler![call])
        .run(tauri::generate_context!())
        .expect("Hana Editor could not start");
}
