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
    ("engine.gitNeedConfirm", "This cannot be undone, so Git needs your confirmation first"),
    (
        "engine.gitDiverged",
        "Your branch and the remote branch each have new commits, so Pull cannot just move forward. Choose merge or rebase",
    ),
    ("engine.gitBusy", "Finish or abort the merge, rebase, cherry-pick or revert in progress first"),
    ("engine.gitBadAction", "Hana Editor does not know that Git action"),
    ("engine.gitMarkersLeft", "The text still has conflict markers (<<<<<<<, =======, >>>>>>>)"),
    ("engine.terminalNoSession", "That terminal is closed"),
    ("engine.terminalNoShell", "No shell was found for the terminal, or the chosen one is not installed"),
    (
        "engine.harnessNoKey",
        "Not connected to Hana Harness yet. Open Harness and choose Allow, or paste its key in Settings › Hana Harness",
    ),
    ("engine.harnessNotRunning", "Hana Harness is not running, or its apps API is off"),
    ("engine.harnessUnauthorized", "Hana Harness no longer accepts this key. Open Harness and choose Allow, or paste a new key"),
    ("engine.harnessOff", "Hana Harness has the apps API switched off"),
    ("engine.harnessNoRoute", "Hana Harness has no model it can use right now"),
    ("engine.harnessLimit", "The AI quota in Hana Harness is used up"),
    ("engine.harnessBusy", "Hana Harness is busy with another request"),
    ("engine.harnessTooLarge", "That is too much text to send to Hana Harness"),
    ("engine.harnessBadRequest", "Hana Harness could not read the request; update both apps"),
    ("engine.harnessNotFound", "Hana Harness does not have that thread"),
    ("engine.harnessInternal", "Hana Harness could not answer"),
    ("engine.harnessEmpty", "Hana Harness finished but sent no text. Check the chat model in Harness › Settings"),
    ("engine.harnessKeyShape", "A Hana Harness key starts with hhk_ and has no spaces"),
    ("engine.hunkMoved", "Those lines changed since, so the edit was not undone; open it in Harness"),
    ("engine.hunkGone", "That edit is no longer in the thread"),
    ("engine.notText", "This file is not text, so it was not changed"),
    ("engine.linkBad", "This link is not one Hana Editor understands"),
    ("engine.linkNewer", "This link is from a newer app; update Hana Editor"),
    ("engine.linkUnknownFolder", "This file is not in a folder Hana Editor knows; open the folder first"),
    ("engine.alreadyExists", "A file or folder with that name is already there"),
    ("engine.copyIntoItself", "A folder cannot be copied into itself"),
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
    ("engine.lsp.javaMissing", "The Java helper is not installed yet"),
    ("engine.lsp.webMissing", "The web helpers are not installed yet"),
    ("engine.lsp.startFailed", "The language helper could not start"),
    ("engine.lsp.stopped", "The language helper stopped"),
    ("engine.lsp.slow", "The language helper is taking too long"),
    ("engine.lsp.failedRequest", "The language helper could not answer"),
    ("engine.javaUnknown", "That Java is not one of the Javas found on this machine"),
    ("engine.javaMissing", "This project needs a Java that is not installed on this machine"),
    ("engine.noFailedTests", "There are no failed tests to run again"),
    ("engine.lsp.downloading", "Downloading the language helper and its runtime"),
    ("engine.lsp.downloadFailed", "The language helper could not be downloaded from {host}. Download it yourself and choose the file"),
    ("engine.lsp.hashMismatch", "The file downloaded from {host} did not match its checksum, so it was deleted"),
    ("engine.lsp.hashDiffers", "This file is not the version Hana Editor expects. Install it anyway?"),
    ("engine.lsp.badArchive", "This file is not a language helper or its runtime (Eclipse JDT LS, Java, Node.js or the web helpers)"),
    ("engine.lsp.installFailed", "The language helper could not be installed"),
    ("engine.alreadyRunning", "This service is already running"),
    ("engine.gradleStart", "Gradle could not be started"),
    ("engine.debug.alreadyRunning", "A debug session is already running"),
    ("engine.debug.noSession", "There is no debug session running"),
    ("engine.debug.notPaused", "The program is not stopped at a breakpoint"),
    ("engine.debug.badRequest", "Hana Editor does not know how to debug that"),
    ("engine.debug.cancelled", "Debugging was stopped before it started"),
    ("engine.debug.noPort", "Hana Editor could not find a free port for the debugger"),
    ("engine.debug.downloading", "Downloading the debugger: {text}%"),
    ("engine.debug.building", "Gradle is building the program, waiting for it to start"),
    ("engine.debug.javaStarting", "Waiting for the Java helper to get ready"),
    ("engine.debug.attaching", "Connecting the debugger to the program"),
    ("engine.debug.programEnded", "The program ended before the debugger could connect (exit code {text}). See the Run tab"),
    ("engine.debug.programSlow", "The program did not start in 15 minutes, so debugging was stopped"),
    ("engine.debug.bundleMissing", "The Java debugger is not loaded in the Java helper"),
    ("engine.debug.adapterFailed", "The debugger answered with an error: {text}"),
    ("engine.debug.adapterClosed", "The debugger closed the connection"),
    ("engine.debug.noInitialized", "The debugger did not get ready in time"),
    ("engine.debug.launchFailed", "The debugger could not start the program: {text}"),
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
