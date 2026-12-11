//! Prints the numbers `docs/perf.md` quotes: open + index of a generated 1,000-file project, Ctrl P, project text search, and the
//! memory of the core with no language server. Ignored by default (it measures, it does not guard; the guards are in
//! `search/tests.rs`). Run: `cargo test -p editor-core --release --test perf_report -- --ignored --nocapture`
use editor_core::handlers::Core;
use serde_json::json;
use std::time::Instant;

fn ms<T>(f: impl FnOnce() -> T) -> (T, f64) {
    let t = Instant::now();
    let r = f();
    (r, t.elapsed().as_secs_f64() * 1000.0)
}

#[test]
#[ignore]
fn numbers_for_perf_md() {
    let root = std::env::temp_dir().join(format!("editor-perf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for i in 0..1000 {
        let dir = root.join(format!("services/svc{}/src/main/java/com/acme/pkg{}", i % 20, i % 50));
        std::fs::create_dir_all(&dir).unwrap();
        let body: String = (0..100).map(|l| format!("    private final Service svc{l} = new Service{i}(); // line {l}\n")).collect();
        std::fs::write(dir.join(format!("Thing{i}Controller.java")), body).unwrap();
    }
    let data = root.join("data");
    let core = Core::new(data);
    let rss0 = editor_core::selftest::rss_mb();
    let (_, open) = ms(|| core.handle("open_folder", &json!({ "path": root.to_string_lossy() })).unwrap());
    // the first Ctrl P builds the file index when it is not ready yet
    let (_, first_p) = ms(|| core.handle("search_files", &json!({ "query": "thing7ctrl", "limit": 20 })).unwrap());
    let mut p = Vec::new();
    for q in ["thing7ctrl", "svc3 th", "controller", "t99c"] {
        let (_, t) = ms(|| core.handle("search_files", &json!({ "query": q, "limit": 20 })).unwrap());
        p.push(t);
    }
    let req = |q: &str| json!({ "request": { "search_id": "p", "query": q, "match_case": true, "whole_word": false, "regex": false, "include": null, "exclude": null, "limit": 500 } });
    let (_, first_t) = ms(|| core.handle("search_text", &req("Service999")).unwrap());
    let (_, t2) = ms(|| core.handle("search_text", &req("Service998")).unwrap());
    let (_, t3) = ms(|| core.handle("search_text", &req("svc42 = new")).unwrap());
    let rss1 = editor_core::selftest::rss_mb();
    println!("PERF open_folder {open:.1} ms; first Ctrl P {first_p:.2} ms; Ctrl P later {p:?} ms");
    println!("PERF text search first {first_t:.1} ms, then {t2:.1} ms and {t3:.1} ms (1,000 files x 100 lines)");
    println!("PERF core RSS before {rss0:?} MB, after open + index + searches {rss1:?} MB");
    core.shutdown();
    let _ = std::fs::remove_dir_all(&root);
}
