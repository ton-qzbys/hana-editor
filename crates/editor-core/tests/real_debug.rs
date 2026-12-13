//! B5 against REAL adapters. Ignored by default (they download js-debug and a Node, or need a Java helper); run with
//! `cargo test -p editor-core --test real_debug -- --ignored --nocapture --test-threads=1`.
use editor_core::contract::{DebugBreakpoint, DebugStartRequest};
use editor_core::debug::{node::NodeBackend, Debug};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn until(what: &str, secs: u64, f: impl Fn() -> bool) {
    let t0 = Instant::now();
    while !f() {
        assert!(t0.elapsed() < Duration::from_secs(secs), "timed out waiting for: {what}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// js-debug on the private Node, a script with a breakpoint on line 3: stops there, reads locals, evaluates, continues to the end.
/// The data folder is `HANA_DEBUG_DATA` (so a second run does not download again) or a temporary one.
#[test]
#[ignore = "downloads js-debug and the private Node"]
fn js_debug_hits_a_breakpoint_in_a_node_script() {
    let tmp = tempfile::tempdir().unwrap();
    let data = std::env::var("HANA_DEBUG_DATA").map(std::path::PathBuf::from).unwrap_or_else(|_| tmp.path().join("data"));
    let root = tmp.path().join("proj");
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/app.js"), "const a = 1;\nconst items = [a, 2, 3];\nconst b = a + 41;\nconsole.log('answer', b);\n")
        .unwrap();
    let dbg = Debug::new(data, Arc::new(NodeBackend { mirror: None }));
    let events: Arc<Mutex<Vec<(String, serde_json::Value)>>> = Arc::default();
    let ev = events.clone();
    dbg.set_event_sink(Arc::new(move |n, p| ev.lock().unwrap().push((n.to_string(), p))));
    dbg.set_root(Some(root.clone()));
    dbg.set_breakpoints("src/app.js", vec![DebugBreakpoint { line: 3, condition: None, log_message: None, verified: true, message: None }])
        .unwrap();
    dbg.start(DebugStartRequest { kind: "node".into(), script: Some("src/app.js".into()), ..Default::default() }).unwrap();
    until("paused at the breakpoint", 180, || {
        let s = dbg.state();
        assert!(s.status != "ended", "ended early: {s:?}");
        s.status == "paused"
    });
    let st = dbg.state();
    eprintln!("{st:#?}");
    assert_eq!(st.reason.as_deref(), Some("breakpoint"));
    assert_eq!((st.frames[0].path.as_deref(), st.frames[0].line), (Some("src/app.js"), 3));
    let local = st.scopes.iter().find(|s| s.name == "Local" || s.name == "Locals").expect("a local scope");
    let vars = dbg.variables(local.reference).unwrap();
    eprintln!("{vars:#?}");
    assert!(vars.iter().any(|v| v.name == "a" && v.value == "1"));
    let items = vars.iter().find(|v| v.name == "items").expect("items");
    assert!(items.reference > 0, "an array has children");
    assert!(dbg.variables(items.reference).unwrap().iter().any(|v| v.name == "1" && v.value == "2"));
    assert_eq!(dbg.evaluate("a + 41", "watch").unwrap().value, "42");
    dbg.control("next").unwrap();
    until("stepped", 30, || dbg.state().status == "paused" && dbg.state().frames.first().is_some_and(|f| f.line == 4));
    dbg.control("continue").unwrap();
    until("ended", 60, || dbg.state().status == "ended");
    let out: Vec<String> =
        events.lock().unwrap().iter().filter(|(n, _)| n == "debug_output").map(|(_, p)| p["text"].as_str().unwrap().to_string()).collect();
    eprintln!("{out:?}");
    assert!(out.iter().any(|l| l.contains("answer 42")), "the program's own output reaches the Debug console");
}

/// Java: Gradle `bootRun` of the sample under a JDWP agent, java-debug loaded into the real Java helper (jdtls), a breakpoint in
/// `hello()`, hit by a real HTTP request. Needs a JDK 17+ and a network for Gradle, Maven Central, GitHub and eclipse.org; the first run
/// downloads ~200 MB (set `HANA_DEBUG_DATA` to keep them between runs).
#[test]
#[ignore = "needs Java, Gradle and a long first download"]
fn java_debug_hits_a_breakpoint_in_the_spring_sample() {
    use editor_core::handlers::Core;
    use serde_json::{json, Value};
    use std::io::{Read, Write};
    use std::net::TcpStream;
    fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap().flatten() {
            let (p, name) = (e.path(), e.file_name());
            if name == "build" || name == ".gradle" {
                continue;
            }
            if p.is_dir() {
                copy_dir(&p, &to.join(&name));
            } else {
                std::fs::copy(&p, to.join(&name)).unwrap();
            }
        }
    }
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("sample");
    copy_dir(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/spring-sample"), &root);
    let data = std::env::var("HANA_DEBUG_DATA").map(std::path::PathBuf::from).unwrap_or_else(|_| tmp.path().join("data"));
    let core = Core::new(data);
    core.set_root(Some(root.clone()));
    let states: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
    let s2 = states.clone();
    core.set_event_sink(Arc::new(move |n, p| s2.lock().unwrap().push((n.to_string(), p))));
    let file = "src/main/java/com/acme/sample/SampleApplication.java";
    let placed = core.handle("debug_set_breakpoints", &json!({"path": file, "breakpoints": [{"line": 18}]})).unwrap();
    assert_eq!(placed[0]["line"], 18);
    core.handle("debug_start", &json!({"request": {"kind": "service", "service_id": ".", "profiles": ["sit"]}})).unwrap();
    let state = || core.handle("debug_state", &json!({})).unwrap();
    let t0 = Instant::now();
    let mut asked = false;
    loop {
        let s = state();
        eprintln!("[{:>3}s] {} {:?}", t0.elapsed().as_secs(), s["status"], s["detail"]);
        assert!(s["status"] != "ended", "ended early: {s}");
        if s["status"] == "running" && !asked {
            asked = true;
            // the service listens on 18081 once Spring is up: ask /hello from another thread (it waits at the breakpoint)
            std::thread::spawn(|| {
                let t = Instant::now();
                while t.elapsed() < Duration::from_secs(300) {
                    if let Ok(mut c) = TcpStream::connect("127.0.0.1:18081") {
                        let _ = write!(c, "GET /hello HTTP/1.0\r\nHost: localhost\r\n\r\n");
                        let mut out = String::new();
                        let _ = c.read_to_string(&mut out);
                        if out.ends_with("hello") {
                            return;
                        }
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
            });
        }
        if s["status"] == "paused" {
            break;
        }
        assert!(t0.elapsed() < Duration::from_secs(1500), "no stop at the breakpoint: {s}");
        std::thread::sleep(Duration::from_secs(3));
    }
    let s = state();
    eprintln!("{s:#}");
    assert_eq!(s["reason"], "breakpoint");
    assert_eq!(s["frames"][0]["path"], file);
    assert_eq!(s["frames"][0]["line"], 18);
    let scope = s["scopes"].as_array().unwrap().iter().find(|x| x["name"] == "Local" || x["name"] == "Locals").expect("locals scope");
    let vars = core.handle("debug_variables", &json!({"reference": scope["reference"]})).unwrap();
    eprintln!("{vars:#}");
    assert!(vars.as_array().unwrap().iter().any(|v| v["name"] == "this"));
    let e = core.handle("debug_evaluate", &json!({"expression": "1 + 1", "context": "watch"})).unwrap();
    assert_eq!(e["value"], "2", "{e}");
    core.handle("debug_control", &json!({"action": "continue"})).unwrap();
    std::thread::sleep(Duration::from_secs(2));
    core.handle("debug_control", &json!({"action": "stop"})).unwrap();
    let t1 = Instant::now();
    while state()["status"] != "ended" {
        assert!(t1.elapsed() < Duration::from_secs(60), "did not end");
        std::thread::sleep(Duration::from_millis(200));
    }
    core.lsp.stop_all();
}
