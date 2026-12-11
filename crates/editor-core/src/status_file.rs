//! The Hana status file (contract v1, project file `plans/hana-status-file-contract.md`): `<status dir>/editor.json` with
//! a few counts, so Hana Monitor's "Hana apps" tab can show Hana Editor next to Harness and Lens. Counts and times only:
//! never a file name, a folder, a path, an address or a key. Written atomically (tmp + rename), at most once per
//! 5 s, at least every 60 s while the app runs, and once more at quit with zero counts and `every: 0`. A write error
//! is never shown (Monitor treats a missing file as "not running").
//!
//! Counts (all whole numbers ≥ 0; a reader ignores keys it does not know): `openFiles` (tabs open), `unsaved` (tabs with
//! changes not saved) and `languageServers` (language helpers running now).
//!
//! Top-level `"mcp": {"port": n}` (integration contract §3, additive, `v` stays 1) is there only while the app's MCP
//! server is switched on AND listening (the shell passes `McpHost::port`); absent otherwise, and in the closed line.
//! Never the key.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Seconds between writes while the app runs (the file's `every`).
pub const EVERY: u64 = 60;
/// No two writes closer than this, however fast the counts change.
pub const MIN_GAP: Duration = Duration::from_secs(5);
pub const FILE: &str = "editor.json";

pub type Counts = BTreeMap<&'static str, u64>;
type CountsFn = dyn Fn() -> Counts + Send + Sync;
type PortFn = dyn Fn() -> Option<u16> + Send + Sync;

/// The OS folder of the contract: `%LOCALAPPDATA%\Hana\status` on Windows, `~/Library/Application Support/Hana/status`
/// on the Mac; nothing elsewhere (the cloud tests pass their own folder).
pub fn default_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Hana").join("status"))
    } else if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library").join("Application Support").join("Hana").join("status"))
    } else {
        None
    }
}

/// The file's text: `v`, `app`, `time` (RFC 3339 with the local offset), `every`, `pid`, `counts`.
pub fn body(counts: &Counts, every: u64, time: &jiff::Zoned, mcp_port: Option<u16>) -> String {
    let mut v = serde_json::json!({
        "v": 1,
        "app": "editor",
        "time": time.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
        "every": every,
        "pid": std::process::id(),
        "counts": counts,
    });
    if let Some(port) = mcp_port {
        v["mcp"] = serde_json::json!({ "port": port });
    }
    serde_json::to_string_pretty(&v).unwrap_or_default()
}

/// `editor.json.tmp` then a rename over `editor.json`: a reader never sees half a file. Makes the folder when missing.
pub fn write_atomic(dir: &Path, text: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!("{FILE}.tmp"));
    std::fs::write(&tmp, text.as_bytes())?;
    std::fs::rename(&tmp, dir.join(FILE))
}

struct State {
    last_at: Option<Instant>,
    last: Option<(Counts, Option<u16>)>,
    closed: bool,
}

/// One writer per app. Cheap to clone.
#[derive(Clone)]
pub struct StatusFile {
    dir: PathBuf,
    counts: Arc<CountsFn>,
    port: Arc<PortFn>,
    state: Arc<Mutex<State>>,
}

impl StatusFile {
    /// Writes now, then checks every 5 s on a background thread: a write when the counts moved (at most once per 5 s)
    /// or the 60 s keep-alive. `dir` None = the OS folder; on a system without one nothing is written.
    pub fn start(dir: Option<PathBuf>, counts: impl Fn() -> Counts + Send + Sync + 'static) -> Option<StatusFile> {
        StatusFile::start_with_port(dir, counts, || None)
    }

    /// Like `start`, and `mcp_port` says the port of the MCP server while it is on and listening (a change is written
    /// like a count change).
    pub fn start_with_port(
        dir: Option<PathBuf>,
        counts: impl Fn() -> Counts + Send + Sync + 'static,
        mcp_port: impl Fn() -> Option<u16> + Send + Sync + 'static,
    ) -> Option<StatusFile> {
        let file = StatusFile::new(dir.or_else(default_dir)?, counts).with_mcp_port(mcp_port);
        file.tick(Instant::now());
        let t = file.clone();
        let _ = std::thread::Builder::new().name("hana-status-file".into()).spawn(move || loop {
            std::thread::sleep(MIN_GAP);
            if !t.tick(Instant::now()) {
                return;
            }
        });
        Some(file)
    }

    /// Without the background thread (tests drive `tick` themselves).
    pub fn new(dir: PathBuf, counts: impl Fn() -> Counts + Send + Sync + 'static) -> StatusFile {
        StatusFile {
            dir,
            counts: Arc::new(counts),
            port: Arc::new(|| None),
            state: Arc::new(Mutex::new(State { last_at: None, last: None, closed: false })),
        }
    }

    pub fn with_mcp_port(mut self, mcp_port: impl Fn() -> Option<u16> + Send + Sync + 'static) -> StatusFile {
        self.port = Arc::new(mcp_port);
        self
    }

    /// One check: writes when the counts moved and the last write is 5 s old, or when the last write is 60 s old.
    /// False once closed.
    pub fn tick(&self, now: Instant) -> bool {
        let counts = (self.counts)();
        let port = (self.port)();
        let mut s = self.state.lock().unwrap();
        if s.closed {
            return false;
        }
        let gap = s.last_at.map(|t| now.duration_since(t));
        let moved = s.last.as_ref().map(|(c, p)| (c, p)) != Some((&counts, &port));
        let due = gap.is_none_or(|g| (moved && g >= MIN_GAP) || g >= Duration::from_secs(EVERY));
        if due {
            let _ = write_atomic(&self.dir, &body(&counts, EVERY, &jiff::Zoned::now(), port));
            s.last_at = Some(now);
            s.last = Some((counts, port));
        }
        true
    }

    /// At quit: every count 0 and `every: 0` ("closed"); nothing more is written after it.
    pub fn closed(&self) {
        let mut s = self.state.lock().unwrap();
        if s.closed {
            return;
        }
        s.closed = true;
        let zero: Counts = (self.counts)().into_keys().map(|k| (k, 0)).collect();
        let _ = write_atomic(&self.dir, &body(&zero, 0, &jiff::Zoned::now(), None));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn read(dir: &Path) -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(dir.join(FILE)).unwrap()).unwrap()
    }

    #[test]
    fn writes_counts_only_on_change_after_the_gap_keeps_alive_and_says_closed() {
        let dir = std::env::temp_dir().join(format!("hana-editor-status-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let away = Arc::new(AtomicU64::new(1));
        let a = away.clone();
        let f = StatusFile::new(dir.clone(), move || Counts::from([("openFiles", a.load(Ordering::Relaxed))]));
        let t0 = Instant::now();
        assert!(f.tick(t0));
        let v = read(&dir);
        assert_eq!((v["v"].as_u64(), v["app"].as_str(), v["every"].as_u64()), (Some(1), Some("editor"), Some(EVERY)));
        assert_eq!(v["counts"], serde_json::json!({"openFiles": 1}));
        assert_eq!(v["pid"].as_u64(), Some(std::process::id() as u64));
        assert!(v["time"].as_str().unwrap().parse::<jiff::Timestamp>().is_ok(), "RFC 3339 with an offset");
        assert!(!dir.join("editor.json.tmp").exists());
        // a change inside the 5 s gap waits; after it, it is written
        away.store(2, Ordering::Relaxed);
        f.tick(t0 + Duration::from_secs(2));
        assert_eq!(read(&dir)["counts"]["openFiles"], 1);
        f.tick(t0 + Duration::from_secs(6));
        assert_eq!(read(&dir)["counts"]["openFiles"], 2);
        // nothing moved: the next write is the keep-alive
        std::fs::remove_file(dir.join(FILE)).unwrap();
        f.tick(t0 + Duration::from_secs(30));
        assert!(!dir.join(FILE).exists());
        f.tick(t0 + Duration::from_secs(70));
        assert!(dir.join(FILE).exists());
        f.closed();
        let v = read(&dir);
        assert_eq!((v["every"].as_u64(), &v["counts"]), (Some(0), &serde_json::json!({"openFiles": 0})));
        assert!(!f.tick(t0 + Duration::from_secs(200)), "nothing after closed");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mcp_port_is_there_only_while_listening_and_never_the_key() {
        let dir = std::env::temp_dir().join(format!("hana-editor-status-mcp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let port = Arc::new(AtomicU64::new(0));
        let p = port.clone();
        let f = StatusFile::new(dir.clone(), || Counts::from([("openFiles", 0)])).with_mcp_port(move || match p.load(Ordering::Relaxed) {
            0 => None,
            n => Some(n as u16),
        });
        let t0 = Instant::now();
        f.tick(t0);
        assert!(read(&dir).get("mcp").is_none(), "off: no key at all");
        // listening: written as soon as the 5 s gap allows, counts unchanged
        port.store(47645, Ordering::Relaxed);
        f.tick(t0 + Duration::from_secs(2));
        assert!(read(&dir).get("mcp").is_none());
        f.tick(t0 + Duration::from_secs(6));
        assert_eq!(read(&dir)["mcp"], serde_json::json!({"port": 47645}));
        // moved to another port
        port.store(47700, Ordering::Relaxed);
        f.tick(t0 + Duration::from_secs(12));
        assert_eq!(read(&dir)["mcp"], serde_json::json!({"port": 47700}));
        // switched off again
        port.store(0, Ordering::Relaxed);
        f.tick(t0 + Duration::from_secs(18));
        assert!(read(&dir).get("mcp").is_none());
        // the closed line never has it
        port.store(47645, Ordering::Relaxed);
        f.closed();
        assert!(read(&dir).get("mcp").is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_file_holds_no_names() {
        let text = body(&Counts::from([("openFiles", 3)]), EVERY, &jiff::Zoned::now(), None);
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let keys: Vec<&String> = v.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["app", "counts", "every", "pid", "time", "v"]);
        let with = body(&Counts::new(), EVERY, &jiff::Zoned::now(), Some(47645));
        let v: serde_json::Value = serde_json::from_str(&with).unwrap();
        assert_eq!(v["mcp"], serde_json::json!({"port": 47645}));
    }
}
