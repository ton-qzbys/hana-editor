//! L3 language helpers: a generic LSP client (`rpc`), the mapping to the contract (`convert`), the programs (`servers`) and
//! this manager. One server per (helper, project root), started the first time a file of its language is asked about, stopped
//! after 10 idle minutes (unless the setting is "always"); "light" never starts the Java helper.
pub mod convert;
pub mod java;
pub mod rpc;
pub mod servers;
pub mod spring;

use crate::contract::{CompletionItem, HoverInfo, Location, LspServerState, Problem, Settings, TextEdits};
use crate::error::EditorError;
use rpc::Client;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const IDLE_STOP: Duration = Duration::from_secs(600);
const ASK_TIMEOUT: Duration = Duration::from_secs(10);
const INIT_TIMEOUT: Duration = Duration::from_secs(60);

/// Starts a helper: `(helper, root)` → a connected client, or the `words` key why not.
pub type Launcher = Arc<dyn Fn(&str, &Path) -> Result<Arc<Client>, String> + Send + Sync>;
/// Tells the UI something happened: `(event name, payload)`.
pub type EventSink = Arc<dyn Fn(&str, Value) + Send + Sync>;

struct Server {
    helper: String,
    root: PathBuf,
    client: Arc<Client>,
    last_used: Mutex<Instant>,
    /// path → (version, hash of the text the server has)
    docs: Mutex<HashMap<String, (i32, u64)>>,
}

#[derive(Default)]
struct Inner {
    servers: Vec<Arc<Server>>,
    /// helper → last failure words key (shown as "failed"/"missing")
    failed: HashMap<String, (String, String)>,
    /// text the UI pushed for files with unsaved edits
    buffers: HashMap<String, String>,
    watcher_started: bool,
    installing: bool,
}

pub struct Lsp {
    settings_path: PathBuf,
    launcher: Launcher,
    events: Arc<Mutex<Option<EventSink>>>,
    /// Where the Java helper is installed (`Some` when this Lsp manages the jdtls download).
    java_data: Option<PathBuf>,
    java_url: String,
    java_sha: String,
    /// The private Java runtime next to it (pinned per platform).
    runtime_url: String,
    runtime_sha: String,
    inner: Arc<Mutex<Inner>>,
    idle_stop: Duration,
}

fn hash(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

impl Lsp {
    pub fn new(settings_path: PathBuf, launcher: Launcher) -> Lsp {
        Lsp {
            settings_path,
            launcher,
            events: Arc::default(),
            java_data: None,
            java_url: java::JDTLS_URL.into(),
            java_sha: java::JDTLS_SHA256.into(),
            runtime_url: java::runtime_asset().url.into(),
            runtime_sha: java::runtime_asset().sha256.into(),
            inner: Arc::default(),
            idle_stop: IDLE_STOP,
        }
    }

    /// The real launcher: finds the program, starts it, runs the LSP handshake.
    pub fn real_launcher(data_dir: PathBuf) -> Launcher {
        Arc::new(move |helper, root| {
            let (program, args, init) = if helper == "java" {
                let env = crate::jdk::Env::real();
                if !java::installed(&data_dir) {
                    return Err("engine.lsp.javaMissing".into());
                }
                let lombok = java::uses_lombok(root).then(|| java::lombok_jar(&java::gradle_home())).flatten();
                let (exe, args) = java::launch(&data_dir, root, lombok.as_deref()).ok_or("engine.lsp.javaMissing")?;
                (exe, args, Some(java::init_options(java::project_java(&data_dir, root, &env).as_ref(), &crate::net::java_proxy_options())))
            } else {
                let (p, a) = servers::command_for(helper, root).map_err(|k| k.to_string())?;
                (p, a, None)
            };
            let client = servers::spawn(&program, &args, root, &[]).map_err(|_| "engine.lsp.startFailed".to_string())?;
            handshake(&client, root, init).map_err(|_| {
                client.shutdown();
                "engine.lsp.startFailed".to_string()
            })?;
            Ok(client)
        })
    }

    pub fn set_event_sink(&self, sink: EventSink) {
        *self.events.lock().unwrap() = Some(sink);
    }

    fn settings(&self) -> Settings {
        crate::settings::load(&self.settings_path)
    }

    /// Let this Lsp download and install the Java helper into `data_dir` the first time a Java file is asked about.
    pub fn manage_java(mut self, data_dir: PathBuf, url: &str, sha256: &str) -> Lsp {
        self.java_data = Some(data_dir);
        self.java_url = url.into();
        self.java_sha = sha256.into();
        self
    }

    /// The private runtime's own download address and SHA-256 (tests point it at a local server).
    pub fn with_runtime(mut self, url: &str, sha256: &str) -> Lsp {
        self.runtime_url = url.into();
        self.runtime_sha = sha256.into();
        self
    }

    fn emit_state(&self, helper: &str) {
        emit_state(&self.events, &self.inner, helper);
    }

    fn state_of(&self, helper: &str) -> LspServerState {
        state_of(&self.inner, helper)
    }

    pub fn status(&self) -> Vec<LspServerState> {
        servers::HELPERS.iter().map(|h| self.state_of(h)).collect()
    }

    /// The running server for a file's helper and root, starting it when needed.
    fn server_for(&self, path: &str) -> Result<Arc<Server>, EditorError> {
        let helper = convert::helper_for(path).ok_or_else(|| EditorError::LanguageHelper("engine.lsp.noHelper".into()))?;
        let root = servers::project_root(helper, Path::new(path));
        self.start(helper, &root)
    }

    fn start(&self, helper: &str, root: &Path) -> Result<Arc<Server>, EditorError> {
        if let Some(s) = self.inner.lock().unwrap().servers.iter().find(|s| s.helper == helper && s.root == root && s.client.alive()) {
            *s.last_used.lock().unwrap() = Instant::now();
            return Ok(s.clone());
        }
        if helper == "java" && self.settings().language_helper_mode == "light" {
            return Err(self.fail(helper, "off", "engine.lsp.lightMode"));
        }
        if helper == "java" {
            self.ensure_java_installed()?;
        }
        let client = match (self.launcher)(helper, root) {
            Ok(c) => c,
            Err(key) => {
                let state = if key.ends_with("Missing") { "missing" } else { "failed" };
                return Err(self.fail(helper, state, &key));
            }
        };
        let server = Arc::new(Server {
            helper: helper.into(),
            root: root.into(),
            client,
            last_used: Mutex::new(Instant::now()),
            docs: Mutex::default(),
        });
        {
            let mut inner = self.inner.lock().unwrap();
            inner.servers.retain(|s| s.client.alive());
            inner.servers.push(server.clone());
            inner.failed.remove(helper);
        }
        self.ensure_watcher();
        self.emit_state(helper);
        Ok(server)
    }

    /// The first Java question downloads JDT LS in the background (progress in the state detail `engine.lsp.downloading:<percent>`).
    fn ensure_java_installed(&self) -> Result<(), EditorError> {
        let Some(data) = self.java_data.clone() else { return Ok(()) };
        if java::installed(&data) {
            return Ok(());
        }
        {
            let mut inner = self.inner.lock().unwrap();
            if inner.installing {
                return Err(EditorError::LanguageHelper("engine.lsp.downloading".into()));
            }
            inner.installing = true;
            inner.failed.insert("java".into(), ("starting".into(), "engine.lsp.downloading:0".into()));
        }
        self.emit_state("java");
        let (inner, events) = (self.inner.clone(), self.events.clone());
        // what is still missing: (url, sha, is the helper); one progress over all of it
        let mut parts: Vec<(String, String, bool)> = vec![];
        if !java::jdtls_installed(&data) {
            parts.push((self.java_url.clone(), self.java_sha.clone(), true));
        }
        if !java::runtime_installed(&data) {
            parts.push((self.runtime_url.clone(), self.runtime_sha.clone(), false));
        }
        std::thread::spawn(move || {
            let n = parts.len() as u64;
            let last = Mutex::new(0u64);
            let mut result: Result<(), &'static str> = Ok(());
            for (i, (url, sha, is_helper)) in parts.iter().enumerate() {
                let name = if *is_helper {
                    "jdtls.tar.gz"
                } else if url.to_ascii_lowercase().ends_with(".zip") {
                    "runtime.zip"
                } else {
                    "runtime.tar.gz"
                };
                let archive = data.join("downloads").join(name);
                let step = i as u64;
                result = java::download_verified(url, &archive, sha, &|done, total| {
                    let part = total.map(|t| done * 100 / t.max(1)).unwrap_or(0);
                    let pct = (step * 100 + part) / n;
                    let mut l = last.lock().unwrap();
                    if pct >= *l + 5 {
                        *l = pct;
                        inner.lock().unwrap().failed.insert("java".into(), ("starting".into(), format!("engine.lsp.downloading:{pct}")));
                        emit_state(&events, &inner, "java");
                    }
                })
                .and_then(|_| {
                    if *is_helper {
                        java::install_jdtls(&archive, &data, true)
                    } else {
                        java::install_runtime(&archive, &data, true)
                    }
                });
                let _ = std::fs::remove_file(&archive);
                if result.is_err() {
                    break;
                }
            }
            let mut g = inner.lock().unwrap();
            g.installing = false;
            match result {
                Ok(()) => {
                    g.failed.remove("java");
                }
                Err(key) => {
                    g.failed.insert("java".into(), ("failed".into(), key.into()));
                }
            }
            drop(g);
            emit_state(&events, &inner, "java");
        });
        Err(EditorError::LanguageHelper("engine.lsp.downloading".into()))
    }

    /// "Choose a zip": install a part of the Java helper from an archive the owner downloaded (company networks block the download).
    /// Two archives make the helper: the helper itself (JDT LS) and the Java runtime that runs it; choose them one after the other,
    /// the kind is read from inside the file. A file whose hash is not one of the two pinned ones is refused with
    /// `engine.lsp.hashDiffers` unless `accept_different` (the UI warns first and asks again).
    pub fn install_java_from(&self, archive: &str, accept_different: bool) -> Result<(), EditorError> {
        let data = self.java_data.clone().ok_or_else(|| EditorError::LanguageHelper("engine.lsp.noHelper".into()))?;
        let path = Path::new(archive);
        let hash = java::sha256_file(path).ok();
        let same = hash.as_ref().is_some_and(|h| h.eq_ignore_ascii_case(&self.java_sha) || h.eq_ignore_ascii_case(&self.runtime_sha));
        if !same && !accept_different && path.is_file() {
            return Err(EditorError::LanguageHelper("engine.lsp.hashDiffers".into()));
        }
        java::install_any(path, &data, same).map_err(|k| EditorError::LanguageHelper(k.into()))?;
        self.inner.lock().unwrap().failed.remove("java");
        self.emit_state("java");
        Ok(())
    }

    fn fail(&self, helper: &str, state: &str, key: &str) -> EditorError {
        self.inner.lock().unwrap().failed.insert(helper.into(), (state.into(), key.into()));
        self.emit_state(helper);
        EditorError::LanguageHelper(key.into())
    }

    /// Start a helper by name now (Settings › Language helpers); it needs a file or a folder it has been asked about.
    pub fn start_named(&self, helper: &str, root: Option<&Path>) -> Result<(), EditorError> {
        if !servers::HELPERS.contains(&helper) {
            return Err(EditorError::LanguageHelper("engine.lsp.noHelper".into()));
        }
        let root = root.ok_or_else(|| EditorError::LanguageHelper("engine.noProject".into()))?;
        self.start(helper, root).map(|_| ())
    }

    pub fn stop_named(&self, helper: &str) {
        let gone: Vec<Arc<Server>> = {
            let mut inner = self.inner.lock().unwrap();
            let (gone, keep) = inner.servers.drain(..).partition(|s| s.helper == helper);
            inner.servers = keep;
            gone
        };
        for s in gone {
            s.client.shutdown();
        }
        self.emit_state(helper);
    }

    fn ensure_watcher(&self) {
        let mut inner = self.inner.lock().unwrap();
        if inner.watcher_started {
            return;
        }
        inner.watcher_started = true;
        let (shared, settings_path, limit) = (self.inner.clone(), self.settings_path.clone(), self.idle_stop);
        let sink = self.events.lock().unwrap().clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(limit.min(Duration::from_secs(30)).max(Duration::from_millis(50)));
            let always = crate::settings::load(&settings_path).language_helper_mode == "always";
            let stale: Vec<Arc<Server>> = {
                let mut g = shared.lock().unwrap();
                let (stale, keep): (Vec<_>, Vec<_>) =
                    g.servers.drain(..).partition(|s| !s.client.alive() || (!always && s.last_used.lock().unwrap().elapsed() >= limit));
                g.servers = keep;
                stale
            };
            for s in &stale {
                s.client.shutdown();
                if let Some(sink) = &sink {
                    sink("lsp_state", json!({"language": s.helper, "state": "off", "detail": null, "ram_mb": null, "idle_seconds": null}));
                }
            }
        });
    }

    /// The UI pushes the text of a file with unsaved edits; later answers use it instead of the disk.
    pub fn sync(&self, path: &str, text: &str) -> Result<(), EditorError> {
        self.inner.lock().unwrap().buffers.insert(path.into(), text.into());
        let srv = {
            let inner = self.inner.lock().unwrap();
            inner.servers.iter().find(|s| s.docs.lock().unwrap().contains_key(path)).cloned()
        };
        if let Some(s) = srv {
            self.open_or_change(&s, path)?;
        }
        Ok(())
    }

    fn text_of(&self, path: &str) -> Result<String, EditorError> {
        if let Some(t) = self.inner.lock().unwrap().buffers.get(path) {
            return Ok(t.clone());
        }
        std::fs::read_to_string(path).map_err(|_| EditorError::NotFound(path.into()))
    }

    fn open_or_change(&self, s: &Server, path: &str) -> Result<(), EditorError> {
        let text = self.text_of(path)?;
        let h = hash(&text);
        let mut docs = s.docs.lock().unwrap();
        let uri = convert::path_to_uri(path);
        let err = |e: String| EditorError::LanguageHelper(if e == "stopped" { "engine.lsp.stopped".into() } else { e });
        match docs.get_mut(path) {
            None => {
                docs.insert(path.into(), (1, h));
                s.client
                    .notify(
                        "textDocument/didOpen",
                        json!({"textDocument": {"uri": uri, "languageId": convert::language_id(path), "version": 1, "text": text}}),
                    )
                    .map_err(err)
            }
            Some((v, old)) if *old != h => {
                *v += 1;
                *old = h;
                s.client
                    .notify(
                        "textDocument/didChange",
                        json!({"textDocument": {"uri": uri, "version": *v}, "contentChanges": [{"text": text}]}),
                    )
                    .map_err(err)
            }
            Some(_) => Ok(()),
        }
    }

    /// Run one position request against the right server.
    fn ask(&self, method: &str, path: &str, extra: Value, line: u32, col: u32) -> Result<Value, EditorError> {
        let s = self.server_for(path)?;
        self.open_or_change(&s, path)?;
        let mut params = json!({"textDocument": {"uri": convert::path_to_uri(path)}, "position": {"line": line, "character": col}});
        if let (Some(p), Some(e)) = (params.as_object_mut(), extra.as_object()) {
            p.extend(e.clone());
        }
        *s.last_used.lock().unwrap() = Instant::now();
        s.client.request(method, params, ASK_TIMEOUT).map_err(|e| match e.as_str() {
            "stopped" => EditorError::LanguageHelper("engine.lsp.stopped".into()),
            "timeout" => EditorError::LanguageHelper("engine.lsp.slow".into()),
            _ => EditorError::LanguageHelper("engine.lsp.failedRequest".into()),
        })
    }

    /// A Spring `application*.properties` file: answered from the metadata index, no server.
    fn spring_line(&self, path: &str, line: u32) -> Option<(Arc<Vec<spring::Prop>>, String)> {
        if !spring::is_spring_properties(path) {
            return None;
        }
        let text = self.text_of(path).ok()?;
        let line_text = text.lines().nth(line as usize).unwrap_or("").to_string();
        let root = servers::project_root("java", Path::new(path));
        Some((spring::index_for(&root, &java::gradle_home()), line_text))
    }

    pub fn complete(&self, path: &str, line: u32, col: u32) -> Result<Vec<CompletionItem>, EditorError> {
        if let Some((idx, text)) = self.spring_line(path, line) {
            return Ok(spring::complete(&idx, &text, col));
        }
        Ok(convert::completions(&self.ask("textDocument/completion", path, json!({}), line, col)?))
    }
    pub fn hover(&self, path: &str, line: u32, col: u32) -> Result<Option<HoverInfo>, EditorError> {
        if let Some((idx, text)) = self.spring_line(path, line) {
            return Ok(spring::hover(&idx, &text));
        }
        Ok(convert::hover(&self.ask("textDocument/hover", path, json!({}), line, col)?))
    }
    pub fn definition(&self, path: &str, line: u32, col: u32) -> Result<Vec<Location>, EditorError> {
        Ok(convert::locations(&self.ask("textDocument/definition", path, json!({}), line, col)?))
    }
    pub fn references(&self, path: &str, line: u32, col: u32) -> Result<Vec<Location>, EditorError> {
        Ok(convert::locations(&self.ask("textDocument/references", path, json!({"context": {"includeDeclaration": false}}), line, col)?))
    }
    pub fn rename(&self, path: &str, line: u32, col: u32, new_name: &str) -> Result<TextEdits, EditorError> {
        Ok(convert::workspace_edit(&self.ask("textDocument/rename", path, json!({"newName": new_name}), line, col)?))
    }
    pub fn format(&self, path: &str) -> Result<TextEdits, EditorError> {
        let st = self.settings();
        let v = self.ask("textDocument/formatting", path, json!({"options": {"tabSize": st.tab_size, "insertSpaces": true}}), 0, 0)?;
        Ok(convert::file_edits(path, &v))
    }

    pub fn problems(&self) -> Vec<Problem> {
        let inner = self.inner.lock().unwrap();
        let mut out = Vec::new();
        for s in inner.servers.iter().filter(|s| s.client.alive()) {
            for (uri, list) in s.client.diagnostics.lock().unwrap().iter() {
                out.extend(convert::problems(uri, list));
            }
        }
        out.sort_by(|a, b| (&a.path, a.line, a.col).cmp(&(&b.path, b.line, b.col)));
        out
    }

    pub fn stop_all(&self) {
        for h in servers::HELPERS {
            self.stop_named(h);
        }
    }
}

/// The LSP handshake every server gets: `initialize` (with what this client can show) then `initialized`.
pub fn handshake(client: &Client, root: &Path, init: Option<Value>) -> Result<(), String> {
    let root_uri = convert::path_to_uri(&root.to_string_lossy());
    let mut params = json!({
        "processId": std::process::id(),
        "clientInfo": {"name": "Hana Editor"},
        "rootUri": root_uri,
        "workspaceFolders": [{"uri": root_uri, "name": root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()}],
        "capabilities": {
            "workspace": {"configuration": true, "workspaceEdit": {"documentChanges": true}},
            "textDocument": {
                "synchronization": {"didSave": false},
                "completion": {"completionItem": {"snippetSupport": false, "documentationFormat": ["plaintext", "markdown"]}},
                "hover": {"contentFormat": ["plaintext", "markdown"]},
                "definition": {"linkSupport": true},
                "references": {},
                "rename": {"prepareSupport": false},
                "formatting": {},
                "publishDiagnostics": {"relatedInformation": false}
            }
        }
    });
    if let Some(o) = init {
        params["initializationOptions"] = o;
    }
    client.request("initialize", params, INIT_TIMEOUT)?;
    client.notify("initialized", json!({}))
}

/// Answers carry absolute paths; the UI works with project-relative ones (`/` separators). Paths outside the project (a JDK source
/// file, a jar) stay absolute. Recursive: every `"path"` string in the value.
pub fn relativize(v: Value, root: &Path) -> Value {
    let norm = |s: &str| s.replace('\\', "/");
    let root_s = norm(&root.to_string_lossy());
    let prefix = format!("{}/", root_s.trim_end_matches('/'));
    match v {
        Value::Array(a) => Value::Array(a.into_iter().map(|x| relativize(x, root)).collect()),
        Value::Object(o) => Value::Object(
            o.into_iter()
                .map(|(k, x)| match (&k[..], &x) {
                    ("path", Value::String(p)) => {
                        let n = norm(p);
                        let inside =
                            if cfg!(windows) { n.to_lowercase().starts_with(&prefix.to_lowercase()) } else { n.starts_with(&prefix) };
                        let out = if inside { n[prefix.len()..].to_string() } else { p.clone() };
                        (k, Value::String(out))
                    }
                    _ => (k, relativize(x, root)),
                })
                .collect(),
        ),
        other => other,
    }
}

pub fn command_names() -> &'static [&'static str] {
    &[
        "lsp_status",
        "lsp_start",
        "lsp_stop",
        "lsp_complete",
        "lsp_hover",
        "lsp_definition",
        "lsp_references",
        "lsp_rename",
        "lsp_format",
        "lsp_sync",
        "list_problems",
    ]
}

/// Handler arms of lane L3. `root` is the open folder (used by `lsp_start`).
pub fn handle(lsp: &Lsp, root: Option<&Path>, command: &str, args: &Value) -> Result<Value, EditorError> {
    let s = |k: &str| args[k].as_str().unwrap_or("").to_string();
    let n = |k: &str| args[k].as_u64().unwrap_or(0) as u32;
    match command {
        "lsp_status" => Ok(json!(lsp.status())),
        "lsp_start" => lsp.start_named(&s("language"), root).map(|_| Value::Null),
        "lsp_stop" => {
            lsp.stop_named(&s("language"));
            Ok(Value::Null)
        }
        "lsp_install" => match s("language").as_str() {
            "java" => lsp.install_java_from(&s("archive"), args["acceptDifferent"].as_bool().unwrap_or(false)).map(|_| Value::Null),
            _ => Err(EditorError::LanguageHelper("engine.lsp.noHelper".into())),
        },
        "lsp_sync" => lsp.sync(&s("path"), &s("text")).map(|_| Value::Null),
        "lsp_complete" => lsp.complete(&s("path"), n("line"), n("col")).map(|v| json!(v)),
        "lsp_hover" => lsp.hover(&s("path"), n("line"), n("col")).map(|v| json!(v)),
        "lsp_definition" => lsp.definition(&s("path"), n("line"), n("col")).map(|v| json!(v)),
        "lsp_references" => lsp.references(&s("path"), n("line"), n("col")).map(|v| json!(v)),
        "lsp_rename" => lsp.rename(&s("path"), n("line"), n("col"), &s("newName")).map(|v| json!(v)),
        "lsp_format" => lsp.format(&s("path")).map(|v| json!(v)),
        "list_problems" => Ok(json!(lsp.problems())),
        _ => Err(EditorError::Internal(format!("not an L3 command: {command}"))),
    }
}

fn emit_state(events: &Mutex<Option<EventSink>>, inner: &Mutex<Inner>, helper: &str) {
    if let Some(sink) = events.lock().unwrap().clone() {
        sink("lsp_state", serde_json::to_value(state_of(inner, helper)).unwrap_or(Value::Null));
    }
}

fn state_of(inner: &Mutex<Inner>, helper: &str) -> LspServerState {
    let inner = inner.lock().unwrap();
    let running: Vec<&Arc<Server>> = inner.servers.iter().filter(|s| s.helper == helper && s.client.alive()).collect();
    if !running.is_empty() {
        let ram: f64 = running.iter().filter_map(|s| s.client.pid().and_then(servers::process_ram_mb)).sum();
        let idle = running.iter().map(|s| s.last_used.lock().unwrap().elapsed().as_secs()).min();
        // jdtls says "Starting" while it imports the Gradle project
        let starting = running.iter().any(|s| s.client.status.lock().unwrap().as_deref() == Some("Starting"));
        let state = if starting { "starting" } else { "ready" };
        return LspServerState {
            language: helper.into(),
            state: state.into(),
            detail: None,
            ram_mb: (ram > 0.0).then_some(ram),
            idle_seconds: idle,
        };
    }
    if let Some((state, detail)) = inner.failed.get(helper) {
        return LspServerState {
            language: helper.into(),
            state: state.clone(),
            detail: Some(detail.clone()),
            ram_mb: None,
            idle_seconds: None,
        };
    }
    LspServerState { language: helper.into(), state: "off".into(), detail: None, ram_mb: None, idle_seconds: None }
}

#[cfg(test)]
mod tests;
