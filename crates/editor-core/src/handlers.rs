//! The core's command table. `handle` is what the shell (and later the MCP server) calls with a command name and its
//! arguments as a JSON object (camelCase keys). A command whose lane has not landed answers `NotBuilt` with a `words` key, so
//! the UI says it in the chosen language. Each lane replaces its arms with real code and removes them from the stub list.
use crate::contract::{self, Settings};
use crate::error::EditorError;
use crate::l4::{EventSink, L4};
use crate::settings;
use serde_json::{json, Value};
use std::path::PathBuf;

/// The core's state: where its files live. Lanes add their own state here.
pub struct Core {
    pub data_dir: PathBuf,
    pub l4: L4,
}

impl Core {
    pub fn new(data_dir: PathBuf) -> Core {
        let l4 = L4::new(data_dir.clone());
        Core { data_dir, l4 }
    }

    /// The open folder (lane L1 calls this from `open_folder`); Java, Run and Test work inside it.
    pub fn set_project_root(&self, root: Option<PathBuf>) {
        *self.l4.root.lock().unwrap() = root;
    }

    /// Where the core sends events (the shell emits them to the window).
    pub fn set_event_sink(&self, sink: EventSink) {
        *self.l4.sink.lock().unwrap() = Some(sink);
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
            "java_overview" => Ok(json!(self.l4.java_overview()?)),
            "set_project_java" => Ok(json!(self.l4.set_project_java(args["jdkPath"].as_str().unwrap_or_default())?)),
            "list_services" => Ok(json!(self.l4.list_services()?)),
            "run_service" => {
                let profiles = args["profiles"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                Ok(json!(self.l4.run_service(args["serviceId"].as_str().unwrap_or_default(), profiles)?))
            }
            "stop_service" => self.l4.runs.stop(args["runId"].as_str().unwrap_or_default()).map(|_| Value::Null),
            "run_log" => Ok(json!(self.l4.runs.log(args["runId"].as_str().unwrap_or_default(), args["from"].as_u64().unwrap_or(0))?)),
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
        for cmd in contract::COMMANDS.iter().filter(|c| {
            ![
                "app_info",
                "get_settings",
                "save_settings",
                "java_overview",
                "set_project_java",
                "list_services",
                "run_service",
                "stop_service",
                "run_log",
            ]
            .contains(c)
        }) {
            assert_eq!(c.handle(cmd, &json!({})), Err(EditorError::NotBuilt("engine.notBuilt".into())), "{cmd}");
        }
        assert!(matches!(c.handle("nope", &json!({})), Err(EditorError::Internal(_))));
    }
}
