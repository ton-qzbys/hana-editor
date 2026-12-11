//! In-app update (T9, same flow as Hana Base and Hana Lens): check the download site, then download, verify the signature
//! (minisign, the shared Hana apps key in `tauri.conf.json`), install and restart. ต้นอ่อน presses both buttons; nothing downloads on
//! its own. The Windows installer runs quietly (no window) and reopens the app by itself.
//! The core knows nothing of this (it has no Tauri): the shell's `call` answers these three commands before the core is asked.
use editor_core::contract::{UpdateInfo, UpdateProgress};
use editor_core::error::EditorError;
use serde_json::{json, Value};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

/// The update found by the last check, kept until it is installed.
#[derive(Default)]
pub struct Pending {
    update: Mutex<Option<Update>>,
    /// The version whose quiet install failed (set once at start from the marker, handed out once).
    failed: Mutex<Option<String>>,
}

impl Pending {
    pub fn set_failed(&self, version: Option<String>) {
        *self.failed.lock().unwrap() = version;
    }
}

/// Where the "installing" marker lives, next to the settings.
pub fn marker_path() -> std::path::PathBuf {
    editor_core::settings::data_dir().join("update-installing.json")
}

/// The contract commands this module answers; `None` = not an update command.
pub async fn handle(app: &AppHandle, command: &str) -> Option<Result<Value, EditorError>> {
    let err = |e: String| EditorError::Internal(e);
    match command {
        "check_update" => Some(check(app).await.map_err(err)),
        "install_update" => Some(install(app).await.map_err(err)),
        "update_last_failure" => {
            let p = app.state::<Pending>();
            let v = p.failed.lock().unwrap().take();
            Some(Ok(json!(v)))
        }
        _ => None,
    }
}

async fn check(app: &AppHandle) -> Result<Value, String> {
    let found = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let info = UpdateInfo {
        available: found.is_some(),
        version: found.as_ref().map(|u| u.version.clone()),
        notes: found.as_ref().and_then(|u| u.body.clone()),
    };
    *app.state::<Pending>().update.lock().unwrap() = found;
    serde_json::to_value(info).map_err(|e| e.to_string())
}

async fn install(app: &AppHandle) -> Result<Value, String> {
    let update =
        app.state::<Pending>().update.lock().unwrap().take().ok_or_else(|| "no update was found: check for updates first".to_string())?;
    let mut downloaded: u64 = 0;
    let (a, b) = (app.clone(), app.clone());
    let (from, to) = (app.package_info().version.to_string(), update.version.clone());
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = a.emit("update_progress", UpdateProgress { downloaded, total });
            },
            // the installer runs with no window and closes the app: note it, so a failed install is told at the next start
            move || {
                editor_core::update_marker::mark(&marker_path(), &from, &to);
                let _ = b.emit("update_progress", UpdateProgress { downloaded, total: Some(downloaded) });
            },
        )
        .await
        .map_err(|e| e.to_string())?;
    app.restart()
}
