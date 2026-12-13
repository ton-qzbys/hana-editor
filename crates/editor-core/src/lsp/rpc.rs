//! A small LSP client over any reader/writer pair (a child's stdio in the app, in-memory pipes in tests): `Content-Length`
//! framing, request/response matching with a timeout, diagnostics kept per file, and quiet answers to the requests servers
//! send to the client (`workspace/configuration`, `client/registerCapability`, progress creation).
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::process::Child;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Pending = Arc<Mutex<HashMap<i64, Sender<Result<Value, Value>>>>>;
type Writer = Arc<Mutex<Box<dyn Write + Send>>>;

pub struct Client {
    writer: Writer,
    pending: Pending,
    next: AtomicI64,
    alive: Arc<AtomicBool>,
    /// Latest diagnostics per document URI (the raw LSP `Diagnostic` objects).
    pub diagnostics: Arc<Mutex<HashMap<String, Vec<Value>>>>,
    /// The last `language/status` type the server sent (jdtls: "Starting", "ServiceReady", "Error").
    pub status: Arc<Mutex<Option<String>>>,
    child: Mutex<Option<Child>>,
}

/// Write one framed message.
pub fn write_message(w: &mut dyn Write, v: &Value) -> std::io::Result<()> {
    let body = serde_json::to_vec(v).map_err(std::io::Error::other)?;
    write!(w, "Content-Length: {}\r\n\r\n", body.len())?;
    w.write_all(&body)?;
    w.flush()
}

/// Read one framed message; `Ok(None)` at the end of the stream.
pub fn read_message(r: &mut impl BufRead) -> std::io::Result<Option<Value>> {
    let mut len: Option<usize> = None;
    loop {
        let mut line = String::new();
        if r.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some(v) = line.strip_prefix("Content-Length:") {
            len = v.trim().parse().ok();
        }
    }
    let Some(len) = len else { return Err(std::io::Error::other("missing Content-Length")) };
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    serde_json::from_slice(&buf).map(Some).map_err(std::io::Error::other)
}

impl Client {
    pub fn new(reader: impl Read + Send + 'static, writer: impl Write + Send + 'static, child: Option<Child>) -> Arc<Client> {
        let c = Arc::new(Client {
            writer: Arc::new(Mutex::new(Box::new(writer))),
            pending: Arc::default(),
            next: AtomicI64::new(1),
            alive: Arc::new(AtomicBool::new(true)),
            diagnostics: Arc::default(),
            status: Arc::default(),
            child: Mutex::new(child),
        });
        let (writer, pending, alive, diags, status) =
            (c.writer.clone(), c.pending.clone(), c.alive.clone(), c.diagnostics.clone(), c.status.clone());
        std::thread::spawn(move || {
            let mut r = BufReader::new(reader);
            while let Ok(Some(msg)) = read_message(&mut r) {
                let method = msg.get("method").and_then(Value::as_str).map(str::to_string);
                match (method, msg.get("id")) {
                    (None, Some(id)) => {
                        if let Some(tx) = id.as_i64().and_then(|i| pending.lock().unwrap().remove(&i)) {
                            let _ = tx.send(match msg.get("error") {
                                Some(e) => Err(e.clone()),
                                None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
                            });
                        }
                    }
                    (Some(m), Some(id)) => {
                        // a request from the server: answer quietly so it never waits for us
                        let result = match m.as_str() {
                            "workspace/configuration" => {
                                let n = msg["params"]["items"].as_array().map_or(0, Vec::len);
                                json!(vec![Value::Null; n])
                            }
                            _ => Value::Null,
                        };
                        let _ = write_message(&mut **writer.lock().unwrap(), &json!({"jsonrpc":"2.0","id":id,"result":result}));
                    }
                    (Some(m), None) => match m.as_str() {
                        "textDocument/publishDiagnostics" => {
                            let uri = msg["params"]["uri"].as_str().unwrap_or("").to_string();
                            let list = msg["params"]["diagnostics"].as_array().cloned().unwrap_or_default();
                            diags.lock().unwrap().insert(uri, list);
                        }
                        "language/status" => {
                            if std::env::var_os("HANA_DAP_TRACE").is_some() {
                                eprintln!("[lsp] language/status {} {}", msg["params"]["type"], msg["params"]["message"]);
                            }
                            *status.lock().unwrap() = msg["params"]["type"].as_str().map(str::to_string);
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
            alive.store(false, Ordering::SeqCst);
            pending.lock().unwrap().clear(); // waiting requests see a closed channel
        });
        c
    }

    pub fn alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    pub fn notify(&self, method: &str, params: Value) -> Result<(), String> {
        write_message(&mut **self.writer.lock().unwrap(), &json!({"jsonrpc":"2.0","method":method,"params":params}))
            .map_err(|e| e.to_string())
    }

    pub fn request(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        let id = self.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        self.pending.lock().unwrap().insert(id, tx);
        let sent = write_message(&mut **self.writer.lock().unwrap(), &json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        if let Err(e) = sent {
            self.pending.lock().unwrap().remove(&id);
            return Err(e.to_string());
        }
        match rx.recv_timeout(timeout) {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(e)) => Err(e["message"].as_str().unwrap_or("server error").to_string()),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                self.pending.lock().unwrap().remove(&id);
                let _ = self.notify("$/cancelRequest", json!({ "id": id }));
                Err("timeout".into())
            }
            Err(_) => Err("stopped".into()),
        }
    }

    /// Ask the server to stop, then make sure the process is gone.
    pub fn shutdown(&self) {
        if self.alive() {
            let _ = self.request("shutdown", Value::Null, Duration::from_secs(2));
            let _ = self.notify("exit", Value::Null);
        }
        if let Some(mut child) = self.child.lock().unwrap().take() {
            std::thread::sleep(Duration::from_millis(100));
            let _ = child.kill();
            let _ = child.wait();
        }
        self.alive.store(false, Ordering::SeqCst);
    }

    pub fn pid(&self) -> Option<u32> {
        self.child.lock().unwrap().as_ref().map(Child::id)
    }
}
