//! hana-term: the in-app terminal shared by the Hana apps (Harness, Editor). Real shells on a pseudo-terminal (ConPTY on
//! Windows, a pty on Mac/Linux), shell profiles and their start levels, per-command marks (OSC 133). No Tauri, no words:
//! an app drives `Terminals`, forwards `TerminalEvent`s to its window and turns `TermError` into its own text.
//! Vendored into an app by `scripts/hana-ui-sync.mjs --crates` (copy + `hana-term.lock`, same idea as `ui/src/hana-ui`).
pub mod error;
pub mod marks;
pub mod shell;
pub mod types;

pub use error::TermError;
pub use shell::*;
pub use types::*;
