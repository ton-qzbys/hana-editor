//! B5 Debug: a Debug Adapter Protocol session for Java (java-debug inside the Java helper) and JavaScript / TypeScript (js-debug on the
//! private Node). The manager here is adapter-neutral: a [`Backend`] prepares the program and the adapter and hands over a connected
//! transport plus the `launch` / `attach` arguments; this module runs the DAP conversation (initialize, breakpoints, configurationDone,
//! stopped → stack + scopes, stepping, variables, evaluate, stop) and keeps one [`DebugState`] that the UI gets as `debug_state`
//! events. Nothing here knows a Tauri type, and tests use a fake adapter over a loopback socket.
pub mod adapters;
pub mod dap;
pub mod java;
pub mod node;
#[cfg(test)]
mod tests;

use crate::contract::{
    DebugBreakpoint, DebugEvaluation, DebugFileBreakpoints, DebugFrame, DebugOutput, DebugScope, DebugStartRequest, DebugState,
    DebugVariable,
};
use crate::error::EditorError;
use crate::l4::EventSink;
use dap::{Dap, Incoming};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const COMMANDS: &[&str] = &[
    "debug_start",
    "debug_control",
    "debug_state",
    "debug_set_breakpoints",
    "debug_breakpoints",
    "debug_variables",
    "debug_select_frame",
    "debug_evaluate",
];

const ASK: Duration = Duration::from_secs(15);
/// Frames asked for at each stop (deep Spring stacks fold into one line, so 60 is plenty).
const FRAME_LEVELS: u32 = 60;

/// A connected adapter: the two halves of a socket (or any pipe).
pub struct Transport {
    pub reader: Box<dyn Read + Send>,
    pub writer: Box<dyn Write + Send>,
}

impl Transport {
    /// Connect to an adapter on `127.0.0.1:port`, retrying until `wait` has passed (the adapter may still be starting).
    pub fn tcp(port: u16, wait: Duration, cancel: &AtomicBool) -> Result<Transport, String> {
        let t0 = Instant::now();
        loop {
            match TcpStream::connect(("127.0.0.1", port)) {
                Ok(s) => {
                    let _ = s.set_nodelay(true);
                    let r = s.try_clone().map_err(|e| e.to_string())?;
                    return Ok(Transport { reader: Box::new(r), writer: Box::new(s) });
                }
                Err(e) => {
                    if cancel.load(Ordering::SeqCst) || t0.elapsed() > wait {
                        return Err(e.to_string());
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
    }
}

/// What a backend hands over: the connection and how to start the conversation.
pub struct Opened {
    pub transport: Transport,
    /// DAP `adapterID`: "java" or "pwa-node".
    pub adapter_id: String,
    /// "launch" or "attach".
    pub request: &'static str,
    pub args: Value,
    pub name: String,
    /// The Run-tab run that holds the program's output (Gradle), when there is one.
    pub run_id: Option<String>,
    /// Adapters that ask for more connections (js-debug `startDebugging`) are reached on this port.
    pub child_port: Option<u16>,
    /// Runs once when the session is over: stops the program and the adapter process.
    pub on_end: Option<Box<dyn FnOnce() + Send>>,
}

pub struct OpenCtx {
    pub root: PathBuf,
    pub data_dir: PathBuf,
    /// Set when the user stops the session while it is still starting.
    pub cancel: Arc<AtomicBool>,
    /// `Some(words key with argument)` shows what the start is waiting for; `None` clears it.
    pub progress: Arc<dyn Fn(Option<String>) + Send + Sync>,
    /// The Run-tab run of the program, as soon as it exists (so the UI can show its output while the program is still building).
    pub on_run: Arc<dyn Fn(String) + Send + Sync>,
}

pub trait Backend: Send + Sync {
    /// Prepare the program and the adapter (download, build, start) and connect. May take minutes (Gradle compiles); it must check
    /// `ctx.cancel` while it waits.
    fn open(&self, ctx: &OpenCtx, req: &DebugStartRequest) -> Result<Opened, EditorError>;
    /// Called about once a minute while a session lives (the Java backend keeps its language helper from idling out).
    fn keep_alive(&self) {}
}

/// The real backend: Java kinds go to [`java::JavaBackend`], Node kinds to [`node::NodeBackend`].
pub struct RealBackend {
    pub java: java::JavaBackend,
    pub node: node::NodeBackend,
}

impl Backend for RealBackend {
    fn open(&self, ctx: &OpenCtx, req: &DebugStartRequest) -> Result<Opened, EditorError> {
        match req.kind.as_str() {
            "node" | "attach_node" => self.node.open(ctx, req),
            _ => self.java.open(ctx, req),
        }
    }
    fn keep_alive(&self) {
        self.java.keep_alive();
    }
}

struct Conn {
    dap: Arc<Dap>,
    thread: Mutex<Option<i64>>,
    root: bool,
    caps: Mutex<Value>,
    ended: AtomicBool,
}

struct Session {
    root: PathBuf,
    request: DebugStartRequest,
    cancel: Arc<AtomicBool>,
    conns: Mutex<Vec<Arc<Conn>>>,
    focus: Mutex<Option<Arc<Conn>>>,
    child_port: Mutex<Option<u16>>,
    on_end: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    finished: AtomicBool,
}

struct Inner {
    data_dir: PathBuf,
    backend: Arc<dyn Backend>,
    sink: Mutex<Option<EventSink>>,
    root: Mutex<Option<PathBuf>>,
    /// Breakpoints of the open folder: project-relative path → breakpoints.
    bps: Mutex<BTreeMap<String, Vec<DebugBreakpoint>>>,
    session: Mutex<Option<Arc<Session>>>,
    state: Mutex<DebugState>,
    counter: AtomicU64,
}

#[derive(Clone)]
pub struct Debug {
    inner: Arc<Inner>,
}

pub fn off_state() -> DebugState {
    DebugState {
        status: "off".into(),
        session_id: None,
        name: String::new(),
        kind: String::new(),
        detail: None,
        reason: None,
        frames: vec![],
        frame_id: None,
        scopes: vec![],
        exit_code: None,
        run_id: None,
    }
}

/// The words (or the text) of an error, for `DebugState.detail`.
fn detail_of(e: &EditorError) -> String {
    match e {
        EditorError::NotBuilt(s)
        | EditorError::NotFound(s)
        | EditorError::File(s)
        | EditorError::Settings(s)
        | EditorError::LanguageHelper(s)
        | EditorError::Java(s)
        | EditorError::Git(s)
        | EditorError::Harness(s)
        | EditorError::BadPattern(s)
        | EditorError::Internal(s) => s.clone(),
        EditorError::Cancelled => "engine.debug.cancelled".into(),
    }
}

/// `abs` as a project-relative path with `/`, or `None` when it is outside the folder.
pub fn to_rel(root: &Path, abs: &str) -> Option<String> {
    let norm = |s: &str| s.replace('\\', "/");
    let root_s = norm(&root.to_string_lossy());
    let prefix = format!("{}/", root_s.trim_end_matches('/'));
    let a = norm(abs);
    let inside = if cfg!(windows) { a.to_lowercase().starts_with(&prefix.to_lowercase()) } else { a.starts_with(&prefix) };
    inside.then(|| a[prefix.len()..].to_string())
}

/// A project-relative path as an absolute native path.
pub fn to_abs(root: &Path, rel: &str) -> PathBuf {
    rel.split('/').filter(|p| !p.is_empty()).fold(root.to_path_buf(), |p, part| p.join(part))
}

/// Stack frames from a DAP `stackTrace` body. A frame with no source file inside the folder is `hidden` (framework, JDK, node internals).
pub fn frames_of(root: &Path, body: &Value) -> Vec<DebugFrame> {
    body["stackFrames"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|f| {
                    let abs = f["source"]["path"].as_str();
                    let rel = abs.and_then(|p| to_rel(root, p));
                    let subtle =
                        f["presentationHint"].as_str() == Some("subtle") || f["source"]["presentationHint"].as_str() == Some("deemphasize");
                    DebugFrame {
                        id: f["id"].as_i64().unwrap_or(0),
                        name: f["name"].as_str().unwrap_or("").to_string(),
                        hidden: rel.is_none() || (subtle && rel.is_none()),
                        path: rel.or_else(|| abs.map(String::from)),
                        line: f["line"].as_u64().unwrap_or(0) as u32,
                        col: f["column"].as_u64().unwrap_or(0) as u32,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn variables_of(body: &Value) -> Vec<DebugVariable> {
    body["variables"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|v| DebugVariable {
                    name: v["name"].as_str().unwrap_or("").into(),
                    value: v["value"].as_str().unwrap_or("").into(),
                    type_name: v["type"].as_str().map(String::from),
                    reference: v["variablesReference"].as_i64().unwrap_or(0),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn name_of(req: &DebugStartRequest) -> String {
    match req.kind.as_str() {
        "service" | "test" => req.service_id.clone().unwrap_or_default(),
        "node" => req.script.clone().unwrap_or_default(),
        _ => req.port.map(|p| format!(":{p}")).unwrap_or_default(),
    }
}

impl Debug {
    pub fn new(data_dir: PathBuf, backend: Arc<dyn Backend>) -> Debug {
        Debug {
            inner: Arc::new(Inner {
                data_dir,
                backend,
                sink: Mutex::new(None),
                root: Mutex::new(None),
                bps: Mutex::new(BTreeMap::new()),
                session: Mutex::new(None),
                state: Mutex::new(off_state()),
                counter: AtomicU64::new(0),
            }),
        }
    }

    pub fn set_event_sink(&self, sink: EventSink) {
        *self.inner.sink.lock().unwrap() = Some(sink);
    }

    /// The open folder changed: the breakpoints of that folder are read from disk; a running session of the old folder is stopped.
    pub fn set_root(&self, root: Option<PathBuf>) {
        let _ = self.control("stop");
        *self.inner.root.lock().unwrap() = root.clone();
        *self.inner.bps.lock().unwrap() = root.map(|r| self.load_bps(&r)).unwrap_or_default();
    }

    fn bp_file(&self) -> PathBuf {
        self.inner.data_dir.join("debug-breakpoints.json")
    }

    fn load_bps(&self, root: &Path) -> BTreeMap<String, Vec<DebugBreakpoint>> {
        let all: BTreeMap<String, BTreeMap<String, Vec<DebugBreakpoint>>> =
            std::fs::read_to_string(self.bp_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        all.get(&root.to_string_lossy().to_string()).cloned().unwrap_or_default()
    }

    fn save_bps(&self) {
        let Some(root) = self.inner.root.lock().unwrap().clone() else { return };
        let mut all: BTreeMap<String, BTreeMap<String, Vec<DebugBreakpoint>>> =
            std::fs::read_to_string(self.bp_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        all.insert(root.to_string_lossy().to_string(), self.inner.bps.lock().unwrap().clone());
        if let Ok(text) = serde_json::to_string_pretty(&all) {
            let _ = std::fs::create_dir_all(&self.inner.data_dir);
            let _ = std::fs::write(self.bp_file(), text);
        }
    }

    pub fn state(&self) -> DebugState {
        self.inner.state.lock().unwrap().clone()
    }

    fn root(&self) -> Result<PathBuf, EditorError> {
        self.inner.root.lock().unwrap().clone().ok_or_else(|| EditorError::NotFound("engine.noProject".into()))
    }

    // ---- breakpoints
    pub fn breakpoints(&self) -> Vec<DebugFileBreakpoints> {
        self.inner.bps.lock().unwrap().iter().map(|(p, b)| DebugFileBreakpoints { path: p.clone(), breakpoints: b.clone() }).collect()
    }

    /// Replace the breakpoints of one file (project-relative `path`). A live session gets them at once and says which it could place.
    pub fn set_breakpoints(&self, path: &str, mut list: Vec<DebugBreakpoint>) -> Result<Vec<DebugBreakpoint>, EditorError> {
        let root = self.root()?;
        list.sort_by_key(|b| b.line);
        list.dedup_by_key(|b| b.line);
        for b in &mut list {
            b.condition = b.condition.take().filter(|c| !c.trim().is_empty());
            b.log_message = b.log_message.take().filter(|c| !c.trim().is_empty());
            b.verified = true;
            b.message = None;
        }
        if list.is_empty() {
            self.inner.bps.lock().unwrap().remove(path);
        } else {
            self.inner.bps.lock().unwrap().insert(path.to_string(), list.clone());
        }
        self.save_bps();
        let session = self.inner.session.lock().unwrap().clone();
        if let Some(s) = session {
            let conns: Vec<Arc<Conn>> = s.conns.lock().unwrap().iter().filter(|c| !c.ended.load(Ordering::SeqCst)).cloned().collect();
            for c in conns {
                if let Some(checked) = send_breakpoints(&c, &root, path, &list) {
                    list = checked;
                }
            }
        }
        Ok(list)
    }

    // ---- sessions
    pub fn start(&self, req: DebugStartRequest) -> Result<DebugState, EditorError> {
        let root = self.root()?;
        if let Some(s) = self.inner.session.lock().unwrap().as_ref() {
            if !s.finished.load(Ordering::SeqCst) {
                return Err(EditorError::Internal("engine.debug.alreadyRunning".into()));
            }
        }
        if !matches!(req.kind.as_str(), "service" | "test" | "attach_java" | "node" | "attach_node") {
            return Err(EditorError::Internal("engine.debug.badRequest".into()));
        }
        let id = format!("debug-{}", self.inner.counter.fetch_add(1, Ordering::SeqCst) + 1);
        let sess = Arc::new(Session {
            root: root.clone(),
            request: req.clone(),
            cancel: Arc::new(AtomicBool::new(false)),
            conns: Mutex::new(vec![]),
            focus: Mutex::new(None),
            child_port: Mutex::new(None),
            on_end: Mutex::new(None),
            finished: AtomicBool::new(false),
        });
        *self.inner.session.lock().unwrap() = Some(sess.clone());
        self.update(|s| {
            *s = DebugState { status: "starting".into(), session_id: Some(id), name: name_of(&req), kind: req.kind.clone(), ..off_state() };
        });
        let inner = self.inner.clone();
        std::thread::spawn(move || run_session(inner, sess, req));
        Ok(self.state())
    }

    fn update(&self, f: impl FnOnce(&mut DebugState)) {
        update(&self.inner, f);
    }

    fn live(&self) -> Result<(Arc<Session>, Arc<Conn>), EditorError> {
        let s = self
            .inner
            .session
            .lock()
            .unwrap()
            .clone()
            .filter(|s| !s.finished.load(Ordering::SeqCst))
            .ok_or_else(|| EditorError::Internal("engine.debug.noSession".into()))?;
        let conn = s
            .focus
            .lock()
            .unwrap()
            .clone()
            .or_else(|| s.conns.lock().unwrap().first().cloned())
            .ok_or_else(|| EditorError::Internal("engine.debug.noSession".into()))?;
        Ok((s, conn))
    }

    /// `continue`, `next`, `step_in`, `step_out`, `pause`, `stop`, `restart`.
    pub fn control(&self, action: &str) -> Result<DebugState, EditorError> {
        let session = self.inner.session.lock().unwrap().clone().filter(|s| !s.finished.load(Ordering::SeqCst));
        match action {
            "stop" => {
                if let Some(s) = session {
                    stop_session(&self.inner, &s);
                }
                Ok(self.state())
            }
            "restart" => {
                let Some(s) = session else { return Err(EditorError::Internal("engine.debug.noSession".into())) };
                let req = s.request.clone();
                stop_session(&self.inner, &s);
                let me = self.clone();
                std::thread::spawn(move || {
                    let t0 = Instant::now();
                    while !s.finished.load(Ordering::SeqCst) && t0.elapsed() < Duration::from_secs(15) {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    let _ = me.start(req);
                });
                Ok(self.state())
            }
            "continue" | "next" | "step_in" | "step_out" | "pause" => {
                let (s, c) = self.live()?;
                let paused = self.state().status == "paused";
                if action != "pause" && !paused {
                    return Err(EditorError::Internal("engine.debug.notPaused".into()));
                }
                let command = match action {
                    "continue" => "continue",
                    "next" => "next",
                    "step_in" => "stepIn",
                    "step_out" => "stepOut",
                    _ => "pause",
                };
                let thread = c.thread.lock().unwrap().unwrap_or(0);
                if action != "pause" {
                    *s.focus.lock().unwrap() = None;
                    self.update(|st| {
                        st.status = "running".into();
                        st.frames.clear();
                        st.scopes.clear();
                        st.frame_id = None;
                        st.reason = None;
                    });
                }
                c.dap
                    .request(command, json!({"threadId": thread}), ASK)
                    .map_err(|e| EditorError::Internal(format!("engine.debug.adapterFailed:{e}")))?;
                Ok(self.state())
            }
            _ => Err(EditorError::Internal("engine.debug.badRequest".into())),
        }
    }

    pub fn variables(&self, reference: i64) -> Result<Vec<DebugVariable>, EditorError> {
        let (_, c) = self.live()?;
        let body = c
            .dap
            .request("variables", json!({"variablesReference": reference}), ASK)
            .map_err(|e| EditorError::Internal(format!("engine.debug.adapterFailed:{e}")))?;
        Ok(variables_of(&body))
    }

    /// Show another frame of the stopped stack: its scopes replace the old ones.
    pub fn select_frame(&self, frame_id: i64) -> Result<DebugState, EditorError> {
        let (_, c) = self.live()?;
        let scopes = scopes_of(&c, frame_id);
        self.update(|st| {
            st.frame_id = Some(frame_id);
            st.scopes = scopes;
        });
        Ok(self.state())
    }

    /// `context`: "watch" | "hover" | "repl". An expression the adapter cannot evaluate comes back with `error` set (not as a failure).
    pub fn evaluate(&self, expression: &str, context: &str) -> Result<DebugEvaluation, EditorError> {
        let (_, c) = self.live()?;
        let frame = self.state().frame_id;
        let mut args = json!({"expression": expression, "context": if context.is_empty() { "repl" } else { context }});
        if let Some(f) = frame {
            args["frameId"] = json!(f);
        }
        Ok(match c.dap.request("evaluate", args, ASK) {
            Ok(b) => DebugEvaluation {
                value: b["result"].as_str().unwrap_or("").into(),
                type_name: b["type"].as_str().map(String::from),
                reference: b["variablesReference"].as_i64().unwrap_or(0),
                error: None,
            },
            Err(e) => DebugEvaluation { value: String::new(), type_name: None, reference: 0, error: Some(e) },
        })
    }

    pub fn handle(&self, command: &str, args: &Value) -> Result<Value, EditorError> {
        let s = |k: &str| args[k].as_str().unwrap_or("").to_string();
        match command {
            "debug_start" => {
                let req: DebugStartRequest =
                    serde_json::from_value(args["request"].clone()).map_err(|_| EditorError::Internal("engine.debug.badRequest".into()))?;
                Ok(json!(self.start(req)?))
            }
            "debug_control" => Ok(json!(self.control(&s("action"))?)),
            "debug_state" => Ok(json!(self.state())),
            "debug_set_breakpoints" => {
                let list: Vec<DebugBreakpoint> = serde_json::from_value(args["breakpoints"].clone())
                    .map_err(|_| EditorError::Internal("engine.debug.badRequest".into()))?;
                Ok(json!(self.set_breakpoints(&s("path"), list)?))
            }
            "debug_breakpoints" => Ok(json!(self.breakpoints())),
            "debug_variables" => Ok(json!(self.variables(args["reference"].as_i64().unwrap_or(0))?)),
            "debug_select_frame" => Ok(json!(self.select_frame(args["frameId"].as_i64().unwrap_or(0))?)),
            "debug_evaluate" => Ok(json!(self.evaluate(&s("expression"), &s("context"))?)),
            _ => Err(EditorError::Internal(format!("not a B5 command: {command}"))),
        }
    }
}

fn emit(inner: &Inner, name: &str, payload: Value) {
    if let Some(sink) = inner.sink.lock().unwrap().as_ref() {
        sink(name, payload);
    }
}

fn update(inner: &Inner, f: impl FnOnce(&mut DebugState)) {
    let snap = {
        let mut s = inner.state.lock().unwrap();
        f(&mut s);
        s.clone()
    };
    emit(inner, "debug_state", json!(snap));
}

fn output(inner: &Inner, category: &str, text: &str) {
    if !text.is_empty() {
        emit(inner, "debug_output", json!(DebugOutput { category: category.into(), text: text.into() }));
    }
}

/// Ends a session: asks the adapters to disconnect, stops the program and the adapter process, tells the UI. Runs once.
fn finish(inner: &Arc<Inner>, sess: &Arc<Session>, exit_code: Option<i32>, detail: Option<String>) {
    if sess.finished.swap(true, Ordering::SeqCst) {
        return;
    }
    sess.cancel.store(true, Ordering::SeqCst);
    let conns: Vec<Arc<Conn>> = sess.conns.lock().unwrap().clone();
    for c in conns {
        if c.dap.alive() {
            let _ = c.dap.request("disconnect", json!({"terminateDebuggee": true}), Duration::from_secs(2));
        }
    }
    if let Some(f) = sess.on_end.lock().unwrap().take() {
        f();
    }
    update(inner, |s| {
        s.status = "ended".into();
        s.frames.clear();
        s.scopes.clear();
        s.frame_id = None;
        s.reason = None;
        s.exit_code = exit_code;
        if detail.is_some() {
            s.detail = detail;
        }
    });
}

fn stop_session(inner: &Arc<Inner>, sess: &Arc<Session>) {
    sess.cancel.store(true, Ordering::SeqCst);
    let (inner, sess) = (inner.clone(), sess.clone());
    // the disconnect may take a moment (a program that is busy); never make the window wait for it
    std::thread::spawn(move || finish(&inner, &sess, None, None));
}

fn run_session(inner: Arc<Inner>, sess: Arc<Session>, req: DebugStartRequest) {
    let progress: Arc<dyn Fn(Option<String>) + Send + Sync> = {
        let inner = inner.clone();
        Arc::new(move |d| update(&inner, |s| s.detail = d))
    };
    let on_run: Arc<dyn Fn(String) + Send + Sync> = {
        let inner = inner.clone();
        Arc::new(move |id| update(&inner, |s| s.run_id = Some(id)))
    };
    let ctx = OpenCtx { root: sess.root.clone(), data_dir: inner.data_dir.clone(), cancel: sess.cancel.clone(), progress, on_run };
    let opened = match inner.backend.open(&ctx, &req) {
        Ok(o) => o,
        Err(e) => {
            if sess.cancel.load(Ordering::SeqCst) {
                finish(&inner, &sess, None, None);
            } else {
                finish(&inner, &sess, None, Some(detail_of(&e)));
            }
            return;
        }
    };
    *sess.child_port.lock().unwrap() = opened.child_port;
    *sess.on_end.lock().unwrap() = opened.on_end;
    update(&inner, |s| {
        s.detail = None;
        s.name = if opened.name.is_empty() { s.name.clone() } else { opened.name.clone() };
        s.run_id = opened.run_id.clone();
    });
    if sess.cancel.load(Ordering::SeqCst) {
        finish(&inner, &sess, None, None);
        return;
    }
    // keep the language helper alive while the session lives
    {
        let (inner, sess) = (inner.clone(), sess.clone());
        std::thread::spawn(move || {
            let mut waited = 0;
            while !sess.finished.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(500));
                waited += 1;
                if waited % 120 == 0 {
                    inner.backend.keep_alive();
                }
            }
        });
    }
    drive_new(&inner, &sess, opened.transport, &opened.adapter_id, opened.request, opened.args, true);
}

/// Connect a new DAP connection (the first one, or a child) and run its conversation on the calling thread until it ends.
fn drive_new(inner: &Arc<Inner>, sess: &Arc<Session>, t: Transport, adapter_id: &str, request: &str, args: Value, root_conn: bool) {
    let (tx, rx) = mpsc::channel();
    let dap = Dap::new(t.reader, t.writer, tx);
    let conn =
        Arc::new(Conn { dap, thread: Mutex::new(None), root: root_conn, caps: Mutex::new(json!({})), ended: AtomicBool::new(false) });
    sess.conns.lock().unwrap().push(conn.clone());
    let result = drive(inner, sess, &conn, &rx, adapter_id, request, args);
    conn.ended.store(true, Ordering::SeqCst);
    if root_conn {
        let (code, detail) = match result {
            Ok(code) => (code, None),
            Err(e) => (None, Some(e)),
        };
        finish(inner, sess, code, detail);
    }
}

fn adapter_failed(e: String) -> String {
    format!("engine.debug.adapterFailed:{e}")
}

fn drive(
    inner: &Arc<Inner>,
    sess: &Arc<Session>,
    conn: &Arc<Conn>,
    rx: &Receiver<Incoming>,
    adapter_id: &str,
    request: &str,
    args: Value,
) -> Result<Option<i32>, String> {
    let caps = conn
        .dap
        .request(
            "initialize",
            json!({
                "clientID": "hana-editor", "clientName": "Hana Editor", "adapterID": adapter_id,
                "linesStartAt1": true, "columnsStartAt1": true, "pathFormat": "path",
                "supportsVariableType": true, "supportsVariablePaging": false,
                "supportsRunInTerminalRequest": false, "supportsStartDebuggingRequest": true, "supportsProgressReporting": false
            }),
            Duration::from_secs(120),
        )
        .map_err(adapter_failed)?;
    *conn.caps.lock().unwrap() = caps.clone();
    // `launch` / `attach` is answered only after `configurationDone` by some adapters, so it is sent and waited for later
    let launched = conn.dap.send(request, args);
    let mut exit_code: Option<i32> = None;
    // wait for `initialized`, handling whatever else arrives
    let t0 = Instant::now();
    loop {
        if sess.cancel.load(Ordering::SeqCst) {
            return Ok(None);
        }
        if t0.elapsed() > Duration::from_secs(60) {
            return Err("engine.debug.noInitialized".into());
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Incoming::Event { event, .. }) if event == "initialized" => break,
            Ok(Incoming::Closed) => return Err("engine.debug.adapterClosed".into()),
            Ok(other) => {
                handle_incoming(inner, sess, conn, other, &mut exit_code);
            }
            Err(_) => {}
        }
    }
    for (path, list) in inner.bps.lock().unwrap().clone() {
        send_breakpoints(conn, &sess.root, &path, &list);
    }
    let _ = conn.dap.request("setExceptionBreakpoints", json!({"filters": []}), ASK);
    if caps["supportsConfigurationDoneRequest"].as_bool().unwrap_or(true) {
        let _ = conn.dap.request("configurationDone", json!({}), Duration::from_secs(60));
    }
    let mut running_reported = false;
    loop {
        if sess.cancel.load(Ordering::SeqCst) {
            return Ok(exit_code);
        }
        if !running_reported {
            match launched.try_recv() {
                Ok(Ok(_)) => {
                    running_reported = true;
                    if conn.root {
                        update(inner, |s| {
                            if s.status == "starting" {
                                s.status = "running".into();
                            }
                            s.detail = None;
                        });
                    }
                }
                Ok(Err(e)) => return Err(format!("engine.debug.launchFailed:{e}")),
                Err(mpsc::TryRecvError::Disconnected) => return Err("engine.debug.adapterClosed".into()),
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Incoming::Closed) => return Ok(exit_code),
            Ok(m) => {
                if handle_incoming(inner, sess, conn, m, &mut exit_code) {
                    return Ok(exit_code);
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(exit_code),
        }
    }
}

/// One message from the adapter. Returns true when this connection is over (`terminated`).
fn handle_incoming(inner: &Arc<Inner>, sess: &Arc<Session>, conn: &Arc<Conn>, m: Incoming, exit_code: &mut Option<i32>) -> bool {
    match m {
        Incoming::Event { event, body } => match event.as_str() {
            "output" => {
                let cat = match body["category"].as_str().unwrap_or("console") {
                    "stdout" => "stdout",
                    "stderr" => "stderr",
                    "telemetry" => return false,
                    _ => "console",
                };
                output(inner, cat, body["output"].as_str().unwrap_or("").trim_end_matches(['\r', '\n']));
            }
            "exited" => *exit_code = body["exitCode"].as_i64().map(|c| c as i32),
            "terminated" => return true,
            "continued" => {
                if sess.focus.lock().unwrap().as_ref().is_some_and(|f| Arc::ptr_eq(f, conn)) {
                    *sess.focus.lock().unwrap() = None;
                    update(inner, |s| {
                        s.status = "running".into();
                        s.frames.clear();
                        s.scopes.clear();
                        s.frame_id = None;
                    });
                }
            }
            "stopped" => on_stopped(inner, sess, conn, &body),
            _ => {}
        },
        Incoming::Request { seq, command, arguments } => match command.as_str() {
            "startDebugging" => {
                let port = *sess.child_port.lock().unwrap();
                match port {
                    Some(p) => {
                        conn.dap.respond(seq, &command, Ok(json!({})));
                        let (inner, sess) = (inner.clone(), sess.clone());
                        std::thread::spawn(move || {
                            let cfg = arguments["configuration"].clone();
                            let kind = arguments["request"].as_str().unwrap_or("launch").to_string();
                            let adapter = cfg["type"].as_str().unwrap_or("pwa-node").to_string();
                            let request = if kind == "attach" { "attach" } else { "launch" };
                            if let Ok(t) = Transport::tcp(p, Duration::from_secs(10), &sess.cancel) {
                                drive_new(&inner, &sess, t, &adapter, request, cfg, false);
                            }
                        });
                    }
                    None => conn.dap.respond(seq, &command, Err("not supported".into())),
                }
            }
            "runInTerminal" => conn.dap.respond(seq, &command, Err("not supported".into())),
            _ => conn.dap.respond(seq, &command, Err("not supported".into())),
        },
        Incoming::Closed => return true,
    }
    false
}

fn on_stopped(inner: &Arc<Inner>, sess: &Arc<Session>, conn: &Arc<Conn>, body: &Value) {
    let thread = body["threadId"].as_i64();
    if thread.is_some() {
        *conn.thread.lock().unwrap() = thread;
    }
    let reason = match body["reason"].as_str().unwrap_or("pause") {
        "breakpoint" | "function breakpoint" | "data breakpoint" => "breakpoint",
        "step" => "step",
        "exception" => "exception",
        "pause" => "pause",
        other => other,
    }
    .to_string();
    let frames_body = conn
        .dap
        .request("stackTrace", json!({"threadId": thread.unwrap_or(0), "startFrame": 0, "levels": FRAME_LEVELS}), ASK)
        .unwrap_or(Value::Null);
    let frames = frames_of(&sess.root, &frames_body);
    // the scopes of the first frame that has our source (the framework frames above it, if any, are not what the person wants)
    let top = frames.iter().find(|f| !f.hidden).or(frames.first()).map(|f| f.id);
    let scopes = top.map(|id| scopes_of(conn, id)).unwrap_or_default();
    *sess.focus.lock().unwrap() = Some(conn.clone());
    update(inner, |s| {
        // a stop that came while we were asking the adapter wins: `finish` sets `finished` before it writes `ended`
        if sess.finished.load(Ordering::SeqCst) {
            return;
        }
        s.status = "paused".into();
        s.reason = Some(reason);
        s.frames = frames;
        s.frame_id = top;
        s.scopes = scopes;
        s.detail = body["text"].as_str().filter(|t| !t.is_empty()).map(|t| format!("raw:{t}"));
    });
}

fn scopes_of(conn: &Conn, frame_id: i64) -> Vec<DebugScope> {
    conn.dap
        .request("scopes", json!({"frameId": frame_id}), ASK)
        .ok()
        .and_then(|b| {
            b["scopes"].as_array().map(|a| {
                a.iter()
                    .map(|s| DebugScope {
                        name: s["name"].as_str().unwrap_or("").into(),
                        reference: s["variablesReference"].as_i64().unwrap_or(0),
                        expensive: s["expensive"].as_bool().unwrap_or(false),
                    })
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// `setBreakpoints` for one file on one connection; the answer says which could be placed. `None` when the adapter did not answer.
fn send_breakpoints(conn: &Conn, root: &Path, rel: &str, list: &[DebugBreakpoint]) -> Option<Vec<DebugBreakpoint>> {
    let path = to_abs(root, rel).to_string_lossy().to_string();
    let bps: Vec<Value> = list
        .iter()
        .map(|b| {
            let mut v = json!({"line": b.line});
            if let Some(c) = &b.condition {
                v["condition"] = json!(c);
            }
            if let Some(m) = &b.log_message {
                v["logMessage"] = json!(m);
            }
            v
        })
        .collect();
    let body = conn
        .dap
        .request("setBreakpoints", json!({"source": {"path": path}, "breakpoints": bps, "lines": list.iter().map(|b| b.line).collect::<Vec<_>>(), "sourceModified": false}), ASK)
        .ok()?;
    let answers = body["breakpoints"].as_array()?;
    Some(
        list.iter()
            .enumerate()
            .map(|(i, b)| {
                let a = answers.get(i);
                DebugBreakpoint {
                    verified: a.and_then(|a| a["verified"].as_bool()).unwrap_or(true),
                    message: a.and_then(|a| a["message"].as_str()).map(String::from),
                    ..b.clone()
                }
            })
            .collect(),
    )
}
