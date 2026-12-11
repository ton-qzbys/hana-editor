//! The core's command table. `handle` is what the shell (and later the MCP server) calls with a command name and its
//! arguments as a JSON object (camelCase keys). A command whose lane has not landed answers `NotBuilt` with a `words` key, so
//! the UI says it in the chosen language. Each lane replaces its arms with real code and removes them from the stub list.
use crate::contract::{self, Settings};
use crate::error::EditorError;
use crate::settings;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;

/// The core's state: where its files live. Lanes add their own state here.
pub struct Core {
    pub data_dir: PathBuf,
    /// The open folder (`open_folder` sets it, `close_folder` clears it). Git and the terminal work in it.
    pub root: Mutex<Option<PathBuf>>,
    /// L5: terminals and their environment.
    pub l5: crate::terminal::L5State,
}

impl Core {
    pub fn new(data_dir: PathBuf) -> Core {
        Core { data_dir, root: Mutex::new(None), l5: Default::default() }
    }

    /// The shell calls this once with a function that delivers an event (name, JSON payload) to the window; the `terminal` event
    /// starts flowing. Other lanes with events hook in here too.
    pub fn set_event_sink(&self, sink: crate::terminal::Sink) {
        self.l5.forward(sink);
    }

    pub fn set_root(&self, root: Option<PathBuf>) {
        *self.root.lock().unwrap() = root;
    }

    fn root(&self) -> Result<PathBuf, EditorError> {
        self.root.lock().unwrap().clone().ok_or_else(|| EditorError::NotFound("engine.noProject".into()))
    }

    /// L5 commands: git (system `git` in the open folder) and the terminal. `None` = not an L5 command.
    fn handle_l5(&self, command: &str, args: &Value) -> Option<Result<Value, EditorError>> {
        use crate::git;
        let s = |k: &str| args[k].as_str().unwrap_or("").to_string();
        let n = |k: &str, d: u64| args[k].as_u64().unwrap_or(d) as u32;
        let paths = || -> Vec<String> {
            args["paths"].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default()
        };
        let root = || self.root();
        let rootp = self.root.lock().unwrap().clone();
        let done = |r: Result<(), EditorError>| r.map(|_| Value::Null);
        Some(match command {
            "git_status" => root().and_then(|r| git::status(&r)).map(|v| json!(v)),
            "git_diff" => root().and_then(|r| git::diff(&r, &s("path"), args["staged"].as_bool().unwrap_or(false))).map(|v| json!(v)),
            "git_stage" => done(root().and_then(|r| git::stage(&r, &paths()))),
            "git_unstage" => done(root().and_then(|r| git::unstage(&r, &paths()))),
            "git_commit" => done(root().and_then(|r| git::commit(&r, &s("message")))),
            "git_push" => done(root().and_then(|r| git::push(&r))),
            "git_pull" => done(root().and_then(|r| git::pull(&r))),
            "git_branches" => root().and_then(|r| git::branches(&r)).map(|v| json!(v)),
            "git_switch" => done(root().and_then(|r| git::switch(&r, &s("branch")))),
            "git_blame" => root().and_then(|r| git::blame(&r, &s("path"), n("line", 1))).map(|v| json!(v)),
            "git_log" => root().and_then(|r| git::log(&r, n("limit", 20))).map(|v| json!(v)),
            "terminal_profiles" => Ok(json!(self.l5.profiles())),
            "terminal_prestart" => {
                done(self.l5.prestart(rootp.as_deref(), args["cwd"].as_str(), n("cols", 100) as u16, n("rows", 24) as u16))
            }
            "terminal_open" => self
                .l5
                .open(rootp.as_deref(), args["profile"].as_str(), args["cwd"].as_str(), n("cols", 100) as u16, n("rows", 24) as u16)
                .map(|v| json!(v)),
            "terminal_attach" => self.l5.terminals.attach(&s("terminalId")).map(|v| json!(v)).map_err(crate::terminal::map),
            "terminal_write" => done(self.l5.terminals.write(&s("terminalId"), s("data").as_bytes()).map_err(crate::terminal::map)),
            "terminal_resize" => {
                done(self.l5.terminals.resize(&s("terminalId"), n("cols", 100) as u16, n("rows", 24) as u16).map_err(crate::terminal::map))
            }
            "terminal_close" => {
                self.l5.terminals.close(&s("terminalId"));
                Ok(Value::Null)
            }
            _ => return None,
        })
    }

    /// Closes every shell (the app is quitting).
    pub fn shutdown(&self) {
        self.l5.terminals.close_all();
    }

    pub fn handle(&self, command: &str, args: &Value) -> Result<Value, EditorError> {
        if let Some(r) = self.handle_l5(command, args) {
            return r;
        }
        let path = settings::settings_path(&self.data_dir);
        match command {
            "app_info" => Ok(json!(contract::app_info(&self.data_dir.to_string_lossy()))),
            "get_settings" => Ok(json!(settings::load(&path))),
            "save_settings" => {
                let s: Settings = serde_json::from_value(args["settings"].clone()).map_err(|e| EditorError::Settings(e.to_string()))?;
                settings::save(&path, &s)?;
                Ok(json!(s))
            }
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
    fn git_and_terminal_commands_work_through_handle() {
        let c = core("l5");
        // no folder open yet
        assert_eq!(c.handle("git_status", &json!({})), Err(EditorError::NotFound("engine.noProject".into())));
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        let g = |a: &[&str]| assert!(std::process::Command::new("git").args(a).current_dir(r).status().unwrap().success());
        g(&["init", "-q", "-b", "main"]);
        std::fs::write(r.join("a.txt"), "x\n").unwrap();
        c.set_root(Some(r.to_path_buf()));
        let st = c.handle("git_status", &json!({})).unwrap();
        assert_eq!(st["branch"], "main");
        assert_eq!(st["files"][0]["path"], "a.txt");
        c.handle("git_stage", &json!({ "paths": ["a.txt"] })).unwrap();
        assert_eq!(c.handle("git_status", &json!({})).unwrap()["files"][0]["staged"], true);
        assert!(matches!(c.handle("git_stage", &json!({ "paths": ["../x"] })), Err(EditorError::Git(_))));
        // a terminal opens in the folder, echoes, reports its end and closes
        if let Some(sh) = c.l5.profiles().into_iter().find(|p| p.available) {
            let info = c.handle("terminal_open", &json!({ "profile": sh.id, "cols": 80, "rows": 24 })).unwrap();
            let id = info["id"].as_str().unwrap().to_string();
            assert_eq!(std::path::PathBuf::from(info["cwd"].as_str().unwrap()), r.to_path_buf());
            c.handle("terminal_attach", &json!({ "terminalId": id })).unwrap();
            c.handle("terminal_write", &json!({ "terminalId": id, "data": "exit\r" })).unwrap();
            c.handle("terminal_close", &json!({ "terminalId": id })).unwrap();
            assert_eq!(
                c.handle("terminal_write", &json!({ "terminalId": id, "data": "x" })),
                Err(EditorError::Internal("engine.terminalNoSession".into()))
            );
        }
        c.shutdown();
        let _ = std::fs::remove_dir_all(&c.data_dir);
    }

    #[test]
    fn every_other_command_says_not_built() {
        let c = core("b");
        for cmd in contract::COMMANDS
            .iter()
            .filter(|c| !["app_info", "get_settings", "save_settings"].contains(c) && contract::lane_of(c) != Some("L5"))
        {
            assert_eq!(c.handle(cmd, &json!({})), Err(EditorError::NotBuilt("engine.notBuilt".into())), "{cmd}");
        }
        assert!(matches!(c.handle("nope", &json!({})), Err(EditorError::Internal(_))));
    }
}
