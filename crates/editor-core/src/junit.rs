//! L4: reading the JUnit XML that Gradle writes (`build/test-results/test/*.xml`) into `TestResult`s.
use crate::contract::TestResult;
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use regex::Regex;
use std::path::Path;
use std::time::SystemTime;

fn attr(e: &BytesStart, name: &str) -> Option<String> {
    e.attributes().flatten().find(|a| a.key.as_ref() == name.as_bytes()).and_then(|a| a.unescape_value().ok().map(|v| v.into_owned()))
}

/// `expected: <201> but was: <200>` (JUnit 5), `expected: 201 but was: 200`, or AssertJ's `Expecting ... to be equal to: ... but was: ...`.
pub fn expected_actual(message: &str) -> (Option<String>, Option<String>) {
    static R: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let r = R.get_or_init(|| Regex::new(r"(?s)expected:\s*<?(.*?)>?\s+but was:\s*<?(.*?)>?\s*$").unwrap());
    match r.captures(message.trim()) {
        Some(c) => (Some(c[1].trim().to_string()), Some(c[2].trim().to_string())),
        None => (None, None),
    }
}

/// The first `Class.java:21` frame of the test class in a stack trace: the line to jump to.
fn line_of(trace: &str, simple_class: &str) -> Option<u32> {
    let pat = format!(r"\({}\.java:(\d+)\)", regex::escape(simple_class));
    Regex::new(&pat).ok()?.captures(trace).and_then(|c| c[1].parse().ok())
}

fn make_case(e: &BytesStart) -> TestResult {
    let class = attr(e, "classname").unwrap_or_default();
    let millis = attr(e, "time").and_then(|t| t.parse::<f64>().ok()).map(|s| (s * 1000.0).round() as u64).unwrap_or(0);
    let name = attr(e, "name").unwrap_or_default();
    let name = name.strip_suffix("()").unwrap_or(&name).to_string();
    TestResult { class, name, status: "passed".into(), millis, expected: None, actual: None, path: None, line: None }
}

fn finish(mut t: TestResult, service: &Path, project_root: &Path, out: &mut Vec<TestResult>) {
    let rel = format!("src/test/java/{}.java", t.class.split('$').next().unwrap_or("").replace('.', "/"));
    let file = service.join(&rel);
    if file.exists() {
        t.path = Some(file.strip_prefix(project_root).unwrap_or(&file).to_string_lossy().replace('\\', "/"));
    }
    out.push(t);
}

/// Parses one XML report. `source_root` (the service folder) is used to find the test file: `src/test/java/<package>/<Class>.java`;
/// `path` is relative to `project_root`.
pub fn parse_report(xml: &str, service: &Path, project_root: &Path) -> Vec<TestResult> {
    let mut rd = Reader::from_str(xml);
    let mut out: Vec<TestResult> = vec![];
    let mut cur: Option<TestResult> = None;
    let mut in_fail = false;
    let mut fail_text = String::new();
    loop {
        match rd.read_event() {
            Ok(Event::Start(e)) if e.name().as_ref() == b"testcase" => cur = Some(make_case(&e)),
            Ok(Event::Empty(e)) if e.name().as_ref() == b"testcase" => finish(make_case(&e), service, project_root, &mut out),
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if matches!(e.name().as_ref(), b"failure" | b"error") => {
                if let Some(t) = cur.as_mut() {
                    t.status = "failed".into();
                    let (ex, ac) = expected_actual(&attr(&e, "message").unwrap_or_default());
                    t.expected = ex;
                    t.actual = ac;
                }
                in_fail = true;
                fail_text.clear();
            }
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) if e.name().as_ref() == b"skipped" => {
                if let Some(t) = cur.as_mut() {
                    t.status = "skipped".into();
                }
            }
            Ok(Event::Text(t)) if in_fail => fail_text.push_str(&t.unescape().unwrap_or_default()),
            Ok(Event::CData(t)) if in_fail => fail_text.push_str(&String::from_utf8_lossy(&t)),
            Ok(Event::End(e)) if matches!(e.name().as_ref(), b"failure" | b"error") => {
                in_fail = false;
                if let Some(t) = cur.as_mut() {
                    let simple = t.class.rsplit('.').next().unwrap_or("").to_string();
                    t.line = line_of(&fail_text, &simple);
                    if t.expected.is_none() {
                        let first = fail_text.lines().next().unwrap_or("");
                        let (ex, ac) = expected_actual(first.split_once(": ").map(|x| x.1).unwrap_or(first));
                        t.expected = ex;
                        t.actual = ac;
                    }
                }
            }
            Ok(Event::End(e)) if e.name().as_ref() == b"testcase" => {
                if let Some(t) = cur.take() {
                    finish(t, service, project_root, &mut out);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    out
}

/// Every report in `build/test-results/test` changed at or after `since`, parsed and sorted by class and name.
pub fn read_results(service: &Path, project_root: &Path, since: SystemTime) -> Vec<TestResult> {
    let dir = service.join("build/test-results/test");
    let mut out = vec![];
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "xml").unwrap_or(false)
                && e.metadata().and_then(|m| m.modified()).map(|m| m >= since).unwrap_or(false)
            {
                if let Ok(xml) = std::fs::read_to_string(&p) {
                    out.extend(parse_report(&xml, service, project_root));
                }
            }
        }
    }
    out.sort_by(|a, b| (&a.class, &a.name).cmp(&(&b.class, &b.name)));
    out
}

/// `--tests` filters that rerun exactly these results: `Class.method` (a parameterized or dynamic name falls back to the class).
pub fn filters_for(results: &[TestResult]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for r in results {
        let method = r.name.split(['(', '[']).next().unwrap_or("");
        let f = if method.is_empty() || method != r.name { r.class.clone() } else { format!("{}.{}", r.class, method) };
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<testsuite name="com.acme.OrderControllerTest" tests="4" skipped="1" failures="1" errors="0" time="1.2">
  <testcase name="getOrder_returns200()" classname="com.acme.OrderControllerTest" time="0.412"/>
  <testcase name="create_returns201()" classname="com.acme.OrderControllerTest" time="0.301">
    <failure message="Status expected: &lt;201&gt; but was: &lt;200&gt;" type="java.lang.AssertionError">java.lang.AssertionError: Status expected: &lt;201&gt; but was: &lt;200&gt;
	at org.springframework.test.util.AssertionErrors.fail(AssertionErrors.java:59)
	at com.acme.OrderControllerTest.create_returns201(OrderControllerTest.java:21)
</failure>
  </testcase>
  <testcase name="later()" classname="com.acme.OrderControllerTest" time="0.0"><skipped/></testcase>
  <testcase name="boom()" classname="com.acme.OrderControllerTest" time="0.01"><error message="NullPointerException" type="java.lang.NullPointerException">at com.acme.OrderControllerTest.boom(OrderControllerTest.java:40)</error></testcase>
</testsuite>"#;

    #[test]
    fn report_gives_status_time_expected_actual_and_line() {
        let r = parse_report(XML, Path::new("/nope"), Path::new("/nope"));
        assert_eq!(r.len(), 4);
        assert_eq!((r[0].name.as_str(), r[0].status.as_str(), r[0].millis), ("getOrder_returns200", "passed", 412));
        assert_eq!(
            (r[1].status.as_str(), r[1].expected.as_deref(), r[1].actual.as_deref(), r[1].line),
            ("failed", Some("201"), Some("200"), Some(21))
        );
        assert_eq!(r[2].status, "skipped");
        assert_eq!((r[3].status.as_str(), r[3].line), ("failed", Some(40)));
    }

    #[test]
    fn expected_actual_styles() {
        assert_eq!(expected_actual("expected: <201> but was: <200>"), (Some("201".into()), Some("200".into())));
        assert_eq!(expected_actual("expected: 1 but was: 2"), (Some("1".into()), Some("2".into())));
        assert_eq!(expected_actual("boom"), (None, None));
    }

    #[test]
    fn rerun_filters() {
        let f = |c: &str, n: &str| TestResult {
            class: c.into(),
            name: n.into(),
            status: "failed".into(),
            millis: 0,
            expected: None,
            actual: None,
            path: None,
            line: None,
        };
        assert_eq!(filters_for(&[f("a.B", "x"), f("a.B", "x"), f("a.C", "p[1]"), f("a.D", "q(int)")]), vec!["a.B.x", "a.C", "a.D"]);
    }

    #[test]
    fn path_is_found_under_src_test_java() {
        let d = std::env::temp_dir().join(format!("hana-editor-junit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("svc/src/test/java/com/acme")).unwrap();
        std::fs::write(d.join("svc/src/test/java/com/acme/OrderControllerTest.java"), "").unwrap();
        let r = parse_report(XML, &d.join("svc"), &d);
        assert_eq!(r[0].path.as_deref(), Some("svc/src/test/java/com/acme/OrderControllerTest.java"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
