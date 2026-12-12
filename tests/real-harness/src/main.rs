//! Starts the Harness apps API on a free loopback port with a test key and a MockProvider, makes a git repository `svc` in a temp
//! folder and one thread whose worktree (under `.hana-worktrees`) holds one edited file, prints one JSON line
//! `{port,key,folder,svc,worktree_thread}` and runs until its stdin closes. Usage: real-harness [mock-latency-ms]
use hana_core::engine::Engine;
use hana_core::mock::MockProvider;
use hana_core::secrets::MemorySecrets;
use serde_json::json;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

fn git(dir: &Path, args: &[&str]) {
    let o = Command::new("git").arg("-C").arg(dir).args(["-c", "user.name=t", "-c", "user.email=t@t"]).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
}

#[tokio::main(flavor = "multi_thread")]
async fn main() {
    let latency: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(20);
    let data = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let svc = folder.path().join("svc");
    std::fs::create_dir_all(&svc).unwrap();
    git(&svc, &["init", "-q"]);
    std::fs::write(svc.join("App.java"), "class App {\n  int a;\n}\n").unwrap();
    git(&svc, &["add", "-A"]);
    git(&svc, &["commit", "-q", "-m", "init"]);
    let e = Engine::in_memory(data.path().to_path_buf(), Arc::new(MemorySecrets::default()));
    e.enable_demo(Arc::new(MockProvider::new().with_latency_ms(latency)));
    e.create_project("Work", "#e0668a", "", Some(folder.path().to_string_lossy().into_owned()), None);
    let mut port = 0;
    for _ in 0..8 {
        port = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap().local_addr().unwrap().port();
        e.apps_api_use_port(port);
        if e.apps_api_set_on(true).running {
            break;
        }
    }
    let project = e.list_projects().remove(0);
    let wt = svc.join(".hana-worktrees").join("x");
    git(&svc, &["worktree", "add", "-q", "-b", "hana/x", wt.to_str().unwrap()]);
    std::fs::write(wt.join("App.java"), "class App {\n  int a;\n  int b;\n}\n").unwrap();
    let target = String::from_utf8(Command::new("git").arg("-C").arg(&svc).args(["rev-parse", "--abbrev-ref", "HEAD"]).output().unwrap().stdout).unwrap().trim().to_string();
    let mut th = e.create_thread(&project.id, "Edit", "x", None, None, None).unwrap();
    th.worktree_path = Some(wt.to_string_lossy().into_owned());
    th.repos = vec![serde_json::from_value(json!({ "rel": ".", "target": target, "branch": "hana/x", "materialized": true })).unwrap()];
    e.0.store.put_thread(&th).unwrap();
    println!("{}", json!({ "port": port, "key": e.apps_api_key(), "folder": folder.path(), "svc": svc, "worktree_thread": th.id }));
    // stdin lines `allow` / `deny` answer the oldest open pairing request (waits up to 10 s for one), standing in for the user's click
    // on the Allow bar; the end of stdin ends the process
    let eng = e.clone();
    let _ = tokio::task::spawn_blocking(move || {
        let handle = tokio::runtime::Handle::current();
        for line in std::io::stdin().lines() {
            let Ok(line) = line else { break };
            let allow = match line.trim() {
                "allow" => true,
                "deny" => false,
                _ => continue,
            };
            for _ in 0..100 {
                if let Some(r) = eng.pair_state().requests.first() {
                    let _ = handle.block_on(eng.pair_answer(&r.id, allow));
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
        }
    })
    .await;
}
