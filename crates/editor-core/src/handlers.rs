//! The core's command table. `handle` is what the shell (and later the MCP server) calls with a command name and its
//! arguments as a JSON object (camelCase keys). A command whose lane has not landed answers `NotBuilt` with a `words` key, so
//! the UI says it in the chosen language. Each lane replaces its arms with real code and removes them from the stub list.
use crate::contract::{self, ReplaceRequest, Settings, TextSearchRequest, UndoToken};
use crate::error::EditorError;
use crate::l4::{EventSink, L4};
use crate::l7::{self, L7};
use crate::lsp::{self, Lsp};
use crate::mcp::KeyStore;
use crate::search::{self, Search};
use crate::settings;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// The core's state: where its files live. Lanes add their own state here.
pub struct Core {
    pub data_dir: PathBuf,
    /// The open folder (lane L1's `open_folder` calls `set_root`; `None` = no folder open).
    root: Mutex<Option<PathBuf>>,
    /// L2: file index, text search, replace.
    pub search: Search,
    pub l4: L4,
    pub lsp: Lsp,
    /// L7: the AI server and the state the window publishes.
    pub l7: L7,
}

impl Core {
    pub fn new(data_dir: PathBuf) -> Core {
        Core::with_key_store(data_dir, None)
    }

    /// The shell passes the OS credential store for the MCP key; tests and `--selftest` use memory.
    pub fn with_key_store(data_dir: PathBuf, store: Option<Arc<dyn KeyStore>>) -> Core {
        let l7 = L7::new(data_dir.clone(), store);
        let l4 = L4::new(data_dir.clone());
        let lsp = Lsp::new(settings::settings_path(&data_dir), Lsp::real_launcher(data_dir.clone()));
        Core { data_dir, root: Mutex::new(None), search: Search::default(), l4, lsp, l7 }
    }

    /// Call once the core is in an `Arc`, after `set_event_sink`: lets the MCP tools call the core's own commands and starts
    /// the server when the settings say it is on.
    pub fn attach(self: &Arc<Core>) {
        self.l7.attach(Arc::downgrade(self));
    }

    /// The open folder changed (`None` = closed): lane L1's `open_folder` / `close_folder` call this. Search drops everything built
    /// for the old folder; Java, Run and Test (L4) work inside the new one.
    pub fn set_root(&self, root: Option<PathBuf>) {
        self.set_project_root(root.clone());
        *self.root.lock().unwrap() = root;
        self.search.invalidate();
    }

    /// A file or folder was created, deleted or renamed (the watcher of lane L1 calls this): the file index is walked again.
    pub fn files_changed(&self) {
        self.search.invalidate();
    }

    pub fn root(&self) -> Result<PathBuf, EditorError> {
        self.root.lock().unwrap().clone().ok_or_else(|| EditorError::NotFound("engine.noProject".into()))
    }

    fn arg<T: serde::de::DeserializeOwned>(args: &Value, name: &str) -> Result<T, EditorError> {
        serde_json::from_value(args[name].clone()).map_err(|e| EditorError::Internal(format!("{name}: {e}")))
    }

    /// The commands of lane L2 (search, replace, symbols, the palette's list).
    fn handle_search(&self, command: &str, args: &Value) -> Result<Value, EditorError> {
        let root: &Path = &self.root()?;
        match command {
            "search_files" => {
                let q: String = Self::arg(args, "query").unwrap_or_default();
                let limit: u32 = Self::arg(args, "limit").unwrap_or(0);
                Ok(json!(self.search.search_files(root, &q, limit as usize)))
            }
            "search_text" => Ok(json!(self.search.search_text(root, &Self::arg::<TextSearchRequest>(args, "request")?)?)),
            "cancel_search" => {
                self.search.cancel_search(&Self::arg::<String>(args, "searchId")?);
                Ok(Value::Null)
            }
            "replace_preview" => Ok(json!(self.search.replace_preview(root, &Self::arg::<ReplaceRequest>(args, "request")?)?)),
            "replace_apply" => {
                let r = self.search.replace_apply(root, &Self::arg::<ReplaceRequest>(args, "request")?)?;
                self.files_changed();
                Ok(json!(r))
            }
            "undo_replace" => {
                self.search.undo_replace(&Self::arg::<UndoToken>(args, "token")?)?;
                Ok(Value::Null)
            }
            "search_symbols" => {
                let q: String = Self::arg(args, "query").unwrap_or_default();
                let limit: u32 = Self::arg(args, "limit").unwrap_or(0);
                Ok(json!(self.search.search_symbols(root, &q, limit as usize)))
            }
            _ => Err(EditorError::Internal(format!("unknown command: {command}"))),
        }
    }

    /// The open folder as lane L4 sees it (Java, Run and Test); `set_root` sets this too.
    pub fn set_project_root(&self, root: Option<PathBuf>) {
        *self.l4.root.lock().unwrap() = root;
    }

    /// Where the core sends events (`index_progress`, `run_output` ...): the shell emits them to the window.
    pub fn set_event_sink(&self, sink: EventSink) {
        self.l7.set_emit(sink.clone());
        self.lsp.set_event_sink(sink.clone());
        self.search.set_emitter(sink.clone());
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
            "import_vscode" => Ok(json!(crate::firstrun::import_vscode(args["what"].as_str().unwrap_or("vscode")))),
            "list_themes" => Ok(json!(crate::firstrun::list_themes())),
            "list_commands" => Ok(json!(search::list_commands())),
            "search_files" | "search_text" | "cancel_search" | "replace_preview" | "replace_apply" | "undo_replace" | "search_symbols" => {
                self.handle_search(command, args)
            }
            "java_overview" => Ok(json!(self.l4.java_overview()?)),
            "set_project_java" => Ok(json!(self.l4.set_project_java(args["jdkPath"].as_str().unwrap_or_default())?)),
            c if l7::COMMANDS.contains(&c) => self.l7.handle(c, args),
            c if lsp::command_names().contains(&c) => {
                let root = self.l4.root.lock().unwrap().clone();
                lsp::handle(&self.lsp, root.as_deref(), c, args)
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
    fn search_commands_need_a_folder_and_then_answer_through_the_core() {
        let c = core("s");
        assert_eq!(c.handle("search_files", &json!({"query": "a", "limit": 5})), Err(EditorError::NotFound("engine.noProject".into())));
        assert_eq!(c.handle("list_commands", &json!({})).unwrap()[0]["id"], "open_file");
        let dir = c.data_dir.join("proj");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Hello.java"), "class Hello {}\n").unwrap();
        c.set_root(Some(dir));
        assert_eq!(c.handle("search_files", &json!({"query": "hel", "limit": 5})).unwrap()[0]["path"], "Hello.java");
        let hits = c.handle("search_text", &json!({"request": {"search_id": "a", "query": "class"}})).unwrap();
        assert_eq!(hits[0]["line"], 1);
        let bad = c.handle("search_text", &json!({"request": {"query": "(", "regex": true}}));
        assert!(matches!(bad, Err(EditorError::BadPattern(_))));
        let r = json!({"request": {"search": {"query": "Hello"}, "replacement": "Hi"}});
        let token = c.handle("replace_apply", &r).unwrap();
        assert_eq!(std::fs::read_to_string(c.root().unwrap().join("Hello.java")).unwrap(), "class Hi {}\n");
        c.handle("undo_replace", &json!({ "token": token })).unwrap();
        assert_eq!(std::fs::read_to_string(c.root().unwrap().join("Hello.java")).unwrap(), "class Hello {}\n");
        let _ = std::fs::remove_dir_all(&c.data_dir);
    }

    #[test]
    fn every_other_command_says_not_built() {
        let c = core("b");
        for cmd in contract::COMMANDS.iter().filter(|c| {
            !["app_info", "get_settings", "save_settings", "java_overview", "set_project_java", "import_vscode", "list_themes"].contains(c)
                && !l7::COMMANDS.contains(c)
                && !lsp::command_names().contains(c)
                && contract::lane_of(c) != Some("L2")
        }) {
            assert_eq!(c.handle(cmd, &json!({})), Err(EditorError::NotBuilt("engine.notBuilt".into())), "{cmd}");
        }
        assert!(matches!(c.handle("nope", &json!({})), Err(EditorError::Internal(_))));
    }
}
