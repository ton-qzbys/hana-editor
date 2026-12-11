//! The core's command table. `handle` is what the shell (and later the MCP server) calls with a command name and its
//! arguments as a JSON object (camelCase keys). A command whose lane has not landed answers `NotBuilt` with a `words` key, so
//! the UI says it in the chosen language. Each lane replaces its arms with real code and removes them from the stub list.
use crate::contract::{self, Settings};
use crate::error::EditorError;
use crate::l4::L4;
use crate::project::{self, Project};
use crate::settings;
use crate::textio;
use crate::watch::{Emitter, Watch};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;

/// The core's state: where its files live. Lanes add their own state here.
pub struct Core {
    pub data_dir: PathBuf,
    /// L1: the open folder and its watcher.
    project: Mutex<Option<Project>>,
    watch: Mutex<Option<Watch>>,
    emitter: Mutex<Option<Emitter>>,
    pub l4: L4,
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, EditorError> {
    args[key].as_str().ok_or_else(|| EditorError::Internal(format!("missing argument: {key}")))
}

impl Core {
    pub fn new(data_dir: PathBuf) -> Core {
        let l4 = L4::new(data_dir.clone());
        Core { data_dir, project: Mutex::new(None), watch: Mutex::new(None), emitter: Mutex::new(None), l4 }
    }

    /// The shell gives the core a way to send events (`file_changed`, run output ...); without one the core sends none.
    pub fn set_emitter(&self, emitter: Emitter) {
        *self.l4.sink.lock().unwrap() = Some(emitter.clone());
        *self.emitter.lock().unwrap() = Some(emitter);
    }

    /// Run `f` on the open project, or answer `engine.noProject`.
    fn with_project<T>(&self, f: impl FnOnce(&Project) -> Result<T, EditorError>) -> Result<T, EditorError> {
        match self.project.lock().unwrap().as_ref() {
            Some(p) => f(p),
            None => Err(EditorError::NotFound("engine.noProject".into())),
        }
    }

    /// Java, Run and Test work inside the open folder.
    pub fn set_project_root(&self, root: Option<PathBuf>) {
        *self.l4.root.lock().unwrap() = root;
    }

    fn open_folder(&self, path: &str) -> Result<Value, EditorError> {
        let p = Project::open(path)?;
        let info = p.info();
        project::remember(&self.data_dir, &info)?;
        // the old watcher stops first; the new one starts only if there is somewhere to send events
        *self.watch.lock().unwrap() = None;
        if let Some(emit) = self.emitter.lock().unwrap().clone() {
            *self.watch.lock().unwrap() = Watch::start(&p.root, emit).ok();
        }
        self.set_project_root(Some(p.root.clone()));
        *self.project.lock().unwrap() = Some(p);
        Ok(json!(info))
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
            // L1 editor core
            "open_folder" => self.open_folder(arg_str(args, "path")?),
            "close_folder" => {
                self.set_project_root(None);
                *self.watch.lock().unwrap() = None;
                *self.project.lock().unwrap() = None;
                Ok(Value::Null)
            }
            "recent_projects" => Ok(json!(project::load_recent(&self.data_dir))),
            "forget_recent" => project::forget(&self.data_dir, arg_str(args, "path")?).map(|_| Value::Null),
            "list_dir" => self.with_project(|p| p.list_dir(arg_str(args, "path")?)).map(|v| json!(v)),
            "read_file" => self
                .with_project(|p| {
                    let (abs, rel) = p.resolve(arg_str(args, "path")?)?;
                    textio::read(&abs, &rel)
                })
                .map(|v| json!(v)),
            "save_file" => self
                .with_project(|p| {
                    let (abs, rel) = p.resolve(arg_str(args, "path")?)?;
                    textio::write(&abs, &rel, arg_str(args, "text")?, arg_str(args, "encoding")?, arg_str(args, "lineEnding")?)
                })
                .map(|_| Value::Null),
            "create_entry" => {
                self.with_project(|p| p.create_entry(arg_str(args, "path")?, args["isDir"].as_bool().unwrap_or(false))).map(|_| Value::Null)
            }
            "rename_entry" => self.with_project(|p| p.rename_entry(arg_str(args, "from")?, arg_str(args, "to")?)).map(|_| Value::Null),
            "delete_entry" => self.with_project(|p| p.delete_entry(&self.data_dir, arg_str(args, "path")?)).map(|t| json!(t)),
            "undo_delete" => self.with_project(|p| p.undo_delete(&self.data_dir, arg_str(args, "token")?)).map(|_| Value::Null),
            "java_overview" => Ok(json!(self.l4.java_overview()?)),
            "set_project_java" => Ok(json!(self.l4.set_project_java(args["jdkPath"].as_str().unwrap_or_default())?)),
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
            contract::lane_of(c) != Some("app") && contract::lane_of(c) != Some("L1") && !["java_overview", "set_project_java"].contains(c)
        }) {
            assert_eq!(c.handle(cmd, &json!({})), Err(EditorError::NotBuilt("engine.notBuilt".into())), "{cmd}");
        }
        assert!(matches!(c.handle("nope", &json!({})), Err(EditorError::Internal(_))));
    }

    #[test]
    fn l1_commands_work_end_to_end_inside_one_folder() {
        let c = core("l1");
        let root = c.data_dir.join("proj");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/A.java"), "class A {}\r\n").unwrap();
        // no folder open yet
        assert_eq!(c.handle("list_dir", &json!({ "path": "" })), Err(EditorError::NotFound("engine.noProject".into())));
        let info = c.handle("open_folder", &json!({ "path": root.to_str().unwrap() })).unwrap();
        assert_eq!(info["name"], "proj");
        assert_eq!(c.handle("recent_projects", &json!({})).unwrap()[0]["name"], "proj");
        assert_eq!(c.handle("list_dir", &json!({ "path": "src" })).unwrap()[0]["path"], "src/A.java");
        let f = c.handle("read_file", &json!({ "path": "src/A.java" })).unwrap();
        assert_eq!((f["text"].as_str(), f["line_ending"].as_str()), (Some("class A {}\n"), Some("CRLF")));
        c.handle("save_file", &json!({ "path": "src/A.java", "text": "class B {}\n", "encoding": "UTF-8", "lineEnding": "CRLF" })).unwrap();
        assert_eq!(std::fs::read(root.join("src/A.java")).unwrap(), b"class B {}\r\n");
        assert_eq!(c.handle("read_file", &json!({ "path": "../x" })), Err(EditorError::NotFound("engine.outsideProject".into())));
        let token = c.handle("delete_entry", &json!({ "path": "src" })).unwrap();
        assert!(!root.join("src").exists());
        c.handle("undo_delete", &json!({ "token": token })).unwrap();
        assert!(root.join("src/A.java").exists());
        c.handle("close_folder", &json!({})).unwrap();
        assert!(c.handle("read_file", &json!({ "path": "src/A.java" })).is_err());
        let _ = std::fs::remove_dir_all(&c.data_dir);
    }
}
