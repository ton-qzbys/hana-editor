//! The "installing" marker of a quiet update. The Windows installer runs without a window and closes the app, so when it
//! fails nothing is shown. The app writes this marker just before the installer takes over; at the next start, still
//! running the same version means the install did not work, and the update card says so.
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installing {
    pub from: String,
    pub to: String,
}

/// Remember that an install from `from` to `to` is about to start.
pub fn mark(path: &Path, from: &str, to: &str) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let m = Installing { from: from.to_string(), to: to.to_string() };
    if let Ok(json) = serde_json::to_vec(&m) {
        let _ = std::fs::write(path, json);
    }
}

/// Called once at start. Removes the marker and returns the version that failed to install, if the app is still on the
/// version it had before the install. A damaged marker counts as none.
pub fn resolve(path: &Path, running: &str) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let _ = std::fs::remove_file(path);
    let m: Installing = serde_json::from_str(&text).ok()?;
    (m.from == running).then_some(m.to)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("hana-editor-marker-{}-{name}", std::process::id())).join("installing.json")
    }

    #[test]
    fn same_version_after_install_is_a_failure() {
        let p = tmp("same");
        mark(&p, "0.1.5", "0.1.6");
        assert_eq!(resolve(&p, "0.1.5"), Some("0.1.6".to_string()));
        assert!(!p.exists(), "the marker is used up");
        assert_eq!(resolve(&p, "0.1.5"), None);
    }

    #[test]
    fn a_new_version_is_not_a_failure() {
        let p = tmp("new");
        mark(&p, "0.1.5", "0.1.6");
        assert_eq!(resolve(&p, "0.1.6"), None);
        assert!(!p.exists());
    }

    #[test]
    fn missing_or_damaged_marker_is_none() {
        let p = tmp("bad");
        assert_eq!(resolve(&p, "0.1.5"), None);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "{not json").unwrap();
        assert_eq!(resolve(&p, "0.1.5"), None);
        assert!(!p.exists());
    }
}
