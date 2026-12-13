//! The Editor's side of the Hana Harness apps API (contract v1: `docs/areas/ai-harness.md`, Harness `docs/areas/apps-api.md`).
//! Loopback HTTP, `Authorization: Bearer hhk_...`. The Editor keeps no AI key: chat, ghost text, hand-off and a thread's
//! worktree changes all go through Harness. Blocking calls run on the caller's thread; chat streams and the change watcher run
//! on their own threads and reach the UI through the [`Emitter`] (events `ai_chat_chunk`, `harness_changes`).
use crate::contract::*;
use crate::error::EditorError;
use crate::handoff;
use crate::http;
use crate::hunks;
use crate::known::{clean, KnownFolders};
use crate::links;
use crate::scrub::scrub;
use crate::secrets::{Secrets, HARNESS_KEY};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::net::{Shutdown, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Sends an event to the UI (`name`, payload). The shell sets it to Tauri's `emit`.
pub type Emitter = Arc<dyn Fn(&str, Value) + Send + Sync>;

pub const DEFAULT_PORT: u16 = 47655;
const CALL_TIMEOUT: Duration = Duration::from_secs(60);
const CHAT_TIMEOUT: Duration = Duration::from_secs(120);
const EVENTS_TIMEOUT: Duration = Duration::from_secs(45);
/// Each side of a ghost-text request (the contract's cap).
const COMPLETE_CHARS: usize = 8000;
/// One context chip's text, in characters.
const CONTEXT_CHARS: usize = 60_000;

struct Active {
    stream: TcpStream,
    cancelled: Arc<AtomicBool>,
}

pub struct Inner {
    secrets: Arc<dyn Secrets>,
    data_dir: PathBuf,
    known: Arc<KnownFolders>,
    port: Mutex<Option<u16>>,
    emitter: Mutex<Option<Emitter>>,
    history: Mutex<HashMap<String, Vec<(String, String)>>>,
    active: Mutex<HashMap<String, Active>>,
    titles: Mutex<HashMap<String, String>>,
    watching: AtomicBool,
    pub(crate) stop: AtomicBool,
    /// Pairing v1 (`pairing.rs`): where the ask stands, whether this run asked already, and which ask is the live one.
    pub(crate) pair: Mutex<HarnessPairing>,
    pub(crate) pair_asked: AtomicBool,
    pub(crate) pair_gen: std::sync::atomic::AtomicU64,
}

#[derive(Clone)]
pub struct Harness(pub(crate) Arc<Inner>);

/// The words key of an apps-API error kind.
fn words_of(kind: &str) -> &'static str {
    match kind {
        "unauthorized" => "engine.harnessUnauthorized",
        "off" => "engine.harnessOff",
        "no_route" => "engine.harnessNoRoute",
        "limit" => "engine.harnessLimit",
        "busy" => "engine.harnessBusy",
        "too_large" => "engine.harnessTooLarge",
        "bad_request" => "engine.harnessBadRequest",
        "not_found" => "engine.harnessNotFound",
        _ => "engine.harnessInternal",
    }
}

fn err(key: &str) -> EditorError {
    EditorError::Harness(key.into())
}

/// An error reply `{ "error": { "kind", "message" } }` as the Editor's error.
fn api_error(status: u16, body: &str) -> EditorError {
    let kind =
        serde_json::from_str::<Value>(body).ok().and_then(|v| v["error"]["kind"].as_str().map(String::from)).unwrap_or_else(
            || match status {
                401 => "unauthorized".into(),
                403 | 503 => "off".into(),
                _ => "internal".into(),
            },
        );
    if kind == "cancelled" {
        EditorError::Cancelled
    } else {
        err(words_of(&kind))
    }
}

fn io_error(e: &std::io::Error) -> EditorError {
    use std::io::ErrorKind::*;
    match e.kind() {
        ConnectionRefused | ConnectionReset | ConnectionAborted | TimedOut | WouldBlock | NotConnected => err("engine.harnessNotRunning"),
        _ => err("engine.harnessInternal"),
    }
}

/// The status folder's `harness.json` port: `apps_api.port` while Harness listens.
pub(crate) fn port_from_status_file() -> Option<u16> {
    let dir = if cfg!(windows) {
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Hana").join("status")
    } else if cfg!(target_os = "macos") {
        PathBuf::from(std::env::var_os("HOME")?).join("Library").join("Application Support").join("Hana").join("status")
    } else {
        std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local").join("state")))?
            .join("Hana")
            .join("status")
    };
    let v: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("harness.json")).ok()?).ok()?;
    v["apps_api"]["port"].as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p > 0)
}

fn language_of(path: &str) -> &'static str {
    match Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "java" => "java",
        "ts" | "tsx" => "typescript",
        "js" | "jsx" | "mjs" | "cjs" => "javascript",
        "html" | "htm" => "html",
        "css" | "scss" => "css",
        "properties" => "properties",
        "env" => "env",
        "gradle" => "gradle",
        "json" => "json",
        "md" => "markdown",
        "xml" => "xml",
        "yml" | "yaml" => "yaml",
        "rs" => "rust",
        "kt" => "kotlin",
        "sql" => "sql",
        _ => "text",
    }
}

fn last_chars(s: &str, n: usize) -> &str {
    let count = s.chars().count();
    if count <= n {
        return s;
    }
    let skip = count - n;
    &s[s.char_indices().nth(skip).map(|(i, _)| i).unwrap_or(0)..]
}

fn first_chars(s: &str, n: usize) -> &str {
    s.char_indices().nth(n).map(|(i, _)| &s[..i]).unwrap_or(s)
}

/// A link the Editor may hand to the OS: Harness's scheme, `open?v=1`, at most 2,048 characters, no spaces or control characters.
pub fn harness_link_ok(link: &str) -> bool {
    link.starts_with("hanaharness://open?v=1")
        && link.len() <= 2048
        && !link.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"' || c == '^' || c == '`')
}

fn rel_string(p: &Path) -> String {
    p.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/")
}

/// The current git branch from `.git/HEAD` (no process started); `None` when detached or not a repository.
fn branch_of(root: &Path) -> Option<String> {
    let head = std::fs::read_to_string(root.join(".git").join("HEAD")).ok()?;
    head.trim().strip_prefix("ref: refs/heads/").map(String::from)
}

impl Harness {
    pub fn new(secrets: Arc<dyn Secrets>, data_dir: PathBuf, known: Arc<KnownFolders>) -> Harness {
        Harness(Arc::new(Inner {
            secrets,
            data_dir,
            known,
            port: Mutex::new(None),
            emitter: Mutex::new(None),
            history: Mutex::new(HashMap::new()),
            active: Mutex::new(HashMap::new()),
            titles: Mutex::new(HashMap::new()),
            watching: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            pair: Mutex::new(HarnessPairing::idle()),
            pair_asked: AtomicBool::new(false),
            pair_gen: std::sync::atomic::AtomicU64::new(0),
        }))
    }

    pub fn set_emitter(&self, e: Emitter) {
        *self.0.emitter.lock().unwrap_or_else(|x| x.into_inner()) = Some(e);
    }

    /// Tests and a changed setting: use this port instead of the status file / default.
    pub fn set_port(&self, port: u16) {
        *self.0.port.lock().unwrap_or_else(|x| x.into_inner()) = Some(port);
    }

    /// Stops the change watcher (the app is closing).
    pub fn shutdown(&self) {
        self.0.stop.store(true, Ordering::SeqCst);
    }

    pub(crate) fn override_port(&self) -> Option<u16> {
        *self.0.port.lock().unwrap_or_else(|x| x.into_inner())
    }

    fn port(&self) -> u16 {
        self.0.port.lock().unwrap_or_else(|x| x.into_inner()).or_else(port_from_status_file).unwrap_or(DEFAULT_PORT)
    }

    pub(crate) fn key(&self) -> Result<String, EditorError> {
        self.0.secrets.get(HARNESS_KEY).filter(|k| !k.is_empty()).ok_or_else(|| err("engine.harnessNoKey"))
    }

    pub fn emit(&self, name: &str, payload: Value) {
        if let Some(e) = self.0.emitter.lock().unwrap_or_else(|x| x.into_inner()).clone() {
            e(name, payload);
        }
    }

    /// One JSON call: `POST /v1/<call>` with `v: 1` added to the body.
    fn call(&self, call: &str, mut body: Value) -> Result<Value, EditorError> {
        let key = self.key()?;
        body["v"] = json!(1);
        let r = http::send(self.port(), "POST", &format!("/v1/{call}"), &key, Some(&body.to_string()), CALL_TIMEOUT)
            .map_err(|e| io_error(&e))?;
        let status = r.status;
        let text = r.text().map_err(|e| io_error(&e))?;
        if status != 200 {
            return Err(api_error(status, &text));
        }
        serde_json::from_str(&text).map_err(|_| err("engine.harnessInternal"))
    }

    // ---- key and status

    pub fn set_key(&self, key: &str) -> Result<(), EditorError> {
        let key = key.trim();
        if !key.starts_with("hhk_") || key.len() < 12 || key.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(err("engine.harnessKeyShape"));
        }
        self.0.secrets.set(HARNESS_KEY, key).map_err(EditorError::Settings)
    }

    pub fn forget_key(&self) -> Result<(), EditorError> {
        self.0.secrets.delete(HARNESS_KEY).map_err(EditorError::Settings)
    }

    /// Is Harness answering with our key? Opens the event stream and waits for `hello` (the cheapest authenticated call).
    pub fn status(&self) -> HarnessStatus {
        let mut s = HarnessStatus {
            running: false,
            chat_model: None,
            models: Vec::new(),
            completion_model: None,
            used_today: None,
            key_set: false,
            reason: None,
            version: None,
        };
        let key = match self.key() {
            Ok(k) => k,
            Err(_) => {
                s.reason = Some("engine.harnessNoKey".into());
                return s;
            }
        };
        s.key_set = true;
        match http::send(self.port(), "GET", "/v1/events", &key, None, Duration::from_secs(3)) {
            Err(e) => {
                s.reason = Some(match io_error(&e) {
                    EditorError::Harness(k) => k,
                    _ => "engine.harnessNotRunning".into(),
                })
            }
            Ok(r) if r.status != 200 => {
                let status = r.status;
                let body = r.text().unwrap_or_default();
                if let EditorError::Harness(k) = api_error(status, &body) {
                    s.reason = Some(k);
                }
            }
            Ok(r) => {
                let mut hello = None;
                let _ = r.events(|e, d| {
                    if e == "hello" {
                        hello = serde_json::from_str::<Value>(d).ok();
                    }
                    false
                });
                s.running = hello.is_some();
                s.version = hello.and_then(|h| h["app_version"].as_str().map(String::from));
                if !s.running {
                    s.reason = Some("engine.harnessNotRunning".into());
                } else {
                    self.start_watcher();
                    self.fill_models(&key, &mut s);
                }
            }
        }
        s
    }

    /// `GET /v1/status` (models + calls today for Settings > AI). A Harness without it (older) just leaves the fields empty.
    fn fill_models(&self, key: &str, s: &mut HarnessStatus) {
        let Ok(r) = http::send(self.port(), "GET", "/v1/status", key, None, Duration::from_secs(3)) else { return };
        if r.status != 200 {
            return;
        }
        let Some(v) = r.text().ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { return };
        s.chat_model = v["chat"]["model"].as_str().map(String::from);
        s.models = v["chat"]["models"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|m| {
                        Some(HarnessModel {
                            id: m["id"].as_str()?.to_string(),
                            label: m["label"].as_str().or(m["id"].as_str())?.to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        s.completion_model = v["completion"]["model"].as_str().map(String::from);
        s.used_today = v["usage_today"]["tokens"]
            .as_u64()
            .map(|n| n.to_string())
            .or_else(|| v["usage_today"]["calls"].as_u64().map(|n| n.to_string()));
    }

    // ---- chat

    fn context(&self, chips: &[ContextChip]) -> Result<Vec<Value>, EditorError> {
        let mut out = Vec::new();
        for c in chips {
            let abs = Path::new(&c.path);
            let (_, rel) = self.0.known.root_of(abs).ok_or_else(|| EditorError::NotFound("engine.outsideProject".into()))?;
            let text = match &c.text {
                Some(t) if c.kind == "selection" && c.from_line.is_some() => {
                    // the UI sent the selected text itself (it may not be saved yet)
                    let t = first_chars(&scrub(t), CONTEXT_CHARS).to_string();
                    out.push(json!({ "kind": "selection", "path": rel_string(&rel), "text": t, "from": c.from_line, "to": c.to_line }));
                    continue;
                }
                Some(t) => t.clone(),
                None => std::fs::read_to_string(abs).map_err(|e| EditorError::File(e.to_string()))?,
            };
            let (text, from, to) = if c.kind == "selection" {
                let (a, b) = (c.from_line.unwrap_or(1).max(1), c.to_line.unwrap_or(u32::MAX));
                let part: Vec<&str> = text.lines().skip(a as usize - 1).take((b.saturating_sub(a) as usize).saturating_add(1)).collect();
                (part.join("\n"), Some(a), c.to_line)
            } else {
                (text, None, None)
            };
            let text = first_chars(&scrub(&text), CONTEXT_CHARS).to_string();
            let mut v = json!({ "kind": if c.kind == "selection" { "selection" } else { "file" }, "path": rel_string(&rel), "text": text });
            if let Some(f) = from {
                v["from"] = json!(f);
            }
            if let Some(t) = to {
                v["to"] = json!(t);
            }
            out.push(v);
        }
        Ok(out)
    }

    /// Starts a chat turn: returns at once, the answer arrives as `ai_chat_chunk` events (`done` ends it; `error` is a words key).
    pub fn chat_send(&self, req: &AiChatRequest) -> Result<(), EditorError> {
        let key = self.key()?;
        if req.session_id.is_empty() || req.session_id.chars().count() > 64 {
            return Err(err("engine.harnessBadRequest"));
        }
        if self.0.active.lock().unwrap_or_else(|x| x.into_inner()).contains_key(&req.session_id) {
            return Err(err("engine.harnessBusy"));
        }
        let context = self.context(&req.context)?;
        let mut messages: Vec<Value> = self
            .0
            .history
            .lock()
            .unwrap_or_else(|x| x.into_inner())
            .get(&req.session_id)
            .map(|h| h.iter().map(|(r, t)| json!({ "role": r, "text": t })).collect())
            .unwrap_or_default();
        messages.push(json!({ "role": "user", "text": req.text }));
        let mut body = json!({ "v": 1, "session": req.session_id, "messages": messages, "context": context });
        if let Some(m) = req.model.as_deref().filter(|m| !m.is_empty() && m.chars().count() <= 120) {
            body["model"] = json!(m);
        }
        let r = http::send(self.port(), "POST", "/v1/ai_chat", &key, Some(&body.to_string()), CHAT_TIMEOUT).map_err(|e| io_error(&e))?;
        if r.status != 200 {
            let status = r.status;
            return Err(api_error(status, &r.text().unwrap_or_default()));
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        if let Ok(stream) = r.stream.try_clone() {
            self.0
                .active
                .lock()
                .unwrap_or_else(|x| x.into_inner())
                .insert(req.session_id.clone(), Active { stream, cancelled: cancelled.clone() });
        }
        let (me, sid, asked) = (self.clone(), req.session_id.clone(), req.text.clone());
        std::thread::spawn(move || {
            let (mut answer, mut finished, mut failed) = (String::new(), false, None::<String>);
            let started = std::time::Instant::now();
            let log = |line: String| crate::diag::log(&me.0.data_dir, &line);
            log(format!("ai_chat {sid}: stream open"));
            let read = r.events(|event, data| {
                // event name, size and time only: never the text
                log(format!("ai_chat {sid}: {event} {} bytes at {} ms", data.len(), started.elapsed().as_millis()));
                let v: Value = serde_json::from_str(data).unwrap_or(Value::Null);
                match event {
                    "delta" => {
                        let t = v["text"].as_str().unwrap_or("");
                        answer.push_str(t);
                        me.emit("ai_chat_chunk", json!({ "session_id": sid, "text": t, "done": false, "error": null }));
                    }
                    "reset" => {
                        answer.clear();
                        me.emit("ai_chat_chunk", json!({ "session_id": sid, "text": "", "done": false, "error": null, "reset": true }));
                    }
                    "done" => {
                        finished = true;
                        return false;
                    }
                    "error" => {
                        failed = Some(words_of(v["kind"].as_str().unwrap_or("internal")).to_string());
                        return false;
                    }
                    _ => {}
                }
                true
            });
            if finished && answer.trim().is_empty() {
                // `done` with no text at all: say so instead of an empty answer nobody can explain
                failed = Some("engine.harnessEmpty".into());
                finished = false;
            }
            log(format!("ai_chat {sid}: end finished={finished} error={failed:?} text={} chars", answer.chars().count()));
            if finished {
                me.0.history
                    .lock()
                    .unwrap_or_else(|x| x.into_inner())
                    .entry(sid.clone())
                    .or_default()
                    .extend([("user".to_string(), asked), ("assistant".to_string(), answer)]);
            } else if failed.is_none() && !cancelled.load(Ordering::SeqCst) {
                // the stream broke before `done`
                failed = Some(match read {
                    Err(e) => match io_error(&e) {
                        EditorError::Harness(k) => k,
                        _ => "engine.harnessInternal".into(),
                    },
                    Ok(()) => "engine.harnessInternal".into(),
                });
            }
            me.0.active.lock().unwrap_or_else(|x| x.into_inner()).remove(&sid);
            me.emit("ai_chat_chunk", json!({ "session_id": sid, "text": "", "done": true, "error": failed }));
        });
        Ok(())
    }

    /// Stops a chat answer (closes the stream and tells Harness) or a pending ghost-text call with that id.
    pub fn cancel(&self, id: &str) -> Result<(), EditorError> {
        if let Some(a) = self.0.active.lock().unwrap_or_else(|x| x.into_inner()).get(id) {
            a.cancelled.store(true, Ordering::SeqCst);
            let _ = a.stream.shutdown(Shutdown::Both);
        }
        match self.call("cancel", json!({ "id": id })) {
            Ok(_) | Err(EditorError::Cancelled) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Forgets the history of a session (a new chat, or "clear").
    pub fn forget_session(&self, id: &str) {
        self.0.history.lock().unwrap_or_else(|x| x.into_inner()).remove(id);
    }

    // ---- ghost text

    /// One completion for the cursor. `None` when there is nothing to add or a newer call took over.
    pub fn complete(&self, req: &AiCompleteRequest) -> Result<Option<AiCompletion>, EditorError> {
        let rel = self.0.known.root_of(Path::new(&req.path)).map(|(_, r)| rel_string(&r));
        let mut body = json!({
            "id": req.request_id,
            "language": language_of(&req.path),
            "prefix": last_chars(&scrub(&req.prefix), COMPLETE_CHARS),
            "suffix": first_chars(&scrub(&req.suffix), COMPLETE_CHARS),
        });
        if let Some(p) = rel {
            body["path"] = json!(p);
        }
        match self.call("ai_complete", body) {
            Ok(v) => Ok(v["text"].as_str().filter(|t| !t.trim().is_empty()).map(|t| AiCompletion { text: t.to_string() })),
            Err(EditorError::Cancelled) => Ok(None),
            Err(e) => Err(e),
        }
    }

    // ---- hand-off

    /// "Open in Hana Harness": the OS opens a `hanaharness://open?v=1...` link (Harness registers the scheme). Only that scheme
    /// and shape, never a shell string: the link goes to the system opener as one argument.
    pub fn open_link(&self, link: &str) -> Result<(), EditorError> {
        if !harness_link_ok(link) {
            return Err(err("engine.linkBad"));
        }
        let mut cmd = if cfg!(windows) {
            let mut c = crate::proc::quiet("rundll32");
            c.args(["url.dll,FileProtocolHandler", link]);
            c
        } else if cfg!(target_os = "macos") {
            let mut c = crate::proc::quiet("open");
            c.arg(link);
            c
        } else {
            let mut c = crate::proc::quiet("xdg-open");
            c.arg(link);
            c
        };
        cmd.spawn().map(|_| ()).map_err(|_| err("engine.harnessNotRunning"))
    }

    pub fn hand_off(&self, req: &HandOffRequest) -> Result<HandOffResult, EditorError> {
        let abs = Path::new(&req.file);
        let (root, rel) = self.0.known.root_of(abs).ok_or_else(|| EditorError::NotFound("engine.outsideProject".into()))?;
        let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let link = links::build(&req.file, req.from_line, None);
        let branch = branch_of(&root);
        let text = handoff::build(&handoff::Parts {
            project: &name,
            file: &rel_string(&rel),
            lines: req.from_line.map(|a| (a, req.to_line.unwrap_or(a))),
            branch: branch.as_deref(),
            java: None,
            link: link.as_deref(),
            text: &req.text,
            problems: &req.problems,
            now: handoff::now_secs(),
        });
        let v = self.call("create_task", json!({ "handoff": text, "folder": root.to_string_lossy() }))?;
        Ok(HandOffResult { thread_link: v["link"].as_str().map(String::from) })
    }

    // ---- Harness edits live

    pub fn threads(&self, path: &str) -> Result<Vec<HarnessThread>, EditorError> {
        let v = self.call("threads_for_folder", json!({ "path": path }))?;
        let mut out = Vec::new();
        for t in v["threads"].as_array().cloned().unwrap_or_default() {
            let th = HarnessThread {
                id: t["id"].as_str().unwrap_or("").into(),
                title: t["title"].as_str().unwrap_or("").into(),
                status: t["status"].as_str().unwrap_or("").into(),
                project: t["project"].as_str().unwrap_or("").into(),
                worktree: t["worktree"].as_str().map(String::from),
                updated: t["updated"].as_str().unwrap_or("").into(),
            };
            self.0.titles.lock().unwrap_or_else(|x| x.into_inner()).insert(th.id.clone(), th.title.clone());
            out.push(th);
        }
        Ok(out)
    }

    fn seen_path(&self) -> PathBuf {
        self.0.data_dir.join("harness-seen.json")
    }

    fn seen(&self) -> BTreeMap<String, Vec<String>> {
        std::fs::read_to_string(self.seen_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }

    fn mark_seen(&self, thread: &str, hunk: &str) {
        let mut all = self.seen();
        let list = all.entry(thread.to_string()).or_default();
        if !list.iter().any(|h| h == hunk) {
            list.push(hunk.to_string());
            let keep = list.len().saturating_sub(500);
            list.drain(..keep);
        }
        let _ = std::fs::create_dir_all(&self.0.data_dir);
        let _ = std::fs::write(self.seen_path(), serde_json::to_string(&all).unwrap_or_default());
    }

    pub fn changes(&self, thread: &str) -> Result<HarnessChanges, EditorError> {
        let v = self.call("thread_changes", json!({ "thread": thread }))?;
        let seen = self.seen().remove(thread).unwrap_or_default();
        let (mut files, mut hs) = (Vec::new(), Vec::new());
        for f in v["files"].as_array().cloned().unwrap_or_default() {
            // `path` is relative to the file's repository; the workspace is laid out like the folder, so repo/path is the path in it
            let rel = f["path"].as_str().unwrap_or("");
            let path = match f["repo"].as_str() {
                Some(r) if !r.is_empty() && r != "." => format!("{}/{rel}", r.trim_end_matches('/')),
                _ => rel.to_string(),
            };
            files.push(ChangedFile {
                path: path.clone(),
                status: match f["status"].as_str().unwrap_or("modified") {
                    "added" => "A",
                    "deleted" => "D",
                    "renamed" => "R",
                    _ => "M",
                }
                .into(),
                staged: false,
            });
            for h in f["hunks"].as_array().cloned().unwrap_or_default() {
                let text = h["text"].as_str().unwrap_or("");
                let id = h["id"].as_str().map(String::from).unwrap_or_else(|| hunks::id_of(&path, text));
                hs.push(HarnessHunk {
                    decided: seen.contains(&id),
                    id,
                    path: path.clone(),
                    hunk: DiffHunk {
                        old_start: h["old_start"].as_u64().unwrap_or(0) as u32,
                        new_start: h["new_start"].as_u64().unwrap_or(0) as u32,
                        lines: hunks::parse(text),
                    },
                });
            }
        }
        let title = self.0.titles.lock().unwrap_or_else(|x| x.into_inner()).get(thread).cloned().unwrap_or_else(|| thread.to_string());
        Ok(HarnessChanges {
            thread_id: thread.into(),
            thread_title: title,
            worktree: v["worktree"].as_str().unwrap_or("").into(),
            files,
            hunks: hs,
        })
    }

    /// รับ = mark seen. ไม่รับ = write the revert of that hunk into the thread's worktree (only inside a `.hana-worktrees`
    /// folder, only a relative path without `..`); a hunk that moved on is refused, never forced.
    pub fn decide(&self, thread: &str, hunk: &str, accept: bool) -> Result<(), EditorError> {
        let ch = self.changes(thread)?;
        let h = ch.hunks.iter().find(|h| h.id == hunk).ok_or_else(|| EditorError::NotFound("engine.hunkGone".into()))?;
        if accept {
            self.mark_seen(thread, hunk);
            return Ok(());
        }
        let wt = clean(Path::new(&ch.worktree))
            .filter(|p| p.components().any(|c| c.as_os_str() == ".hana-worktrees"))
            .ok_or_else(|| EditorError::NotFound("engine.outsideProject".into()))?;
        let rel = Path::new(&h.path);
        if rel.is_absolute() || clean(rel).is_none() {
            return Err(EditorError::NotFound("engine.outsideProject".into()));
        }
        let file = wt.join(rel);
        let before = std::fs::read(&file).map_err(|e| EditorError::File(e.to_string()))?;
        let text = String::from_utf8(before).map_err(|_| EditorError::File("engine.notText".into()))?;
        let reverted = hunks::revert(&text, &h.hunk.lines, h.hunk.new_start)?;
        let tmp = file.with_extension("hana-editor.tmp");
        std::fs::write(&tmp, reverted).map_err(|e| EditorError::File(e.to_string()))?;
        std::fs::rename(&tmp, &file).map_err(|e| EditorError::File(e.to_string()))?;
        self.mark_seen(thread, hunk);
        Ok(())
    }

    // ---- the change stream

    /// One background thread reads `GET /v1/events` while a key is set and forwards `thread_changed` as `harness_changes`.
    /// It reconnects with a growing wait (5 s up to 60 s) and ends with the app.
    fn start_watcher(&self) {
        if self.0.watching.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let mut wait = 5u64;
            while !me.0.stop.load(Ordering::SeqCst) {
                let mut got_any = false;
                if let Ok(key) = me.key() {
                    if let Ok(r) = http::send(me.port(), "GET", "/v1/events", &key, None, EVENTS_TIMEOUT) {
                        if r.status == 200 {
                            let m = me.clone();
                            let _ = r.events(|event, data| {
                                got_any = true;
                                if event == "thread_changed" {
                                    if let Some(t) =
                                        serde_json::from_str::<Value>(data).ok().and_then(|v| v["thread"].as_str().map(String::from))
                                    {
                                        m.emit("harness_changes", json!({ "thread_id": t }));
                                    }
                                }
                                !m.0.stop.load(Ordering::SeqCst)
                            });
                        }
                    }
                }
                if got_any {
                    wait = 5;
                }
                for _ in 0..wait {
                    if me.0.stop.load(Ordering::SeqCst) {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(1));
                }
                wait = (wait * 2).min(60);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::http::fake;
    use super::*;
    use crate::secrets::MemorySecrets;

    fn harness(port: u16, known: &[&Path], key: Option<&str>) -> Harness {
        let secrets = Arc::new(MemorySecrets::default());
        if let Some(k) = key {
            secrets.set(HARNESS_KEY, k).unwrap();
        }
        let kf = Arc::new(KnownFolders::default());
        for k in known {
            kf.add(k);
        }
        let dir = std::env::temp_dir().join(format!("hana-editor-hz-{port}-{}", std::process::id()));
        let h = Harness::new(secrets, dir, kf);
        h.set_port(port);
        h
    }

    fn collect_events(h: &Harness) -> Arc<Mutex<Vec<(String, Value)>>> {
        let got = Arc::new(Mutex::new(Vec::new()));
        let g = got.clone();
        h.set_emitter(Arc::new(move |n, v| g.lock().unwrap().push((n.to_string(), v))));
        got
    }

    fn wait_for(got: &Arc<Mutex<Vec<(String, Value)>>>, f: impl Fn(&[(String, Value)]) -> bool) {
        for _ in 0..200 {
            if f(&got.lock().unwrap()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("timed out: {:?}", got.lock().unwrap());
    }

    #[test]
    fn key_must_look_like_a_harness_key_and_no_key_says_so() {
        let h = harness(1, &[], None);
        assert_eq!(h.set_key("sk-nope"), Err(err("engine.harnessKeyShape")));
        assert_eq!(h.set_key("hhk_abc def ghi jkl"), Err(err("engine.harnessKeyShape")));
        assert_eq!(
            h.chat_send(&AiChatRequest { session_id: "s".into(), text: "x".into(), context: vec![], model: None }),
            Err(err("engine.harnessNoKey"))
        );
        let s = h.status();
        assert!(!s.running && !s.key_set && s.reason.as_deref() == Some("engine.harnessNoKey"));
        h.set_key(" hhk_0123456789abcdef ").unwrap();
        assert!(h.status().key_set);
        h.forget_key().unwrap();
        assert!(!h.status().key_set);
    }

    #[test]
    fn status_reads_hello_and_names_why_not() {
        let (port, _) = fake::start(|r| match r.auth.as_str() {
            "Bearer hhk_good_key_123" => fake::sse(&[("hello", r#"{"v":1,"app_version":"0.1.0-dev.1"}"#)]),
            _ => fake::json(401, r#"{"error":{"kind":"unauthorized","message":"no"}}"#),
        });
        let ok = harness(port, &[], Some("hhk_good_key_123")).status();
        assert!(ok.running && ok.version.as_deref() == Some("0.1.0-dev.1") && ok.reason.is_none());
        let bad = harness(port, &[], Some("hhk_other_key_123")).status();
        assert!(!bad.running && bad.reason.as_deref() == Some("engine.harnessUnauthorized"));
        // nothing listens on this port
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let dead = l.local_addr().unwrap().port();
        drop(l);
        assert_eq!(harness(dead, &[], Some("hhk_good_key_123")).status().reason.as_deref(), Some("engine.harnessNotRunning"));
    }

    #[test]
    fn status_adds_models_and_usage_when_harness_has_the_status_call() {
        let (port, _) = fake::start(|r| {
            if r.path == "/v1/status" {
                fake::json(
                    200,
                    r#"{"v":1,"harness_version":"x","chat":{"route":"Claude","model":"sonnet","models":[{"id":"claude-opus-5-5","label":"Claude Opus"},{"id":"claude-sonnet-5-5","label":"Claude Sonnet"}]},"completion":{"model":"haiku"},"usage_today":{"calls":3,"tokens":1200}}"#,
                )
            } else {
                fake::sse(&[("hello", r#"{"v":1,"app_version":"0.1.0-dev.1"}"#)])
            }
        });
        let s = harness(port, &[], Some("hhk_good_key_123")).status();
        assert!(s.running);
        assert_eq!(
            (s.chat_model.as_deref(), s.completion_model.as_deref(), s.used_today.as_deref()),
            (Some("sonnet"), Some("haiku"), Some("1200"))
        );
        assert_eq!(
            s.models.iter().map(|m| (m.id.as_str(), m.label.as_str())).collect::<Vec<_>>(),
            [("claude-opus-5-5", "Claude Opus"), ("claude-sonnet-5-5", "Claude Sonnet")]
        );
    }

    #[test]
    fn the_model_picked_for_a_chat_goes_to_harness_and_none_sends_nothing() {
        let (port, seen) = fake::start(|_| fake::sse(&[("delta", r#"{"text":"ok"}"#), ("done", "{}")]));
        let h = harness(port, &[], Some("hhk_good_key_123"));
        let got = collect_events(&h);
        h.chat_send(&AiChatRequest { session_id: "m1".into(), text: "q".into(), context: vec![], model: Some("claude-opus-5-5".into()) })
            .unwrap();
        wait_for(&got, |e| e.iter().any(|(_, v)| v["done"] == true));
        h.chat_send(&AiChatRequest { session_id: "m2".into(), text: "q".into(), context: vec![], model: None }).unwrap();
        wait_for(&got, |e| e.iter().filter(|(_, v)| v["done"] == true).count() == 2);
        let bodies: Vec<Value> =
            seen.lock().unwrap().iter().filter(|r| r.path == "/v1/ai_chat").map(|r| serde_json::from_str(&r.body).unwrap()).collect();
        assert_eq!(bodies[0]["model"], "claude-opus-5-5");
        assert!(bodies[1].get("model").is_none());
    }

    #[test]
    fn a_reset_drops_the_text_so_far_and_the_history_keeps_only_the_final_answer() {
        let (port, seen) = fake::start(|_| {
            fake::sse(&[
                ("delta", r#"{"text":"half"}"#),
                ("reset", "{}"),
                ("delta", r#"{"text":"whole"}"#),
                ("usage", r#"{"input":1,"output":2}"#),
                ("done", "{}"),
            ])
        });
        let h = harness(port, &[], Some("hhk_good_key_123"));
        let got = collect_events(&h);
        h.chat_send(&AiChatRequest { session_id: "r1".into(), text: "q".into(), context: vec![], model: None }).unwrap();
        wait_for(&got, |e| e.iter().any(|(_, v)| v["done"] == true));
        assert!(got.lock().unwrap().iter().any(|(_, v)| v["reset"] == true));
        h.chat_send(&AiChatRequest { session_id: "r1".into(), text: "again".into(), context: vec![], model: None }).unwrap();
        wait_for(&got, |e| e.iter().filter(|(_, v)| v["done"] == true).count() == 2);
        let body: Value = serde_json::from_str(&seen.lock().unwrap().last().unwrap().body).unwrap();
        assert_eq!(body["messages"][1]["text"], "whole");
    }

    #[test]
    fn chat_streams_chunks_keeps_history_and_sends_context() {
        let dir = std::env::temp_dir().join(format!("hana-editor-chat-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/A.java"), "line1\nline2 password=hunter2hunter2\nline3\nline4\n").unwrap();
        let (port, seen) = fake::start(|_| {
            fake::sse(&[
                ("delta", r#"{"text":"สวัส"}"#),
                ("delta", r#"{"text":"ดี"}"#),
                ("usage", r#"{"input":1,"output":1}"#),
                ("done", "{}"),
            ])
        });
        let h = harness(port, &[&dir], Some("hhk_good_key_123"));
        let got = collect_events(&h);
        let chip = ContextChip {
            kind: "selection".into(),
            path: dir.join("src/A.java").to_string_lossy().into(),
            from_line: Some(2),
            to_line: Some(3),
            text: None,
        };
        h.chat_send(&AiChatRequest { session_id: "s1".into(), text: "ทำไม".into(), context: vec![chip], model: None }).unwrap();
        wait_for(&got, |e| e.iter().any(|(_, v)| v["done"] == true));
        let ev = got.lock().unwrap().clone();
        let text: String = ev.iter().filter(|(n, _)| n == "ai_chat_chunk").map(|(_, v)| v["text"].as_str().unwrap().to_string()).collect();
        assert_eq!(text, "สวัสดี");
        assert_eq!(ev.last().unwrap().1["error"], Value::Null);
        let body: Value = serde_json::from_str(&seen.lock().unwrap()[0].body).unwrap();
        assert_eq!(body["session"], "s1");
        assert_eq!(body["context"][0]["path"], "src/A.java");
        assert_eq!(body["context"][0]["text"], "line2 password=[hidden]\nline3");
        assert_eq!((body["context"][0]["from"].clone(), body["context"][0]["to"].clone()), (json!(2), json!(3)));
        // the second turn carries the first
        h.chat_send(&AiChatRequest { session_id: "s1".into(), text: "ต่อ".into(), context: vec![], model: None }).unwrap();
        wait_for(&got, |e| e.iter().filter(|(_, v)| v["done"] == true).count() == 2);
        let body2: Value = serde_json::from_str(&seen.lock().unwrap()[1].body).unwrap();
        let roles: Vec<&str> = body2["messages"].as_array().unwrap().iter().map(|m| m["role"].as_str().unwrap()).collect();
        assert_eq!(roles, ["user", "assistant", "user"]);
        assert_eq!(body2["messages"][1]["text"], "สวัสดี");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_chat_error_event_is_a_words_key_and_context_outside_the_project_is_refused() {
        let (port, _) = fake::start(|_| fake::sse(&[("error", r#"{"kind":"limit","message":"x"}"#)]));
        let h = harness(port, &[Path::new("/work/p")], Some("hhk_good_key_123"));
        let got = collect_events(&h);
        h.chat_send(&AiChatRequest { session_id: "s".into(), text: "x".into(), context: vec![], model: None }).unwrap();
        wait_for(&got, |e| e.iter().any(|(_, v)| v["done"] == true));
        assert_eq!(got.lock().unwrap().last().unwrap().1["error"], "engine.harnessLimit");
        let out = ContextChip { kind: "file".into(), path: "/etc/passwd".into(), from_line: None, to_line: None, text: None };
        assert_eq!(
            h.chat_send(&AiChatRequest { session_id: "t".into(), text: "x".into(), context: vec![out], model: None }),
            Err(EditorError::NotFound("engine.outsideProject".into()))
        );
    }

    #[test]
    fn ghost_text_trims_the_sides_and_a_cancelled_call_is_none() {
        let (port, seen) = fake::start(|r| {
            if r.body.contains("\"id\":\"old\"") {
                fake::json(499, r#"{"error":{"kind":"cancelled","message":"x"}}"#)
            } else {
                fake::json(200, r#"{"text":"toCommand());","route":"r"}"#)
            }
        });
        let h = harness(port, &[Path::new("/work/p")], Some("hhk_good_key_123"));
        let req = AiCompleteRequest {
            request_id: "n1".into(),
            path: "/work/p/src/A.java".into(),
            prefix: "a".repeat(9000),
            suffix: "b".repeat(9000),
        };
        assert_eq!(h.complete(&req).unwrap(), Some(AiCompletion { text: "toCommand());".into() }));
        let b: Value = serde_json::from_str(&seen.lock().unwrap()[0].body).unwrap();
        assert_eq!(
            (
                b["prefix"].as_str().unwrap().len(),
                b["suffix"].as_str().unwrap().len(),
                b["language"].as_str().unwrap(),
                b["path"].as_str().unwrap()
            ),
            (8000, 8000, "java", "src/A.java")
        );
        assert_eq!(h.complete(&AiCompleteRequest { request_id: "old".into(), ..req }).unwrap(), None);
    }

    #[test]
    fn hand_off_sends_the_v1_text_and_the_project_folder_and_returns_the_link() {
        let dir = std::env::temp_dir().join(format!("hana-editor-ho-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".git")).unwrap();
        std::fs::write(dir.join(".git/HEAD"), "ref: refs/heads/feature/ORD-412\n").unwrap();
        let (port, seen) = fake::start(|_| fake::json(200, r#"{"thread":"t9","link":"hanaharness://open?v=1&thread=t9"}"#));
        let h = harness(port, &[&dir], Some("hhk_good_key_123"));
        let file = dir.join("src/A.java").to_string_lossy().to_string();
        let r = h
            .hand_off(&HandOffRequest {
                file: file.clone(),
                from_line: Some(24),
                to_line: Some(27),
                text: "x = 1; // token=abcdefabcdef1234".into(),
                problems: vec![],
            })
            .unwrap();
        assert_eq!(r.thread_link.as_deref(), Some("hanaharness://open?v=1&thread=t9"));
        let b: Value = serde_json::from_str(&seen.lock().unwrap()[0].body).unwrap();
        let t = b["handoff"].as_str().unwrap();
        assert!(t.starts_with("=== Hana Editor hand-off v1 ===\nkind: editor\nproject: hana-editor-ho-"));
        assert!(
            t.contains("file: src/A.java")
                && t.contains("lines: 24-27")
                && t.contains("branch: feature/ORD-412")
                && t.contains("link: hanaeditor://open?v=1&path=")
        );
        assert!(!t.contains("abcdefabcdef1234") && !t.contains(&dir.to_string_lossy().to_string()));
        assert_eq!(b["folder"], dir.to_string_lossy().to_string());
        assert_eq!(
            h.hand_off(&HandOffRequest { file: "/etc/passwd".into(), from_line: None, to_line: None, text: "".into(), problems: vec![] }),
            Err(EditorError::NotFound("engine.outsideProject".into()))
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn changes_reply(worktree: &str) -> Vec<u8> {
        let hunk = "@@ -2,2 +2,2 @@\n a\n-old\n+new\n";
        fake::json(200, &json!({ "etag": "e1", "worktree": worktree, "base": "main", "files": [{ "path": "src/A.txt", "status": "modified", "hunks": [{ "id": "h1", "old_start": 2, "old_lines": 2, "new_start": 2, "new_lines": 2, "text": hunk }] }] }).to_string())
    }

    #[test]
    fn changes_become_hunks_accept_marks_seen_reject_writes_the_revert() {
        let wt = std::env::temp_dir().join(format!("hana-editor-wt-{}", std::process::id())).join(".hana-worktrees").join("t1");
        std::fs::create_dir_all(wt.join("src")).unwrap();
        std::fs::write(wt.join("src/A.txt"), "top\na\nnew\nend\n").unwrap();
        let wts = wt.to_string_lossy().to_string();
        let (port, _) = fake::start(move |r| if r.path.ends_with("thread_changes") { changes_reply(&wts) } else { fake::json(404, "{}") });
        let h = harness(port, &[], Some("hhk_good_key_123"));
        let c = h.changes("t1").unwrap();
        assert_eq!((c.thread_id.as_str(), c.hunks.len(), c.files[0].status.as_str(), c.hunks[0].decided), ("t1", 1, "M", false));
        assert_eq!(c.hunks[0].hunk.lines.iter().map(|l| l.kind.as_str()).collect::<Vec<_>>(), ["context", "remove", "add"]);
        h.decide("t1", "h1", true).unwrap();
        assert!(h.changes("t1").unwrap().hunks[0].decided);
        assert_eq!(std::fs::read_to_string(wt.join("src/A.txt")).unwrap(), "top\na\nnew\nend\n");
        h.decide("t1", "h1", false).unwrap();
        assert_eq!(std::fs::read_to_string(wt.join("src/A.txt")).unwrap(), "top\na\nold\nend\n");
        // asking again finds the lines changed: refused, file untouched
        assert_eq!(h.decide("t1", "h1", false), Err(EditorError::Harness("engine.hunkMoved".into())));
        assert_eq!(h.decide("t1", "nope", false), Err(EditorError::NotFound("engine.hunkGone".into())));
        let _ = std::fs::remove_dir_all(wt.ancestors().nth(2).unwrap());
    }

    #[test]
    fn reject_never_writes_outside_a_worktree_folder() {
        let dir = std::env::temp_dir().join(format!("hana-editor-out-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/A.txt"), "top\na\nnew\nend\n").unwrap();
        let wts = dir.to_string_lossy().to_string();
        let (port, _) = fake::start(move |_| changes_reply(&wts));
        let h = harness(port, &[], Some("hhk_good_key_123"));
        assert_eq!(h.decide("t", "h1", false), Err(EditorError::NotFound("engine.outsideProject".into())));
        assert_eq!(std::fs::read_to_string(dir.join("src/A.txt")).unwrap(), "top\na\nnew\nend\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_change_stream_becomes_harness_changes_events() {
        let (port, _) =
            fake::start(|_| fake::sse(&[("hello", r#"{"v":1,"app_version":"x"}"#), ("thread_changed", r#"{"thread":"t7","etag":"e"}"#)]));
        let h = harness(port, &[], Some("hhk_good_key_123"));
        let got = collect_events(&h);
        assert!(h.status().running);
        wait_for(&got, |e| e.iter().any(|(n, v)| n == "harness_changes" && v["thread_id"] == "t7"));
        h.shutdown();
    }

    #[test]
    fn threads_are_listed_and_remember_titles() {
        let (port, _) = fake::start(|_| {
            fake::json(
                200,
                r#"{"threads":[{"id":"t1","title":"ORD-412 สร้างคำสั่งซื้อ","status":"working","project":"order","updated":"2026-12-11T10:00:00Z"}]}"#,
            )
        });
        let h = harness(port, &[], Some("hhk_good_key_123"));
        let t = h.threads("/work/order-service").unwrap();
        assert_eq!((t[0].id.as_str(), t[0].status.as_str(), t[0].worktree.clone()), ("t1", "working", None));
        assert_eq!(h.0.titles.lock().unwrap().get("t1").unwrap(), "ORD-412 สร้างคำสั่งซื้อ");
    }

    #[test]
    fn a_selection_sent_by_the_ui_is_used_as_it_is_in_the_editor() {
        let dir = std::env::temp_dir().join(format!("hana-editor-sel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("A.java"), "on disk\n").unwrap();
        let (port, seen) = fake::start(|_| fake::sse(&[("done", "{}")]));
        let h = harness(port, &[&dir], Some("hhk_good_key_123"));
        let got = collect_events(&h);
        let chip = ContextChip {
            kind: "selection".into(),
            path: dir.join("A.java").to_string_lossy().into(),
            from_line: Some(4),
            to_line: Some(5),
            text: Some("typed not saved token=abcdefabcdef1234".into()),
        };
        h.chat_send(&AiChatRequest { session_id: "s".into(), text: "x".into(), context: vec![chip], model: None }).unwrap();
        wait_for(&got, |e| e.iter().any(|(_, v)| v["done"] == true));
        let body: Value = serde_json::from_str(&seen.lock().unwrap()[0].body).unwrap();
        assert_eq!(body["context"][0]["text"], "typed not saved token=[hidden]");
        assert_eq!((body["context"][0]["from"].clone(), body["context"][0]["to"].clone()), (json!(4), json!(5)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_harness_links_go_to_the_system_opener() {
        assert!(harness_link_ok("hanaharness://open?v=1&thread=t9"));
        for bad in [
            "https://example.com",
            "hanaharness://open?v=2",
            "hanaharness://open?v=1&x=a b",
            "hanaharness://open?v=1&x=\"&calc",
            "file:///c:/windows/system32/calc.exe",
            "hanaharness://open?v=1\n",
        ] {
            assert!(!harness_link_ok(bad), "{bad}");
        }
        assert_eq!(harness(1, &[], None).open_link("calc.exe"), Err(err("engine.linkBad")));
    }
}
