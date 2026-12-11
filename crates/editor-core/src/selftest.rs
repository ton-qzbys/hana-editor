//! `--selftest`: a headless check that never opens a window (Windows test runs on ต้นอ่อน's PC use it).
use crate::handlers::Core;
use serde_json::{json, Value};
use std::time::Instant;

pub fn run(core: &Core) -> Value {
    let t = Instant::now();
    let info = core.handle("app_info", &json!({})).unwrap_or(Value::Null);
    let settings = core.handle("get_settings", &json!({})).unwrap_or(Value::Null);
    let ok = info["name"] == "Hana Editor" && settings["editor_theme"].is_string() && !crate::contract::COMMANDS.is_empty();
    json!({
        "ok": ok,
        "app": info["name"],
        "version": info["version"],
        "commands": crate::contract::COMMANDS.len(),
        "events": crate::contract::EVENTS.len(),
        "language": settings["language"],
        "rss_mb_at_start": rss_mb(),
        "total_ms": t.elapsed().as_secs_f64() * 1000.0,
    })
}

/// The process's memory in use (MB), where the system says it cheaply (Linux); null elsewhere (Windows: Task Manager).
pub fn rss_mb() -> Option<f64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let kb: f64 = s.lines().find(|l| l.starts_with("VmRSS:"))?.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb / 1024.0)
}

#[cfg(test)]
mod tests {
    #[test]
    fn selftest_passes_without_a_settings_file() {
        let core = super::super::handlers::Core::with_secrets(
            std::env::temp_dir().join("hana-editor-no-such-dir"),
            std::sync::Arc::new(crate::secrets::MemorySecrets::default()),
        );
        let v = super::run(&core);
        assert_eq!(v["ok"], true);
        assert_eq!(v["app"], "Hana Editor");
    }
}
