//! L5 terminal: the shared `hana-term` engine (vendored from hana-ui, never edited here) driven for the open folder. The shell
//! starts in the project folder, with the extra environment the Java lane gives (`JAVA_HOME` of the project's JDK, `set_env`);
//! until that lane lands it is the machine's PATH. Output leaves as the `terminal` event (a `hana_term::TerminalEvent`).
use crate::error::EditorError;
use hana_term::{TermError, TerminalSettings, Terminals};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub type Sink = Arc<dyn Fn(&str, Value) + Send + Sync>;

#[derive(Default)]
pub struct L5State {
    pub terminals: Terminals,
    settings: Mutex<TerminalSettings>,
    env: Mutex<Vec<(String, String)>>,
}

impl L5State {
    /// The environment every new shell gets on top of the machine's (`JAVA_HOME`, a `PATH` with that JDK first). Set by the Java lane.
    pub fn set_env(&self, env: Vec<(String, String)>) {
        *self.env.lock().unwrap() = env;
    }

    /// Sends every terminal event to `sink` as the `terminal` event, on a thread of its own that ends with the app.
    pub fn forward(&self, sink: Sink) {
        let mut rx = self.terminals.subscribe();
        let _ = std::thread::Builder::new().name("editor-terminal-events".into()).spawn(move || loop {
            match rx.blocking_recv() {
                Ok(ev) => sink("terminal", json!(ev)),
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        });
    }

    fn cwd(root: Option<&Path>, given: Option<&str>) -> Option<String> {
        given.filter(|c| !c.trim().is_empty()).map(str::to_string).or_else(|| root.map(|r| r.to_string_lossy().into_owned()))
    }

    fn spec(&self, profile: Option<&str>) -> Result<hana_term::ShellSpec, EditorError> {
        let s = self.settings.lock().unwrap().clone();
        let all = hana_term::detect_profiles(&s);
        let p = match profile.filter(|p| !p.is_empty()) {
            Some(id) => all.into_iter().find(|p| p.id == id).ok_or_else(|| EditorError::Internal("engine.terminalNoShell".into()))?,
            None => hana_term::default_profile(&s).ok_or_else(|| EditorError::Internal("engine.terminalNoShell".into()))?,
        };
        let mut spec = hana_term::spec_for(&p).map_err(map)?;
        spec.env.extend(self.env.lock().unwrap().iter().cloned());
        Ok(spec)
    }

    pub fn profiles(&self) -> Vec<hana_term::TerminalProfile> {
        hana_term::detect_profiles(&self.settings.lock().unwrap())
    }

    pub fn open(
        &self,
        root: Option<&Path>,
        profile: Option<&str>,
        cwd: Option<&str>,
        cols: u16,
        rows: u16,
    ) -> Result<hana_term::TerminalInfo, EditorError> {
        let spec = self.spec(profile)?;
        let dir = PathBuf::from(Self::cwd(root, cwd).unwrap_or_default());
        self.terminals.open_spec(&spec, &dir, cols, rows).map_err(map)
    }

    pub fn prestart(&self, root: Option<&Path>, cwd: Option<&str>, cols: u16, rows: u16) -> Result<(), EditorError> {
        if !self.settings.lock().unwrap().pre_start {
            return Ok(());
        }
        let spec = self.spec(None)?;
        let dir = PathBuf::from(Self::cwd(root, cwd).unwrap_or_default());
        self.terminals.prestart(&spec, &dir, cols, rows).map_err(map)
    }
}

/// `hana-term`'s codes as the core's words (a key, or the system's own text for a failure it describes itself).
pub fn map(e: TermError) -> EditorError {
    match e {
        TermError::NoSession => EditorError::Internal("engine.terminalNoSession".into()),
        TermError::NotAvailable(_) => EditorError::Internal("engine.terminalNoShell".into()),
        TermError::NoDefault | TermError::UnknownProfile(_) => EditorError::Internal("engine.terminalNoShell".into()),
        TermError::Spawn(d) | TermError::Write(d) | TermError::Other(d) => EditorError::Internal(d),
    }
}
