//! Pairing v1, the Editor's side (hana-ui `docs/integration.md` 4d): ask Hana Harness for its key, wait for the user's Allow in
//! Harness, keep the key in the credential store. No key to paste. The Editor asks at most once by itself per run (the UI calls
//! `harness_pair_request` with `user: false` when there is no working key); a denied or expired ask is asked again only when the
//! user presses "ขออีกครั้ง" (`user: true`). Manual key paste stays in Settings as the fallback.
use crate::contract::HarnessPairing;
use crate::harness::{port_from_status_file, Harness};
use crate::http;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Harness keeps a request 2 minutes; each long poll waits up to 25 s.
const POLL_READ: Duration = Duration::from_secs(32);
const POLLS: usize = 8;

impl Harness {
    pub fn pair_state(&self) -> HarnessPairing {
        self.0.pair.lock().unwrap_or_else(|x| x.into_inner()).clone()
    }

    fn pair_set(&self, state: &str) -> HarnessPairing {
        let s = HarnessPairing::of(state);
        *self.0.pair.lock().unwrap_or_else(|x| x.into_inner()) = s.clone();
        self.emit("harness_pair", json!(s));
        s
    }

    /// Ask Harness to pair. `user` = the user pressed the button (always asks); otherwise it asks only the first time in this run.
    /// `mcp` = the Editor's own MCP port and key when that server is on, so Harness gets the Editor's tools too.
    pub fn pair_request(&self, user: bool, mcp: Option<(u16, String)>) -> HarnessPairing {
        if self.pair_state().state == "waiting" {
            return self.pair_state();
        }
        if !user && self.0.pair_asked.load(Ordering::SeqCst) {
            return self.pair_state();
        }
        // a fresh read of harness.json: no file / no port = Harness is not running (or its switch is off)
        let Some(port) = self.override_port().or_else(port_from_status_file) else {
            return self.pair_set("no_harness");
        };
        self.0.pair_asked.store(true, Ordering::SeqCst);
        let gen = self.0.pair_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let s = self.pair_set("waiting");
        let me = self.clone();
        std::thread::Builder::new()
            .name("hana-editor-pair".into())
            .spawn(move || {
                let end = me.pair_run(port, gen, mcp);
                if me.0.pair_gen.load(Ordering::SeqCst) == gen {
                    me.pair_set(end);
                }
            })
            .ok();
        s
    }

    /// The user cancelled the wait: the result of the running ask is dropped.
    pub fn pair_cancel(&self) -> HarnessPairing {
        self.0.pair_gen.fetch_add(1, Ordering::SeqCst);
        self.pair_set("idle")
    }

    /// The ask and the polling; returns the state it ended in. Nothing is stored before Harness says `allowed`.
    fn pair_run(&self, port: u16, gen: u64, mcp: Option<(u16, String)>) -> &'static str {
        let body = json!({
            "v": 1,
            "app": "editor",
            "name": "Hana Editor",
            "pid": std::process::id(),
            "mcp": mcp.map(|(p, k)| json!({ "port": p, "key": k })).unwrap_or(Value::Null),
        });
        let Ok(r) = http::send(port, "POST", "/v1/pair", "", Some(&body.to_string()), Duration::from_secs(10)) else {
            return "unreachable";
        };
        let status = r.status;
        let Ok(text) = r.text() else { return "unreachable" };
        let id = match (status, serde_json::from_str::<Value>(&text).ok().and_then(|v| v["pairId"].as_str().map(String::from))) {
            (202, Some(id)) => id,
            _ => return "unreachable",
        };
        for _ in 0..POLLS {
            if self.0.pair_gen.load(Ordering::SeqCst) != gen || self.0.stop.load(Ordering::SeqCst) {
                return "idle";
            }
            let Ok(r) = http::send(port, "GET", &format!("/v1/pair/{id}"), "", None, POLL_READ) else { return "unreachable" };
            let status = r.status;
            let Ok(text) = r.text() else { return "unreachable" };
            if status == 404 {
                return "expired";
            }
            let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            match v["status"].as_str() {
                Some("allowed") => {
                    if self.0.pair_gen.load(Ordering::SeqCst) != gen {
                        return "idle"; // cancelled while the answer was on its way: nothing is kept
                    }
                    return match v["key"].as_str().map(|k| self.set_key(k)) {
                        Some(Ok(())) => "allowed",
                        _ => "unreachable",
                    };
                }
                Some("denied") => return "denied",
                Some("expired") => return "expired",
                _ => {}
            }
        }
        "expired"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::fake;
    use crate::known::KnownFolders;
    use crate::secrets::{MemorySecrets, Secrets, HARNESS_KEY};
    use std::sync::{Arc, Mutex};

    fn harness(port: u16) -> (Harness, Arc<MemorySecrets>) {
        let secrets = Arc::new(MemorySecrets::default());
        let h = Harness::new(secrets.clone(), std::env::temp_dir(), Arc::new(KnownFolders::default()));
        h.set_port(port);
        (h, secrets)
    }

    fn wait_state(h: &Harness, want: &str) {
        for _ in 0..200 {
            if h.pair_state().state == want {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("state is {} not {want}", h.pair_state().state);
    }

    #[test]
    fn allow_saves_the_key_and_sends_name_pid_and_the_mcp_key_without_authorization() {
        let (port, seen) = fake::start(|req| match (req.method.as_str(), req.path.as_str()) {
            ("POST", "/v1/pair") => fake::json(202, r#"{"pairId":"p1"}"#),
            _ => fake::json(200, r#"{"status":"allowed","key":"hhk_0123456789abcdef0123456789abcdef"}"#),
        });
        let (h, secrets) = harness(port);
        let events = Arc::new(Mutex::new(vec![]));
        let e2 = events.clone();
        h.set_emitter(Arc::new(move |n, p| e2.lock().unwrap().push((n.to_string(), p))));
        assert_eq!(h.pair_request(false, Some((47645, "hek_abc".into()))).state, "waiting");
        wait_state(&h, "allowed");
        assert_eq!(secrets.get(HARNESS_KEY).as_deref(), Some("hhk_0123456789abcdef0123456789abcdef"));
        let s = seen.lock().unwrap();
        assert_eq!(s[0].auth, "", "the pair calls carry no key");
        let b: Value = serde_json::from_str(&s[0].body).unwrap();
        assert_eq!((b["app"].as_str(), b["name"].as_str(), b["v"].as_u64()), (Some("editor"), Some("Hana Editor"), Some(1)));
        assert_eq!(
            (b["pid"].as_u64(), b["mcp"]["port"].as_u64(), b["mcp"]["key"].as_str()),
            (Some(std::process::id() as u64), Some(47645), Some("hek_abc"))
        );
        assert_eq!(s[1].path, "/v1/pair/p1");
        let ev = events.lock().unwrap();
        assert!(ev.iter().any(|(n, p)| n == "harness_pair" && p["state"] == "waiting"));
        assert!(ev.iter().any(|(n, p)| n == "harness_pair" && p["state"] == "allowed"));
    }

    #[test]
    fn mcp_is_null_when_the_editor_server_is_off() {
        let (port, seen) = fake::start(|req| {
            if req.method == "POST" {
                fake::json(202, r#"{"pairId":"p2"}"#)
            } else {
                fake::json(200, r#"{"status":"denied"}"#)
            }
        });
        let (h, _) = harness(port);
        h.pair_request(false, None);
        wait_state(&h, "denied");
        assert!(serde_json::from_str::<Value>(&seen.lock().unwrap()[0].body).unwrap()["mcp"].is_null());
    }

    #[test]
    fn denied_stores_nothing_and_is_not_asked_again_by_itself_only_by_the_user() {
        let (port, seen) = fake::start(|req| {
            if req.method == "POST" {
                fake::json(202, r#"{"pairId":"p3"}"#)
            } else {
                fake::json(200, r#"{"status":"denied"}"#)
            }
        });
        let (h, secrets) = harness(port);
        h.pair_request(false, None);
        wait_state(&h, "denied");
        assert!(secrets.get(HARNESS_KEY).is_none());
        let asks = |s: &Vec<fake::Request>| s.iter().filter(|r| r.method == "POST").count();
        assert_eq!(asks(&seen.lock().unwrap()), 1);
        assert_eq!(h.pair_request(false, None).state, "denied", "no second ask by itself in the same run");
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(asks(&seen.lock().unwrap()), 1);
        h.pair_request(true, None); // "ขออีกครั้ง"
        for _ in 0..100 {
            if asks(&seen.lock().unwrap()) == 2 {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        assert_eq!(asks(&seen.lock().unwrap()), 2);
    }

    #[test]
    fn a_vanished_request_is_expired_and_a_dead_port_is_unreachable() {
        let (port, _) = fake::start(|req| {
            if req.method == "POST" {
                fake::json(202, r#"{"pairId":"p4"}"#)
            } else {
                fake::json(404, r#"{"error":{"kind":"not_found","message":"x"}}"#)
            }
        });
        let (h, _) = harness(port);
        h.pair_request(false, None);
        wait_state(&h, "expired");
        let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let (h2, _) = harness(dead);
        h2.pair_request(false, None);
        wait_state(&h2, "unreachable");
    }

    #[test]
    fn rate_limited_or_refused_asks_say_unreachable_and_cancel_drops_the_answer() {
        let (port, _) = fake::start(|_| fake::json(429, r#"{"error":{"kind":"limit","message":"x"}}"#));
        let (h, _) = harness(port);
        h.pair_request(false, None);
        wait_state(&h, "unreachable");
        // cancel while waiting: the late `allowed` is dropped
        let (port, _) = fake::start(|req| {
            if req.method == "POST" {
                fake::json(202, r#"{"pairId":"p5"}"#)
            } else {
                std::thread::sleep(Duration::from_millis(300));
                fake::json(200, r#"{"status":"allowed","key":"hhk_0123456789abcdef0123456789abcdef"}"#)
            }
        });
        let (h, secrets) = harness(port);
        h.pair_request(false, None);
        assert_eq!(h.pair_cancel().state, "idle");
        std::thread::sleep(Duration::from_millis(700));
        assert_eq!(h.pair_state().state, "idle");
        assert!(secrets.get(HARNESS_KEY).is_none());
    }

    #[test]
    fn no_harness_json_and_no_port_means_no_harness_and_does_not_use_up_the_one_ask() {
        let secrets = Arc::new(MemorySecrets::default());
        let h = Harness::new(secrets, std::env::temp_dir(), Arc::new(KnownFolders::default()));
        // no port override and (in the test environment) no harness.json: `no_harness` unless a real Harness left a file here
        if port_from_status_file().is_none() {
            assert_eq!(h.pair_request(false, None).state, "no_harness");
            assert!(!h.0.pair_asked.load(Ordering::SeqCst));
        }
    }
}
