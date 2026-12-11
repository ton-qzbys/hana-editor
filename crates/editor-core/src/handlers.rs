//! The core's command table. `handle` is what the shell (and later the MCP server) calls with a command name and its
//! arguments as a JSON object (camelCase keys). A command whose lane has not landed answers `NotBuilt` with a `words` key, so
//! the UI says it in the chosen language. Each lane replaces its arms with real code and removes them from the stub list.
use crate::contract::{self, Settings};
use crate::error::EditorError;
use crate::lsp::{self, Lsp};
use crate::settings;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;

/// The core's state: where its files live. Lanes add their own state here.
pub struct Core {
    pub data_dir: PathBuf,
    /// The open folder (lane L1 sets it in `open_folder`); `None` until one is open.
    pub project_root: Mutex<Option<PathBuf>>,
    pub lsp: Lsp,
}

impl Core {
    pub fn new(data_dir: PathBuf) -> Core {
        let lsp = Lsp::new(settings::settings_path(&data_dir), Lsp::real_launcher(data_dir.clone()));
        Core { data_dir, project_root: Mutex::new(None), lsp }
    }

    pub fn handle(&self, command: &str, args: &Value) -> Result<Value, EditorError> {
        let path = settings::settings_path(&self.data_dir);
        match command {
            "app_info" => Ok(json!(contract::app_info(&self.data_dir.to_string_lossy()))),
            "get_settings" => Ok(json!(settings::load(&path))),
            "save_settings" => {
                let s: Settings = serde_json::from_value(args["settings"].clone()).map_err(|e| EditorError::Settings(e.to_string()))?;
                settings::save(&path, &s)?;
                Ok(json!(s))
            }
            c if lsp::command_names().contains(&c) => lsp::handle(&self.lsp, self.project_root.lock().unwrap().as_deref(), c, args),
            c if contract::COMMANDS.contains(&c) => Err(EditorError::NotBuilt("engine.notBuilt".into())),
            c => Err(EditorError::Internal(format!("unknown command: {c}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core(name: &str) -> Core {
        let d = std::env::temp_dir().join(format!("hana-editor-h-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Core::new(d)
    }

    #[test]
    fn app_info_and_settings_work() {
        let c = core("a");
        assert_eq!(c.handle("app_info", &json!({})).unwrap()["name"], "Hana Editor");
        let mut s = c.handle("get_settings", &json!({})).unwrap();
        s["tab_size"] = json!(2);
        c.handle("save_settings", &json!({ "settings": s })).unwrap();
        assert_eq!(c.handle("get_settings", &json!({})).unwrap()["tab_size"], 2);
        let _ = std::fs::remove_dir_all(&c.data_dir);
    }

    #[test]
    fn every_other_command_says_not_built() {
        let c = core("b");
        for cmd in contract::COMMANDS
            .iter()
            .filter(|c| !["app_info", "get_settings", "save_settings"].contains(c) && !lsp::command_names().contains(c))
        {
            assert_eq!(c.handle(cmd, &json!({})), Err(EditorError::NotBuilt("engine.notBuilt".into())), "{cmd}");
        }
        assert!(matches!(c.handle("nope", &json!({})), Err(EditorError::Internal(_))));
    }
}
