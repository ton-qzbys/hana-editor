//! Lane L7 inside the core: the MCP server's host, the state the window publishes, and the five `mcp_*` / `publish_state`
//! commands. `Core` owns one `L7` and forwards its commands here (one arm in `handlers.rs`), so the other lanes' edits to
//! `handlers.rs` do not collide with this lane's.
use crate::contract::{McpLogLine, McpStatus, OpenLink};
use crate::error::EditorError;
use crate::handlers::Core;
use crate::mcp::{HostStatus, KeyStore, McpHost, MemoryKeyStore};
use crate::mcp_log::McpLog;
use crate::mcp_tools::McpBackend;
use crate::settings;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, Weak};

/// Tells the window something happened (`link_open`, ...). Same type as the other lanes' event sink.
pub type Emit = Arc<dyn Fn(&str, Value) + Send + Sync>;

/// The commands this lane answers.
pub const COMMANDS: &[&str] = &["mcp_status", "mcp_set_enabled", "mcp_new_key", "mcp_read_log", "publish_state"];

pub struct L7 {
    data_dir: PathBuf,
    mcp: Arc<McpHost>,
    shared: Arc<Shared>,
    runtime: OnceLock<tokio::runtime::Runtime>,
}

/// What the MCP tools reach back into. Set up by `L7::attach`.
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
        let mut s = self.ui_state.lock().unwrap().clone();
        // the folder the core itself has open wins over what the window last said
        if let Some(root) = self.core.get().and_then(Weak::upgrade).and_then(|c| c.root().ok()) {
            if s.is_null() {
                s = json!({});
            }
            s["project"] = json!(root.to_string_lossy());
        }
        // run ids and services: what the window published wins, else the core's own (lane L4)
        if let Some(core) = self.core.get().and_then(Weak::upgrade) {
            if let Some(hints) = core.l4.state_hints().as_object().filter(|h| !h.is_empty()) {
                if s.is_null() {
                    s = json!({});
                }
                for (k, v) in hints {
                    if s[k].is_null() {
                        s[k] = v.clone();
                    }
                }
            }
        }
        s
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

impl L7 {
    /// `store` keeps the key: the shell passes the OS credential store, tests use memory.
    pub fn new(data_dir: PathBuf, store: Option<Arc<dyn KeyStore>>) -> L7 {
        let store = store.unwrap_or_else(|| Arc::new(MemoryKeyStore::default()));
        let shared = Arc::new(Shared {
            data_dir: data_dir.clone(),
            ui_state: Mutex::new(Value::Null),
            emit: Mutex::new(None),
            core: OnceLock::new(),
        });
        let log = Arc::new(McpLog::at_path(data_dir.join("mcp-reads.jsonl")));
        let mcp = Arc::new(McpHost::new(shared.clone(), log, store));
        L7 { data_dir, mcp, shared, runtime: OnceLock::new() }
    }

    /// The event sink (set with the other lanes' sinks by `Core::set_event_sink`).
    pub fn set_emit(&self, emit: Emit) {
        *self.shared.emit.lock().unwrap() = Some(emit);
    }

    /// Lets the MCP tools call the core's own commands, and starts the server when the settings say it is on.
    pub fn attach(&self, core: Weak<Core>) {
        let _ = self.shared.core.set(core);
        let s = settings::load(&settings::settings_path(&self.data_dir));
        if s.mcp_enabled {
            self.apply(true, s.mcp_port);
        }
    }

    /// The server's own small runtime, made on first use: a core with the AI switch off has no extra thread.
    fn apply(&self, enabled: bool, port: u16) {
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

    /// The Editor's own MCP server for a pair request: its port and key, only while it listens.
    pub fn pair_info(&self) -> Option<(u16, String)> {
        let h: HostStatus = self.mcp.status();
        match (h.listening, h.key) {
            (true, Some(k)) => Some((h.port, k)),
            _ => None,
        }
    }

    /// The port of the running server (for `editor.json`).
    pub fn port(&self) -> Option<u16> {
        self.mcp.port()
    }

    /// Tab counts the window last published (for `editor.json`): `openFiles`, `unsaved`, `languageServers`.
    pub fn status_counts(&self) -> crate::status_file::Counts {
        let s = self.shared.ui_state.lock().unwrap();
        let open = s["openFiles"].as_array().map(|a| a.len() as u64).unwrap_or(0);
        let unsaved = s["openFiles"].as_array().map(|a| a.iter().filter(|f| f["unsaved"] == true).count() as u64).unwrap_or(0);
        crate::status_file::Counts::from([
            ("openFiles", open),
            ("unsaved", unsaved),
            ("languageServers", s["languageServers"].as_u64().unwrap_or(0)),
        ])
    }

    fn status(&self) -> McpStatus {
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

    pub fn handle(&self, command: &str, args: &Value) -> Result<Value, EditorError> {
        let path = settings::settings_path(&self.data_dir);
        match command {
            "mcp_status" => Ok(json!(self.status())),
            "mcp_set_enabled" => {
                let enabled = args["enabled"].as_bool().unwrap_or(false);
                let mut s = settings::load(&path);
                s.mcp_enabled = enabled;
                settings::save(&path, &s)?;
                self.apply(enabled, s.mcp_port);
                Ok(json!(self.status()))
            }
            "mcp_new_key" => {
                self.mcp.new_key().map_err(|p| EditorError::Internal(format!("{}: {}", p.kind, p.detail)))?;
                Ok(json!(self.mcp.status().key.unwrap_or_default()))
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

    #[test]
    fn bangkok_time_is_utc_plus_7() {
        assert_eq!(bangkok("2026-12-11T20:00:00Z"), "2026-12-12 03:00:00");
        assert_eq!(bangkok("not a time"), "not a time");
    }

    #[cfg(unix)]
    #[test]
    fn run_log_and_test_results_answer_from_the_cores_own_runs() {
        use crate::mcp_log::McpLog;
        use crate::mcp_tools::Tools;
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("hana-editor-l7l4-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("build.gradle"), "plugins { id 'org.springframework.boot' }").unwrap();
        let script = d.join("gradlew");
        std::fs::write(&script, "#!/bin/sh\necho 'ERROR boom in the service'\nmkdir -p build/test-results/test\ncat > build/test-results/test/TEST-a.B.xml <<'X'\n<testsuite><testcase name=\"bad()\" classname=\"a.B\" time=\"0.2\"><failure message=\"expected: &lt;1&gt; but was: &lt;2&gt;\">x</failure></testcase></testsuite>\nX\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let core = Arc::new(Core::new(d.join("data")));
        core.attach();
        core.set_root(Some(d.clone()));
        let backend: Arc<dyn McpBackend> = core.l7.shared.clone();
        let tools = Tools { backend, log: Arc::new(McpLog::in_memory()) };
        // nothing ran yet
        assert!(tools.call("editor_run_log", &json!({})).unwrap_err().contains("No run yet"));
        let wait = |id: &str| {
            let t0 = std::time::Instant::now();
            while core.l4.runs.get(id).unwrap().lock().unwrap().exited.is_none() {
                assert!(t0.elapsed().as_secs() < 10, "run did not end");
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        let run = core.handle("run_service", &json!({"serviceId": ".", "profiles": ["sit"]})).unwrap();
        wait(run["run_id"].as_str().unwrap());
        let log = tools.call("editor_run_log", &json!({})).unwrap();
        assert!(log.contains("[error] ERROR boom in the service"), "{log}");
        let test = core.handle("run_tests", &json!({"request": {"service_id": ".", "filter": null}})).unwrap();
        wait(test["run_id"].as_str().unwrap());
        let res = tools.call("editor_test_results", &json!({"failedOnly": true})).unwrap();
        assert!(res.contains("bad") && res.contains("failed"), "{res}");
        let state = tools.call("editor_state", &json!({})).unwrap();
        assert!(state.contains("lastRunId") && state.contains("\"services\""), "{state}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
