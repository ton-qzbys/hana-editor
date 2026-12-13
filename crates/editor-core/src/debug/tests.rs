//! The session manager against a fake adapter that speaks DAP over a loopback socket.
use super::dap::Incoming;
use super::*;
use crate::lsp::rpc::{read_message, write_message};
use std::io::BufReader;
use std::net::TcpListener;

type Log = Arc<Mutex<Vec<(usize, String, Value)>>>;

struct Fake {
    port: u16,
    log: Log,
}

impl Fake {
    fn commands(&self) -> Vec<String> {
        self.log.lock().unwrap().iter().map(|(_, c, _)| c.clone()).collect()
    }
    fn find(&self, command: &str) -> Vec<(usize, Value)> {
        self.log.lock().unwrap().iter().filter(|(_, c, _)| c == command).map(|(i, _, a)| (*i, a.clone())).collect()
    }
}

/// `root`: the project folder (frame paths are made from it). `child`: the first connection asks for a second one
/// (`startDebugging`, like js-debug) and only that second connection stops at the breakpoint.
fn fake_adapter(root: PathBuf, child: bool) -> Fake {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let log: Log = Arc::default();
    let l2 = log.clone();
    std::thread::spawn(move || {
        for (idx, conn) in listener.incoming().enumerate() {
            let Ok(conn) = conn else { break };
            let (log, root) = (l2.clone(), root.clone());
            std::thread::spawn(move || serve(conn, idx, child, root, log));
        }
    });
    Fake { port, log }
}

fn serve(conn: TcpStream, idx: usize, child: bool, root: PathBuf, log: Log) {
    let mut r = BufReader::new(conn.try_clone().unwrap());
    let mut w = conn;
    let mut seq = 100;
    let mut next = || {
        seq += 1;
        seq
    };
    let mut pending_launch: Option<(i64, String)> = None;
    let mut has_bp = false;
    let stops_here = !child || idx > 0;
    let src = root.join("src/main/java/OrderService.java").to_string_lossy().to_string();
    while let Ok(Some(m)) = read_message(&mut r) {
        let cmd = m["command"].as_str().unwrap_or("").to_string();
        let args = m["arguments"].clone();
        let rs = m["seq"].as_i64().unwrap_or(0);
        log.lock().unwrap().push((idx, cmd.clone(), args.clone()));
        let ok = |w: &mut TcpStream, body: Value, n: i64| {
            write_message(w, &json!({"seq": n, "type": "response", "request_seq": rs, "success": true, "command": cmd, "body": body}))
                .unwrap()
        };
        let event = |w: &mut TcpStream, name: &str, body: Value, n: i64| {
            write_message(w, &json!({"seq": n, "type": "event", "event": name, "body": body})).unwrap()
        };
        match cmd.as_str() {
            "initialize" => {
                ok(
                    &mut w,
                    json!({"supportsConfigurationDoneRequest": true, "supportsConditionalBreakpoints": true, "supportsLogPoints": true}),
                    next(),
                );
                event(&mut w, "initialized", json!({}), next());
            }
            "launch" | "attach" => pending_launch = Some((rs, cmd.clone())),
            "setBreakpoints" => {
                let bps = args["breakpoints"].as_array().cloned().unwrap_or_default();
                has_bp |= !bps.is_empty();
                let answers: Vec<Value> = bps.iter().map(|b| json!({"verified": b["line"] != 99, "line": b["line"], "message": if b["line"] == 99 { json!("no code here") } else { Value::Null }})).collect();
                ok(&mut w, json!({"breakpoints": answers}), next());
            }
            "setExceptionBreakpoints" => ok(&mut w, json!({}), next()),
            "configurationDone" => {
                ok(&mut w, json!({}), next());
                if let Some((lrs, lcmd)) = pending_launch.take() {
                    write_message(
                        &mut w,
                        &json!({"seq": next(), "type": "response", "request_seq": lrs, "success": true, "command": lcmd, "body": {}}),
                    )
                    .unwrap();
                }
                if child && idx == 0 {
                    write_message(&mut w, &json!({"seq": next(), "type": "request", "command": "startDebugging", "arguments": {"request": "attach", "configuration": {"type": "pwa-node", "name": "child"}}})).unwrap();
                } else if stops_here && has_bp {
                    event(&mut w, "output", json!({"category": "stdout", "output": "hello\n"}), next());
                    event(&mut w, "stopped", json!({"reason": "breakpoint", "threadId": 1, "allThreadsStopped": true}), next());
                }
            }
            "threads" => ok(&mut w, json!({"threads": [{"id": 1, "name": "main"}]}), next()),
            "stackTrace" => ok(
                &mut w,
                json!({"stackFrames": [
                    {"id": 1000, "name": "OrderService.create", "source": {"path": src}, "line": 22, "column": 9},
                    {"id": 1001, "name": "DispatcherServlet.doDispatch", "source": {"path": "/jdk/DispatcherServlet.java"}, "line": 5, "column": 1},
                    {"id": 1002, "name": "Thread.run", "line": 0, "column": 0}
                ]}),
                next(),
            ),
            "scopes" => {
                let f = args["frameId"].as_i64().unwrap_or(0);
                ok(
                    &mut w,
                    json!({"scopes": [{"name": if f == 1000 { "Locals" } else { "Frame 2" }, "variablesReference": 10 + f, "expensive": false}, {"name": "Static", "variablesReference": 50, "expensive": true}]}),
                    next(),
                );
            }
            "variables" => {
                let r = args["variablesReference"].as_i64().unwrap_or(0);
                if r == 11 {
                    ok(
                        &mut w,
                        json!({"variables": [{"name": "customerId", "value": "1042", "type": "long", "variablesReference": 0}]}),
                        next(),
                    );
                } else {
                    ok(
                        &mut w,
                        json!({"variables": [
                            {"name": "request", "value": "CreateOrderRequest@41", "type": "CreateOrderRequest", "variablesReference": 11},
                            {"name": "n", "value": "2", "type": "int", "variablesReference": 0}
                        ]}),
                        next(),
                    );
                }
            }
            "evaluate" => {
                if args["expression"] == "bad(" {
                    write_message(&mut w, &json!({"seq": next(), "type": "response", "request_seq": rs, "success": false, "command": cmd, "message": "x", "body": {"error": {"format": "cannot find symbol bad"}}})).unwrap();
                } else {
                    ok(&mut w, json!({"result": "42", "type": "int", "variablesReference": 0}), next());
                }
            }
            "next" | "stepIn" | "stepOut" => {
                ok(&mut w, json!({}), next());
                event(&mut w, "stopped", json!({"reason": "step", "threadId": 1}), next());
            }
            "continue" => {
                ok(&mut w, json!({"allThreadsContinued": true}), next());
                event(&mut w, "exited", json!({"exitCode": 0}), next());
                event(&mut w, "terminated", json!({}), next());
            }
            "disconnect" => {
                ok(&mut w, json!({}), next());
                break;
            }
            _ => ok(&mut w, json!({}), next()),
        }
    }
}

struct FakeBackend {
    port: u16,
    child: bool,
    ended: Arc<AtomicBool>,
}

impl Backend for FakeBackend {
    fn open(&self, ctx: &OpenCtx, req: &DebugStartRequest) -> Result<Opened, EditorError> {
        if req.service_id.as_deref() == Some("boom") {
            return Err(EditorError::Internal("engine.debug.programEnded:1".into()));
        }
        (ctx.progress)(Some("engine.debug.building".into()));
        let transport = Transport::tcp(self.port, Duration::from_secs(5), &ctx.cancel).map_err(EditorError::Internal)?;
        let ended = self.ended.clone();
        Ok(Opened {
            transport,
            adapter_id: "java".into(),
            request: "attach",
            args: json!({"hostName": "127.0.0.1", "port": 5005}),
            name: "order-service".into(),
            run_id: Some("run-7".into()),
            child_port: self.child.then_some(self.port),
            on_end: Some(Box::new(move || ended.store(true, Ordering::SeqCst))),
        })
    }
}

struct Rig {
    dbg: Debug,
    events: Arc<Mutex<Vec<(String, Value)>>>,
    fake: Fake,
    ended: Arc<AtomicBool>,
    root: tempfile::TempDir,
    _data: tempfile::TempDir,
}

fn rig(child: bool) -> Rig {
    let root = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let fake = fake_adapter(root.path().to_path_buf(), child);
    let ended = Arc::new(AtomicBool::new(false));
    let dbg = Debug::new(data.path().to_path_buf(), Arc::new(FakeBackend { port: fake.port, child, ended: ended.clone() }));
    let events: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
    let ev = events.clone();
    dbg.set_event_sink(Arc::new(move |n, p| ev.lock().unwrap().push((n.to_string(), p))));
    dbg.set_root(Some(root.path().to_path_buf()));
    Rig { dbg, events, fake, ended, root, _data: data }
}

fn until(what: &str, f: impl Fn() -> bool) {
    let t0 = Instant::now();
    while !f() {
        assert!(t0.elapsed() < Duration::from_secs(15), "timed out waiting for: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn svc() -> DebugStartRequest {
    DebugStartRequest { kind: "service".into(), service_id: Some("order-service".into()), ..Default::default() }
}

fn bp(line: u32) -> DebugBreakpoint {
    DebugBreakpoint { line, condition: None, log_message: None, verified: true, message: None }
}

#[test]
fn paths_and_frames() {
    let root = Path::new("/work/proj");
    assert_eq!(to_rel(root, "/work/proj/src/A.java").as_deref(), Some("src/A.java"));
    assert_eq!(to_rel(root, "/work/project2/A.java"), None);
    assert_eq!(to_rel(Path::new("C:\\work\\proj"), "C:\\work\\proj\\src\\A.java").as_deref(), Some("src/A.java"));
    assert!(to_abs(root, "src/A.java").ends_with("src/A.java") || to_abs(root, "src/A.java").ends_with("src\\A.java"));
    let body = json!({"stackFrames": [
        {"id": 1, "name": "a", "source": {"path": "/work/proj/src/A.java"}, "line": 3, "column": 1},
        {"id": 2, "name": "b", "source": {"path": "/lib/B.java"}, "line": 9, "column": 1},
        {"id": 3, "name": "c", "line": 0, "column": 0}
    ]});
    let f = frames_of(root, &body);
    assert_eq!((f[0].path.as_deref(), f[0].hidden), (Some("src/A.java"), false));
    assert_eq!((f[1].path.as_deref(), f[1].hidden), (Some("/lib/B.java"), true));
    assert_eq!((f[2].path.clone(), f[2].hidden), (None, true));
}

#[test]
fn a_breakpoint_is_hit_variables_and_stepping_work_and_the_session_ends() {
    let r = rig(false);
    r.dbg
        .set_breakpoints("src/main/java/OrderService.java", vec![DebugBreakpoint { condition: Some("n > 1".into()), ..bp(22) }, bp(30)])
        .unwrap();
    let st = r.dbg.start(svc()).unwrap();
    assert_eq!(st.status, "starting");
    assert!(r.dbg.start(svc()).is_err(), "a second session is refused");
    until("paused", || r.dbg.state().status == "paused");
    let st = r.dbg.state();
    assert_eq!(st.reason.as_deref(), Some("breakpoint"));
    assert_eq!(st.name, "order-service");
    assert_eq!(st.run_id.as_deref(), Some("run-7"));
    assert_eq!(st.frames.len(), 3);
    assert_eq!(
        (st.frames[0].path.as_deref(), st.frames[0].line, st.frames[0].hidden),
        (Some("src/main/java/OrderService.java"), 22, false)
    );
    assert!(st.frames[1].hidden && st.frames[2].hidden);
    assert_eq!(st.frame_id, Some(1000));
    assert_eq!(st.scopes[0].name, "Locals");
    // the breakpoints went to the adapter with the absolute path and the condition, before the program was told to go on
    let sent = r.fake.find("setBreakpoints");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].1["breakpoints"][0]["condition"], "n > 1");
    assert!(sent[0].1["source"]["path"].as_str().unwrap().ends_with("OrderService.java"));
    let cmds = r.fake.commands();
    let pos = |c: &str| cmds.iter().position(|x| x == c).unwrap();
    assert!(pos("initialize") < pos("setBreakpoints") && pos("setBreakpoints") < pos("configurationDone"));
    assert!(cmds.contains(&"attach".to_string()));
    // variables, children, frames, evaluate
    let vars = r.dbg.variables(st.scopes[0].reference).unwrap();
    assert_eq!((vars[0].name.as_str(), vars[0].reference, vars[1].value.as_str()), ("request", 11, "2"));
    assert_eq!(r.dbg.variables(11).unwrap()[0].name, "customerId");
    let st2 = r.dbg.select_frame(1001).unwrap();
    assert_eq!((st2.frame_id, st2.scopes[0].name.as_str()), (Some(1001), "Frame 2"));
    r.dbg.select_frame(1000).unwrap();
    let ok = r.dbg.evaluate("n + 40", "watch").unwrap();
    assert_eq!((ok.value.as_str(), ok.error.clone()), ("42", None));
    assert_eq!(r.fake.find("evaluate")[0].1["frameId"], 1000);
    assert_eq!(r.dbg.evaluate("bad(", "repl").unwrap().error.as_deref(), Some("cannot find symbol bad"));
    // output reached the console channel
    assert!(r.events.lock().unwrap().iter().any(|(n, p)| n == "debug_output" && p["text"] == "hello" && p["category"] == "stdout"));
    // step, then continue to the end
    r.dbg.control("continue").unwrap();
    until("ended", || r.dbg.state().status == "ended");
    assert_eq!(r.dbg.state().exit_code, Some(0));
    assert!(r.ended.load(Ordering::SeqCst), "the program is stopped when the session ends");
    assert!(r.dbg.control("continue").is_err());
    // a new session can start after the old one ended
    assert!(r.dbg.start(svc()).is_ok());
}

#[test]
fn stepping_and_refusals() {
    let r = rig(false);
    r.dbg.set_breakpoints("src/main/java/OrderService.java", vec![bp(22)]).unwrap();
    assert!(r.dbg.control("next").is_err(), "no session yet");
    r.dbg.start(svc()).unwrap();
    until("paused", || r.dbg.state().status == "paused");
    for (action, command) in [("next", "next"), ("step_in", "stepIn"), ("step_out", "stepOut")] {
        let n = r.fake.find(command).len();
        r.dbg.control(action).unwrap();
        until(action, || r.dbg.state().status == "paused" && r.fake.find(command).len() == n + 1);
        assert_eq!(r.dbg.state().reason.as_deref(), Some("step"));
        assert_eq!(r.fake.find(command).last().unwrap().1["threadId"], 1);
    }
    assert!(r.dbg.control("jump").is_err());
    r.dbg.control("stop").unwrap();
    until("ended", || r.dbg.state().status == "ended");
    assert!(r.fake.commands().contains(&"disconnect".to_string()));
    assert!(r.ended.load(Ordering::SeqCst));
}

#[test]
fn breakpoints_set_while_running_reach_the_adapter_and_say_which_could_not_be_placed() {
    let r = rig(false);
    r.dbg.start(svc()).unwrap();
    until("running", || r.dbg.state().status == "running");
    let out = r.dbg.set_breakpoints("src/main/java/OrderService.java", vec![bp(5), bp(99)]).unwrap();
    assert!(out[0].verified && !out[1].verified);
    assert_eq!(out[1].message.as_deref(), Some("no code here"));
    assert_eq!(r.fake.find("setBreakpoints").len(), 1); // none at the start (no file had breakpoints), then this one
    r.dbg.control("stop").unwrap();
    until("ended", || r.dbg.state().status == "ended");
}

#[test]
fn breakpoints_are_kept_per_folder_on_disk() {
    let r = rig(false);
    r.dbg.set_breakpoints("a.java", vec![bp(3), bp(3), DebugBreakpoint { log_message: Some("  ".into()), ..bp(1) }]).unwrap();
    let list = r.dbg.breakpoints();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].breakpoints.iter().map(|b| b.line).collect::<Vec<_>>(), vec![1, 3]);
    assert!(list[0].breakpoints[0].log_message.is_none(), "an empty logpoint text is no logpoint");
    // another Debug on the same data folder and folder sees them
    let again = Debug::new(r._data.path().to_path_buf(), Arc::new(FakeBackend { port: 1, child: false, ended: Arc::default() }));
    again.set_root(Some(r.root.path().to_path_buf()));
    assert_eq!(again.breakpoints().len(), 1);
    again.set_breakpoints("a.java", vec![]).unwrap();
    assert!(again.breakpoints().is_empty());
}

#[test]
fn a_failed_start_says_why_and_ends() {
    let r = rig(false);
    r.dbg.start(DebugStartRequest { kind: "service".into(), service_id: Some("boom".into()), ..Default::default() }).unwrap();
    until("ended", || r.dbg.state().status == "ended");
    assert_eq!(r.dbg.state().detail.as_deref(), Some("engine.debug.programEnded:1"));
    assert!(r.dbg.start(DebugStartRequest { kind: "weird".into(), ..Default::default() }).is_err());
}

#[test]
fn a_session_with_no_folder_open_says_so() {
    let data = tempfile::tempdir().unwrap();
    let d = Debug::new(data.path().to_path_buf(), Arc::new(FakeBackend { port: 1, child: false, ended: Arc::default() }));
    assert_eq!(d.start(svc()), Err(EditorError::NotFound("engine.noProject".into())));
    assert_eq!(d.state().status, "off");
}

#[test]
fn an_adapter_that_asks_for_a_second_connection_gets_it_and_the_second_one_is_driven() {
    let r = rig(true);
    r.dbg.set_breakpoints("src/main/java/OrderService.java", vec![bp(22)]).unwrap();
    r.dbg.start(svc()).unwrap();
    until("paused in the child", || r.dbg.state().status == "paused");
    // the second connection did the stopping, so it gets the follow-up questions
    assert!(!r.fake.find("stackTrace").is_empty() && r.fake.find("stackTrace").iter().all(|(i, _)| *i == 1));
    assert_eq!(r.fake.find("attach").iter().map(|(i, _)| *i).collect::<Vec<_>>(), vec![0, 1]);
    assert_eq!(r.fake.find("attach")[1].1["name"], "child");
    r.dbg.control("next").unwrap();
    until("stepped", || r.fake.find("next").len() == 1);
    assert_eq!(r.fake.find("next")[0].0, 1);
    r.dbg.control("stop").unwrap();
    until("ended", || r.dbg.state().status == "ended");
    until("both disconnected", || r.fake.find("disconnect").len() == 2);
}

#[test]
fn the_state_travels_as_events() {
    let r = rig(false);
    r.dbg.set_breakpoints("src/main/java/OrderService.java", vec![bp(22)]).unwrap();
    r.dbg.start(svc()).unwrap();
    until("paused", || r.dbg.state().status == "paused");
    let ev = r.events.lock().unwrap();
    let states: Vec<&str> = ev.iter().filter(|(n, _)| n == "debug_state").map(|(_, p)| p["status"].as_str().unwrap()).collect();
    assert_eq!(states.first(), Some(&"starting"));
    assert!(states.contains(&"running") && states.last() == Some(&"paused"));
    let paused = ev.iter().rev().find(|(n, p)| n == "debug_state" && p["status"] == "paused").unwrap();
    assert_eq!(paused.1["frames"][0]["path"], "src/main/java/OrderService.java");
    drop(ev);
    // the unused import keeps the `Incoming` type in the API of this module's tests
    let _ = Incoming::Closed;
}
