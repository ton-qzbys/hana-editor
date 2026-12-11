//! The core's command table. `handle` is what the shell (and later the MCP server) calls with a command name and its
//! arguments as a JSON object (camelCase keys). A command whose lane has not landed answers `NotBuilt` with a `words` key, so
//! the UI says it in the chosen language. Each lane replaces its arms with real code and removes them from the stub list.
use crate::contract::{self, McpLogLine, McpStatus, OpenLink, Settings};
use crate::error::EditorError;
use crate::l4::L4;
use crate::mcp::{HostStatus, KeyStore, McpHost, MemoryKeyStore};
use crate::mcp_log::McpLog;
use crate::mcp_tools::McpBackend;
use crate::settings;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, Weak};

/// Tells the window something happened (`link_open`, ...). The shell sets it to a Tauri event; tests leave it unset.
pub type Emit = Arc<dyn Fn(&str, Value) + Send + Sync>;

/// The core's state: where its files live. Lanes add their own state here.
pub struct Core {
    pub data_dir: PathBuf,
    pub l4: L4,
    /// L7: the AI server, the window's published state, the event sink.
    mcp: Arc<McpHost>,
    shared: Arc<Shared>,
    runtime: OnceLock<tokio::runtime::Runtime>,
}

/// What the MCP tools reach back into. Set up by `Core::attach`.
struct Shared {
    data_dir: PathBuf,
    ui_state: Mutex<Value>,
    emit: Mutex<Option<Emit>>,
    core: OnceLock<Weak<Core>>,
}

impl McpBackend for Shared {
    fn command(&self, name: &str, args: &Value) -> Result<Value, EditorError> {
        match self.core.get().and_then(Weak::upgrade) {
            Some(core) => core.handle(name, args),
            None => Err(EditorError::Internal("engine.notReady".into())),
        }
    }
    fn ui_state(&self) -> Value {
        self.ui_state.lock().unwrap().clone()
    }
    fn actions_allowed(&self) -> bool {
        settings::load(&settings::settings_path(&self.data_dir)).mcp_allow_actions
    }
    fn open(&self, link: &OpenLink) -> Result<(), String> {
        let emit = self.emit.lock().unwrap().clone().ok_or("no window")?;
        emit("link_open", json!(link));
        Ok(())
    }
}

impl Core {
    pub fn new(data_dir: PathBuf) -> Core {
        Core::with_key_store(data_dir, Arc::new(MemoryKeyStore::default()))
    }

    /// The shell passes the OS credential store here; tests use memory.
    pub fn with_key_store(data_dir: PathBuf, store: Arc<dyn KeyStore>) -> Core {
        let shared = Arc::new(Shared {
            data_dir: data_dir.clone(),
            ui_state: Mutex::new(Value::Null),
            emit: Mutex::new(None),
            core: OnceLock::new(),
        });
        let log = Arc::new(McpLog::at_path(data_dir.join("mcp-reads.jsonl")));
        let mcp = Arc::new(McpHost::new(shared.clone(), log, store));
        let l4 = L4::new(data_dir.clone());
        Core { data_dir, l4, mcp, shared, runtime: OnceLock::new() }
    }

    /// Call once the core is in an `Arc`: lets the MCP tools call the core's own commands, and starts the server when the
    /// settings say it is on.
    pub fn attach(self: &Arc<Core>, emit: Option<Emit>) {
        let _ = self.shared.core.set(Arc::downgrade(self));
        if let Some(sink) = emit {
            self.set_event_sink(sink);
        }
        let s = settings::load(&settings::settings_path(&self.data_dir));
        if s.mcp_enabled {
            self.apply_mcp(true, s.mcp_port);
        }
    }

    /// The server's own small runtime, made on first use: a core with the AI switch off has no extra thread.
    fn apply_mcp(&self, enabled: bool, port: u16) {
        if !enabled && self.runtime.get().is_none() {
            return;
        }
        let rt = self.runtime.get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .thread_name("hana-editor-mcp")
                .enable_all()
                .build()
                .expect("mcp runtime")
        });
        rt.block_on(self.mcp.apply(enabled, port));
    }

    /// The port of the running server (for `editor.json`).
    pub fn mcp_port(&self) -> Option<u16> {
        self.mcp.port()
    }

    /// Tab counts the window last published (for `editor.json`): `openFiles`, `unsaved`, `languageServers`.
    pub fn status_counts(&self) -> crate::status_file::Counts {
        let s = self.shared.ui_state.lock().unwrap();
        let n = |k: &str| s[k].as_u64().unwrap_or(0);
        let open = s["openFiles"].as_array().map(|a| a.len() as u64).unwrap_or(0);
        let unsaved = s["openFiles"].as_array().map(|a| a.iter().filter(|f| f["unsaved"] == true).count() as u64).unwrap_or(0);
        crate::status_file::Counts::from([("openFiles", open), ("unsaved", unsaved), ("languageServers", n("languageServers"))])
    }

    fn mcp_status(&self) -> McpStatus {
        let h: HostStatus = self.mcp.status();
        McpStatus {
            enabled: h.enabled,
            port: h.port,
            listening: h.listening,
            key_set: self.mcp.key_set(),
            address: h.address,
            key: h.key,
            problem: h.problem,
        }
    }

    /// The open folder (lane L1 calls this from `open_folder`); Java, Run and Test work inside it.
    pub fn set_project_root(&self, root: Option<PathBuf>) {
        *self.l4.root.lock().unwrap() = root;
    }

    /// Where the core sends events (the shell emits them to the window).
    pub fn set_event_sink(&self, sink: Emit) {
        *self.shared.emit.lock().unwrap() = Some(sink.clone());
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
            "mcp_status" => Ok(json!(self.mcp_status())),
            "mcp_set_enabled" => {
                let enabled = args["enabled"].as_bool().unwrap_or(false);
                let mut s = settings::load(&path);
                s.mcp_enabled = enabled;
                settings::save(&path, &s)?;
                self.apply_mcp(enabled, s.mcp_port);
                Ok(json!(self.mcp_status()))
            }
            "mcp_new_key" => {
                self.mcp.new_key().map_err(|p| EditorError::Internal(format!("{}: {}", p.kind, p.detail)))?;
                let key = self.mcp.status().key;
                Ok(json!(key.unwrap_or_default()))
            }
            "mcp_read_log" => {
                let days = args["days"].as_u64().unwrap_or(7) as u32;
                let lines: Vec<McpLogLine> = self
                    .mcp
                    .log()
                    .list(days)
                    .into_iter()
                    .take(50)
                    .map(|e| McpLogLine { when: bangkok(&e.at), tool: e.tool, ok: e.ok })
                    .collect();
                Ok(json!(lines))
            }
            "publish_state" => {
                *self.shared.ui_state.lock().unwrap() = args["state"].clone();
                Ok(Value::Null)
            }
            "java_overview" => Ok(json!(self.l4.java_overview()?)),
            "set_project_java" => Ok(json!(self.l4.set_project_java(args["jdkPath"].as_str().unwrap_or_default())?)),
            c if contract::COMMANDS.contains(&c) => Err(EditorError::NotBuilt("engine.notBuilt".into())),
            c => Err(EditorError::Internal(format!("unknown command: {c}"))),
        }
    }
}

/// An RFC 3339 time as Bangkok time (UTC+7), "2026-12-12 03:04:05".
fn bangkok(at: &str) -> String {
    match at.parse::<jiff::Timestamp>().ok().and_then(|t| t.in_tz("Asia/Bangkok").ok()) {
        Some(z) => z.strftime("%Y-%m-%d %H:%M:%S").to_string(),
        None => at.to_string(),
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
                "mcp_status",
                "mcp_set_enabled",
                "mcp_new_key",
                "mcp_read_log",
                "publish_state",
            ]
            .contains(c)
        }) {
            assert_eq!(c.handle(cmd, &json!({})), Err(EditorError::NotBuilt("engine.notBuilt".into())), "{cmd}");
        }
        assert!(matches!(c.handle("nope", &json!({})), Err(EditorError::Internal(_))));
    }
}
