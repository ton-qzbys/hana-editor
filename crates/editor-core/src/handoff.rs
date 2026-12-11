//! "Send to Hana Harness": the Editor hand-off v1 text (`=== Hana Editor hand-off v1 ===`, hana-ui `docs/integration.md` 4b).
//! Built here in the core so the same scrub runs on everything that leaves: secrets are hidden (`scrub.rs`), the text is cut at
//! 200 lines x 2,000 characters, and no full path goes in (the project folder name and a path inside it only).
use crate::contract::Problem;
use crate::scrub::scrub;
use std::time::{SystemTime, UNIX_EPOCH};

pub const HEADER: &str = "=== Hana Editor hand-off v1 ===";
pub const MAX_LINES: usize = 200;
pub const LINE_CHARS: usize = 2000;
/// Each `key: value` line is cut at this many characters.
pub const VALUE_CHARS: usize = 300;
const MAX_PROBLEMS: usize = 50;

pub struct Parts<'a> {
    pub project: &'a str,
    /// Relative to the project folder, `/` separators.
    pub file: &'a str,
    pub lines: Option<(u32, u32)>,
    pub branch: Option<&'a str>,
    pub java: Option<&'a str>,
    pub link: Option<&'a str>,
    pub text: &'a str,
    pub problems: &'a [Problem],
    /// Seconds since 1970 (UTC).
    pub now: u64,
}

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// `YYYY-MM-DD HH:MM (UTC+7)`, Bangkok time.
pub fn bangkok(secs: u64) -> String {
    let t = secs + 7 * 3600;
    let (days, rem) = ((t / 86400) as i64, t % 86400);
    // civil date from days since 1970 (Howard Hinnant's algorithm)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02} (UTC+7)", rem / 3600, rem % 3600 / 60)
}

fn one_line(s: &str) -> String {
    s.chars().map(|c| if matches!(c, '\r' | '\n' | '\t') { ' ' } else { c }).collect()
}

fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let mut out: String = s.chars().take(n).collect();
    out.push('…');
    out
}

fn line(key: &str, v: &str) -> Option<String> {
    let v = v.trim();
    (!v.is_empty()).then(|| format!("{key}: {}", cut(&one_line(&scrub(v)), VALUE_CHARS)))
}

pub fn build(p: &Parts) -> String {
    let mut out: Vec<String> = vec![HEADER.into(), "kind: editor".into()];
    out.extend(line("project", p.project));
    out.extend(line("file", p.file));
    if let Some((a, b)) = p.lines {
        out.push(format!("lines: {a}-{}", b.max(a)));
    }
    out.extend(p.branch.and_then(|b| line("branch", b)));
    out.extend(p.java.and_then(|j| line("java", j)));
    out.push(format!("when: {}", bangkok(p.now)));
    // a link is built from names, never cut (a cut link opens the wrong place) and not scrubbed
    out.extend(p.link.filter(|l| l.chars().count() <= VALUE_CHARS * 2).map(|l| format!("link: {l}")));
    out.push("=== text ===".into());
    // scrub the whole text first, then cut (a secret cut in half would no longer match)
    let scrubbed = scrub(p.text);
    let all: Vec<&str> = scrubbed.lines().collect();
    for l in all.iter().take(MAX_LINES) {
        out.push(cut(l, LINE_CHARS));
    }
    if all.len() > MAX_LINES {
        out.push(format!("… ({} more lines)", all.len() - MAX_LINES));
    }
    if !p.problems.is_empty() {
        out.push("=== problems ===".into());
        for pr in p.problems.iter().take(MAX_PROBLEMS) {
            out.push(format!("{}\t{}\t{}", pr.line, pr.severity, cut(&one_line(&scrub(&pr.message)), VALUE_CHARS)));
        }
    }
    out.push("=== end ===".into());
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts<'a>(text: &'a str, problems: &'a [Problem]) -> Parts<'a> {
        Parts {
            project: "order-service",
            file: "src/main/java/A.java",
            lines: Some((24, 27)),
            branch: Some("feature/x"),
            java: Some("17"),
            link: Some("hanaeditor://open?v=1&path=%2Fw"),
            text,
            problems,
            now: 1_796_000_000,
        }
    }

    #[test]
    fn bangkok_time_is_utc_plus_7() {
        assert_eq!(bangkok(0), "1970-01-01 07:00 (UTC+7)");
        assert_eq!(bangkok(1_767_225_600), "2026-01-01 07:00 (UTC+7)");
        assert_eq!(bangkok(1_767_225_600 - 60), "2026-01-01 06:59 (UTC+7)");
    }

    #[test]
    fn builds_the_v1_shape() {
        let probs = [Problem {
            path: "A.java".into(),
            line: 25,
            col: 3,
            severity: "error".into(),
            message: "cannot find symbol".into(),
            source: None,
        }];
        let t = build(&parts("var order = s.create(req);", &probs));
        let lines: Vec<&str> = t.lines().collect();
        assert_eq!(lines[0], HEADER);
        assert!(lines.contains(&"kind: editor") && lines.contains(&"project: order-service") && lines.contains(&"lines: 24-27"));
        assert!(lines.contains(&"=== text ===") && lines.contains(&"var order = s.create(req);"));
        assert!(lines.contains(&"25\terror\tcannot find symbol") && lines.last() == Some(&"=== end ==="));
    }

    #[test]
    fn hides_secrets_and_cuts_long_text() {
        let long = (0..250).map(|i| format!("line {i} password=hunter2hunter2")).collect::<Vec<_>>().join("\n");
        let t = build(&parts(&long, &[]));
        assert!(!t.contains("hunter2") && t.contains("password=[hidden]"));
        assert!(t.contains("(50 more lines)") && !t.contains("line 200 "));
        let wide = "x".repeat(5000);
        assert!(build(&parts(&wide, &[])).lines().any(|l| l.chars().count() == LINE_CHARS + 1));
    }
}
