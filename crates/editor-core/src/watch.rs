//! The folder watcher (L1): `notify` on every folder of the project that no `.gitignore` leaves out (so `node_modules` and
//! `build` cost nothing), changes grouped for 150 ms and sent as `file_changed` events. Runs only while a folder is open.
use crate::contract::FileChanged;
use ignore::WalkBuilder;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// How events leave the core (the shell turns them into Tauri events; tests collect them).
pub type Emitter = Arc<dyn Fn(&str, serde_json::Value) + Send + Sync>;

const MAX_WATCHED_DIRS: usize = 4000;
const GROUP_MS: u64 = 150;

/// Dropping this stops the watcher and its thread.
pub struct Watch {
    _watcher: Arc<Mutex<RecommendedWatcher>>,
}

fn relative(root: &Path, p: &Path) -> Option<String> {
    let rel = p.strip_prefix(root).ok()?;
    let s: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    if s.first().map(|f| f == ".git").unwrap_or(false) {
        return None;
    }
    Some(s.join("/"))
}

fn kind_name(k: &EventKind) -> Option<&'static str> {
    match k {
        EventKind::Create(_) => Some("created"),
        EventKind::Modify(notify::event::ModifyKind::Name(_)) => Some("renamed"),
        EventKind::Modify(_) => Some("modified"),
        EventKind::Remove(_) => Some("removed"),
        _ => None,
    }
}

impl Watch {
    pub fn start(root: &Path, emit: Emitter) -> Result<Watch, notify::Error> {
        let (tx, rx) = channel::<Event>();
        let watcher = Arc::new(Mutex::new(notify::recommended_watcher(move |res: notify::Result<Event>| {
            if let Ok(ev) = res {
                let _ = tx.send(ev);
            }
        })?));
        let mut n = 0;
        for e in WalkBuilder::new(root).hidden(false).require_git(false).filter_entry(|e| e.file_name() != ".git").build().flatten() {
            if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                if n >= MAX_WATCHED_DIRS {
                    break;
                }
                if watcher.lock().unwrap().watch(e.path(), RecursiveMode::NonRecursive).is_ok() {
                    n += 1;
                }
            }
        }
        let weak = Arc::downgrade(&watcher);
        let root: PathBuf = root.to_path_buf();
        std::thread::spawn(move || loop {
            // wait for the first event, then gather what follows within the group window
            let Ok(first) = rx.recv() else { return };
            let mut batch = vec![first];
            loop {
                match rx.recv_timeout(Duration::from_millis(GROUP_MS)) {
                    Ok(ev) => batch.push(ev),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            let mut seen = BTreeSet::new();
            for ev in batch {
                let Some(kind) = kind_name(&ev.kind) else { continue };
                for p in &ev.paths {
                    let Some(rel) = relative(&root, p) else { continue };
                    // a new folder joins the watch (unless it is ignored: the walk tells)
                    if kind == "created" && p.is_dir() {
                        if let Some(w) = weak.upgrade() {
                            for e in WalkBuilder::new(p).hidden(false).require_git(false).build().flatten() {
                                if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                                    let _ = w.lock().unwrap().watch(e.path(), RecursiveMode::NonRecursive);
                                }
                            }
                        }
                    }
                    if seen.insert((rel.clone(), kind)) {
                        emit("file_changed", serde_json::json!(FileChanged { path: rel, kind: kind.into() }));
                    }
                }
            }
        });
        Ok(Watch { _watcher: watcher })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_arrive_as_events_and_ignored_folders_stay_quiet() {
        let d = std::env::temp_dir().join(format!("hana-editor-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::create_dir_all(d.join("build")).unwrap();
        std::fs::write(d.join(".gitignore"), "build/\n").unwrap();
        let got: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
        let sink = got.clone();
        let w = Watch::start(
            &d,
            Arc::new(move |name, v| {
                assert_eq!(name, "file_changed");
                sink.lock().unwrap().push((v["path"].as_str().unwrap().to_string(), v["kind"].as_str().unwrap().to_string()));
            }),
        )
        .unwrap();
        std::fs::write(d.join("src/A.java"), "x").unwrap();
        std::fs::write(d.join("build/out.class"), "x").unwrap();
        let mut ok = false;
        for _ in 0..50 {
            std::thread::sleep(Duration::from_millis(100));
            if got.lock().unwrap().iter().any(|(p, _)| p == "src/A.java") {
                ok = true;
                break;
            }
        }
        assert!(ok, "no event for src/A.java: {:?}", got.lock().unwrap());
        assert!(!got.lock().unwrap().iter().any(|(p, _)| p.starts_with("build")));
        drop(w);
        let _ = std::fs::remove_dir_all(&d);
    }
}
