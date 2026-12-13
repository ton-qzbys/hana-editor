//! `editor.log` in the data folder: a small diagnostic log (event names, sizes and timings only, never message text, code or keys).
//! Kept under 256 KB (the older half goes to `editor.log.1`). A failed write is ignored: logging never breaks a feature.
use std::io::Write;
use std::path::Path;

const LIMIT: u64 = 256 * 1024;

pub fn log(data_dir: &Path, line: &str) {
    let path = data_dir.join("editor.log");
    if std::fs::metadata(&path).map(|m| m.len() > LIMIT).unwrap_or(false) {
        let _ = std::fs::rename(&path, data_dir.join("editor.log.1"));
    }
    let _ = std::fs::create_dir_all(data_dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let secs = crate::handoff::now_secs() as i64;
        let _ = writeln!(f, "{} {line}", crate::git::bangkok(secs));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn appends_lines_with_a_time() {
        let d = std::env::temp_dir().join(format!("hana-editor-diag-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        super::log(&d, "ai_chat delta 12 bytes");
        super::log(&d, "ai_chat done");
        let t = std::fs::read_to_string(d.join("editor.log")).unwrap();
        assert_eq!(t.lines().count(), 2);
        assert!(t.lines().next().unwrap().ends_with("ai_chat delta 12 bytes"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
