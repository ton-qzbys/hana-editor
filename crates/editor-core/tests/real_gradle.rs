//! Real runs of lane L4 against the sample project in `tests/fixtures/spring-sample` (a Spring Boot + Gradle wrapper project with two
//! profiles, one passing and one failing JUnit test). They need a JDK 17+ and a network that reaches the Gradle distribution and
//! Maven Central, and take a few minutes the first time, so they are ignored by default:
//!
//!     cargo test -p editor-core --test real_gradle -- --ignored --nocapture --test-threads=1
//!
//! The sample is copied to a temp folder first, so the repository stays clean.
use editor_core::handlers::Core;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn copy_dir(from: &Path, to: &Path) {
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

fn project(name: &str) -> (Core, PathBuf) {
    let root = std::env::temp_dir().join(format!("hana-editor-real-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/spring-sample"), &root);
    let core = Core::new(root.join("data"));
    core.set_root(Some(root.clone()));
    (core, root)
}

fn wait_until(what: &str, secs: u64, mut ok: impl FnMut() -> bool) {
    let t0 = Instant::now();
    while !ok() {
        assert!(t0.elapsed().as_secs() < secs, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn log_text(core: &Core, run_id: &str) -> String {
    core.l4.runs.log(run_id, 0).unwrap().lines.iter().map(|l| l.text.clone()).collect::<Vec<_>>().join("\n")
}

fn exited(core: &Core, run_id: &str) -> Option<i32> {
    core.l4.runs.get(run_id).unwrap().lock().unwrap().exited
}

fn http_get(port: u16, path: &str) -> Option<String> {
    let mut s = TcpStream::connect_timeout(&format!("127.0.0.1:{port}").parse().unwrap(), Duration::from_millis(500)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    write!(s, "GET {path} HTTP/1.0\r\nHost: localhost\r\n\r\n").ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    Some(out)
}

#[test]
#[ignore = "needs a JDK 17+ and network for Gradle; run with --ignored"]
fn real_gradle_test_run_reads_the_real_junit_xml() {
    let (core, root) = project("test");
    let services: Value = core.handle("list_services", &json!({})).unwrap();
    assert_eq!(services[0]["id"], ".");
    assert_eq!(services[0]["port"], 18081);
    assert_eq!(services[0]["profiles"], json!(["sit", "uat"]));
    let info = core.handle("run_tests", &json!({ "request": { "service_id": ".", "filter": null } })).unwrap();
    let run_id = info["run_id"].as_str().unwrap().to_string();
    wait_until("the Gradle test run", 600, || exited(&core, &run_id).is_some());
    std::thread::sleep(Duration::from_millis(300));
    let results: Vec<Value> = serde_json::from_value(core.handle("test_results", &json!({ "runId": run_id })).unwrap()).unwrap();
    let log = log_text(&core, &run_id);
    assert_eq!(results.len(), 2, "results: {results:?}\n{log}");
    let pass = results.iter().find(|r| r["name"] == "hello_passes").unwrap();
    let fail = results.iter().find(|r| r["name"] == "status_fails_on_purpose").unwrap();
    assert_eq!(pass["status"], "passed");
    assert_eq!(
        (fail["status"].clone(), fail["expected"].clone(), fail["actual"].clone()),
        (json!("failed"), json!("201"), json!("200")),
        "{fail}"
    );
    assert_eq!(fail["path"], "src/test/java/com/acme/sample/SampleApplicationTest.java");
    assert!(fail["line"].as_u64().is_some_and(|l| l > 10), "line: {}", fail["line"]);
    // run again: only the failed test
    let again = core.handle("rerun_failed", &json!({ "runId": run_id })).unwrap();
    let again_id = again["run_id"].as_str().unwrap().to_string();
    wait_until("the second test run", 600, || exited(&core, &again_id).is_some());
    std::thread::sleep(Duration::from_millis(300));
    let second: Vec<Value> = serde_json::from_value(core.handle("test_results", &json!({ "runId": again_id })).unwrap()).unwrap();
    assert!(second.iter().all(|r| r["name"] == "status_fails_on_purpose"), "{second:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "needs a JDK 17+ and network for Gradle; run with --ignored"]
fn real_boot_run_shows_the_port_and_stop_kills_the_tree() {
    let (core, root) = project("boot");
    let info = core.handle("run_service", &json!({ "serviceId": ".", "profiles": ["sit"] })).unwrap();
    let run_id = info["run_id"].as_str().unwrap().to_string();
    wait_until("the port line in the log", 600, || {
        core.l4.runs.get(&run_id).unwrap().lock().unwrap().port.is_some() || exited(&core, &run_id).is_some()
    });
    let log = log_text(&core, &run_id);
    assert_eq!(core.l4.runs.get(&run_id).unwrap().lock().unwrap().port, Some(18081), "{log}");
    assert!(log.contains("profile") && log.contains("sit"), "the sit profile should be active:\n{log}");
    let services: Value = core.handle("list_services", &json!({})).unwrap();
    assert_eq!(services[0]["chosen"], json!(["sit"]));
    let hello = http_get(18081, "/hello").expect("the service answers on its port");
    assert!(hello.ends_with("hello"), "{hello}");
    core.handle("stop_service", &json!({ "runId": run_id })).unwrap();
    wait_until("the run to end", 60, || exited(&core, &run_id).is_some());
    // the java child must be gone with gradle: nothing listens any more
    wait_until("the port to close", 30, || http_get(18081, "/hello").is_none());
    let _ = std::fs::remove_dir_all(&root);
}
