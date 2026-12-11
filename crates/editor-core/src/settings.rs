//! `settings.json` in the data folder. Never holds a password or a key (the MCP key lives in the credential store, lane L7).
use crate::contract::Settings;
use crate::error::EditorError;
use std::path::{Path, PathBuf};

/// `%APPDATA%\Hana Editor` on Windows, `~/Library/Application Support/Hana Editor` on the Mac, `~/.local/share/hana-editor` elsewhere.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("HANA_EDITOR_DATA") {
        return PathBuf::from(dir);
    }
    if cfg!(windows) {
        if let Some(a) = std::env::var_os("APPDATA") {
            return PathBuf::from(a).join("Hana Editor");
        }
    }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    if cfg!(target_os = "macos") {
        home.join("Library").join("Application Support").join("Hana Editor")
    } else {
        home.join(".local").join("share").join("hana-editor")
    }
}

pub fn settings_path(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}

/// The saved settings; defaults when the file is missing or cannot be read (a broken file never stops the app).
pub fn load(path: &Path) -> Settings {
    std::fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(path: &Path, settings: &Settings) -> Result<(), EditorError> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| EditorError::Settings(e.to_string()))?;
    }
    let text = serde_json::to_string_pretty(settings).map_err(|e| EditorError::Settings(e.to_string()))?;
    // write beside, then rename: a crash never leaves half a file
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| EditorError::Settings(e.to_string()))?;
    std::fs::rename(&tmp, path).map_err(|e| EditorError::Settings(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hana-editor-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn missing_or_broken_file_gives_defaults() {
        let d = temp("broken");
        assert_eq!(load(&settings_path(&d)), Settings::default());
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(settings_path(&d), "{ not json").unwrap();
        assert_eq!(load(&settings_path(&d)), Settings::default());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn round_trip_keeps_unknown_fields() {
        let d = temp("round");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(settings_path(&d), r#"{"keymap":"intellij","later_lane":[1,2]}"#).unwrap();
        let mut s = load(&settings_path(&d));
        assert_eq!(s.keymap, "intellij");
        s.tab_size = 2;
        save(&settings_path(&d), &s).unwrap();
        let again = load(&settings_path(&d));
        assert_eq!(again.tab_size, 2);
        assert_eq!(again.extra["later_lane"][1], 2);
        let _ = std::fs::remove_dir_all(&d);
    }
}
