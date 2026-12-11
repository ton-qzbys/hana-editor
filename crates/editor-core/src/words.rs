//! Words the core sends to the UI. The core never writes a Thai or English sentence into an error or event: it sends one of
//! these keys and the UI shows `t(key)` from `ui/src/i18n/{th,en}.ts` (a vitest checks every key is in both catalogs).
//! The English text beside each key is for places without the UI catalogs: the MCP tools (lane L7) and logs.

/// `(key, English)`.
pub const WORDS: &[(&str, &str)] = &[
    ("engine.notBuilt", "This part of Hana Editor is not ready yet"),
    ("engine.noProject", "Open a folder first"),
    ("engine.outsideProject", "This path is outside the open folder, so Hana Editor does not touch it"),
    ("engine.alreadyExists", "A file or folder with that name is already there"),
    ("engine.isFolder", "This is a folder, not a file"),
    ("engine.fileTooBig", "This file is too big to open here (over 64 MB)"),
    ("engine.binaryFile", "This is not a text file, so Hana Editor does not open it"),
    ("engine.noRight", "Hana Editor has no right to change this file"),
    ("engine.fileFailed", "The file could not be read or written"),
    ("engine.badPattern", "This search expression is not valid"),
    ("engine.replaceFileChanged", "Some files changed after the replace, so they were left as they are"),
    ("engine.undoGone", "There is nothing to undo any more"),
    ("engine.lsp.noHelper", "No language helper for this kind of file"),
    ("engine.lsp.lightMode", "Light mode is on, so the Java helper is off"),
    ("engine.lsp.nodeMissing", "Node.js is not installed, so the TypeScript helper cannot start"),
    ("engine.lsp.tsMissing", "typescript-language-server is not installed (npm install -g typescript-language-server typescript)"),
    ("engine.lsp.htmlMissing", "vscode-html-language-server is not installed (npm install -g vscode-langservers-extracted)"),
    ("engine.lsp.cssMissing", "vscode-css-language-server is not installed (npm install -g vscode-langservers-extracted)"),
    ("engine.lsp.javaMissing", "The Java helper is not installed yet"),
    ("engine.lsp.startFailed", "The language helper could not start"),
    ("engine.lsp.stopped", "The language helper stopped"),
    ("engine.lsp.slow", "The language helper is taking too long"),
    ("engine.lsp.failedRequest", "The language helper could not answer"),
    ("engine.javaUnknown", "That Java is not one of the Javas found on this machine"),
    ("engine.javaMissing", "This project needs a Java that is not installed on this machine"),
    ("engine.noFailedTests", "There are no failed tests to run again"),
    ("engine.lsp.downloading", "Downloading the Java helper (Eclipse JDT LS)"),
    ("engine.lsp.downloadFailed", "The Java helper could not be downloaded. Download it yourself and choose the file"),
    ("engine.lsp.hashMismatch", "The downloaded Java helper did not match its checksum, so it was deleted"),
    ("engine.lsp.hashDiffers", "This file is not the Java helper version Hana Editor expects. Install it anyway?"),
    ("engine.lsp.badArchive", "This file is not the Java helper (Eclipse JDT LS)"),
    ("engine.lsp.installFailed", "The Java helper could not be installed"),
    ("engine.lsp.javaTooOld", "The Java helper needs Java 17 or newer, and none is installed"),
    ("engine.alreadyRunning", "This service is already running"),
    ("engine.gradleStart", "Gradle could not be started"),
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
