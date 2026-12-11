//! The wire types of the terminal: what a shell session is, what the UI hears from it, and the settings that choose a shell.
//! Every type crosses the app's IPC as JSON (camelCase), so an app's contract file re-exports these.
use serde::{Deserialize, Serialize};

pub type Id = String;

/// How much of a shell's start-up files run. `None` = no start-up files, so the prompt comes at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartLevel {
    /// The shell's normal login start-up (`bash --login -i`).
    #[default]
    Full,
    /// Only the file the user chose (`bash --rcfile F -i`).
    Rcfile,
    /// No start-up files at all (`bash --noprofile --norc -i`).
    None,
}

/// What the user changed for one shell. A missing field keeps the detected / default value.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TerminalProfileSetting {
    /// `git-bash` · `powershell` · `pwsh` · `cmd` · `zsh` · `bash`
    pub id: String,
    /// Program path chosen by the user instead of the detected one.
    pub path: Option<String>,
    pub level: StartLevel,
    /// Used when `level` is `rcfile`.
    pub rcfile: Option<String>,
}

/// The terminal's colours: follow the app theme, or stay dark in a light app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TerminalColors {
    #[default]
    Theme,
    Dark,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TerminalSettings {
    /// Profile id the "+" button opens; empty = the first available one.
    pub profile: String,
    pub profiles: Vec<TerminalProfileSetting>,
    /// Keep one shell started in the background so the panel opens at once.
    pub pre_start: bool,
    /// Ctrl+C copies when text is selected, otherwise it interrupts.
    pub copy_rule: bool,
    /// Open in the current project's code folder (else the home folder).
    pub start_in_project: bool,
    /// Text size in the terminal: one of the type scale, 12 · 13 · 14 · 16.
    pub text_size: u32,
    pub colors: TerminalColors,
}

impl Default for TerminalSettings {
    fn default() -> Self {
        TerminalSettings {
            profile: String::new(),
            profiles: vec![],
            pre_start: true,
            copy_rule: true,
            start_in_project: true,
            text_size: 13,
            colors: TerminalColors::Theme,
        }
    }
}

/// One shell the machine may have, for the "+" menu and the settings page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalProfile {
    pub id: String,
    /// Full name shown in the UI (`Git Bash`, `Windows PowerShell`, `PowerShell 7`, `Command Prompt`, `zsh`, `bash`).
    pub name: String,
    pub available: bool,
    /// Program that would run (the user's path, else the detected one).
    pub path: Option<String>,
    /// Why it is greyed: a stable code the UI translates (`not_found`, `bad_path`).
    pub reason: Option<String>,
    pub level: StartLevel,
    pub rcfile: Option<String>,
}

/// A shell session. Its output arrives as `TerminalEvent`s after `terminal_attach`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalInfo {
    pub id: Id,
    pub profile: String,
    pub name: String,
    pub cwd: String,
    /// Took a shell that was already started (the panel opened without waiting).
    pub prestarted: bool,
}

/// What `terminal_attach` returns: everything the shell printed before the panel was ready, and its state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalAttach {
    /// Base64 of the bytes printed so far.
    pub backlog: String,
    /// Set when the shell already ended.
    pub exit_code: Option<i32>,
    /// Milliseconds from starting the program to its first output; null while it printed nothing.
    pub start_ms: Option<u64>,
    /// The command that runs now or ended last (shells with marks only); null when none ran yet.
    #[serde(default)]
    pub command: Option<TerminalCommandState>,
}

/// A command started (`running`) or ended (with its exit code) in a shell that prints per-command marks (`marks.rs`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalCommandState {
    pub id: Id,
    pub running: bool,
    pub exit_code: Option<i32>,
}

/// What `terminal_last_command` returns: the last finished command of a tab, for "Ask for help".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalLastCommand {
    /// The command line as typed; null when the shell gives no marks or did not say it.
    pub command: Option<String>,
    pub exit_code: Option<i32>,
    /// The folder it ran in (as the shell writes it).
    pub cwd: String,
    /// Plain text (colour codes out), the last 16 KB. Without marks: the end of everything the tab printed.
    pub output: String,
    /// The shell prints per-command marks.
    pub marked: bool,
}

/// Pushed on the Tauri event `hana://terminal` (apart from `hana://event`: output is fast and must not crowd it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "data", rename_all = "snake_case")]
pub enum TerminalEvent {
    Output(TerminalOutput),
    Exit(TerminalExit),
    Command(TerminalCommandState),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalOutput {
    pub id: Id,
    /// Base64 of the raw bytes (a UTF-8 character may be split between two events; the UI decodes bytes, not text).
    pub data: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TerminalExit {
    pub id: Id,
    pub code: Option<i32>,
}

pub fn new_id() -> Id {
    uuid::Uuid::new_v4().simple().to_string()
}
