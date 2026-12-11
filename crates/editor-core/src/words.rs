//! Words the core sends to the UI. The core never writes a Thai or English sentence into an error or event: it sends one of
//! these keys and the UI shows `t(key)` from `ui/src/i18n/{th,en}.ts` (a vitest checks every key is in both catalogs).
//! The English text beside each key is for places without the UI catalogs: the MCP tools (lane L7) and logs.

/// `(key, English)`.
pub const WORDS: &[(&str, &str)] = &[
    ("engine.notBuilt", "This part of Hana Editor is not ready yet"),
    ("engine.noProject", "Open a folder first"),
    ("engine.outsideProject", "This path is outside the open folder, so Hana Editor does not touch it"),
    ("engine.harnessNoKey", "Paste the Hana Harness key in Settings › Hana Harness first"),
    ("engine.harnessNotRunning", "Hana Harness is not running, or its apps API is off"),
    ("engine.harnessUnauthorized", "Hana Harness did not accept the key; copy a new key from Harness"),
    ("engine.harnessOff", "Hana Harness has the apps API switched off"),
    ("engine.harnessNoRoute", "Hana Harness has no model it can use right now"),
    ("engine.harnessLimit", "The AI quota in Hana Harness is used up"),
    ("engine.harnessBusy", "Hana Harness is busy with another request"),
    ("engine.harnessTooLarge", "That is too much text to send to Hana Harness"),
    ("engine.harnessBadRequest", "Hana Harness could not read the request; update both apps"),
    ("engine.harnessNotFound", "Hana Harness does not have that thread"),
    ("engine.harnessInternal", "Hana Harness could not answer"),
    ("engine.harnessKeyShape", "A Hana Harness key starts with hhk_ and has no spaces"),
    ("engine.hunkMoved", "Those lines changed since, so the edit was not undone; open it in Harness"),
    ("engine.hunkGone", "That edit is no longer in the thread"),
    ("engine.notText", "This file is not text, so it was not changed"),
    ("engine.linkBad", "This link is not one Hana Editor understands"),
    ("engine.linkNewer", "This link is from a newer app; update Hana Editor"),
    ("engine.linkUnknownFolder", "This file is not in a folder Hana Editor knows; open the folder first"),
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
