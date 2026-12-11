//! Words the core sends to the UI. The core never writes a Thai or English sentence into an error or event: it sends one of
//! these keys and the UI shows `t(key)` from `ui/src/i18n/{th,en}.ts` (a vitest checks every key is in both catalogs).
//! The English text beside each key is for places without the UI catalogs: the MCP tools (lane L7) and logs.

/// `(key, English)`.
pub const WORDS: &[(&str, &str)] = &[
    ("engine.notBuilt", "This part of Hana Editor is not ready yet"),
    ("engine.noProject", "Open a folder first"),
    ("engine.outsideProject", "This path is outside the open folder, so Hana Editor does not touch it"),
    ("engine.gitMissing", "Git is not installed on this computer, or it is not on the PATH"),
    ("engine.gitNoRepo", "This folder is not a Git repository"),
    ("engine.gitEmptyMessage", "Write a commit message first"),
    ("engine.gitBadName", "That is not a branch name Git can switch to"),
    ("engine.gitNoRemote", "This repository has no remote called origin to push to"),
    ("engine.gitTimeout", "Git did not answer in time (the network may be blocked)"),
    ("engine.gitUncommitted", "Not committed yet"),
    ("engine.terminalNoSession", "That terminal is closed"),
    ("engine.terminalNoShell", "No shell was found for the terminal, or the chosen one is not installed"),
];

/// The English words of a key (the key itself when it is unknown, so nothing is ever blank).
pub fn english(key: &str) -> &str {
    WORDS.iter().find(|(k, _)| *k == key).map(|(_, v)| *v).unwrap_or(key)
}

#[cfg(test)]
mod tests {
    #[test]
    fn keys_are_unique_and_start_with_engine() {
        let mut seen = std::collections::BTreeSet::new();
        for (k, v) in super::WORDS {
            assert!(k.starts_with("engine.") && !v.is_empty(), "{k}");
            assert!(seen.insert(*k), "{k} twice");
        }
        assert_eq!(super::english("engine.noProject"), "Open a folder first");
        assert_eq!(super::english("nope"), "nope");
    }
}
