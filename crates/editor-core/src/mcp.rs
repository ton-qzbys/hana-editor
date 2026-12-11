//! Hana Editor as an MCP server (lane L7), so an AI (Claude, Hana Harness or any MCP client) can see the open project, its
//! problems, run log, test results and terminal, and (only when the user allows it) start a run or a test.
//! Same pattern as Hana Draw, Hana Lens and Hana Base: Streamable HTTP on 127.0.0.1 only, JSON replies, a bearer key kept in the
//! system's credential store (Windows Credential Manager / the Mac Keychain), off until the user switches it on.
//! Tools in `mcp_tools.rs`, every call logged (`mcp_log.rs`). No Tauri here: the core owns an `McpHost` and calls `apply`
//! when the settings change.
use crate::contract::{MCP_DEFAULT_PORT, MCP_KEY_PREFIX};
use crate::mcp_log::McpLog;
use crate::mcp_tools::{self, McpBackend, Tools};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::Router;
use serde::Serialize;
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, RwLock};
use tokio::sync::oneshot;

/// The port used when the user has not chosen one: fixed, so the address pasted into the AI's settings stays valid.
pub const DEFAULT_PORT: u16 = MCP_DEFAULT_PORT;
pub const PROTOCOL_VERSIONS: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];
const MAX_BODY: usize = 256 * 1024;

/// Where the bearer key lives. The shell uses the OS credential store; tests use memory.
pub trait KeyStore: Send + Sync {
    fn get(&self) -> Result<Option<String>, String>;
    fn set(&self, key: &str) -> Result<(), String>;
}

#[derive(Default)]
pub struct MemoryKeyStore(Mutex<Option<String>>);

impl KeyStore for MemoryKeyStore {
    fn get(&self) -> Result<Option<String>, String> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn set(&self, key: &str) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(key.to_string());
        Ok(())
    }
}

/// A random key: `hek_` + 64 hex characters.
pub fn new_key() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| e.to_string())?;
    Ok(format!("{MCP_KEY_PREFIX}{}", bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()))
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// JSON-RPC handling without any socket, so it can be tested directly.
pub struct McpService {
    tools: Tools,
    key: RwLock<String>,
}

impl McpService {
    pub fn new(backend: Arc<dyn McpBackend>, log: Arc<McpLog>, key: String) -> Self {
        McpService { tools: Tools { backend, log }, key: RwLock::new(key) }
    }

    pub fn set_key(&self, key: &str) {
        *self.key.write().unwrap() = key.to_string();
    }

    fn key_ok(&self, given: &str) -> bool {
        let key = self.key.read().unwrap();
        !key.is_empty() && same(given, &key)
    }

    /// One JSON-RPC message. `None` for a notification (nothing to answer).
    pub fn handle(&self, msg: &Value) -> Option<Value> {
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str);
        let (Some(method), Some(id)) = (method, id) else {
            // a notification (no id) or a stray response: nothing to say
            return None;
        };
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        let reply = |result: Value| json!({"jsonrpc": "2.0", "id": id, "result": result});
        let error = |code: i32, message: &str| json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}});
        Some(match method {
            "initialize" => {
                let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or("");
                let version = PROTOCOL_VERSIONS.iter().find(|v| **v == asked).unwrap_or(&PROTOCOL_VERSIONS[0]);
                reply(json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {"name": "Hana Editor", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": mcp_tools::INSTRUCTIONS,
                }))
            }
            "ping" => reply(json!({})),
            "tools/list" => reply(json!({"tools": mcp_tools::definitions()})),
            "tools/call" => {
                let Some(name) = params.get("name").and_then(Value::as_str) else {
                    return Some(error(-32602, "tools/call needs a tool name"));
                };
                if !mcp_tools::definitions().as_array().is_some_and(|t| t.iter().any(|d| d["name"] == name)) {
                    return Some(error(-32602, &format!("Unknown tool: {name}")));
                }
                let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
                let (text, is_error) = match self.tools.call(name, &args) {
                    Ok(t) => (t, false),
                    Err(e) => (e, true),
                };
                reply(json!({"content": [{"type": "text", "text": text}], "isError": is_error}))
            }
            _ => error(-32601, "Method not found"),
        })
    }
}

fn host_is_loopback(host: &str) -> bool {
    let name =
        if let Some(rest) = host.strip_prefix('[') { rest.split(']').next().unwrap_or("") } else { host.split(':').next().unwrap_or("") };
    matches!(name, "127.0.0.1" | "localhost" | "::1")
}

fn origin_is_loopback(origin: &str) -> bool {
    origin.split_once("://").is_some_and(|(_, rest)| host_is_loopback(rest.split('/').next().unwrap_or("")))
}

fn status(code: StatusCode, text: &'static str) -> Response {
    (code, text).into_response()
}

async fn post_mcp(State(svc): State<Arc<McpService>>, headers: HeaderMap, body: Bytes) -> Response {
    // a web page in the user's browser must not be able to talk to this server (DNS rebinding, cross-site calls)
    let get = |n: header::HeaderName| headers.get(n).and_then(|v| v.to_str().ok());
    if get(header::HOST).is_some_and(|h| !host_is_loopback(h)) || get(header::ORIGIN).is_some_and(|o| !origin_is_loopback(o)) {
        return status(StatusCode::FORBIDDEN, "forbidden");
    }
    let given = get(header::AUTHORIZATION).and_then(|v| v.strip_prefix("Bearer ")).unwrap_or("");
    if !svc.key_ok(given) {
        return (StatusCode::UNAUTHORIZED, [(header::WWW_AUTHENTICATE, "Bearer")], "missing or wrong key").into_response();
    }
    let Ok(msg) = serde_json::from_slice::<Value>(&body) else {
        let e = json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "Parse error"}});
        return (StatusCode::BAD_REQUEST, axum::Json(e)).into_response();
    };
    // the tools read documents (CPU work, no waiting): keep them off the server's async threads
    let out = match tokio::task::spawn_blocking(move || answer(&svc, &msg)).await {
        Ok(out) => out,
        Err(_) => {
            let e = json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32603, "message": "Internal error"}});
            return (StatusCode::INTERNAL_SERVER_ERROR, axum::Json(e)).into_response();
        }
    };
    match out {
        Some(v) => axum::Json(v).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

/// One message or a batch.
fn answer(svc: &McpService, msg: &Value) -> Option<Value> {
    match msg {
        Value::Array(items) => {
            let mut all = Vec::new();
            for m in items {
                if let Some(r) = svc.handle(m) {
                    all.push(r);
                }
            }
            if all.is_empty() {
                None
            } else {
                Some(Value::Array(all))
            }
        }
        one => svc.handle(one),
    }
}

/// What can go wrong when the server is switched on.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct McpProblem {
    /// `port_busy`, `key_store` or `other`; the UI writes the sentence in the chosen language.
    pub kind: String,
    pub detail: String,
}

impl McpProblem {
    fn new(kind: &str, detail: impl Into<String>) -> Self {
        McpProblem { kind: kind.into(), detail: detail.into() }
    }
}

/// A running server. Dropping it stops it.
pub struct McpServer {
    addr: SocketAddr,
    stop: Option<oneshot::Sender<()>>,
    task: Option<tokio::task::JoinHandle<()>>,
}

/// How long switching off waits for open calls to finish before the server is cut.
const STOP_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

impl McpServer {
    pub async fn start(service: Arc<McpService>, port: u16) -> Result<McpServer, McpProblem> {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await.map_err(|e| {
            if e.kind() == std::io::ErrorKind::AddrInUse || e.kind() == std::io::ErrorKind::PermissionDenied {
                McpProblem::new("port_busy", port.to_string())
            } else {
                McpProblem::new("other", e.to_string())
            }
        })?;
        let addr = listener.local_addr().map_err(|e| McpProblem::new("other", e.to_string()))?;
        let app = Router::new().route("/mcp", post(post_mcp)).layer(axum::extract::DefaultBodyLimit::max(MAX_BODY)).with_state(service);
        let (tx, rx) = oneshot::channel();
        let task = tokio::spawn(async move {
            let _ = axum::serve(listener, app)
                .with_graceful_shutdown(async move {
                    let _ = rx.await;
                })
                .await;
        });
        Ok(McpServer { addr, stop: Some(tx), task: Some(task) })
    }

    /// Stops the server and returns only once the port is closed (on Windows the listener otherwise lingers a moment
    /// after the signal, and "off" must mean off). Open calls get `STOP_WAIT` to finish, then the server is cut.
    pub async fn stop(mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
        if let Some(task) = self.task.take() {
            let abort = task.abort_handle();
            if tokio::time::timeout(STOP_WAIT, task).await.is_err() {
                abort.abort();
            }
        }
    }

    pub fn port(&self) -> u16 {
        self.addr.port()
    }
}

impl Drop for McpServer {
    fn drop(&mut self) {
        if let Some(tx) = self.stop.take() {
            let _ = tx.send(());
        }
    }
}

pub fn url_for(port: u16) -> String {
    format!("http://127.0.0.1:{port}/mcp")
}

#[derive(Default)]
struct Inner {
    enabled: bool,
    port: u16,
    server: Option<McpServer>,
    key: Option<String>,
    problem: Option<McpProblem>,
}

/// Owns the switch: starts and stops the server when the settings change, keeps the key in the credential store.
pub struct McpHost {
    backend: Arc<dyn McpBackend>,
    log: Arc<McpLog>,
    store: Arc<dyn KeyStore>,
    service: Mutex<Option<Arc<McpService>>>,
    inner: Mutex<Inner>,
    busy: tokio::sync::Mutex<()>,
}

impl McpHost {
    pub fn new(backend: Arc<dyn McpBackend>, log: Arc<McpLog>, store: Arc<dyn KeyStore>) -> Self {
        McpHost { backend, log, store, service: Mutex::new(None), inner: Mutex::new(Inner::default()), busy: tokio::sync::Mutex::new(()) }
    }

    pub fn log(&self) -> &McpLog {
        &self.log
    }
    fn key(&self) -> Result<String, McpProblem> {
        if let Some(k) = self.store.get().map_err(|e| McpProblem::new("key_store", e))? {
            if !k.is_empty() {
                return Ok(k);
            }
        }
        let k = new_key().map_err(|e| McpProblem::new("other", e))?;
        self.store.set(&k).map_err(|e| McpProblem::new("key_store", e))?;
        Ok(k)
    }

    /// Makes the server match the settings: starts it, moves it to another port, or stops it.
    pub async fn apply(&self, enabled: bool, port: u16) {
        let _one_at_a_time = self.busy.lock().await;
        let port = if port == 0 { DEFAULT_PORT } else { port };
        let old = {
            let mut i = self.inner.lock().unwrap();
            if i.enabled == enabled && i.port == port && (i.server.is_some() == enabled || i.problem.is_some()) {
                return; // nothing changed
            }
            i.enabled = enabled;
            i.port = port;
            i.problem = None;
            i.server.take()
        };
        if let Some(server) = old {
            server.stop().await; // the port is free again when this returns
        }
        if !enabled {
            self.inner.lock().unwrap().key = None;
            return;
        }
        let started = async {
            let key = self.key()?;
            let service = {
                let mut s = self.service.lock().unwrap();
                match s.as_ref() {
                    Some(svc) => {
                        svc.set_key(&key);
                        svc.clone()
                    }
                    None => {
                        let svc = Arc::new(McpService::new(self.backend.clone(), self.log.clone(), key.clone()));
                        *s = Some(svc.clone());
                        svc
                    }
                }
            };
            McpServer::start(service, port).await.map(|srv| (srv, key))
        }
        .await;
        let mut i = self.inner.lock().unwrap();
        match started {
            Ok((server, key)) => {
                i.server = Some(server);
                i.key = Some(key);
            }
            Err(p) => {
                i.key = None;
                i.problem = Some(p);
            }
        }
    }

    /// Replaces the key; whoever still has the old one is refused from now on.
    pub fn new_key(&self) -> Result<(), McpProblem> {
        let k = new_key().map_err(|e| McpProblem::new("other", e))?;
        self.store.set(&k).map_err(|e| McpProblem::new("key_store", e))?;
        if let Some(svc) = self.service.lock().unwrap().as_ref() {
            svc.set_key(&k);
        }
        let mut i = self.inner.lock().unwrap();
        if i.server.is_some() {
            i.key = Some(k);
        }
        Ok(())
    }

    /// The port the server listens on now; None while it is off, starting or failed (for the status file).
    pub fn port(&self) -> Option<u16> {
        self.inner.lock().unwrap().server.as_ref().map(|s| s.port())
    }

    /// What the Settings card shows. `problem` is `port_busy:<port>`, `key_store:<detail>` or `other:<detail>`; the UI
    /// words it in the chosen language.
    pub fn status(&self) -> HostStatus {
        let i = self.inner.lock().unwrap();
        let running = i.server.as_ref().map(|s| s.port());
        HostStatus {
            enabled: i.enabled,
            port: running.unwrap_or(i.port),
            listening: running.is_some(),
            address: running.map(url_for),
            key: running.and(i.key.clone()),
            problem: i.problem.as_ref().map(|p| format!("{}:{}", p.kind, p.detail)),
        }
    }

    /// Whether a key is in the credential store (for the card, even while off).
    pub fn key_set(&self) -> bool {
        self.store.get().ok().flatten().is_some_and(|k| !k.is_empty())
    }
}

/// What the host knows; `Core` turns it into the contract's `McpStatus`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostStatus {
    pub enabled: bool,
    pub port: u16,
    pub listening: bool,
    pub address: Option<String>,
    pub key: Option<String>,
    pub problem: Option<String>,
}
