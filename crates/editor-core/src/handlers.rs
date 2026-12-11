//! The core's command table. `handle` is what the shell (and later the MCP server) calls with a command name and its
//! arguments as a JSON object (camelCase keys). A command whose lane has not landed answers `NotBuilt` with a `words` key, so
//! the UI says it in the chosen language. Each lane replaces its arms with real code and removes them from the stub list.
use crate::contract::{self, ReplaceRequest, Settings, TextSearchRequest, UndoToken};
use crate::error::EditorError;
use crate::l4::{EventSink, L4};
use crate::l7::{self, L7};
use crate::lsp::{self, Lsp};
use crate::mcp::KeyStore;
use crate::project::{self, Project};
use crate::search::{self, Search};
use crate::settings;
use crate::textio;
use crate::watch::{Emitter, Watch};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// The core's state: where its files live. Lanes add their own state here.
pub struct Core {
    pub data_dir: PathBuf,
    /// The open folder (lane L1's `open_folder` calls `set_root`; `None` = no folder open).
    root: Mutex<Option<PathBuf>>,
    /// L2: file index, text search, replace.
    pub search: Search,
    /// L1: the open folder (path rules, tree, files) and its watcher.
    project: Mutex<Option<Project>>,
    watch: Mutex<Option<Watch>>,
    emitter: Mutex<Option<Emitter>>,
    /// Set by the watcher when files were created, deleted or renamed; the next command drops the file index first.
    tree_dirty: Arc<AtomicBool>,
    pub l4: L4,
    pub lsp: Lsp,
    /// L7: the AI server and the state the window publishes.
    pub l7: L7,
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, EditorError> {
    args[key].as_str().ok_or_else(|| EditorError::Internal(format!("missing argument: {key}")))
}

impl Core {
    pub fn new(data_dir: PathBuf) -> Core {
        Core::with_key_store(data_dir, None)
    }

    /// The shell passes the OS credential store for the MCP key; tests and `--selftest` use memory.
    pub fn with_key_store(data_dir: PathBuf, store: Option<Arc<dyn KeyStore>>) -> Core {
        let l7 = L7::new(data_dir.clone(), store);
        let l4 = L4::new(data_dir.clone());
        let lsp = Lsp::new(settings::settings_path(&data_dir), Lsp::real_launcher(data_dir.clone())).manage_java(
            data_dir.clone(),
            crate::lsp::java::JDTLS_URL,
            crate::lsp::java::JDTLS_SHA256,
        );
        Core {
            data_dir,
            root: Mutex::new(None),
            search: Search::default(),
            project: Mutex::new(None),
            watch: Mutex::new(None),
            emitter: Mutex::new(None),
            tree_dirty: Arc::new(AtomicBool::new(false)),
            l4,
            lsp,
            l7,
        }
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

    /// Run `f` on the open project, or answer `engine.noProject`.
    fn with_project<T>(&self, f: impl FnOnce(&Project) -> Result<T, EditorError>) -> Result<T, EditorError> {
        match self.project.lock().unwrap().as_ref() {
            Some(p) => f(p),
            None => Err(EditorError::NotFound("engine.noProject".into())),
        }
    }

    fn open_folder(&self, path: &str) -> Result<Value, EditorError> {
        let p = Project::open(path)?;
        let info = p.info();
        project::remember(&self.data_dir, &info)?;
        // the old watcher stops first; the new one starts only if there is somewhere to send events
        *self.watch.lock().unwrap() = None;
        if let Some(emit) = self.emitter.lock().unwrap().clone() {
            let dirty = self.tree_dirty.clone();
            let wrapped: Emitter = Arc::new(move |name, v| {
                if name == "file_changed" && v["kind"] != "modified" {
                    dirty.store(true, Ordering::Relaxed);
                }
                emit(name, v);
            });
            *self.watch.lock().unwrap() = Watch::start(&p.root, wrapped).ok();
        }
        self.set_root(Some(p.root.clone()));
        *self.project.lock().unwrap() = Some(p);
        Ok(json!(info))
    }

    fn close_folder(&self) {
        *self.watch.lock().unwrap() = None;
        *self.project.lock().unwrap() = None;
        self.set_root(None);
    }

    /// The commands of lane L1 (folder, tree, files).
    fn handle_files(&self, command: &str, args: &Value) -> Result<Value, EditorError> {
        match command {
            "open_folder" => self.open_folder(arg_str(args, "path")?),
            "close_folder" => {
                self.close_folder();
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
                let r = self.with_project(|p| p.create_entry(arg_str(args, "path")?, args["isDir"].as_bool().unwrap_or(false)));
                self.files_changed();
                r.map(|_| Value::Null)
            }
            "rename_entry" => {
                let r = self.with_project(|p| p.rename_entry(arg_str(args, "from")?, arg_str(args, "to")?));
                self.files_changed();
                r.map(|_| Value::Null)
            }
            "delete_entry" => {
                let r = self.with_project(|p| p.delete_entry(&self.data_dir, arg_str(args, "path")?));
                self.files_changed();
                r.map(|t| json!(t))
            }
            "undo_delete" => {
                let r = self.with_project(|p| p.undo_delete(&self.data_dir, arg_str(args, "token")?));
                self.files_changed();
                r.map(|_| Value::Null)
            }
            _ => Err(EditorError::Internal(format!("unknown command: {command}"))),
        }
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
        *self.emitter.lock().unwrap() = Some(sink.clone());
        self.l7.set_emit(sink.clone());
        self.lsp.set_event_sink(sink.clone());
        self.search.set_emitter(sink.clone());
        *self.l4.sink.lock().unwrap() = Some(sink);
    }

    pub fn handle(&self, command: &str, args: &Value) -> Result<Value, EditorError> {
        // files came or went outside the editor: the next search builds its index again
        if self.tree_dirty.swap(false, Ordering::Relaxed) {
            self.files_changed();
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
            "import_vscode" => Ok(json!(crate::firstrun::import_vscode(args["what"].as_str().unwrap_or("vscode")))),
            "list_themes" => Ok(json!(crate::firstrun::list_themes())),
            "open_folder" | "close_folder" | "recent_projects" | "forget_recent" | "list_dir" | "read_file" | "save_file"
            | "create_entry" | "rename_entry" | "delete_entry" | "undo_delete" => self.handle_files(command, args),
            "list_commands" => Ok(json!(search::list_commands())),
            "search_files" | "search_text" | "cancel_search" | "replace_preview" | "replace_apply" | "undo_replace" | "search_symbols" => {
                self.handle_search(command, args)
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
            "run_tests" => {
                let r = &args["request"];
                let filters = r["filter"].as_str().filter(|f| !f.is_empty()).map(|f| vec![f.to_string()]).unwrap_or_default();
                Ok(json!(self.l4.run_tests(r["service_id"].as_str().unwrap_or_default(), filters)?))
            }
            "test_results" => Ok(json!(self.l4.test_results(args["runId"].as_str().unwrap_or_default())?)),
            "rerun_failed" => Ok(json!(self.l4.rerun_failed(args["runId"].as_str().unwrap_or_default())?)),
            "run_log" => Ok(json!(self.l4.runs.log(args["runId"].as_str().unwrap_or_default(), args["from"].as_u64().unwrap_or(0))?)),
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
            ![
                "app_info",
                "get_settings",
                "save_settings",
                "java_overview",
                "set_project_java",
                "import_vscode",
                "list_themes",
                "list_services",
                "run_service",
                "stop_service",
                "run_log",
                "run_tests",
                "test_results",
                "rerun_failed",
            ]
            .contains(c)
                && !l7::COMMANDS.contains(c)
                && !lsp::command_names().contains(c)
                && contract::lane_of(c) != Some("L2")
                && contract::lane_of(c) != Some("L1")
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
        // the same folder is the root of search and Java
        assert_eq!(c.root().unwrap(), std::fs::canonicalize(&root).unwrap());
        c.handle("close_folder", &json!({})).unwrap();
        assert!(c.handle("read_file", &json!({ "path": "src/A.java" })).is_err());
        assert!(c.root().is_err());
        let _ = std::fs::remove_dir_all(&c.data_dir);
    }
}
