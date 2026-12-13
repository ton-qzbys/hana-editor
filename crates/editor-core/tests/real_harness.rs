//! The Editor's Harness client against the REAL Harness apps API (hana-core + MockProvider in another process, loopback, test key):
//! status, ai_chat, ai_complete + cancel, create_task, threads_for_folder, thread_changes (+ revert), events.
//! Ignored by default (it needs the hana-harness repository). Build the server once, then run:
//!   cd tests/real-harness && cargo build
//!   HANA_APPS_SERVER=$PWD/tests/real-harness/target/debug/real-harness cargo test -p editor-core --test real_harness -- --ignored
use editor_core::contract::*;
use editor_core::harness::Harness;
use editor_core::known::KnownFolders;
use editor_core::secrets::{MemorySecrets, Secrets};
use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type Events = Arc<Mutex<Vec<(String, Value)>>>;

struct Server {
    child: Child,
    info: Value,
}

impl Server {
    fn start(latency_ms: u64) -> Server {
        let bin = std::env::var("HANA_APPS_SERVER").expect("HANA_APPS_SERVER = path of tests/real-harness/target/debug/real-harness");
        let mut child = Command::new(bin).arg(latency_ms.to_string()).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut line = String::new();
        BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
        Server { child, info: serde_json::from_str(&line).unwrap_or_else(|e| panic!("server said {line:?}: {e}")) }
    }
    fn s(&self, k: &str) -> String {
        self.info[k].as_str().unwrap().to_string()
    }
    fn client(&self) -> (Harness, Events, std::path::PathBuf) {
        let secrets = Arc::new(MemorySecrets::default());
        secrets.set("harness-key", &self.s("key")).unwrap();
        let known = Arc::new(KnownFolders::default());
        known.add(std::path::Path::new(&self.s("svc")));
        let dir = std::env::temp_dir().join(format!("hana-editor-real-{}-{}", self.info["port"], std::process::id()));
        let h = Harness::new(secrets, dir.clone(), known);
        h.set_port(self.info["port"].as_u64().unwrap() as u16);
        let events: Events = Arc::new(Mutex::new(Vec::new()));
        let g = events.clone();
        h.set_emitter(Arc::new(move |n, v| g.lock().unwrap().push((n.to_string(), v))));
        (h, events, dir)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

fn wait_for(events: &Events, ok: impl Fn(&[(String, Value)]) -> bool) {
    let end = Instant::now() + Duration::from_secs(15);
    while Instant::now() < end {
        if ok(&events.lock().unwrap()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("not seen: {:?}", events.lock().unwrap());
}

#[test]
#[ignore = "needs the hana-harness repository: see the file header"]
fn the_editor_client_works_against_the_real_apps_api() {
    let sv = Server::start(20);
    let (h, events, _dir) = sv.client();
    let app = format!("{}/App.java", sv.s("svc"));

    // status: hello, models, usage
    let s = h.status();
    assert!(s.running, "{s:?}");
    assert!(s.version.is_some() && s.chat_model.is_some() && s.completion_model.is_some(), "{s:?}");

    // ai_chat: text arrives and the last chunk is done without an error; a second turn works (history is ours)
    for (i, text) in ["why does this fail? token ghp_abcdefghijklmnopqrstuvwxyz0123456789", "and now?"].iter().enumerate() {
        h.chat_send(&AiChatRequest {
            session_id: "s1".into(),
            text: text.to_string(),
            context: vec![ContextChip { kind: "file".into(), path: app.clone(), from_line: None, to_line: None, text: None }],
            model: None,
        })
        .unwrap();
        wait_for(&events, |e| e.iter().filter(|(n, v)| n == "ai_chat_chunk" && v["done"] == true).count() == i + 1);
    }
    {
        let ev = events.lock().unwrap();
        assert!(
            ev.iter().any(|(n, v)| n == "ai_chat_chunk" && v["done"] == false && !v["text"].as_str().unwrap().is_empty()),
            "no text came"
        );
        assert!(ev.iter().filter(|(_, v)| v["done"] == true).all(|(_, v)| v["error"].is_null()), "{ev:?}");
    }

    // ai_complete gives text
    let c = h
        .complete(&AiCompleteRequest { request_id: "c1".into(), path: app.clone(), prefix: "int x = ".into(), suffix: ";".into() })
        .unwrap();
    assert!(c.is_some_and(|c| !c.text.is_empty()));

    // create_task (hand-off) makes a thread with a link; threads_for_folder lists it
    let handed = h
        .hand_off(&HandOffRequest {
            file: app.clone(),
            from_line: Some(1),
            to_line: Some(2),
            text: "why is a here?".into(),
            problems: vec![],
        })
        .unwrap();
    let link = handed.thread_link.expect("a link");
    assert!(link.starts_with("hanaharness://open?v=1&thread="), "{link}");
    let id = link.rsplit('=').next().unwrap().to_string();
    assert!(h.threads(&sv.s("svc")).unwrap().iter().any(|t| t.id == id));

    // events: the ask task runs on the mock; its steps arrive as harness_changes
    wait_for(&events, |e| e.iter().any(|(n, v)| n == "harness_changes" && v["thread_id"] == id.as_str()));

    // thread_changes on the real worktree, then a refused hunk writes the file back
    let wt = sv.s("worktree_thread");
    let ch = h.changes(&wt).unwrap();
    // (the mock agent of the open ask task may add a file of its own: look at App.java only)
    let mine: Vec<_> = ch.hunks.iter().filter(|x| x.path == "App.java").collect();
    assert_eq!(mine.len(), 1, "{ch:?}");
    // a real hunk carries its context lines: new_start is the first CONTEXT line (the UI offsets by them)
    assert_eq!(mine[0].hunk.lines.first().map(|l| l.kind.as_str()), Some("context"));
    assert!(mine[0].hunk.lines.iter().any(|l| l.kind == "add" && l.text.contains("int b;")));
    h.decide(&wt, &mine[0].id, false).unwrap();
    assert_eq!(std::fs::read_to_string(std::path::Path::new(&ch.worktree).join("App.java")).unwrap(), "class App {\n  int a;\n}\n");
    assert!(h.changes(&wt).unwrap().hunks.iter().all(|x| x.path != "App.java"), "the refused hunk is gone");

    // a folder no project holds: nothing listed
    assert!(h.threads("/somewhere/else").unwrap().is_empty());
}

#[test]
#[ignore = "needs the hana-harness repository: see the file header"]
fn a_completion_cancelled_while_it_runs_answers_nothing() {
    let sv = Server::start(1500);
    let (h, _events, _dir) = sv.client();
    let h2 = h.clone();
    let app = format!("{}/App.java", sv.s("svc"));
    let t = std::thread::spawn(move || {
        h2.complete(&AiCompleteRequest { request_id: "c2".into(), path: app, prefix: "int y = ".into(), suffix: "".into() })
    });
    std::thread::sleep(Duration::from_millis(400));
    h.cancel("c2").unwrap();
    assert!(t.join().unwrap().unwrap().is_none());
}

/// Pairing v1 against the real server: no key saved, the Editor asks, "the user" answers Allow (stdin of the server), the key
/// arrives, is saved, and works on a real call; a second server run answers Deny.
#[test]
#[ignore = "needs the hana-harness repository: see the file header"]
fn pairing_gets_the_key_without_pasting_it() {
    use std::io::Write;
    let mut sv = Server::start(20);
    let secrets = Arc::new(MemorySecrets::default());
    let known = Arc::new(KnownFolders::default());
    let dir = std::env::temp_dir().join(format!("hana-editor-pair-{}-{}", sv.info["port"], std::process::id()));
    let h = Harness::new(secrets.clone(), dir, known);
    h.set_port(sv.info["port"].as_u64().unwrap() as u16);
    let events: Events = Arc::new(Mutex::new(Vec::new()));
    let g = events.clone();
    h.set_emitter(Arc::new(move |n, v| g.lock().unwrap().push((n.to_string(), v))));
    assert!(!h.status().key_set);
    assert_eq!(h.pair_request(true, Some((47645, "hek_realtest0123".into()))).state, "waiting");
    writeln!(sv.child.stdin.as_mut().unwrap(), "allow").unwrap();
    wait_for(&events, |e| e.iter().any(|(n, v)| n == "harness_pair" && v["state"] == "allowed"));
    assert_eq!(secrets.get("harness-key").as_deref(), Some(sv.s("key").as_str()), "the shared apps-API key");
    let st = h.status();
    assert!(st.running && st.key_set, "{st:?}");
    // a second ask by itself does not go out; the user's button asks again and is denied
    assert_eq!(h.pair_request(false, None).state, "allowed");
    assert_eq!(h.pair_request(true, None).state, "waiting");
    writeln!(sv.child.stdin.as_mut().unwrap(), "deny").unwrap();
    wait_for(&events, |e| e.iter().any(|(n, v)| n == "harness_pair" && v["state"] == "denied"));
}
