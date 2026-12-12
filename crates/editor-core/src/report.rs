//! Report a problem: the one POST (wire format v1, plans/report-problem-2026-12-12/build-brief.md).
//! hana-ui draws the dialog and keeps the outbox; the UI builds the report JSON and hands it here with the picture (base64 PNG).
//! The key is compiled in (`HANA_REPORT_KEY` at build time, set by `scripts/release.ps1`); it never reaches the UI bundle.
//! Nothing here logs the text or the picture.

use base64::Engine;
use serde::Serialize;

pub const URL: &str = "https://hana-harness.cortexboxai.com/api/report";
/// Biggest picture the server takes (6 MB); a bigger one is not sent and the text goes alone.
const MAX_PICTURE: usize = 6 * 1024 * 1024;

/// The anti-noise key of this build ("" = reporting is off in this build).
pub fn key() -> &'static str {
    option_env!("HANA_REPORT_KEY").unwrap_or("")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SendOutcome {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// Sending again cannot help (the server said the shape or size is wrong, or this build has no key): the UI does not keep it.
    pub permanent: bool,
}

impl SendOutcome {
    fn done() -> Self {
        Self { ok: true, error: None, permanent: false }
    }
    fn failed(error: impl Into<String>, permanent: bool) -> Self {
        Self { ok: false, error: Some(error.into()), permanent }
    }
}

/// The multipart body: `report` (JSON) and, when there is one, `picture` (PNG).
pub fn multipart_body(boundary: &str, report: &str, picture: Option<&[u8]>) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"report\"; filename=\"report.json\"\r\nContent-Type: application/json\r\n\r\n").as_bytes());
    b.extend_from_slice(report.as_bytes());
    b.extend_from_slice(b"\r\n");
    if let Some(p) = picture {
        b.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"picture\"; filename=\"picture.png\"\r\nContent-Type: image/png\r\n\r\n").as_bytes());
        b.extend_from_slice(p);
        b.extend_from_slice(b"\r\n");
    }
    b.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    b
}

/// Post one report (blocking: the shell calls it on a worker thread). `picture` is base64 PNG or None (text only).
pub fn post(url: &str, key: &str, report: &str, picture: Option<&str>) -> SendOutcome {
    if key.is_empty() {
        return SendOutcome::failed("not set up", true);
    }
    let png = match picture {
        Some(p) => match base64::engine::general_purpose::STANDARD.decode(p) {
            Ok(v) if v.len() <= MAX_PICTURE => Some(v),
            _ => None,
        },
        None => None,
    };
    let boundary = format!("hana{:x}", std::process::id() as u64 ^ (report.len() as u64 * 7919));
    let body = multipart_body(&boundary, report, png.as_deref());
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(30)).build();
    match agent
        .post(url)
        .set("X-Hana-Report-Key", key)
        .set("Content-Type", &format!("multipart/form-data; boundary={boundary}"))
        .send_bytes(&body)
    {
        Ok(r) if r.status() == 201 => SendOutcome::done(),
        Ok(r) => SendOutcome::failed(r.status().to_string(), false),
        Err(ureq::Error::Status(code, _)) => SendOutcome::failed(code.to_string(), code == 400 || code == 413),
        Err(_) => SendOutcome::failed("network", false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// A fake endpoint on 127.0.0.1: reads one request, answers with `status`, hands the raw request back.
    fn fake(status: u16) -> (String, std::thread::JoinHandle<Vec<u8>>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/api/report", l.local_addr().unwrap());
        let h = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut got = Vec::new();
            let mut buf = [0u8; 8192];
            loop {
                let n = s.read(&mut buf).unwrap();
                got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got).to_string();
                if let Some(i) = text.find("\r\n\r\n") {
                    let len = text[..i]
                        .to_lowercase()
                        .split("content-length:")
                        .nth(1)
                        .and_then(|r| r.trim().split("\r\n").next().and_then(|v| v.trim().parse::<usize>().ok()))
                        .unwrap_or(0);
                    if got.len() >= i + 4 + len {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let reply = format!("HTTP/1.1 {status} X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
            s.write_all(reply.as_bytes()).unwrap();
            got
        });
        (url, h)
    }

    #[test]
    fn body_has_report_and_picture_parts() {
        let b = String::from_utf8(multipart_body("B", "{\"v\":1}", Some(b"PNG"))).unwrap();
        assert!(b.contains("name=\"report\"") && b.contains("{\"v\":1}") && b.contains("name=\"picture\"") && b.ends_with("--B--\r\n"));
        let t = String::from_utf8(multipart_body("B", "{}", None)).unwrap();
        assert!(!t.contains("picture"));
    }

    #[test]
    fn no_key_is_a_permanent_not_set_up() {
        let r = post("http://127.0.0.1:1/x", "", "{}", None);
        assert_eq!(r, SendOutcome::failed("not set up", true));
    }

    #[test]
    fn created_is_ok_and_the_key_header_and_picture_arrive() {
        let (url, h) = fake(201);
        let png = base64::engine::general_purpose::STANDARD.encode(b"\x89PNGdata");
        let r = post(&url, "k-test", "{\"v\":1,\"id\":\"a\"}", Some(&png));
        assert!(r.ok);
        let raw = String::from_utf8_lossy(&h.join().unwrap()).to_string();
        assert!(raw.to_lowercase().contains("x-hana-report-key: k-test"));
        assert!(raw.contains("name=\"picture\"") && raw.contains("{\"v\":1,\"id\":\"a\"}"));
    }

    #[test]
    fn statuses_map_to_kept_or_not_kept() {
        for (status, permanent) in [(400u16, true), (413, true), (401, false), (429, false), (500, false)] {
            let (url, h) = fake(status);
            let r = post(&url, "k", "{}", None);
            h.join().unwrap();
            assert_eq!(r, SendOutcome::failed(status.to_string(), permanent), "{status}");
        }
    }

    #[test]
    fn an_unreachable_server_is_kept() {
        let r = post("http://127.0.0.1:1/api/report", "k", "{}", None);
        assert!(!r.ok && !r.permanent);
    }
}
