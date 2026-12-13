//! A small Debug Adapter Protocol client over any reader/writer pair (a TCP stream in the app, in-memory or loopback pipes in tests).
//! Same `Content-Length` framing as LSP, so the framing functions are the LSP ones. Responses go to the caller that asked
//! (`request` blocks with a timeout, `send` hands back a receiver so a `launch` can wait until `configurationDone` has been sent);
//! events and requests from the adapter are pushed to one channel that the session thread reads.
use crate::lsp::rpc::{read_message, write_message};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What the adapter sends on its own.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    Event {
        event: String,
        body: Value,
    },
    /// A request from the adapter to us (`runInTerminal`, `startDebugging`): answer it with `Dap::respond`.
    Request {
        seq: i64,
        command: String,
        arguments: Value,
    },
    /// The connection ended.
    Closed,
}

type Pending = Arc<Mutex<HashMap<i64, Sender<Result<Value, String>>>>>;

pub struct Dap {
    writer: Mutex<Box<dyn Write + Send>>,
    pending: Pending,
    seq: AtomicI64,
    alive: Arc<AtomicBool>,
}

impl Dap {
    pub fn new(reader: impl Read + Send + 'static, writer: impl Write + Send + 'static, tx: Sender<Incoming>) -> Arc<Dap> {
        let dap = Arc::new(Dap {
            writer: Mutex::new(Box::new(writer)),
            pending: Arc::default(),
            seq: AtomicI64::new(1),
            alive: Arc::new(AtomicBool::new(true)),
        });
        let (pending, alive) = (dap.pending.clone(), dap.alive.clone());
        std::thread::spawn(move || {
            let mut r = BufReader::new(reader);
            while let Ok(Some(msg)) = read_message(&mut r) {
                trace("<-", &msg);
                match msg["type"].as_str() {
                    Some("response") => {
                        let Some(id) = msg["request_seq"].as_i64() else { continue };
                        if let Some(waiting) = pending.lock().unwrap().remove(&id) {
                            let _ = waiting.send(if msg["success"].as_bool().unwrap_or(false) {
                                Ok(msg.get("body").cloned().unwrap_or(Value::Null))
                            } else {
                                Err(error_text(&msg))
                            });
                        }
                    }
                    Some("event") => {
                        let _ = tx.send(Incoming::Event {
                            event: msg["event"].as_str().unwrap_or("").into(),
                            body: msg.get("body").cloned().unwrap_or(Value::Null),
                        });
                    }
                    Some("request") => {
                        let _ = tx.send(Incoming::Request {
                            seq: msg["seq"].as_i64().unwrap_or(0),
                            command: msg["command"].as_str().unwrap_or("").into(),
                            arguments: msg.get("arguments").cloned().unwrap_or(Value::Null),
                        });
                    }
                    _ => {}
                }
            }
            alive.store(false, Ordering::SeqCst);
            pending.lock().unwrap().clear(); // waiting requests see a closed channel
            let _ = tx.send(Incoming::Closed);
        });
        dap
    }

    pub fn alive(&self) -> bool {
        self.alive.load(Ordering::SeqCst)
    }

    /// Send a request and get the receiver of its response (does not wait).
    pub fn send(&self, command: &str, arguments: Value) -> Receiver<Result<Value, String>> {
        let seq = self.seq.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        self.pending.lock().unwrap().insert(seq, tx);
        let msg = json!({"seq": seq, "type": "request", "command": command, "arguments": arguments});
        trace("->", &msg);
        let sent = write_message(&mut **self.writer.lock().unwrap(), &msg);
        // the reader sets `alive` to false before it clears `pending`, so a request that slipped in after the clear is caught here
        if sent.is_err() || !self.alive() {
            self.pending.lock().unwrap().remove(&seq);
        }
        rx
    }

    /// Send a request and wait for its response.
    pub fn request(&self, command: &str, arguments: Value, timeout: Duration) -> Result<Value, String> {
        wait(&self.send(command, arguments), timeout)
    }

    /// Answer a request the adapter sent (`seq` of the `Incoming::Request`).
    pub fn respond(&self, request_seq: i64, command: &str, result: Result<Value, String>) {
        let seq = self.seq.fetch_add(1, Ordering::SeqCst);
        let msg = match result {
            Ok(body) => {
                json!({"seq": seq, "type": "response", "request_seq": request_seq, "success": true, "command": command, "body": body})
            }
            Err(m) => {
                json!({"seq": seq, "type": "response", "request_seq": request_seq, "success": false, "command": command, "message": m})
            }
        };
        let _ = write_message(&mut **self.writer.lock().unwrap(), &msg);
    }
}

/// `HANA_DAP_TRACE=1` prints the name and size of every message (never the content) to stderr: for finding out why an adapter is silent.
fn trace(dir: &str, msg: &Value) {
    if std::env::var_os("HANA_DAP_TRACE").is_some() {
        let name = msg["command"].as_str().or_else(|| msg["event"].as_str()).unwrap_or("");
        eprintln!("[dap {dir}] {} {name} {} bytes", msg["type"].as_str().unwrap_or("?"), msg.to_string().len());
    }
}

/// Wait for one response.
pub fn wait(rx: &Receiver<Result<Value, String>>, timeout: Duration) -> Result<Value, String> {
    match rx.recv_timeout(timeout) {
        Ok(r) => r,
        Err(mpsc::RecvTimeoutError::Timeout) => Err("timeout".into()),
        Err(_) => Err("closed".into()),
    }
}

/// The adapter's own words for a failed response: `body.error.format` when there is one, else `message`.
fn error_text(msg: &Value) -> String {
    msg["body"]["error"]["format"].as_str().or_else(|| msg["message"].as_str()).unwrap_or("error").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};

    fn pair() -> (TcpStream, TcpStream) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let a = TcpStream::connect(l.local_addr().unwrap()).unwrap();
        let (b, _) = l.accept().unwrap();
        (a, b)
    }

    #[test]
    fn requests_get_their_own_response_events_and_requests_go_to_the_channel() {
        let (client, server) = pair();
        let (tx, rx) = mpsc::channel();
        let dap = Dap::new(client.try_clone().unwrap(), client, tx);
        let mut sr = BufReader::new(server.try_clone().unwrap());
        let mut sw = server;
        let h = std::thread::spawn(move || {
            let m = read_message(&mut sr).unwrap().unwrap();
            assert_eq!(m["command"], "threads");
            write_message(&mut sw, &json!({"seq": 1, "type": "event", "event": "output", "body": {"output": "hi"}})).unwrap();
            write_message(&mut sw, &json!({"seq": 2, "type": "request", "command": "startDebugging", "arguments": {"x": 1}})).unwrap();
            write_message(&mut sw, &json!({"seq": 3, "type": "response", "request_seq": m["seq"], "success": true, "command": "threads", "body": {"threads": []}})).unwrap();
            let m2 = read_message(&mut sr).unwrap().unwrap();
            assert_eq!(m2["type"], "response");
            assert_eq!(m2["request_seq"], 2);
            let m3 = read_message(&mut sr).unwrap().unwrap();
            write_message(&mut sw, &json!({"seq": 4, "type": "response", "request_seq": m3["seq"], "success": false, "command": "evaluate", "message": "x", "body": {"error": {"format": "cannot find symbol"}}})).unwrap();
        });
        let body = dap.request("threads", json!({}), Duration::from_secs(5)).unwrap();
        assert_eq!(body["threads"], json!([]));
        assert!(matches!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Incoming::Event { event, .. } if event == "output"));
        match rx.recv_timeout(Duration::from_secs(5)).unwrap() {
            Incoming::Request { seq, command, .. } => {
                assert_eq!(command, "startDebugging");
                dap.respond(seq, &command, Ok(json!({})));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(dap.request("evaluate", json!({}), Duration::from_secs(5)), Err("cannot find symbol".to_string()));
        h.join().unwrap();
        assert!(matches!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Incoming::Closed));
        assert!(!dap.alive());
    }
}
