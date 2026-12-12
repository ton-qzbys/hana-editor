//! A tiny HTTP/1.1 client for the Harness apps API on loopback (127.0.0.1 only): JSON bodies, `Connection: close`, a plain
//! body or `Transfer-Encoding: chunked`, and Server-Sent Events read line by line. No TLS, no redirects, no proxy: the only
//! peer is Hana Harness on the same computer, so a full HTTP crate would only cost size and start-up time.
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

pub struct Response {
    pub status: u16,
    reader: BufReader<TcpStream>,
    chunked: bool,
    length: Option<usize>,
    /// A second handle on the socket, so another thread can close it to stop a read.
    pub stream: TcpStream,
}

/// Opens the connection and sends the request; the status line and headers are already read when this returns.
/// `read_timeout` is how long one read may wait (an SSE stream gets a keep-alive comment every 20 s).
pub fn send(port: u16, method: &str, path: &str, key: &str, body: Option<&str>, read_timeout: Duration) -> io::Result<Response> {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2))?;
    stream.set_read_timeout(Some(read_timeout))?;
    stream.set_write_timeout(Some(Duration::from_secs(10)))?;
    let body = body.unwrap_or("");
    // an empty key sends no Authorization header (the pairing calls need none)
    let auth = if key.is_empty() { String::new() } else { format!("Authorization: Bearer {key}\r\n") };
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{auth}X-Hana-App: editor\r\nConnection: close\r\n");
    if method == "POST" {
        head.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n", body.len()));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.as_bytes())?;
    let keep = stream.try_clone()?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let status = line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad status line"))?;
    let (mut chunked, mut length) = (false, None);
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            if k == "transfer-encoding" && v.to_ascii_lowercase().contains("chunked") {
                chunked = true;
            } else if k == "content-length" {
                length = v.parse().ok();
            }
        }
    }
    Ok(Response { status, reader, chunked, length, stream: keep })
}

impl Response {
    /// The whole body as text (JSON replies).
    pub fn text(mut self) -> io::Result<String> {
        let mut out = Vec::new();
        self.body().read_to_end(&mut out)?;
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    fn body(&mut self) -> Body<'_> {
        Body { r: &mut self.reader, chunked: self.chunked, left: self.length, chunk_left: 0, done: false }
    }

    /// Reads Server-Sent Events: `f(event, data)` for each one; return `false` to stop. Comment lines (keep-alive) are skipped.
    pub fn events(mut self, mut f: impl FnMut(&str, &str) -> bool) -> io::Result<()> {
        let mut lines = BufReader::new(self.body());
        let (mut event, mut data) = (String::new(), String::new());
        let mut line = String::new();
        loop {
            line.clear();
            if lines.read_line(&mut line)? == 0 {
                return Ok(());
            }
            let l = line.trim_end_matches(['\r', '\n']);
            if l.is_empty() {
                if !event.is_empty() || !data.is_empty() {
                    let name = if event.is_empty() { "message" } else { &event };
                    if !f(name, &data) {
                        return Ok(());
                    }
                }
                event.clear();
                data.clear();
            } else if l.starts_with(':') {
                continue;
            } else if let Some(v) = l.strip_prefix("event:") {
                event = v.trim().to_string();
            } else if let Some(v) = l.strip_prefix("data:") {
                if !data.is_empty() {
                    data.push('\n');
                }
                data.push_str(v.strip_prefix(' ').unwrap_or(v));
            }
        }
    }
}

/// The body with chunked framing removed.
struct Body<'a> {
    r: &'a mut BufReader<TcpStream>,
    chunked: bool,
    left: Option<usize>,
    chunk_left: usize,
    done: bool,
}

impl Read for Body<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.done || buf.is_empty() {
            return Ok(0);
        }
        if !self.chunked {
            let want = self.left.map_or(buf.len(), |l| l.min(buf.len()));
            if want == 0 {
                self.done = true;
                return Ok(0);
            }
            let n = self.r.read(&mut buf[..want])?;
            if let Some(l) = self.left.as_mut() {
                *l -= n;
            }
            if n == 0 {
                self.done = true;
            }
            return Ok(n);
        }
        if self.chunk_left == 0 {
            let mut line = String::new();
            self.r.read_line(&mut line)?;
            if line.trim().is_empty() {
                // the CRLF that ends the previous chunk
                line.clear();
                self.r.read_line(&mut line)?;
            }
            let size = usize::from_str_radix(line.trim().split(';').next().unwrap_or("0"), 16)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad chunk size"))?;
            if size == 0 {
                self.done = true;
                return Ok(0);
            }
            self.chunk_left = size;
        }
        let want = self.chunk_left.min(buf.len());
        let n = self.r.read(&mut buf[..want])?;
        if n == 0 {
            self.done = true;
        }
        self.chunk_left -= n;
        Ok(n)
    }
}

#[cfg(test)]
pub mod fake {
    //! A fake Harness for tests: answers each connection from a closure `(method, path, headers, body) -> reply bytes`.
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    pub struct Request {
        pub method: String,
        pub path: String,
        pub auth: String,
        pub body: String,
    }

    pub fn json(status: u16, body: &str) -> Vec<u8> {
        format!(
            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
        .into_bytes()
    }

    /// An SSE reply with the events as chunked pieces (the way axum sends them).
    pub fn sse(events: &[(&str, &str)]) -> Vec<u8> {
        let mut out =
            b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n".to_vec();
        for (e, d) in events {
            let piece = format!(": keep-alive\n\nevent: {e}\ndata: {d}\n\n");
            out.extend(format!("{:x}\r\n{piece}\r\n", piece.len()).into_bytes());
        }
        out.extend(b"0\r\n\r\n");
        out
    }

    /// Starts the fake; returns its port and the list of requests it saw.
    pub fn start(reply: impl Fn(&Request) -> Vec<u8> + Send + 'static) -> (u16, Arc<Mutex<Vec<Request>>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let s2 = seen.clone();
        std::thread::spawn(move || {
            for conn in l.incoming() {
                let Ok(mut c) = conn else { break };
                let mut r = BufReader::new(c.try_clone().unwrap());
                let mut first = String::new();
                if r.read_line(&mut first).unwrap_or(0) == 0 {
                    continue;
                }
                let mut parts = first.split_whitespace();
                let (method, path) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
                let (mut auth, mut len) = (String::new(), 0usize);
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    if h.trim().is_empty() {
                        break;
                    }
                    let lower = h.to_ascii_lowercase();
                    if let Some(v) = lower.strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap_or(0);
                    }
                    if lower.starts_with("authorization:") {
                        auth = h.split_once(':').unwrap().1.trim().to_string();
                    }
                }
                let mut body = vec![0u8; len];
                r.read_exact(&mut body).unwrap();
                let req = Request { method, path, auth, body: String::from_utf8_lossy(&body).into_owned() };
                let out = reply(&req);
                s2.lock().unwrap().push(req);
                let _ = c.write_all(&out);
            }
        });
        (port, seen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_plain_json_reply_and_sends_the_key() {
        let (port, seen) = fake::start(|_| fake::json(200, r#"{"ok":true}"#));
        let r = send(port, "POST", "/v1/x", "hhk_abc", Some(r#"{"v":1}"#), Duration::from_secs(5)).unwrap();
        assert_eq!(r.status, 200);
        assert_eq!(r.text().unwrap(), r#"{"ok":true}"#);
        let s = seen.lock().unwrap();
        assert_eq!(s[0].auth, "Bearer hhk_abc");
        assert_eq!(s[0].body, r#"{"v":1}"#);
    }

    #[test]
    fn reads_chunked_server_sent_events() {
        let (port, _) = fake::start(|_| fake::sse(&[("delta", r#"{"text":"สวัสดี"}"#), ("done", "{}")]));
        let r = send(port, "GET", "/v1/events", "k", None, Duration::from_secs(5)).unwrap();
        let mut got = vec![];
        r.events(|e, d| {
            got.push((e.to_string(), d.to_string()));
            true
        })
        .unwrap();
        assert_eq!(got, vec![("delta".into(), r#"{"text":"สวัสดี"}"#.into()), ("done".into(), "{}".into())]);
    }
}
