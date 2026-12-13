//! L3 language helpers: a generic LSP client (`rpc`), the mapping to the contract (`convert`), the programs (`servers`) and
//! this manager. One server per (helper, project root), started the first time a file of its language is asked about, stopped
//! after 10 idle minutes (unless the setting is "always"); "light" never starts the Java helper.
pub mod convert;
pub mod java;
pub mod mirror;
pub mod rpc;
pub mod servers;
pub mod spring;
pub mod web;
mod web_lock;

use crate::contract::{
    CodeAction, CompletionItem, DocSymbol, HierarchyItem, HoverInfo, Location, LspServerState, Problem, Settings, TextEdits,
};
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
    /// download groups running now (`java`, `web`)
    installing: std::collections::HashSet<&'static str>,
}

use mirror::Check;

/// One download: where from, the file name in `<data>/downloads`, how it is checked, its share of the progress, and how it is installed.
struct Step {
    /// addresses in order: our mirror (when set), then the original source
    urls: Vec<String>,
    file: String,
    check: Check,
    weight: u64,
    install: Install,
}

type Install = Box<dyn Fn(&Path) -> Result<(), &'static str> + Send>;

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
    /// our site's mirror of the helper archives (None in tests): tried before the original source
    mirror: Option<String>,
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
            mirror: None,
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
                let mut init = java::init_options(java::project_java(&data_dir, root, &env).as_ref(), &crate::net::java_proxy_options());
                // B5: the java-debug plugin is loaded by the helper at its start (it adds `vscode.java.startDebugSession`)
                if let Some(jar) = crate::debug::adapters::java_bundle(&data_dir) {
                    init["bundles"] = json!([jar.to_string_lossy()]);
                }
                (exe, args, Some(init))
            } else {
                let (p, a, init) = servers::command_for(helper, &data_dir, root).map_err(|k| k.to_string())?;
                (p, a, init)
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

    /// Try our site first for every helper archive (`mirror::MIRROR_BASE`); the pinned hash decides, the original source is the fallback.
    pub fn with_mirror(mut self, base: Option<&str>) -> Lsp {
        self.mirror = base.map(String::from);
        self
    }

    fn addresses(&self, origin: &str) -> Vec<String> {
        mirror::addresses(self.mirror.as_deref(), origin)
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
        } else if matches!(helper, "typescript" | "html" | "css") {
            self.ensure_web_installed()?;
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

    /// The first Java question downloads JDT LS and its private runtime in the background (progress in the state detail
    /// `engine.lsp.downloading:<percent>`, one percent over both; only what is missing is fetched).
    fn ensure_java_installed(&self) -> Result<(), EditorError> {
        let Some(data) = self.java_data.clone() else { return Ok(()) };
        if java::installed(&data) {
            return Ok(());
        }
        let mut steps: Vec<Step> = vec![];
        if !java::jdtls_installed(&data) {
            let d = data.clone();
            steps.push(Step {
                urls: self.addresses(&self.java_url),
                file: "jdtls.tar.gz".into(),
                check: Check::Hex(self.java_sha.clone()),
                weight: 50,
                install: Box::new(move |a| java::install_jdtls(a, &d, true)),
            });
        }
        if !java::runtime_installed(&data) {
            let d = data.clone();
            let file = if self.runtime_url.to_ascii_lowercase().ends_with(".zip") { "runtime.zip" } else { "runtime.tar.gz" };
            steps.push(Step {
                urls: self.addresses(&self.runtime_url),
                file: file.into(),
                check: Check::Hex(self.runtime_sha.clone()),
                weight: 50,
                install: Box::new(move |a| java::install_runtime(a, &d, true)),
            });
        }
        self.spawn_steps("java", &["java"], data, steps, Box::new(|| Ok(())))
    }

    /// The first TypeScript / JavaScript / HTML / CSS question downloads the private Node and the pinned npm packages (one progress over
    /// all of it, shown on the three web helpers). Packages already unpacked are skipped.
    fn ensure_web_installed(&self) -> Result<(), EditorError> {
        let Some(data) = self.java_data.clone() else { return Ok(()) };
        if web::installed(&data) {
            return Ok(());
        }
        let mut steps: Vec<Step> = vec![];
        if !web::node_installed(&data) {
            let (d, asset) = (data.clone(), web::node_asset());
            let file = if asset.url.ends_with(".zip") { "node.zip" } else { "node.tar.gz" };
            steps.push(Step {
                urls: self.addresses(asset.url),
                file: file.into(),
                check: Check::Hex(asset.sha256.into()),
                weight: 40,
                install: Box::new(move |a| web::install_node(a, &d, true)),
            });
        }
        if !web::web_installed(&data) {
            let missing: Vec<&'static web::Pkg> = web::PKGS.iter().filter(|p| !web::pkg_present(&data, p)).collect();
            let each = (60 / missing.len().max(1) as u64).max(1);
            for (i, p) in missing.into_iter().enumerate() {
                let d = data.clone();
                steps.push(Step {
                    urls: self.addresses(p.url),
                    file: format!("pkg-{i}.tgz"),
                    check: Check::Sri(p.integrity.into()),
                    weight: each,
                    install: Box::new(move |a| web::install_pkg(a, &d, p)),
                });
            }
        }
        let d = data.clone();
        let finish: Box<dyn FnOnce() -> Result<(), &'static str> + Send> =
            Box::new(move || if web::web_installed(&d) { Ok(()) } else { web::mark_complete(&d) });
        self.spawn_steps("web", &["typescript", "html", "css"], data, steps, finish)
    }

    /// Run download steps on a thread with one combined progress; the answer now is "downloading".
    fn spawn_steps(
        &self,
        group: &'static str,
        helpers: &'static [&'static str],
        data: PathBuf,
        steps: Vec<Step>,
        finish: Box<dyn FnOnce() -> Result<(), &'static str> + Send>,
    ) -> Result<(), EditorError> {
        {
            let mut inner = self.inner.lock().unwrap();
            if !inner.installing.insert(group) {
                return Err(EditorError::LanguageHelper("engine.lsp.downloading".into()));
            }
            for h in helpers {
                inner.failed.insert((*h).into(), ("starting".into(), "engine.lsp.downloading:0".into()));
            }
        }
        for h in helpers {
            self.emit_state(h);
        }
        let (inner, events) = (self.inner.clone(), self.events.clone());
        std::thread::spawn(move || {
            let total: u64 = steps.iter().map(|s| s.weight).sum::<u64>().max(1);
            let last = Mutex::new(0u64);
            let mut done_weight = 0u64;
            let mut result: Result<(), (&'static str, String)> = Ok(());
            for step in steps {
                let archive = data.join("downloads").join(&step.file);
                let progress = |done: u64, size: Option<u64>| {
                    let part = size.map(|t| done * step.weight / t.max(1)).unwrap_or(0);
                    let pct = (done_weight + part) * 100 / total;
                    let mut l = last.lock().unwrap();
                    if pct >= *l + 5 {
                        *l = pct;
                        for h in helpers {
                            inner.lock().unwrap().failed.insert((*h).into(), ("starting".into(), format!("engine.lsp.downloading:{pct}")));
                            emit_state(&events, &inner, h);
                        }
                    }
                };
                // a failure carries the key and the hosts that failed (`engine.lsp.downloadFailed:<hosts>`)
                result = mirror::download_chain(&step.urls, &archive, &step.check, &progress)
                    .and_then(|_| (step.install)(&archive).map_err(|k| (k, String::new())));
                let _ = std::fs::remove_file(&archive);
                if result.is_err() {
                    break;
                }
                done_weight += step.weight;
            }
            if result.is_ok() {
                result = finish().map_err(|k| (k, String::new()));
            }
            let mut g = inner.lock().unwrap();
            g.installing.remove(group);
            for h in helpers {
                match result {
                    Ok(()) => {
                        g.failed.remove(*h);
                    }
                    Err((key, ref hosts)) => {
                        let detail = if hosts.is_empty() { key.to_string() } else { format!("{key}:{hosts}") };
                        g.failed.insert((*h).into(), ("failed".into(), detail));
                    }
                }
            }
            drop(g);
            for h in helpers {
                emit_state(&events, &inner, h);
            }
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

    /// "Choose a zip" for the web helpers: the official Node archive (pinned hash) and/or a bundle with a `node_modules` folder holding
    /// typescript-language-server, typescript and vscode-langservers-extracted (no pinned hash, so it asks `acceptDifferent`).
    pub fn install_web_from(&self, archive: &str, accept_different: bool) -> Result<(), EditorError> {
        let data = self.java_data.clone().ok_or_else(|| EditorError::LanguageHelper("engine.lsp.noHelper".into()))?;
        let path = Path::new(archive);
        let same = java::sha256_file(path).is_ok_and(|h| h.eq_ignore_ascii_case(web::node_asset().sha256));
        if !same && !accept_different && path.is_file() {
            return Err(EditorError::LanguageHelper("engine.lsp.hashDiffers".into()));
        }
        web::install_any(path, &data, same).map_err(|k| EditorError::LanguageHelper(k.into()))?;
        for h in ["typescript", "html", "css"] {
            self.inner.lock().unwrap().failed.remove(h);
            self.emit_state(h);
        }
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

    /// B5 Debug: send `workspace/executeCommand` to the Java helper (starting it when needed) and wait while it imports the project.
    /// Used for the java-debug commands (`vscode.java.startDebugSession`). While the helper is still being downloaded the answer is
    /// `LanguageHelper("engine.lsp.downloading")`; the caller waits and asks again.
    pub fn java_execute(&self, root: &Path, command: &str, arguments: Vec<Value>, wait: Duration) -> Result<Value, EditorError> {
        let srv = self.start("java", root)?;
        let t0 = Instant::now();
        loop {
            *srv.last_used.lock().unwrap() = Instant::now();
            let starting = srv.client.status.lock().unwrap().as_deref() == Some("Starting");
            if !starting {
                match srv.client.request("workspace/executeCommand", json!({"command": command, "arguments": arguments}), wait) {
                    Ok(v) => return Ok(v),
                    // the command shows up a moment after the helper says it is ready; a missing bundle never does
                    Err(e) if e.contains("delegateCommandHandler") || e.contains("not found") || e.contains("Unknown command") => {
                        if t0.elapsed() > Duration::from_secs(20) {
                            return Err(EditorError::LanguageHelper("engine.debug.bundleMissing".into()));
                        }
                    }
                    Err(_) => return Err(EditorError::LanguageHelper("engine.lsp.failedRequest".into())),
                }
            }
            if t0.elapsed() > wait {
                return Err(EditorError::LanguageHelper("engine.lsp.slow".into()));
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    }

    /// Keeps the Java helper from idling out while something (a debug session) needs it.
    pub fn touch(&self, helper: &str) {
        for s in self.inner.lock().unwrap().servers.iter().filter(|s| s.helper == helper) {
            *s.last_used.lock().unwrap() = Instant::now();
        }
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
    pub fn implementation(&self, path: &str, line: u32, col: u32) -> Result<Vec<Location>, EditorError> {
        Ok(convert::locations(&self.ask("textDocument/implementation", path, json!({}), line, col)?))
    }
    pub fn symbols(&self, path: &str) -> Result<Vec<DocSymbol>, EditorError> {
        Ok(convert::doc_symbols(&self.ask("textDocument/documentSymbol", path, json!({}), 0, 0)?))
    }
    /// Quick fixes for the range (the helper's own diagnostics that touch it go along, so "Import List" is offered on the error).
    pub fn code_actions(
        &self,
        path: &str,
        line: u32,
        col: u32,
        end_line: u32,
        end_col: u32,
        only: &str,
    ) -> Result<Vec<CodeAction>, EditorError> {
        let s = self.server_for(path)?;
        let uri = convert::path_to_uri(path);
        let diags: Vec<Value> = s
            .client
            .diagnostics
            .lock()
            .unwrap()
            .get(&uri)
            .map(|l| {
                l.iter()
                    .filter(|d| {
                        let (a, b) = (
                            d["range"]["start"]["line"].as_u64().unwrap_or(0) as u32,
                            d["range"]["end"]["line"].as_u64().unwrap_or(0) as u32,
                        );
                        a <= end_line && b >= line
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let mut context = json!({"diagnostics": diags});
        if !only.is_empty() {
            context["only"] = json!([only]);
        }
        let extra = json!({"range": {"start": {"line": line, "character": col}, "end": {"line": end_line, "character": end_col}}, "context": context});
        let v = self.ask("textDocument/codeAction", path, extra, line, col)?;
        Ok(convert::code_actions(&v))
    }
    /// `direction`: `incoming` / `outgoing` (call hierarchy) or `supertypes` / `subtypes` (type hierarchy). The next level is asked
    /// at the place of an item of this answer.
    pub fn hierarchy(&self, path: &str, line: u32, col: u32, direction: &str) -> Result<Vec<HierarchyItem>, EditorError> {
        let (prepare, step, wrapper) = match direction {
            "incoming" => ("textDocument/prepareCallHierarchy", "callHierarchy/incomingCalls", Some("from")),
            "outgoing" => ("textDocument/prepareCallHierarchy", "callHierarchy/outgoingCalls", Some("to")),
            "supertypes" => ("textDocument/prepareTypeHierarchy", "typeHierarchy/supertypes", None),
            "subtypes" => ("textDocument/prepareTypeHierarchy", "typeHierarchy/subtypes", None),
            _ => return Err(EditorError::Internal(format!("bad hierarchy direction: {direction}"))),
        };
        let items = self.ask(prepare, path, json!({}), line, col)?;
        let Some(first) = items.as_array().and_then(|a| a.first()).cloned() else { return Ok(vec![]) };
        let s = self.server_for(path)?;
        let v = s.client.request(step, json!({ "item": first }), ASK_TIMEOUT).map_err(|e| match e.as_str() {
            "stopped" => EditorError::LanguageHelper("engine.lsp.stopped".into()),
            "timeout" => EditorError::LanguageHelper("engine.lsp.slow".into()),
            _ => EditorError::LanguageHelper("engine.lsp.failedRequest".into()),
        })?;
        Ok(convert::hierarchy_items(&v, wrapper))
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
                "implementation": {"linkSupport": true},
                "documentSymbol": {"hierarchicalDocumentSymbolSupport": true},
                "codeAction": {"codeActionLiteralSupport": {"codeActionKind": {"valueSet": ["quickfix", "refactor", "source"]}}, "isPreferredSupport": true},
                "callHierarchy": {},
                "typeHierarchy": {},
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
        "lsp_symbols",
        "lsp_implementation",
        "lsp_code_actions",
        "lsp_hierarchy",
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
        "lsp_install" => {
            // the kind is read from inside the file: the helper or its runtime (Java), Node or the packages (web)
            let (archive, accept) = (s("archive"), args["acceptDifferent"].as_bool().unwrap_or(false));
            match java::archive_kind(Path::new(&archive)) {
                Some(java::Kind::Node | java::Kind::Web) => lsp.install_web_from(&archive, accept).map(|_| Value::Null),
                _ => lsp.install_java_from(&archive, accept).map(|_| Value::Null),
            }
        }
        "lsp_sync" => lsp.sync(&s("path"), &s("text")).map(|_| Value::Null),
        "lsp_complete" => lsp.complete(&s("path"), n("line"), n("col")).map(|v| json!(v)),
        "lsp_hover" => lsp.hover(&s("path"), n("line"), n("col")).map(|v| json!(v)),
        "lsp_definition" => lsp.definition(&s("path"), n("line"), n("col")).map(|v| json!(v)),
        "lsp_references" => lsp.references(&s("path"), n("line"), n("col")).map(|v| json!(v)),
        "lsp_rename" => lsp.rename(&s("path"), n("line"), n("col"), &s("newName")).map(|v| json!(v)),
        "lsp_format" => lsp.format(&s("path")).map(|v| json!(v)),
        "lsp_symbols" => lsp.symbols(&s("path")).map(|v| json!(v)),
        "lsp_implementation" => lsp.implementation(&s("path"), n("line"), n("col")).map(|v| json!(v)),
        "lsp_code_actions" => lsp.code_actions(&s("path"), n("line"), n("col"), n("endLine"), n("endCol"), &s("only")).map(|v| json!(v)),
        "lsp_hierarchy" => lsp.hierarchy(&s("path"), n("line"), n("col"), &s("direction")).map(|v| json!(v)),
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
