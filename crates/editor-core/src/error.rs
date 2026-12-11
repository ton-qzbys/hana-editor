//! Errors the UI can show in plain words. Serialised as `{ "kind": "...", "detail": ... }`;
//! `ui/src/lib/contract.ts` `ERROR_KINDS` mirrors the variant names (a vitest checks it).
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, thiserror::Error)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum EditorError {
    /// The command is in the contract but its lane has not landed yet.
    #[error("not built yet: {0}")]
    NotBuilt(String),
    /// A file or folder that is gone, or outside the open project.
    #[error("not found: {0}")]
    NotFound(String),
    /// A file could not be read or written (no right, in use, disk full).
    #[error("file error: {0}")]
    File(String),
    /// The settings file could not be written.
    #[error("settings could not be saved: {0}")]
    Settings(String),
    /// A language server is missing, failed to start or stopped; the words say which.
    #[error("language helper: {0}")]
    LanguageHelper(String),
    /// No JDK found, or the project needs a Java that is not installed.
    #[error("java: {0}")]
    Java(String),
    /// The `git` command failed or is not installed.
    #[error("git: {0}")]
    Git(String),
    /// Hana Harness is not running, refused the key or did not answer.
    #[error("Hana Harness: {0}")]
    Harness(String),
    /// A search or replace expression that is not valid (the detail is the regex engine's short reason).
    #[error("bad pattern: {0}")]
    BadPattern(String),
    /// A run, test or search was cancelled by the user.
    #[error("cancelled")]
    Cancelled,
    /// A bug: the words say which.
    #[error("{0}")]
    Internal(String),
}
