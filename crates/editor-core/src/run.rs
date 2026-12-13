//! L4: one process per run (Spring Boot `bootRun` or a Gradle test run): output lines with levels, port from the log, stop.
//! `Runs` is shared by the reader threads, so it is cheap to clone (an `Arc`). Events go through the sink the shell set.
use crate::contract::{RunLine, RunLogChunk, RunOutput, TestResult};
use crate::error::EditorError;
use crate::l4::EventSink;
use regex::Regex;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Most lines kept per run; older ones are dropped and `RunLogChunk.next` keeps counting.
pub const MAX_LINES: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Run,
    Test,
}

#[derive(Debug)]
pub struct RunState {
    pub run_id: String,
    pub service_id: String,
    pub kind: Kind,
    pub lines: Vec<RunLine>,
    /// Index of `lines[0]` in the whole output.
    pub start: u64,
    pub exited: Option<i32>,
    pub pid: u32,
    pub port: Option<u16>,
    pub results: Vec<TestResult>,
    pub profiles: Vec<String>,
}

pub type Shared = Arc<Mutex<RunState>>;
pub type OnExit = Box<dyn FnOnce(&Shared, &Sink) + Send>;
pub type Sink = Arc<Mutex<Option<EventSink>>>;

#[derive(Default, Clone)]
pub struct Runs {
    map: Arc<Mutex<HashMap<String, Shared>>>,
    counter: Arc<AtomicU64>,
    /// The newest run id of each kind: `[run, test]` (what the MCP tools use when the AI gives no id).
    last: Arc<Mutex<[Option<String>; 2]>>,
}

/// What to start.
pub struct Spec {
    pub service_id: String,
    pub kind: Kind,
    pub cwd: PathBuf,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub java_home: Option<PathBuf>,
    pub profiles: Vec<String>,
    /// Runs in the reader thread after the process ended (the test run reads its XML here).
    pub on_exit: Option<OnExit>,
}

pub fn emit(sink: &Sink, name: &str, payload: Value) {
    if let Some(s) = sink.lock().unwrap().as_ref() {
        s(name, payload);
    }
}

fn ansi() -> &'static Regex {
    static R: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| Regex::new("\u{1b}\\[[0-9;?]*[A-Za-z]").unwrap())
}

/// Takes the colour codes out of a line.
pub fn strip_ansi(s: &str) -> String {
    ansi().replace_all(s, "").into_owned()
}

/// `error` / `warn` / `info` / `debug` from the level word of a Spring or Gradle log line; `plain` otherwise.
pub fn classify(line: &str) -> &'static str {
    let l = line.trim_start();
    // after a timestamp, the first level word decides: "2026-12-11 14:02:03.123  INFO 1 --- [main] ..."
    for tok in l.split_whitespace().take(5) {
        match tok {
            "ERROR" | "FATAL" | "SEVERE" => return "error",
            "WARN" | "WARNING" => return "warn",
            "INFO" => return "info",
            "DEBUG" | "TRACE" => return "debug",
            _ => {}
        }
    }
    if l.starts_with("Caused by:")
        || l.starts_with("Exception in thread")
        || l.starts_with("FAILURE:")
        || l.starts_with("> Task") && l.ends_with("FAILED")
    {
        return "error";
    }
    "plain"
}

/// `Tomcat started on port 8081 (http)` / `Netty started on port(s): 8081` → 8081.
pub fn parse_port(line: &str) -> Option<u16> {
    static R: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    R.get_or_init(|| Regex::new(r"started on ports?(?:\(s\))?:?\s+(\d{2,5})").unwrap()).captures(line).and_then(|c| c[1].parse().ok())
}

fn kill_tree(pid: u32) {
    if cfg!(windows) {
        let _ = Command::new("taskkill").args(["/PID", &pid.to_string(), "/T", "/F"]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    } else {
        // the child leads its own process group (`process_group(0)`): one signal reaches gradle and the java it started
        let _ = Command::new("kill").args(["-TERM", "--", &format!("-{pid}")]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

fn pump<R: Read + Send + 'static>(r: R, state: Shared, sink: Sink, run_id: String) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut rd = BufReader::new(r);
        let mut buf = vec![];
        let mut batch: Vec<RunLine> = vec![];
        loop {
            buf.clear();
            match rd.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            let text = strip_ansi(String::from_utf8_lossy(&buf).trim_end_matches(['\r', '\n']));
            let line = RunLine { level: classify(&text).into(), text };
            {
                let mut s = state.lock().unwrap();
                if let Some(p) = parse_port(&line.text) {
                    s.port = Some(p);
                }
                s.lines.push(line.clone());
                if s.lines.len() > MAX_LINES {
                    let drop = s.lines.len() - MAX_LINES;
                    s.lines.drain(..drop);
                    s.start += drop as u64;
                }
            }
            batch.push(line);
            // one event per burst: send when nothing more is already waiting
            if rd.buffer().is_empty() || batch.len() >= 200 {
                emit(&sink, "run_output", json!(RunOutput { run_id: run_id.clone(), lines: std::mem::take(&mut batch), exited: None }));
            }
        }
        if !batch.is_empty() {
            emit(&sink, "run_output", json!(RunOutput { run_id, lines: batch, exited: None }));
        }
    })
}

/// The process for a spec: program, args, folder, project Java and profile env, its own process group (Unix) and no console window
/// (Windows). Run, test and the Gradle task list all start their process through here.
pub fn command_for(spec: &Spec) -> Command {
    let mut cmd = Command::new(&spec.program);
    cmd.args(&spec.args).current_dir(&spec.cwd);
    for (k, v) in &spec.env {
        cmd.env(k, v);
    }
    if !spec.profiles.is_empty() {
        cmd.env("SPRING_PROFILES_ACTIVE", spec.profiles.join(","));
    }
    if let Some(j) = &spec.java_home {
        cmd.env("JAVA_HOME", j);
        let mut paths = vec![j.join("bin")];
        if let Some(p) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&p));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            cmd.env("PATH", joined);
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: never a console window on the user's screen
    }
    cmd
}

impl Runs {
    pub fn get(&self, run_id: &str) -> Option<Shared> {
        self.map.lock().unwrap().get(run_id).cloned()
    }

    /// The run of a service that is still going, if any.
    pub fn running(&self, service_id: &str, kind: Kind) -> Option<(String, Shared)> {
        self.map
            .lock()
            .unwrap()
            .iter()
            .find(|(_, s)| {
                let s = s.lock().unwrap();
                s.service_id == service_id && s.kind == kind && s.exited.is_none()
            })
            .map(|(k, v)| (k.clone(), v.clone()))
    }

    pub fn start(&self, sink: &Sink, spec: Spec) -> Result<String, EditorError> {
        let mut cmd = command_for(&spec);
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = cmd.spawn().map_err(|e| EditorError::Java(format!("engine.gradleStart:{e}")))?;
        let spec_kind = spec.kind;
        let run_id = format!("run-{}", self.counter.fetch_add(1, Ordering::SeqCst) + 1);
        let state: Shared = Arc::new(Mutex::new(RunState {
            run_id: run_id.clone(),
            service_id: spec.service_id,
            kind: spec.kind,
            lines: vec![],
            start: 0,
            exited: None,
            pid: child.id(),
            port: None,
            results: vec![],
            profiles: spec.profiles,
        }));
        self.map.lock().unwrap().insert(run_id.clone(), state.clone());
        self.last.lock().unwrap()[usize::from(spec_kind == Kind::Test)] = Some(run_id.clone());
        let out = pump(child.stdout.take().unwrap(), state.clone(), sink.clone(), run_id.clone());
        let err = pump(child.stderr.take().unwrap(), state.clone(), sink.clone(), run_id.clone());
        let (sink2, id2, on_exit) = (sink.clone(), run_id.clone(), spec.on_exit);
        std::thread::spawn(move || {
            let code = child.wait().map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
            let _ = out.join();
            let _ = err.join();
            state.lock().unwrap().exited = Some(code);
            if let Some(f) = on_exit {
                f(&state, &sink2);
            }
            emit(&sink2, "run_output", json!(RunOutput { run_id: id2, lines: vec![], exited: Some(code) }));
        });
        Ok(run_id)
    }

    /// The newest run id of a kind.
    pub fn last(&self, kind: Kind) -> Option<String> {
        self.last.lock().unwrap()[usize::from(kind == Kind::Test)].clone()
    }

    pub fn stop(&self, run_id: &str) -> Result<(), EditorError> {
        let s = self.get(run_id).ok_or_else(|| EditorError::NotFound(run_id.into()))?;
        let (pid, done) = {
            let s = s.lock().unwrap();
            (s.pid, s.exited.is_some())
        };
        if !done {
            kill_tree(pid);
        }
        Ok(())
    }

    pub fn log(&self, run_id: &str, from: u64) -> Result<RunLogChunk, EditorError> {
        let s = self.get(run_id).ok_or_else(|| EditorError::NotFound(run_id.into()))?;
        let s = s.lock().unwrap();
        let skip = from.saturating_sub(s.start) as usize;
        Ok(RunLogChunk { lines: s.lines.iter().skip(skip).cloned().collect(), next: s.start + s.lines.len() as u64 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_and_ports() {
        assert_eq!(classify("2026-12-11T14:05:31.123+07:00 ERROR 1 --- [main] x : boom"), "error");
        assert_eq!(classify("2026-12-11 14:05:31.123  WARN 1 --- [main] x"), "warn");
        assert_eq!(classify("14:02:03.123 INFO  Starting"), "info");
        assert_eq!(classify("  DEBUG x"), "debug");
        assert_eq!(classify("Caused by: java.lang.Exception"), "error");
        assert_eq!(classify("> Task :bootRun"), "plain");
        assert_eq!(classify("> Task :compileJava FAILED"), "error");
        assert_eq!(parse_port("Tomcat started on port 8081 (http) with context path ''"), Some(8081));
        assert_eq!(parse_port("Netty started on port(s): 9000"), Some(9000));
        assert_eq!(parse_port("nothing"), None);
        assert_eq!(strip_ansi("\u{1b}[32mINFO\u{1b}[0m ok"), "INFO ok");
    }

    #[cfg(unix)]
    #[test]
    fn run_streams_lines_reports_port_and_stops() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("hana-editor-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let script = d.join("gradlew");
        std::fs::write(&script, "#!/bin/sh\necho \"args: $@\"\necho \"profiles=$SPRING_PROFILES_ACTIVE\"\necho \"$JAVA_HOME\" 1>&2\necho '2026-12-11 14:02:07  INFO 1 --- [main] Tomcat started on port 8081 (http)'\nsleep 30\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let events: Arc<Mutex<Vec<(String, Value)>>> = Default::default();
        let ev = events.clone();
        let sink: Sink = Arc::new(Mutex::new(Some(Arc::new(move |n: &str, p: Value| ev.lock().unwrap().push((n.into(), p))))));
        let runs = Runs::default();
        let id = runs
            .start(
                &sink,
                Spec {
                    service_id: "svc".into(),
                    kind: Kind::Run,
                    cwd: d.clone(),
                    program: script,
                    args: vec![":svc:bootRun".into()],
                    env: vec![],
                    java_home: Some(PathBuf::from("/opt/jdk")),
                    profiles: vec!["sit".into(), "mock".into()],
                    on_exit: None,
                },
            )
            .unwrap();
        let t0 = std::time::Instant::now();
        while runs.get(&id).unwrap().lock().unwrap().port.is_none() {
            assert!(t0.elapsed().as_secs() < 10, "no port line");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(runs.running("svc", Kind::Run).is_some());
        let chunk = runs.log(&id, 0).unwrap();
        let texts: Vec<_> = chunk.lines.iter().map(|l| l.text.clone()).collect();
        assert!(texts.contains(&"args: :svc:bootRun".to_string()));
        assert!(texts.contains(&"profiles=sit,mock".to_string()));
        assert!(texts.contains(&"/opt/jdk".to_string()));
        assert_eq!(runs.log(&id, chunk.next).unwrap().lines.len(), 0);
        runs.stop(&id).unwrap();
        let t0 = std::time::Instant::now();
        while runs.get(&id).unwrap().lock().unwrap().exited.is_none() {
            assert!(t0.elapsed().as_secs() < 10, "did not stop");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(runs.running("svc", Kind::Run).is_none());
        let ev = events.lock().unwrap();
        assert!(ev.iter().any(|(n, p)| n == "run_output" && p["exited"].is_number()));
        assert!(ev.iter().any(|(n, p)| n == "run_output" && p["lines"].as_array().is_some_and(|l| l.iter().any(|x| x["level"] == "info"))));
        let _ = std::fs::remove_dir_all(&d);
    }
}
