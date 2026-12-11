//! What the AI read or was refused, one JSON line per tool call in `%APPDATA%\Hana Editor\mcp-reads.jsonl`.
//! Lines older than `KEEP_DAYS` are dropped when the log is opened and once a day after that.
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

/// One tool call. Refused or failed calls are logged too, with the reason in `detail`. Never a file's text.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpLogEntry {
    /// RFC 3339.
    pub at: String,
    pub tool: String,
    pub ok: bool,
    pub detail: Option<String>,
}

pub const KEEP_DAYS: u32 = 30;
/// The most entries `mcp_read_log` hands to the UI.
pub const MAX_LIST: usize = 500;

pub struct McpLog {
    path: Option<PathBuf>,
    inner: Mutex<LogInner>,
}

struct LogInner {
    /// Tests and a log that cannot be written keep entries here.
    memory: Vec<McpLogEntry>,
    pruned_at: Option<Timestamp>,
}

fn at(e: &McpLogEntry) -> Option<Timestamp> {
    e.at.parse().ok()
}

fn cutoff(now: Timestamp, days: u32) -> Timestamp {
    now - SignedDuration::from_hours(24 * i64::from(days))
}

impl McpLog {
    pub fn in_memory() -> McpLog {
        McpLog { path: None, inner: Mutex::new(LogInner { memory: Vec::new(), pruned_at: None }) }
    }

    pub fn at_path(path: PathBuf) -> McpLog {
        let log = McpLog { path: Some(path), inner: Mutex::new(LogInner { memory: Vec::new(), pruned_at: None }) };
        log.prune(Timestamp::now());
        log
    }

    fn read_file(&self) -> Vec<McpLogEntry> {
        let Some(p) = &self.path else { return Vec::new() };
        std::fs::read_to_string(p).map(|s| s.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()).unwrap_or_default()
    }

    /// Drops entries older than `KEEP_DAYS` (and lines that do not read).
    pub fn prune(&self, now: Timestamp) {
        let mut inner = self.inner.lock().unwrap();
        let keep_from = cutoff(now, KEEP_DAYS);
        inner.memory.retain(|e| at(e).is_some_and(|t| t >= keep_from));
        inner.pruned_at = Some(now);
        let Some(p) = &self.path else { return };
        if !p.exists() {
            return;
        }
        let kept: Vec<String> = self
            .read_file()
            .into_iter()
            .filter(|e| at(e).is_some_and(|t| t >= keep_from))
            .filter_map(|e| serde_json::to_string(&e).ok())
            .collect();
        let tmp = p.with_extension("jsonl.tmp");
        let body = if kept.is_empty() { String::new() } else { kept.join("\n") + "\n" };
        if std::fs::write(&tmp, body).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }

    /// Adds one entry (its `at` is set here).
    pub fn add(&self, mut entry: McpLogEntry) {
        let now = Timestamp::now();
        entry.at = now.to_string();
        let daily = self.inner.lock().unwrap().pruned_at.is_none_or(|t| now.duration_since(t) > SignedDuration::from_hours(24));
        if daily {
            self.prune(now);
        }
        let mut inner = self.inner.lock().unwrap();
        let written = self.path.as_ref().is_some_and(|p| {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let line = serde_json::to_string(&entry).unwrap_or_default();
            std::fs::OpenOptions::new().create(true).append(true).open(p).and_then(|mut f| writeln!(f, "{line}")).is_ok()
        });
        if !written {
            inner.memory.push(entry);
        }
    }

    /// Entries of the last `days` days (at most `KEEP_DAYS`), newest first, at most `MAX_LIST`.
    pub fn list(&self, days: u32) -> Vec<McpLogEntry> {
        let from = cutoff(Timestamp::now(), days.clamp(1, KEEP_DAYS));
        let mut all = self.read_file();
        all.extend(self.inner.lock().unwrap().memory.iter().cloned());
        let mut all: Vec<(Timestamp, McpLogEntry)> =
            all.into_iter().filter_map(|e| at(&e).map(|t| (t, e))).filter(|(t, _)| *t >= from).collect();
        all.sort_by_key(|e| std::cmp::Reverse(e.0));
        all.into_iter().take(MAX_LIST).map(|(_, e)| e).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(tool: &str) -> McpLogEntry {
        McpLogEntry { at: String::new(), tool: tool.into(), ok: true, detail: None }
    }

    #[test]
    fn entries_are_kept_newest_first_and_old_ones_go() {
        let dir = std::env::temp_dir().join(format!("hana-draw-mcplog-{}", std::process::id()));
        let path = dir.join("mcp-reads.jsonl");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let old = McpLogEntry { at: (Timestamp::now() - SignedDuration::from_hours(24 * 31)).to_string(), ..entry("old") };
        let week = McpLogEntry { at: (Timestamp::now() - SignedDuration::from_hours(24 * 7)).to_string(), ..entry("week") };
        let body = [serde_json::to_string(&old).unwrap(), "not json".into(), serde_json::to_string(&week).unwrap()].join("\n") + "\n";
        std::fs::write(&path, body).unwrap();
        let log = McpLog::at_path(path.clone());
        assert_eq!(std::fs::read_to_string(&path).unwrap().lines().count(), 1, "older than 30 days and broken lines are dropped");
        log.add(entry("a"));
        std::thread::sleep(std::time::Duration::from_millis(5));
        log.add(entry("b"));
        let tools: Vec<String> = log.list(30).into_iter().map(|e| e.tool).collect();
        assert_eq!(tools, ["b", "a", "week"]);
        assert_eq!(log.list(1).len(), 2);
        let again = McpLog::at_path(path);
        assert_eq!(again.list(30).len(), 3, "the log outlives the app");
        std::fs::remove_dir_all(&dir).ok();
    }
}
