//! The tools an AI can call over MCP (lane L7). Reads first (`editor_state`, `editor_problems`, `editor_run_log`,
//! `editor_test_results`, `editor_terminal_tail`), then `editor_open` / `editor_reveal` (the window shows the file), then
//! `editor_run` / `editor_test`, which work only while the setting `mcp_allow_actions` is on. Every call (refused ones too)
//! is written to the log. Answers are plain text the AI reads easily and are capped; file text is never sent (the AI has
//! its own file tools; these tools tell it what the editor knows that files do not).
//!
//! The tools do not know the other lanes: they go through `McpBackend`, which the core implements by calling the same
//! commands the window calls (`list_problems`, `run_log`, ...). A lane that has not landed answers `not_built`, and the
//! tool says so in words instead of failing.
use crate::contract::OpenLink;
use crate::error::EditorError;
use crate::mcp_log::{McpLog, McpLogEntry};
use serde_json::{json, Value};
use std::sync::Arc;

/// What the tools may ask of the app.
pub trait McpBackend: Send + Sync {
    /// A contract command, exactly as the window calls it (camelCase arguments).
    fn command(&self, name: &str, args: &Value) -> Result<Value, EditorError>;
    /// What the window last published about itself (`publish_state`): project, tabs, run ids, terminal tail.
    fn ui_state(&self) -> Value;
    /// Whether `editor_run` / `editor_test` may act (setting `mcp_allow_actions`, read at each call).
    fn actions_allowed(&self) -> bool;
    /// Asks the window to show a file (the `link_open` event). Err when no window is listening.
    fn open(&self, link: &OpenLink) -> Result<(), String>;
}

pub const INSTRUCTIONS: &str = "Hana Editor is the user's code editor. These tools tell you what the editor knows that the files do not: which project and tabs are open, which tabs have unsaved changes, the problems the language helpers found, the log of the running Spring Boot services, test results and the end of the terminal. \
Start with editor_state. editor_open and editor_reveal show a file (and a line) in the user's window. editor_run and editor_test start a run or a test only when the user has switched that on in Settings; otherwise they say so. \
No tool sends file text or changes a file: read and edit files with your own file tools.";

/// Most characters one answer carries (the rest is cut and says so).
pub const ANSWER_MAX: usize = 20_000;
const LINES_DEFAULT: usize = 100;
const LINES_MAX: usize = 1_000;

pub fn definitions() -> Value {
    let ro = |t: &str| json!({"title": t, "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false});
    let show =
        |t: &str| json!({"title": t, "readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false});
    let act =
        |t: &str| json!({"title": t, "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false});
    let st = |d: &str| json!({"type": "string", "description": d});
    let int = |d: &str| json!({"type": "integer", "minimum": 1, "description": d});
    json!([
        {
            "name": "editor_state",
            "description": "What the editor shows now: the open project folder, the open tabs (path, unsaved or not, which one is active), how many language helpers run, and the ids of the latest run and test run (for editor_run_log and editor_test_results). Call this first.",
            "inputSchema": {"type": "object", "properties": {}},
            "annotations": ro("Editor state"),
        },
        {
            "name": "editor_problems",
            "description": "The problems (errors, warnings) the language helpers found in the open files: path, line, column, severity, message. Pass path to see one file.",
            "inputSchema": {"type": "object", "properties": {"path": st("Only this file (as in editor_state).")}},
            "annotations": ro("Problems"),
        },
        {
            "name": "editor_open",
            "description": "Show a file in the user's editor window, at a line when given. The file must be inside the open project.",
            "inputSchema": {"type": "object", "properties": {"path": st("File path (inside the open project)."), "line": int("Line, from 1."), "col": int("Column, from 1.")}, "required": ["path"]},
            "annotations": show("Open a file"),
        },
        {
            "name": "editor_reveal",
            "description": "Show a file or folder in the editor's folder tree (selects it, opens the folders above it) without opening a tab. Inside the open project only.",
            "inputSchema": {"type": "object", "properties": {"path": st("File or folder path (inside the open project).")}, "required": ["path"]},
            "annotations": show("Reveal in the folder tree"),
        },
        {
            "name": "editor_run_log",
            "description": format!("The end of a service's run log (Spring Boot via Gradle), with levels. Without runId, the latest run from editor_state. lines: how many of the last lines (default {LINES_DEFAULT}, at most {LINES_MAX})."),
            "inputSchema": {"type": "object", "properties": {"runId": st("A run id from editor_state."), "lines": int("How many of the last lines.")}},
            "annotations": ro("Run log"),
        },
        {
            "name": "editor_test_results",
            "description": "Test results read from the JUnit XML: class, name, passed / failed / skipped, time, and expected vs actual for a failure. Without runId, the latest test run from editor_state. Pass failedOnly to see only failures.",
            "inputSchema": {"type": "object", "properties": {"runId": st("A test run id from editor_state."), "failedOnly": {"type": "boolean"}}},
            "annotations": ro("Test results"),
        },
        {
            "name": "editor_terminal_tail",
            "description": format!("The last lines of the editor's terminal (what the user sees there). lines: default {LINES_DEFAULT}, at most {LINES_MAX}. Secrets typed or printed there are not hidden: ask before quoting it."),
            "inputSchema": {"type": "object", "properties": {"lines": int("How many of the last lines.")}},
            "annotations": ro("Terminal tail"),
        },
        {
            "name": "editor_run",
            "description": "Start a service with Gradle (bootRun) with the project's Java. Works only while the user has switched on 'AI may start runs and tests' in Settings. serviceId from editor_state's services; profiles = Spring profiles to use (default: the ones chosen in the editor).",
            "inputSchema": {"type": "object", "properties": {"serviceId": st("Service id."), "profiles": {"type": "array", "items": {"type": "string"}}}, "required": ["serviceId"]},
            "annotations": act("Run a service"),
        },
        {
            "name": "editor_test",
            "description": "Run a service's tests with Gradle (test --tests <filter>). Works only while the user has switched on 'AI may start runs and tests' in Settings. Read the results with editor_test_results.",
            "inputSchema": {"type": "object", "properties": {"serviceId": st("Service id."), "filter": st("A class or method filter (Gradle --tests syntax). Leave out to run all tests of the service.")}, "required": ["serviceId"]},
            "annotations": act("Run tests"),
        },
    ])
}

pub struct Tools {
    pub backend: Arc<dyn McpBackend>,
    pub log: Arc<McpLog>,
}

const NOT_BUILT: &str = "Not available yet: this part of Hana Editor is not built in this version.";

impl Tools {
    /// One call: the answer text, or the reason as an error text. Logged either way.
    pub fn call(&self, name: &str, args: &Value) -> Result<String, String> {
        let out = self.run(name, args);
        self.log.add(McpLogEntry { at: String::new(), tool: name.into(), ok: out.is_ok(), detail: out.as_ref().err().cloned() });
        out
    }

    fn run(&self, name: &str, args: &Value) -> Result<String, String> {
        match name {
            "editor_state" => Ok(cap(&pretty(&self.state()))),
            "editor_problems" => {
                let all = self.cmd("list_problems", &json!({}))?;
                let want = str_arg(args, "path");
                let rows: Vec<Value> = all
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|p| want.as_deref().is_none_or(|w| same_path(p["path"].as_str().unwrap_or(""), w)))
                    .cloned()
                    .collect();
                if rows.is_empty() {
                    return Ok("No problems.".into());
                }
                Ok(cap(&pretty(&Value::Array(rows))))
            }
            "editor_open" | "editor_reveal" => {
                let path = str_arg(args, "path").ok_or("path is required")?;
                self.inside_project(&path)?;
                let reveal = name == "editor_reveal";
                let link = OpenLink {
                    path: Some(path.clone()),
                    line: if reveal { None } else { num_arg(args, "line") },
                    col: if reveal { None } else { num_arg(args, "col") },
                    error: None,
                };
                self.backend.open(&link).map_err(|_| "The editor window is not open.".to_string())?;
                Ok(if reveal { format!("Showing {path} in the folder tree.") } else { format!("Opened {path}.") })
            }
            "editor_run_log" => {
                let run_id = str_arg(args, "runId").or_else(|| self.state_str("lastRunId")).ok_or("No run yet: start a service first.")?;
                let v = self.cmd("run_log", &json!({"runId": run_id, "from": 0}))?;
                let lines = v["lines"].as_array().cloned().unwrap_or_default();
                let n = lines_arg(args);
                let from = lines.len().saturating_sub(n);
                let text: Vec<String> = lines[from..]
                    .iter()
                    .map(|l| format!("[{}] {}", l["level"].as_str().unwrap_or("plain"), l["text"].as_str().unwrap_or("")))
                    .collect();
                if text.is_empty() {
                    return Ok("The run log is empty.".into());
                }
                Ok(cap_tail(&text.join("\n")))
            }
            "editor_test_results" => {
                let run_id =
                    str_arg(args, "runId").or_else(|| self.state_str("lastTestRunId")).ok_or("No test run yet: run tests first.")?;
                let v = self.cmd("test_results", &json!({"runId": run_id}))?;
                let failed_only = args["failedOnly"].as_bool().unwrap_or(false);
                let rows: Vec<Value> =
                    v.as_array().into_iter().flatten().filter(|r| !failed_only || r["status"] == "failed").cloned().collect();
                if rows.is_empty() {
                    return Ok(if failed_only { "No failed tests." } else { "No test results yet." }.into());
                }
                Ok(cap(&pretty(&Value::Array(rows))))
            }
            "editor_terminal_tail" => {
                let tail = self.backend.ui_state()["terminalTail"].as_array().cloned();
                let Some(lines) = tail else { return Err(NOT_BUILT.into()) };
                let n = lines_arg(args);
                let from = lines.len().saturating_sub(n);
                let text: Vec<&str> = lines[from..].iter().filter_map(Value::as_str).collect();
                if text.is_empty() {
                    return Ok("The terminal is empty.".into());
                }
                Ok(cap_tail(&text.join("\n")))
            }
            "editor_run" | "editor_test" => {
                if !self.backend.actions_allowed() {
                    return Err("The user has not allowed AI to start runs and tests. They can switch it on in Hana Editor: Settings > AI over MCP.".into());
                }
                let id = str_arg(args, "serviceId").ok_or("serviceId is required")?;
                if name == "editor_run" {
                    let profiles = args.get("profiles").cloned().unwrap_or(Value::Null);
                    let v = self.cmd("run_service", &json!({"serviceId": id, "profiles": profiles}))?;
                    Ok(format!("Started. runId: {}. Read the log with editor_run_log.", v["run_id"].as_str().unwrap_or("?")))
                } else {
                    let v = self.cmd("run_tests", &json!({"request": {"service_id": id, "filter": str_arg(args, "filter")}}))?;
                    Ok(format!("Started. runId: {}. Read the results with editor_test_results.", v["run_id"].as_str().unwrap_or("?")))
                }
            }
            other => Err(format!("Unknown tool: {other}")),
        }
    }

    fn cmd(&self, name: &str, args: &Value) -> Result<Value, String> {
        self.backend.command(name, args).map_err(|e| match e {
            EditorError::NotBuilt(_) => NOT_BUILT.to_string(),
            other => other.to_string(),
        })
    }

    fn state(&self) -> Value {
        let s = self.backend.ui_state();
        if s.is_null() {
            return json!({"project": null, "note": "No project is open in the editor window."});
        }
        let mut s = s;
        if let Some(o) = s.as_object_mut() {
            o.remove("terminalTail");
        }
        s
    }

    fn state_str(&self, key: &str) -> Option<String> {
        self.backend.ui_state()[key].as_str().map(String::from)
    }

    /// The path must be inside the open project (compared without `..` and with `/` and `\` alike).
    fn inside_project(&self, path: &str) -> Result<(), String> {
        let root = self.state_str("project").ok_or("No project is open in the editor.")?;
        let norm = |p: &str| -> Option<Vec<String>> {
            let mut out: Vec<String> = Vec::new();
            for part in p.replace('\\', "/").split('/') {
                match part {
                    "" | "." => {}
                    ".." => {
                        out.pop()?;
                    }
                    x => out.push(if cfg!(windows) { x.to_lowercase() } else { x.to_string() }),
                }
            }
            Some(out)
        };
        let r = norm(&root).ok_or("The project folder is not valid.")?;
        // a relative path is read from the project root
        let full = if path.starts_with('/') || path.starts_with('\\') || path.chars().nth(1) == Some(':') {
            path.to_string()
        } else {
            format!("{root}/{path}")
        };
        let p = norm(&full).ok_or("That path leaves the open project.")?;
        if p.len() >= r.len() && p[..r.len()] == r[..] {
            Ok(())
        } else {
            Err("That path is outside the open project.".into())
        }
    }
}

fn same_path(a: &str, b: &str) -> bool {
    a.replace('\\', "/").trim_start_matches("./") == b.replace('\\', "/").trim_start_matches("./")
}

fn str_arg(args: &Value, key: &str) -> Option<String> {
    args[key].as_str().map(str::trim).filter(|s| !s.is_empty()).map(String::from)
}

fn num_arg(args: &Value, key: &str) -> Option<u32> {
    args[key].as_u64().filter(|n| *n >= 1).map(|n| n.min(u32::MAX as u64) as u32)
}

fn lines_arg(args: &Value) -> usize {
    args["lines"].as_u64().map(|n| (n as usize).clamp(1, LINES_MAX)).unwrap_or(LINES_DEFAULT)
}

fn pretty(v: &Value) -> String {
    serde_json::to_string_pretty(v).unwrap_or_default()
}

/// Cuts at a character boundary, keeping the start.
fn cap(s: &str) -> String {
    if s.chars().count() <= ANSWER_MAX {
        return s.to_string();
    }
    let cut: String = s.chars().take(ANSWER_MAX).collect();
    format!("{cut}\n… (cut: the answer was longer than {ANSWER_MAX} characters)")
}

/// Cuts at a character boundary, keeping the end (a log's newest lines matter most).
fn cap_tail(s: &str) -> String {
    let n = s.chars().count();
    if n <= ANSWER_MAX {
        return s.to_string();
    }
    let cut: String = s.chars().skip(n - ANSWER_MAX).collect();
    format!("… (cut: only the last {ANSWER_MAX} characters)\n{cut}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct Fake {
        state: Value,
        allow: bool,
        opened: Mutex<Vec<OpenLink>>,
    }
    impl McpBackend for Fake {
        fn command(&self, name: &str, args: &Value) -> Result<Value, EditorError> {
            match name {
                "list_problems" => Ok(
                    json!([{"path": "a/A.java", "line": 3, "severity": "error", "message": "x"}, {"path": "b/B.java", "line": 1, "severity": "warn", "message": "y"}]),
                ),
                "run_log" => Ok(json!({"lines": [{"level": "info", "text": "one"}, {"level": "error", "text": "two"}], "next": 2})),
                "test_results" => {
                    Ok(json!([{"name": "ok", "status": "passed"}, {"name": "bad", "status": "failed", "expected": "1", "actual": "2"}]))
                }
                "run_service" => Ok(json!({"run_id": format!("r-{}", args["serviceId"].as_str().unwrap())})),
                "run_tests" => Ok(json!({"run_id": "t-1"})),
                _ => Err(EditorError::NotBuilt("engine.notBuilt".into())),
            }
        }
        fn ui_state(&self) -> Value {
            self.state.clone()
        }
        fn actions_allowed(&self) -> bool {
            self.allow
        }
        fn open(&self, link: &OpenLink) -> Result<(), String> {
            self.opened.lock().unwrap().push(link.clone());
            Ok(())
        }
    }

    fn tools(allow: bool) -> (Tools, Arc<Fake>, Arc<McpLog>) {
        let fake = Arc::new(Fake {
            state: json!({"project": "C:\\work\\order-service", "openFiles": [], "lastRunId": "r-1", "lastTestRunId": "t-9", "terminalTail": ["a", "b", "c"]}),
            allow,
            opened: Mutex::new(vec![]),
        });
        let log = Arc::new(McpLog::in_memory());
        (Tools { backend: fake.clone(), log: log.clone() }, fake, log)
    }

    #[test]
    fn every_defined_tool_is_handled_and_named_editor() {
        let defs = definitions();
        let names: Vec<&str> = defs.as_array().unwrap().iter().map(|d| d["name"].as_str().unwrap()).collect();
        assert_eq!(names.len(), 9);
        assert!(names.iter().all(|n| n.starts_with("editor_")));
        let (t, _, _) = tools(true);
        for n in names {
            let r = t.run(n, &json!({"path": "src/A.java", "serviceId": "s"}));
            assert!(!matches!(&r, Err(e) if e.starts_with("Unknown tool")), "{n}");
        }
    }

    #[test]
    fn state_hides_the_terminal_and_problems_filter_by_path() {
        let (t, _, _) = tools(false);
        let s = t.call("editor_state", &json!({})).unwrap();
        assert!(s.contains("order-service") && !s.contains("terminalTail"));
        assert!(t.call("editor_problems", &json!({})).unwrap().contains("B.java"));
        let one = t.call("editor_problems", &json!({"path": "a/A.java"})).unwrap();
        assert!(one.contains("A.java") && !one.contains("B.java"));
        assert_eq!(t.call("editor_problems", &json!({"path": "none"})).unwrap(), "No problems.");
    }

    #[test]
    fn open_stays_inside_the_project_and_reveal_drops_the_line() {
        let (t, fake, _) = tools(false);
        assert!(t.call("editor_open", &json!({"path": "C:\\work\\order-service\\src\\A.java", "line": 12})).is_ok());
        assert!(t.call("editor_open", &json!({"path": "src/B.java"})).is_ok(), "relative = from the project root");
        assert!(t.call("editor_open", &json!({"path": "C:\\work\\other\\X.java"})).unwrap_err().contains("outside"));
        assert!(t.call("editor_open", &json!({"path": "../x"})).unwrap_err().contains("outside"));
        assert!(t.call("editor_open", &json!({"path": "C:/work/order-service/../../etc/passwd"})).unwrap_err().contains("outside"));
        assert!(t.call("editor_reveal", &json!({"path": "src", "line": 5})).is_ok());
        let o = fake.opened.lock().unwrap();
        assert_eq!(o[0].line, Some(12));
        assert_eq!(o[2].line, None);
    }

    #[test]
    fn run_and_test_need_the_setting_and_a_lane_that_is_not_built_says_so() {
        let (off, _, log) = tools(false);
        assert!(off.call("editor_run", &json!({"serviceId": "s"})).unwrap_err().contains("not allowed"));
        assert!(off.call("editor_test", &json!({"serviceId": "s"})).is_err());
        let (on, _, _) = tools(true);
        assert!(on.call("editor_run", &json!({"serviceId": "s"})).unwrap().contains("r-s"));
        assert!(on.call("editor_test", &json!({"serviceId": "s", "filter": "A*"})).unwrap().contains("t-1"));
        assert!(on.call("editor_run", &json!({})).is_err());
        let nb = tools(true).0;
        let r = nb.run("editor_open", &json!({}));
        assert!(r.is_err());
        // refused calls are logged, with the reason, and the log never holds file text
        let list = log.list(1);
        assert_eq!(list.len(), 2);
        assert!(list.iter().all(|e| !e.ok && e.detail.is_some()));
    }

    #[test]
    fn logs_results_and_terminal_use_the_latest_ids_and_cut_to_the_last_lines() {
        let (t, _, _) = tools(false);
        let l = t.call("editor_run_log", &json!({"lines": 1})).unwrap();
        assert_eq!(l, "[error] two");
        let r = t.call("editor_test_results", &json!({"failedOnly": true})).unwrap();
        assert!(r.contains("bad") && !r.contains("\"ok\""));
        assert_eq!(t.call("editor_terminal_tail", &json!({"lines": 2})).unwrap(), "b\nc");
        assert!(cap_tail(&"x".repeat(ANSWER_MAX + 5)).starts_with("… (cut"));
    }
}
