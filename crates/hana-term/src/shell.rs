//! The in-app terminal: real shells on a pseudo-terminal (ConPTY on Windows, a pty on Mac/Linux).
//!
//! No Tauri here. The app's shell crate drives `Terminals` and forwards `TerminalEvent`s to the window.
//! Speed matters most: one shell is pre-started in the background, so opening the panel takes the one that is
//! already waiting. A session buffers what it prints until the UI attaches, so nothing is lost and typed input
//! (kept by the pty itself) is never dropped.
use crate::error::TermError;
use crate::marks::{self as term_marks, Change, Tracker};
use crate::types::new_id;
use crate::types::{
    StartLevel, TerminalAttach, TerminalCommandState, TerminalEvent, TerminalExit, TerminalInfo, TerminalLastCommand, TerminalOutput,
    TerminalProfile, TerminalSettings,
};
use base64::Engine as _;
use parking_lot::Mutex;
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::broadcast;

/// Most bytes kept for a session nobody has attached to yet (a prompt and a banner are a few hundred).
const BACKLOG_MAX: usize = 256 * 1024;

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(b)
}

// ── what to run ──

/// A program with its arguments and extra environment: what `open_spec` runs. Profiles resolve to one of these.
#[derive(Debug, Clone, PartialEq)]
pub struct ShellSpec {
    pub profile: String,
    pub name: String,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

fn home_dir() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

/// Where a program called `name` is on PATH (first hit), with `.exe` tried on Windows.
pub fn on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let c = dir.join(name);
        if c.is_file() {
            return Some(c);
        }
        if cfg!(windows) {
            let c = dir.join(format!("{name}.exe"));
            if c.is_file() {
                return Some(c);
            }
        }
    }
    None
}

fn first_file(cands: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    cands.into_iter().find(|p| p.is_file())
}

/// Git for Windows' `bash.exe` (never `git-bash.exe`: that opens a window of its own).
fn find_git_bash() -> Option<PathBuf> {
    let mut c = vec![];
    for var in ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(var).filter(|v| !v.is_empty()) {
            let base = PathBuf::from(base);
            let git = if var == "LOCALAPPDATA" { base.join("Programs").join("Git") } else { base.join("Git") };
            c.push(git.join("bin").join("bash.exe"));
            c.push(git.join("usr").join("bin").join("bash.exe"));
        }
    }
    if let Some(git) = on_path("git") {
        // …\Git\cmd\git.exe → …\Git\bin\bash.exe
        if let Some(root) = git.parent().and_then(|p| p.parent()) {
            c.push(root.join("bin").join("bash.exe"));
        }
    }
    first_file(c)
}

fn find_windows_powershell() -> Option<PathBuf> {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    first_file([root.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe")])
}

fn find_cmd() -> Option<PathBuf> {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    first_file([root.join("System32").join("cmd.exe")])
}

fn find_pwsh() -> Option<PathBuf> {
    on_path("pwsh").or_else(|| {
        let pf = std::env::var_os("ProgramFiles").map(PathBuf::from)?;
        first_file([pf.join("PowerShell").join("7").join("pwsh.exe")])
    })
}

/// (id, full name, detector)
type CatalogEntry = (&'static str, &'static str, fn() -> Option<PathBuf>);

/// The shells this operating system may have, in menu order.
fn catalog() -> Vec<CatalogEntry> {
    if cfg!(windows) {
        vec![
            ("git-bash", "Git Bash", find_git_bash),
            ("powershell", "Windows PowerShell", find_windows_powershell),
            ("pwsh", "PowerShell 7", find_pwsh),
            ("cmd", "Command Prompt", find_cmd),
        ]
    } else {
        vec![
            ("zsh", "zsh", || first_file([PathBuf::from("/bin/zsh"), PathBuf::from("/usr/bin/zsh")])),
            ("bash", "bash", || first_file([PathBuf::from("/bin/bash"), PathBuf::from("/usr/bin/bash")])),
            ("pwsh", "PowerShell 7", find_pwsh),
        ]
    }
}

/// Every shell this machine may offer, with the user's overrides applied. A missing one stays in the list, greyed, with a reason.
pub fn detect_profiles(s: &TerminalSettings) -> Vec<TerminalProfile> {
    catalog()
        .into_iter()
        .map(|(id, name, find)| {
            let set = s.profiles.iter().find(|p| p.id == id);
            let custom = set.and_then(|p| p.path.clone()).filter(|p| !p.trim().is_empty());
            let (path, reason) = match &custom {
                Some(p) if Path::new(p).is_file() => (Some(p.clone()), None),
                Some(p) => (Some(p.clone()), Some("bad_path".to_string())),
                None => match find() {
                    Some(p) => (Some(p.to_string_lossy().into_owned()), None),
                    None => (None, Some("not_found".to_string())),
                },
            };
            TerminalProfile {
                id: id.into(),
                name: name.into(),
                available: reason.is_none(),
                path,
                reason,
                level: set.map(|p| p.level).unwrap_or_default(),
                rcfile: set.and_then(|p| p.rcfile.clone()),
            }
        })
        .collect()
}

/// The profile the "+" button opens: the chosen one if it is available, else (macOS / Linux) the user's own login shell
/// when it is one of ours (a Mac set to bash opens bash), else the first available one.
pub fn default_profile(s: &TerminalSettings) -> Option<TerminalProfile> {
    let all = detect_profiles(s);
    let own = if cfg!(windows) { None } else { std::env::var("SHELL").ok().and_then(|sh| login_profile_id(&sh)) };
    all.iter()
        .find(|p| p.id == s.profile && p.available)
        .or_else(|| own.and_then(|id| all.iter().find(|p| p.id == id && p.available)))
        .or_else(|| all.iter().find(|p| p.available))
        .cloned()
}

/// `$SHELL` (`/bin/zsh`, `/opt/homebrew/bin/bash`, `/usr/local/bin/pwsh`) → our profile id for that kind of shell.
fn login_profile_id(shell: &str) -> Option<&'static str> {
    match Path::new(shell).file_name()?.to_str()? {
        "zsh" => Some("zsh"),
        "bash" => Some("bash"),
        "pwsh" => Some("pwsh"),
        _ => None,
    }
}

/// Where Hana keeps the shell-mark scripts (`term_marks.rs`): a folder of the temp dir named after their content, written
/// again when missing (the temp dir may be cleaned while the app runs). The user's own start-up files are never touched.
fn marks_dir() -> Option<PathBuf> {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    for part in [term_marks::BASH, term_marks::ZSH_ENV, term_marks::ZSH_PROFILE, term_marks::ZSH_RC, term_marks::ZSH_LOGIN] {
        h.update(part.as_bytes());
    }
    let tag: String = h.finalize().iter().take(4).map(|b| format!("{b:02x}")).collect();
    let dir = std::env::temp_dir().join(format!("hana-terminal-{tag}"));
    let files = [
        ("hana.bash", term_marks::BASH),
        (".zshenv", term_marks::ZSH_ENV),
        (".zprofile", term_marks::ZSH_PROFILE),
        (".zshrc", term_marks::ZSH_RC),
        (".zlogin", term_marks::ZSH_LOGIN),
    ];
    std::fs::create_dir_all(&dir).ok()?;
    for (name, text) in files {
        let f = dir.join(name);
        if std::fs::read_to_string(&f).ok().as_deref() != Some(text) {
            std::fs::write(&f, text).ok()?;
        }
    }
    Some(dir)
}

/// A path as bash on Windows reads it best (`C:/x/y`); unchanged elsewhere.
fn bash_path(p: &Path) -> String {
    let s = p.to_string_lossy().into_owned();
    if cfg!(windows) {
        s.replace('\\', "/")
    } else {
        s
    }
}

/// `-EncodedCommand` text: UTF-16LE in base64, so no quoting rule of the Windows command line can break the script and the
/// execution policy (which blocks `.ps1` files on a fresh Windows) does not apply to it.
pub fn ps_encoded(script: &str) -> String {
    let bytes: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    b64(&bytes)
}

/// Program, arguments and environment for one profile at its start level. A full start or a chosen rcfile also gets the
/// per-command marks (bash, zsh, PowerShell); the "no start-up files" level and Command Prompt get none.
pub fn spec_for(p: &TerminalProfile) -> Result<ShellSpec, TermError> {
    if !p.available {
        return Err(TermError::NotAvailable(p.name.clone()));
    }
    let program = PathBuf::from(p.path.clone().ok_or_else(|| TermError::NotAvailable(p.name.clone()))?);
    let rc = p.rcfile.clone().filter(|r| !r.trim().is_empty());
    let level = if p.level == StartLevel::Rcfile && rc.is_none() { StartLevel::Full } else { p.level };
    let mut env: Vec<(String, String)> = vec![("TERM".into(), "xterm-256color".into()), ("HANA_TERMINAL".into(), "1".into())];
    let marks = if level == StartLevel::None { None } else { marks_dir() };
    let args: Vec<String> = match p.id.as_str() {
        "git-bash" | "bash" => {
            if p.id == "git-bash" {
                // Git for Windows needs these to start in the folder we give it, as a MinGW shell
                env.push(("HOME".into(), home_dir().to_string_lossy().into_owned()));
                env.push(("CHERE_INVOKING".into(), "1".into()));
                env.push(("MSYSTEM".into(), "MINGW64".into()));
            }
            match (level, rc, &marks) {
                (StartLevel::None, _, _) => vec!["--noprofile".into(), "--norc".into(), "-i".into()],
                // our file runs the user's chosen one (or the login files) first, then adds the marks
                (StartLevel::Rcfile, Some(f), Some(d)) => {
                    env.push(("HANA_RCFILE".into(), bash_path(Path::new(&f))));
                    vec!["--rcfile".into(), bash_path(&d.join("hana.bash")), "-i".into()]
                }
                (StartLevel::Rcfile, Some(f), None) => vec!["--rcfile".into(), f, "-i".into()],
                (_, _, Some(d)) => vec!["--rcfile".into(), bash_path(&d.join("hana.bash")), "-i".into()],
                _ => vec!["--login".into(), "-i".into()],
            }
        }
        "powershell" | "pwsh" => match (level, rc) {
            (StartLevel::None, _) => vec!["-NoLogo".into(), "-NoProfile".into()],
            (StartLevel::Rcfile, Some(f)) => {
                let script = format!(". '{}'\n{}", f.replace('\'', "''"), term_marks::POWERSHELL);
                vec!["-NoLogo".into(), "-NoProfile".into(), "-NoExit".into(), "-EncodedCommand".into(), ps_encoded(&script)]
            }
            _ => vec!["-NoLogo".into(), "-NoExit".into(), "-EncodedCommand".into(), ps_encoded(term_marks::POWERSHELL)],
        },
        "zsh" => {
            if let (Some(d), false) = (&marks, level == StartLevel::None) {
                let user =
                    std::env::var("ZDOTDIR").ok().filter(|z| !z.is_empty()).unwrap_or_else(|| home_dir().to_string_lossy().into_owned());
                env.push(("HANA_USER_ZDOTDIR".into(), user));
                env.push(("ZDOTDIR".into(), d.to_string_lossy().into_owned()));
            }
            match level {
                StartLevel::None => vec!["-f".into(), "-i".into()],
                _ => vec!["-l".into(), "-i".into()],
            }
        }
        _ => vec![],
    };
    Ok(ShellSpec { profile: p.id.clone(), name: p.name.clone(), program, args, env })
}

// ── sessions ──

struct Session {
    info: TerminalInfo,
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    child: Mutex<Box<dyn Child + Send + Sync>>,
    state: Arc<Mutex<Shared>>,
    started: Instant,
}

/// What the reader thread and the commands both touch.
#[derive(Default)]
struct Shared {
    attached: bool,
    backlog: Vec<u8>,
    exit: Option<Option<i32>>,
    first_output_ms: Option<u64>,
    /// ConPTY asks "where is the cursor?" (ESC[6n) before the shell shows anything and waits for the answer.
    cursor_answered: bool,
    /// Per-command marks taken out of the stream, the last finished command and the end of the output (`term_marks.rs`).
    tracker: Tracker,
}

impl Shared {
    fn command_state(&self, id: &str) -> Option<TerminalCommandState> {
        if self.tracker.running() {
            return Some(TerminalCommandState { id: id.to_string(), running: true, exit_code: None });
        }
        self.tracker.last.as_ref().map(|l| TerminalCommandState { id: id.to_string(), running: false, exit_code: l.exit_code })
    }
}

struct Pooled {
    key: String,
    session: Arc<Session>,
}

#[derive(Clone)]
pub struct Terminals(Arc<Inner>);

struct Inner {
    tx: broadcast::Sender<TerminalEvent>,
    sessions: Mutex<HashMap<String, Arc<Session>>>,
    /// At most one shell waiting, started for `key` (= profile|cwd|level).
    pool: Mutex<Option<Pooled>>,
}

fn pool_key(spec: &ShellSpec, cwd: &Path) -> String {
    format!("{}|{}|{}", spec.program.display(), cwd.display(), spec.args.join(" "))
}

fn size(cols: u16, rows: u16) -> PtySize {
    PtySize { rows: rows.clamp(2, 500), cols: cols.clamp(2, 1000), pixel_width: 0, pixel_height: 0 }
}

impl Terminals {
    pub fn new() -> Terminals {
        Terminals(Arc::new(Inner { tx: broadcast::channel(4096).0, sessions: Mutex::new(HashMap::new()), pool: Mutex::new(None) }))
    }

    pub fn subscribe(&self) -> broadcast::Receiver<TerminalEvent> {
        self.0.tx.subscribe()
    }

    fn spawn(&self, spec: &ShellSpec, cwd: &Path, cols: u16, rows: u16, prestarted: bool) -> Result<Arc<Session>, TermError> {
        self.spawn_with(spec, cwd, cols, rows, prestarted, cfg!(windows))
    }

    /// `answer_cursor`: reply to the start-up cursor query ourselves (Windows ConPTY), so a shell nobody has attached to yet still starts,
    /// and keep the query out of the stream so the screen does not answer a second time.
    fn spawn_with(
        &self,
        spec: &ShellSpec,
        cwd: &Path,
        cols: u16,
        rows: u16,
        prestarted: bool,
        answer_cursor: bool,
    ) -> Result<Arc<Session>, TermError> {
        let pair = native_pty_system().openpty(size(cols, rows)).map_err(|e| TermError::Spawn(e.to_string()))?;
        let mut cmd = CommandBuilder::new(&spec.program);
        cmd.args(&spec.args);
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }
        let cwd = if cwd.is_dir() { cwd.to_path_buf() } else { home_dir() };
        cmd.cwd(&cwd);
        let started = Instant::now();
        let child = pair.slave.spawn_command(cmd).map_err(|e| TermError::Spawn(e.to_string()))?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(|e| TermError::Other(e.to_string()))?;
        let writer = Arc::new(Mutex::new(pair.master.take_writer().map_err(|e| TermError::Other(e.to_string()))?));
        let rwriter = writer.clone();
        let id = new_id();
        let state = Arc::new(Mutex::new(Shared::default()));
        let session = Arc::new(Session {
            info: TerminalInfo {
                id: id.clone(),
                profile: spec.profile.clone(),
                name: spec.name.clone(),
                cwd: cwd.to_string_lossy().into_owned(),
                prestarted,
            },
            master: Mutex::new(pair.master),
            writer,
            child: Mutex::new(child),
            state: state.clone(),
            started,
        });
        let tx = self.0.tx.clone();
        let rid = id.clone();
        std::thread::Builder::new()
            .name("hana-terminal-read".into())
            .spawn(move || {
                let mut buf = vec![0u8; 16 * 1024];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            let mut st = state.lock();
                            let mut chunk: &[u8] = &buf[..n];
                            let stripped: Vec<u8>;
                            if answer_cursor && !st.cursor_answered {
                                const Q: &[u8] = b"\x1b[6n";
                                if let Some(i) = chunk.windows(Q.len()).position(|w| w == Q) {
                                    st.cursor_answered = true;
                                    let _ = rwriter.lock().write_all(b"\x1b[1;1R");
                                    let _ = rwriter.lock().flush();
                                    stripped = [&chunk[..i], &chunk[i + Q.len()..]].concat();
                                    chunk = &stripped;
                                }
                            }
                            // the shell's per-command marks never reach the screen
                            let (screen, changes) = st.tracker.feed(chunk);
                            if st.attached {
                                for c in changes {
                                    let (running, exit_code) = match c {
                                        Change::Started => (true, None),
                                        Change::Ended(code) => (false, code),
                                    };
                                    let _ = tx.send(TerminalEvent::Command(TerminalCommandState { id: rid.clone(), running, exit_code }));
                                }
                            }
                            let chunk: &[u8] = &screen;
                            if chunk.is_empty() {
                                continue;
                            }
                            if st.first_output_ms.is_none() {
                                st.first_output_ms = Some(started.elapsed().as_millis() as u64);
                            }
                            if st.attached {
                                let _ = tx.send(TerminalEvent::Output(TerminalOutput { id: rid.clone(), data: b64(chunk) }));
                            } else {
                                st.backlog.extend_from_slice(chunk);
                                let over = st.backlog.len().saturating_sub(BACKLOG_MAX);
                                if over > 0 {
                                    st.backlog.drain(..over);
                                }
                            }
                        }
                    }
                }
                // the end of the output is not the end of the shell (ConPTY keeps its pipe open after the child exits):
                // the watcher below polls the child itself
            })
            .map_err(|e| TermError::Other(e.to_string()))?;
        let tx = self.0.tx.clone();
        let wid = id.clone();
        let wstate = session.state.clone();
        let weak = Arc::downgrade(&session);
        std::thread::Builder::new()
            .name("hana-terminal-wait".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_millis(100));
                let Some(s) = weak.upgrade() else { break };
                let done = s.child.lock().try_wait();
                match done {
                    Ok(Some(status)) => {
                        drop(s);
                        // let the reader hand over the last bytes before the end is announced
                        std::thread::sleep(Duration::from_millis(150));
                        let code = Some(status.exit_code() as i32);
                        let mut st = wstate.lock();
                        st.exit = Some(code);
                        if st.attached {
                            let _ = tx.send(TerminalEvent::Exit(TerminalExit { id: wid.clone(), code }));
                        }
                        break;
                    }
                    Ok(None) => {}
                    Err(_) => break,
                }
            })
            .map_err(|e| TermError::Other(e.to_string()))?;
        self.0.sessions.lock().insert(id, session.clone());
        Ok(session)
    }

    /// Start a shell in the background so the next `open_spec` for the same program, folder and level is instant.
    /// A shell already waiting for another key is closed and replaced.
    pub fn prestart(&self, spec: &ShellSpec, cwd: &Path, cols: u16, rows: u16) -> Result<(), TermError> {
        let key = pool_key(spec, cwd);
        {
            let pool = self.0.pool.lock();
            if let Some(p) = pool.as_ref() {
                if p.key == key && p.session.state.lock().exit.is_none() {
                    return Ok(());
                }
            }
        }
        let session = self.spawn(spec, cwd, cols, rows, true)?;
        let old = self.0.pool.lock().replace(Pooled { key, session });
        if let Some(o) = old {
            self.close(&o.session.info.id);
        }
        Ok(())
    }

    /// Open a session: the waiting shell if it matches, else a new one. The caller then calls `attach`.
    pub fn open_spec(&self, spec: &ShellSpec, cwd: &Path, cols: u16, rows: u16) -> Result<TerminalInfo, TermError> {
        let key = pool_key(spec, cwd);
        let waiting = {
            let mut pool = self.0.pool.lock();
            match pool.take() {
                Some(p) if p.key == key && p.session.state.lock().exit.is_none() => Some(p.session),
                Some(p) => {
                    *pool = Some(p);
                    None
                }
                None => None,
            }
        };
        if let Some(s) = waiting {
            let _ = s.master.lock().resize(size(cols, rows));
            return Ok(s.info.clone());
        }
        Ok(self.spawn(spec, cwd, cols, rows, false)?.info.clone())
    }

    fn get(&self, id: &str) -> Result<Arc<Session>, TermError> {
        self.0.sessions.lock().get(id).cloned().ok_or(TermError::NoSession)
    }

    /// From now on output comes as events. Returns what was printed before (so nothing is lost) and the state.
    pub fn attach(&self, id: &str) -> Result<TerminalAttach, TermError> {
        let s = self.get(id)?;
        let mut st = s.state.lock();
        st.attached = true;
        let backlog = std::mem::take(&mut st.backlog);
        Ok(TerminalAttach {
            backlog: b64(&backlog),
            exit_code: st.exit.flatten(),
            start_ms: st.first_output_ms,
            command: st.command_state(id),
        })
    }

    /// The last command that ended in this tab: its line, exit code, folder and the end of its output. A shell without
    /// marks (Command Prompt, no start-up files) gives the end of what it printed, with no command or code.
    pub fn last_command(&self, id: &str) -> Result<TerminalLastCommand, TermError> {
        let s = self.get(id)?;
        let st = s.state.lock();
        let t = &st.tracker;
        Ok(match (&t.last, t.marked) {
            (Some(l), _) => TerminalLastCommand {
                command: l.command.clone(),
                exit_code: l.exit_code,
                cwd: l.cwd.clone().unwrap_or_else(|| s.info.cwd.clone()),
                output: term_marks::clean_text(&l.output),
                marked: true,
            },
            (None, marked) => TerminalLastCommand {
                command: None,
                exit_code: None,
                cwd: t.cwd.clone().unwrap_or_else(|| s.info.cwd.clone()),
                output: term_marks::clean_text(&t.tail),
                marked,
            },
        })
    }

    /// Has the shell ended (`Some(code)`), and how long did it take to its first output.
    pub fn status(&self, id: &str) -> Result<(Option<Option<i32>>, Option<u64>), TermError> {
        let s = self.get(id)?;
        let st = s.state.lock();
        Ok((st.exit, st.first_output_ms))
    }

    pub fn write(&self, id: &str, data: &[u8]) -> Result<(), TermError> {
        let s = self.get(id)?;
        let mut w = s.writer.lock();
        w.write_all(data).and_then(|_| w.flush()).map_err(|e| TermError::Write(e.to_string()))
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<(), TermError> {
        let s = self.get(id)?;
        let r = s.master.lock().resize(size(cols, rows)).map_err(|e| TermError::Other(e.to_string()));
        r
    }

    /// End the shell and forget the session. Closing an unknown id is not an error.
    pub fn close(&self, id: &str) {
        let Some(s) = self.0.sessions.lock().remove(id) else { return };
        let _ = s.child.lock().kill();
        {
            let mut pool = self.0.pool.lock();
            if pool.as_ref().map(|p| p.session.info.id == id).unwrap_or(false) {
                *pool = None;
            }
        }
    }

    /// Close every session (the app is quitting).
    pub fn close_all(&self) {
        let ids: Vec<String> = self.0.sessions.lock().keys().cloned().collect();
        for id in ids {
            self.close(&id);
        }
    }

    /// Start a throw-away shell and say how many milliseconds passed until it printed something (its prompt).
    /// `None` when nothing came within `limit`.
    pub fn measure(&self, spec: &ShellSpec, cwd: &Path, limit: Duration) -> Result<Option<u64>, TermError> {
        let s = self.spawn(spec, cwd, 100, 30, false)?;
        let id = s.info.id.clone();
        let t = Instant::now();
        let mut ms = None;
        while t.elapsed() < limit {
            if let Some(m) = s.state.lock().first_output_ms {
                ms = Some(m);
                break;
            }
            if s.state.lock().exit.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = s.started; // kept for debugging: the same clock as first_output_ms
        self.close(&id);
        Ok(ms)
    }

    /// Resolve the profile from settings, then `open_spec`.
    pub fn open(
        &self,
        settings: &TerminalSettings,
        profile: Option<&str>,
        cwd: Option<&str>,
        cols: u16,
        rows: u16,
    ) -> Result<TerminalInfo, TermError> {
        let (spec, cwd) = resolve(settings, profile, cwd)?;
        self.open_spec(&spec, &cwd, cols, rows)
    }

    pub fn prestart_for(&self, settings: &TerminalSettings, cwd: Option<&str>, cols: u16, rows: u16) -> Result<(), TermError> {
        if !settings.pre_start {
            return Ok(());
        }
        let (spec, cwd) = resolve(settings, None, cwd)?;
        self.prestart(&spec, &cwd, cols, rows)
    }

    pub fn measure_for(&self, settings: &TerminalSettings, profile: &str) -> Result<Option<u64>, TermError> {
        let (spec, cwd) = resolve(settings, Some(profile), None)?;
        self.measure(&spec, &cwd, Duration::from_secs(20))
    }
}

impl Default for Terminals {
    fn default() -> Self {
        Self::new()
    }
}

fn resolve(settings: &TerminalSettings, profile: Option<&str>, cwd: Option<&str>) -> Result<(ShellSpec, PathBuf), TermError> {
    let p = match profile.filter(|p| !p.is_empty()) {
        Some(id) => detect_profiles(settings).into_iter().find(|p| p.id == id).ok_or_else(|| TermError::UnknownProfile(id.to_string()))?,
        None => default_profile(settings).ok_or(TermError::NoDefault)?,
    };
    let cwd = match cwd.filter(|c| !c.trim().is_empty()) {
        Some(c) if settings.start_in_project => PathBuf::from(c),
        _ => home_dir(),
    };
    Ok((spec_for(&p)?, cwd))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_login_shell_names_its_profile() {
        assert_eq!(login_profile_id("/bin/zsh"), Some("zsh"));
        assert_eq!(login_profile_id("/opt/homebrew/bin/bash"), Some("bash"));
        assert_eq!(login_profile_id("/usr/local/bin/pwsh"), Some("pwsh"));
        assert_eq!(login_profile_id("/opt/homebrew/bin/fish"), None);
    }

    fn sh() -> Option<ShellSpec> {
        let program = if cfg!(windows) { find_cmd()? } else { first_file([PathBuf::from("/bin/sh")])? };
        Some(ShellSpec {
            profile: "test".into(),
            name: "test".into(),
            program,
            args: vec![],
            env: vec![("HANA_TERMINAL".into(), "1".into())],
        })
    }

    fn collect_until(rx: &mut broadcast::Receiver<TerminalEvent>, id: &str, needle: &str, secs: u64) -> String {
        let mut text = String::new();
        let end = Instant::now() + Duration::from_secs(secs);
        while Instant::now() < end && !text.contains(needle) {
            match rx.try_recv() {
                Ok(TerminalEvent::Output(o)) if o.id == id => {
                    text.push_str(&String::from_utf8_lossy(&base64::engine::general_purpose::STANDARD.decode(o.data).unwrap()));
                }
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
        text
    }

    #[test]
    #[cfg(unix)]
    fn the_start_up_cursor_query_is_answered_by_the_engine_and_hidden_from_the_screen() {
        let spec = ShellSpec {
            profile: "test".into(),
            name: "test".into(),
            program: PathBuf::from("/bin/sh"),
            args: vec![
                "-c".into(),
                r#"printf '\033[6n'; stty raw -echo; read -r x; printf 'got:%s:end\n' "$x" | od -c | head -2; sleep 1"#.into(),
            ],
            env: vec![],
        };
        let t = Terminals::new();
        let mut rx = t.subscribe();
        let s = t.spawn_with(&spec, &std::env::temp_dir(), 80, 24, false, true).unwrap();
        let a = t.attach(&s.info.id).unwrap();
        // the shell only goes on once the engine has answered; the query itself never reaches the screen. What it
        // printed before the attach is in the backlog (a quick shell is often done by then)
        let before = String::from_utf8_lossy(&base64::engine::general_purpose::STANDARD.decode(a.backlog).unwrap()).into_owned();
        let out = if before.contains("end") { before } else { before + &collect_until(&mut rx, &s.info.id, "end", 5) };
        assert!(!out.contains("\x1b[6n"), "query leaked: {out:?}");
        assert!(out.contains("1") && out.contains("R"), "no answer reached the shell: {out:?}");
        t.close_all();
    }

    #[test]
    fn runs_a_command_and_streams_its_output() {
        let Some(spec) = sh() else { return };
        let t = Terminals::new();
        let mut rx = t.subscribe();
        let info = t.open_spec(&spec, &std::env::temp_dir(), 80, 24).unwrap();
        let a = t.attach(&info.id).unwrap();
        assert!(a.exit_code.is_none());
        t.write(&info.id, b"echo hana-$HANA_TERMINAL-ok\r").unwrap();
        let out = collect_until(&mut rx, &info.id, if cfg!(windows) { "hana-" } else { "hana-1-ok" }, 10);
        assert!(out.contains("hana-"), "got: {out:?}");
        t.close(&info.id);
        assert!(t.write(&info.id, b"x").is_err());
    }

    #[test]
    fn the_backlog_comes_with_attach_and_the_exit_code_is_reported() {
        let Some(spec) = sh() else { return };
        let t = Terminals::new();
        let mut rx = t.subscribe();
        let info = t.open_spec(&spec, &std::env::temp_dir(), 80, 24).unwrap();
        // typed before the UI attached: the pty keeps it, the output is buffered
        t.write(&info.id, b"echo early-output\rexit 3\r").unwrap();
        let end = Instant::now() + Duration::from_secs(10);
        while Instant::now() < end && t.status(&info.id).unwrap().0.is_none() {
            std::thread::sleep(Duration::from_millis(20));
        }
        let a = t.attach(&info.id).unwrap();
        let back = String::from_utf8_lossy(&base64::engine::general_purpose::STANDARD.decode(a.backlog).unwrap()).into_owned();
        assert!(back.contains("early-output"), "backlog: {back:?}");
        assert_eq!(a.exit_code, Some(3));
        assert!(a.start_ms.is_some());
        let _ = collect_until(&mut rx, &info.id, "never", 0);
    }

    #[test]
    fn a_prestarted_shell_is_taken_by_the_next_open() {
        let Some(spec) = sh() else { return };
        let t = Terminals::new();
        let dir = std::env::temp_dir();
        t.prestart(&spec, &dir, 80, 24).unwrap();
        let first = t.open_spec(&spec, &dir, 100, 30).unwrap();
        assert!(first.prestarted);
        // the pool is empty now: the second open starts a new shell
        let second = t.open_spec(&spec, &dir, 100, 30).unwrap();
        assert!(!second.prestarted);
        assert_ne!(first.id, second.id);
        // another folder does not take a shell waiting for this one
        t.prestart(&spec, &dir, 80, 24).unwrap();
        let other = t.open_spec(&spec, &home_dir().join("__none__"), 80, 24).unwrap();
        assert!(!other.prestarted);
        t.close_all();
    }

    #[test]
    fn resize_works_and_measure_gives_a_time() {
        let Some(spec) = sh() else { return };
        let t = Terminals::new();
        let info = t.open_spec(&spec, &std::env::temp_dir(), 80, 24).unwrap();
        t.resize(&info.id, 120, 40).unwrap();
        t.close(&info.id);
        let ms = t.measure(&spec, &std::env::temp_dir(), Duration::from_secs(10)).unwrap();
        assert!(ms.is_some());
    }

    fn profile(id: &str, level: StartLevel, rc: Option<&str>) -> TerminalProfile {
        TerminalProfile {
            id: id.into(),
            name: id.into(),
            available: true,
            path: Some("/x/prog".into()),
            reason: None,
            level,
            rcfile: rc.map(String::from),
        }
    }

    #[test]
    fn start_levels_become_the_right_arguments() {
        let a = |id, l, rc| spec_for(&profile(id, l, rc)).unwrap().args;
        let ours = bash_path(&marks_dir().unwrap().join("hana.bash"));
        // a full start and a chosen rcfile go through Hana's file, which runs the usual ones first and adds the marks
        assert_eq!(a("bash", StartLevel::Full, None), ["--rcfile", ours.as_str(), "-i"]);
        assert_eq!(a("bash", StartLevel::Rcfile, Some("/h/.fast")), ["--rcfile", ours.as_str(), "-i"]);
        assert_eq!(a("bash", StartLevel::None, None), ["--noprofile", "--norc", "-i"]);
        // an rcfile level without a file falls back to the full start
        assert_eq!(a("bash", StartLevel::Rcfile, None), ["--rcfile", ours.as_str(), "-i"]);
        assert_eq!(a("powershell", StartLevel::Full, None)[..3], ["-NoLogo", "-NoExit", "-EncodedCommand"]);
        assert_eq!(a("pwsh", StartLevel::None, None), ["-NoLogo", "-NoProfile"]);
        let enc = a("pwsh", StartLevel::Rcfile, Some("C:\\a'b.ps1"));
        assert_eq!(enc[..4], ["-NoLogo", "-NoProfile", "-NoExit", "-EncodedCommand"]);
        let raw = base64::engine::general_purpose::STANDARD.decode(enc.last().unwrap()).unwrap();
        let u16s: Vec<u16> = raw.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let script = String::from_utf16(&u16s).unwrap();
        assert!(script.starts_with(". 'C:\\a''b.ps1'\n"), "{script}");
        assert!(script.contains("133;D;"));
        assert!(a("cmd", StartLevel::Full, None).is_empty());
    }

    #[test]
    fn the_marks_go_in_without_touching_the_users_files() {
        let env = |id, l, rc| spec_for(&profile(id, l, rc)).unwrap().env;
        let has = |e: &Vec<(String, String)>, k: &str| e.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone());
        // the chosen rcfile is run by our file, named in the environment
        assert_eq!(has(&env("bash", StartLevel::Rcfile, Some("/h/.fast")), "HANA_RCFILE").as_deref(), Some("/h/.fast"));
        assert_eq!(has(&env("bash", StartLevel::Full, None), "HANA_RCFILE"), None);
        // zsh: Hana's folder of start-up files, which source the user's own from their real folder
        let z = env("zsh", StartLevel::Full, None);
        let dir = PathBuf::from(has(&z, "ZDOTDIR").unwrap());
        assert!(has(&z, "HANA_USER_ZDOTDIR").is_some());
        for f in [".zshenv", ".zprofile", ".zshrc", ".zlogin"] {
            assert!(dir.join(f).is_file(), "{f}");
        }
        assert!(std::fs::read_to_string(dir.join(".zshrc")).unwrap().contains("133;D;"));
        assert_eq!(has(&env("zsh", StartLevel::None, None), "ZDOTDIR"), None);
        // (a file removed from the temp folder is written again on the next start: not tested here, the real bash test
        // running beside this one reads it)
        assert_eq!(std::fs::read_to_string(marks_dir().unwrap().join("hana.bash")).unwrap(), term_marks::BASH);
    }

    /// A real bash with Hana's marks: `false` then `true` gives 1 then 0, the marks never reach the screen.
    #[test]
    #[cfg(unix)]
    fn bash_reports_each_commands_exit_code() {
        let Some(bash) = first_file([PathBuf::from("/bin/bash"), PathBuf::from("/usr/bin/bash")]) else { return };
        let home = tempfile::tempdir().unwrap();
        let mut spec = spec_for(&TerminalProfile {
            id: "bash".into(),
            name: "bash".into(),
            available: true,
            path: Some(bash.to_string_lossy().into_owned()),
            reason: None,
            level: StartLevel::Full,
            rcfile: None,
        })
        .unwrap();
        // a clean home: no user start-up files, a plain prompt
        spec.env.push(("HOME".into(), home.path().to_string_lossy().into_owned()));
        std::fs::write(home.path().join(".bash_profile"), "PS1='hana$ '\n").unwrap();
        let t = Terminals::new();
        let mut rx = t.subscribe();
        let info = t.open_spec(&spec, home.path(), 100, 30).unwrap();
        t.attach(&info.id).unwrap();
        let wait_code = |rx: &mut broadcast::Receiver<TerminalEvent>, screen: &mut String| -> Option<Option<i32>> {
            let end = Instant::now() + Duration::from_secs(10);
            while Instant::now() < end {
                match rx.try_recv() {
                    Ok(TerminalEvent::Command(c)) if c.id == info.id && !c.running => return Some(c.exit_code),
                    Ok(TerminalEvent::Output(o)) if o.id == info.id => {
                        screen.push_str(&String::from_utf8_lossy(&base64::engine::general_purpose::STANDARD.decode(o.data).unwrap()))
                    }
                    Ok(_) => {}
                    Err(_) => std::thread::sleep(Duration::from_millis(10)),
                }
            }
            None
        };
        let mut screen = String::new();
        let _ = collect_until(&mut rx, &info.id, "hana$", 10);
        t.write(&info.id, b"echo boom; false\r").unwrap();
        assert_eq!(wait_code(&mut rx, &mut screen), Some(Some(1)));
        let last = t.last_command(&info.id).unwrap();
        assert_eq!(last.command.as_deref(), Some("echo boom; false"));
        assert_eq!(last.exit_code, Some(1));
        assert!(last.marked);
        assert_eq!(last.output.trim(), "boom");
        t.write(&info.id, b"true\r").unwrap();
        assert_eq!(wait_code(&mut rx, &mut screen), Some(Some(0)));
        // an empty Enter is no command: nothing ends
        t.write(&info.id, b"\r").unwrap();
        let _ = collect_until(&mut rx, &info.id, "never", 1);
        assert_eq!(t.last_command(&info.id).unwrap().command.as_deref(), Some("true"));
        // a failing program, a command from history repeated
        t.write(&info.id, b"ls /definitely-not-here-hana\r").unwrap();
        assert!(matches!(wait_code(&mut rx, &mut screen), Some(Some(c)) if c != 0));
        assert!(t.last_command(&info.id).unwrap().output.contains("definitely-not-here-hana"));
        assert!(!screen.contains("133;"), "a mark leaked: {screen:?}");
        assert_eq!(t.attach(&info.id).unwrap().command.map(|c| c.running), Some(false));
        t.close_all();
    }

    /// The same with zsh (Mac's shell; skipped where zsh is not installed).
    #[test]
    #[cfg(unix)]
    fn zsh_reports_each_commands_exit_code() {
        let Some(zsh) = first_file([PathBuf::from("/bin/zsh"), PathBuf::from("/usr/bin/zsh")]) else { return };
        let home = tempfile::tempdir().unwrap();
        let mut spec = spec_for(&TerminalProfile {
            id: "zsh".into(),
            name: "zsh".into(),
            available: true,
            path: Some(zsh.to_string_lossy().into_owned()),
            reason: None,
            level: StartLevel::Full,
            rcfile: None,
        })
        .unwrap();
        spec.env.retain(|(k, _)| k != "HANA_USER_ZDOTDIR");
        spec.env.push(("HOME".into(), home.path().to_string_lossy().into_owned()));
        spec.env.push(("HANA_USER_ZDOTDIR".into(), home.path().to_string_lossy().into_owned()));
        std::fs::write(home.path().join(".zshrc"), "PS1='hana%# '\nPROMPT_EOL_MARK=''\n").unwrap();
        let t = Terminals::new();
        let mut rx = t.subscribe();
        let info = t.open_spec(&spec, home.path(), 100, 30).unwrap();
        t.attach(&info.id).unwrap();
        let _ = collect_until(&mut rx, &info.id, "hana%", 10);
        let mut codes = vec![];
        for cmd in [&b"echo zboom; false\r"[..], b"true\r"] {
            t.write(&info.id, cmd).unwrap();
            let end = Instant::now() + Duration::from_secs(10);
            while Instant::now() < end {
                match rx.try_recv() {
                    Ok(TerminalEvent::Command(c)) if c.id == info.id && !c.running => {
                        codes.push(c.exit_code);
                        break;
                    }
                    Ok(_) => {}
                    Err(_) => std::thread::sleep(Duration::from_millis(10)),
                }
            }
        }
        assert_eq!(codes, [Some(1), Some(0)]);
        let last = t.last_command(&info.id).unwrap();
        assert_eq!(last.command.as_deref(), Some("true"));
        assert_eq!(last.cwd, home.path().to_string_lossy());
        t.close_all();
    }

    #[test]
    fn a_shell_without_marks_gives_the_end_of_its_output() {
        let Some(spec) = sh() else { return };
        let t = Terminals::new();
        let mut rx = t.subscribe();
        let info = t.open_spec(&spec, &std::env::temp_dir(), 80, 24).unwrap();
        t.attach(&info.id).unwrap();
        t.write(&info.id, b"echo plain-hana-out\r").unwrap();
        let _ = collect_until(&mut rx, &info.id, "plain-hana-out\r\n", 10);
        let last = t.last_command(&info.id).unwrap();
        assert!(!last.marked && last.command.is_none() && last.exit_code.is_none());
        assert!(last.output.contains("plain-hana-out"));
        t.close_all();
    }

    #[test]
    fn git_bash_gets_its_environment_and_every_shell_the_marker() {
        let s = spec_for(&profile("git-bash", StartLevel::Full, None)).unwrap();
        let has = |k: &str, v: &str| s.env.iter().any(|(a, b)| a == k && b == v);
        assert!(has("CHERE_INVOKING", "1") && has("MSYSTEM", "MINGW64") && has("TERM", "xterm-256color") && has("HANA_TERMINAL", "1"));
        assert!(s.env.iter().any(|(k, _)| k == "HOME"));
        let z = spec_for(&profile("zsh", StartLevel::Full, None)).unwrap();
        assert!(z.env.iter().any(|(k, v)| k == "HANA_TERMINAL" && v == "1"));
        assert!(!z.env.iter().any(|(k, _)| k == "MSYSTEM"));
    }

    #[test]
    fn a_missing_shell_is_greyed_with_a_reason_and_cannot_start() {
        let mut s = TerminalSettings::default();
        s.profiles.push(crate::types::TerminalProfileSetting {
            id: catalog()[0].0.into(),
            path: Some("/definitely/not/here".into()),
            ..Default::default()
        });
        let first = detect_profiles(&s).remove(0);
        assert!(!first.available);
        assert_eq!(first.reason.as_deref(), Some("bad_path"));
        assert!(spec_for(&first).is_err());
        // the default skips it
        if let Some(d) = default_profile(&s) {
            assert_ne!(d.id, first.id);
        }
    }

    #[test]
    fn a_missing_folder_falls_back_to_home() {
        let Some(spec) = sh() else { return };
        let t = Terminals::new();
        let info = t.open_spec(&spec, Path::new("/no/such/folder/hana"), 80, 24).unwrap();
        assert_eq!(PathBuf::from(&info.cwd), home_dir());
        t.close(&info.id);
    }
}
