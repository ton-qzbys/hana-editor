//! What can go wrong, as codes an app turns into its own two-language sentence (this crate has no words of its own).

/// The failure of a terminal call. `Display` is English, for logs only; an app maps each case to its catalog.
#[derive(Debug, Clone, PartialEq)]
pub enum TermError {
    /// The session id is unknown (closed or never opened).
    NoSession,
    /// The profile exists but cannot start: carries its full name.
    NotAvailable(String),
    /// No shell on this machine could be found.
    NoDefault,
    /// No profile has this id.
    UnknownProfile(String),
    /// The pty or the program could not start: carries the system's reason.
    Spawn(String),
    /// Typing into the shell failed: carries the system's reason.
    Write(String),
    /// Anything else, as the system said it.
    Other(String),
}

impl std::fmt::Display for TermError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TermError::NoSession => write!(f, "no such terminal session"),
            TermError::NotAvailable(n) => write!(f, "{n} is not available on this machine"),
            TermError::NoDefault => write!(f, "no shell was found on this machine"),
            TermError::UnknownProfile(n) => write!(f, "unknown shell: {n}"),
            TermError::Spawn(d) => write!(f, "the shell could not start: {d}"),
            TermError::Write(d) => write!(f, "could not type into the shell: {d}"),
            TermError::Other(d) => write!(f, "{d}"),
        }
    }
}

impl std::error::Error for TermError {}
