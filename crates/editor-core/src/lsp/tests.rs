use super::*;
use std::io::{Read, Write};
use std::sync::mpsc;

struct ChanReader(mpsc::Receiver<Vec<u8>>, Vec<u8>);
impl Read for ChanReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        while self.1.is_empty() {
            match self.0.recv() {
                Ok(b) => self.1 = b,
                Err(_) => return Ok(0),
            }
        }
        let n = buf.len().min(self.1.len());
        buf[..n].copy_from_slice(&self.1[..n]);
        self.1.drain(..n);
        Ok(n)
    }
}
struct ChanWriter(mpsc::Sender<Vec<u8>>);
impl Write for ChanWriter {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let _ = self.0.send(b.to_vec());
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A fake language server in a thread: answers the requests the lane uses and publishes one warning per opened file.
/// `log` collects the method names it saw.
fn fake_client(log: Arc<Mutex<Vec<String>>>) -> Arc<Client> {
    let (c2s_tx, c2s_rx) = mpsc::channel();
    let (s2c_tx, s2c_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut r = std::io::BufReader::new(ChanReader(c2s_rx, vec![]));
        let mut w = ChanWriter(s2c_tx);
        while let Ok(Some(m)) = rpc::read_message(&mut r) {
            let method = m["method"].as_str().unwrap_or("").to_string();
            log.lock().unwrap().push(method.clone());
            let reply = |w: &mut ChanWriter, result: Value| {
                if m.get("id").is_some() {
                    let _ = rpc::write_message(w, &json!({"jsonrpc":"2.0","id":m["id"],"result":result}));
                }
            };
            match method.as_str() {
                "initialize" => reply(&mut w, json!({"capabilities": {}})),
                "textDocument/completion" => reply(
                    &mut w,
                    json!({"items":[{"label":"findById","kind":2,"detail":"Optional<Order>","documentation":"Finds one order."}]}),
                ),
                "textDocument/hover" => reply(&mut w, json!({"contents":{"kind":"markdown","value":"**Order**"}})),
                "textDocument/definition" => reply(
                    &mut w,
                    json!([{"uri":"file:///x/Order.java","range":{"start":{"line":9,"character":1},"end":{"line":9,"character":6}}}]),
                ),
                "textDocument/references" => reply(&mut w, json!([])),
                "textDocument/rename" => reply(
                    &mut w,
                    json!({"changes":{"file:///x/Order.java":[{"range":{"start":{"line":1,"character":0},"end":{"line":1,"character":3}},"newText":"New"}]}}),
                ),
                "textDocument/formatting" => {
                    reply(&mut w, json!([{"range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}},"newText":"  "}]))
                }
                "textDocument/didOpen" => {
                    let uri = m["params"]["textDocument"]["uri"].clone();
                    let _ = rpc::write_message(
                        &mut w,
                        &json!({"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{"uri":uri,"diagnostics":[{"severity":2,"message":"unused","range":{"start":{"line":0,"character":0},"end":{"line":0,"character":1}}}]}}),
                    );
                }
                "shutdown" => reply(&mut w, Value::Null),
                "exit" => break,
                _ => {}
            }
        }
    });
    let c = Client::new(ChanReader(s2c_rx, vec![]), ChanWriter(c2s_tx), None);
    handshake(&c, Path::new("/x"), None).unwrap();
    c
}

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("hana-editor-lsp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn lsp_with_fake(dir: &Path, log: Arc<Mutex<Vec<String>>>, starts: Arc<Mutex<u32>>) -> Lsp {
    let launcher: Launcher = Arc::new(move |helper, _| {
        *starts.lock().unwrap() += 1;
        if helper == "html" {
            return Err("engine.lsp.htmlMissing".into());
        }
        Ok(fake_client(log.clone()))
    });
    Lsp::new(dir.join("settings.json"), launcher)
}

#[test]
fn answers_come_back_in_contract_shapes_and_the_server_starts_once() {
    let d = temp_dir("a");
    let (log, starts) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(0)));
    let lsp = lsp_with_fake(&d, log.clone(), starts.clone());
    let f = d.join("Order.java");
    std::fs::write(&f, "class Order {}").unwrap();
    let p = f.to_string_lossy().to_string();

    let c = lsp.complete(&p, 0, 5).unwrap();
    assert_eq!((c[0].label.as_str(), c[0].kind.as_str(), c[0].doc.as_deref()), ("findById", "method", Some("Finds one order.")));
    assert_eq!(lsp.hover(&p, 0, 1).unwrap().unwrap().text, "**Order**");
    assert_eq!(lsp.definition(&p, 0, 1).unwrap()[0].line, 9);
    assert!(lsp.references(&p, 0, 1).unwrap().is_empty());
    assert_eq!(lsp.rename(&p, 0, 1, "New").unwrap().files[0].edits[0].new_text, "New");
    assert_eq!(lsp.format(&p).unwrap().files[0].path, p);
    assert_eq!(*starts.lock().unwrap(), 1, "one server for six questions");
    assert_eq!(log.lock().unwrap().iter().filter(|m| *m == "textDocument/didOpen").count(), 1, "file opened once");

    std::thread::sleep(Duration::from_millis(100));
    let pr = lsp.problems();
    assert_eq!((pr.len(), pr[0].severity.as_str(), pr[0].message.as_str()), (1, "warning", "unused"));
    assert_eq!(lsp.status().iter().find(|s| s.language == "java").unwrap().state, "ready");
    lsp.stop_all();
    assert_eq!(lsp.status().iter().find(|s| s.language == "java").unwrap().state, "off");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn unsaved_text_wins_over_the_disk_and_is_sent_as_a_change() {
    let d = temp_dir("b");
    let (log, starts) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(0)));
    let lsp = lsp_with_fake(&d, log.clone(), starts);
    let f = d.join("a.ts");
    std::fs::write(&f, "const a = 1").unwrap();
    let p = f.to_string_lossy().to_string();
    lsp.hover(&p, 0, 0).unwrap();
    handle(&lsp, None, "lsp_sync", &json!({"path": p, "text": "const a = 2"})).unwrap();
    lsp.hover(&p, 0, 0).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let seen = log.lock().unwrap().clone();
    assert_eq!(seen.iter().filter(|m| *m == "textDocument/didChange").count(), 1);
    lsp.stop_all();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_missing_program_is_a_state_not_a_crash_and_light_mode_skips_java() {
    let d = temp_dir("c");
    let (log, starts) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(0)));
    let lsp = lsp_with_fake(&d, log, starts.clone());
    let f = d.join("index.html");
    std::fs::write(&f, "<p>").unwrap();
    let err = lsp.complete(&f.to_string_lossy(), 0, 0).unwrap_err();
    assert_eq!(err, EditorError::LanguageHelper("engine.lsp.htmlMissing".into()));
    let st = lsp.status().into_iter().find(|s| s.language == "html").unwrap();
    assert_eq!((st.state.as_str(), st.detail.as_deref()), ("missing", Some("engine.lsp.htmlMissing")));

    crate::settings::save(&d.join("settings.json"), &Settings { language_helper_mode: "light".into(), ..Settings::default() }).unwrap();
    let j = d.join("A.java");
    std::fs::write(&j, "class A {}").unwrap();
    assert_eq!(lsp.hover(&j.to_string_lossy(), 0, 0).unwrap_err(), EditorError::LanguageHelper("engine.lsp.lightMode".into()));
    assert_eq!(*starts.lock().unwrap(), 1, "light mode never even tried to start Java");
    // a file with no helper
    assert_eq!(lsp.hover("/x/readme.md", 0, 0).unwrap_err(), EditorError::LanguageHelper("engine.lsp.noHelper".into()));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn idle_servers_stop_but_always_mode_keeps_them() {
    let d = temp_dir("d");
    let (log, starts) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(0)));
    let mut lsp = lsp_with_fake(&d, log, starts);
    lsp.idle_stop = Duration::from_millis(150);
    let f = d.join("a.css");
    std::fs::write(&f, "a{}").unwrap();
    let p = f.to_string_lossy().to_string();
    crate::settings::save(&d.join("settings.json"), &Settings { language_helper_mode: "always".into(), ..Settings::default() }).unwrap();
    lsp.hover(&p, 0, 0).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(lsp.status().iter().find(|s| s.language == "css").unwrap().state, "ready", "always keeps it");
    crate::settings::save(&d.join("settings.json"), &Settings::default()).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(lsp.status().iter().find(|s| s.language == "css").unwrap().state, "off", "on_open stops it when idle");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn every_l3_command_is_in_the_contract() {
    for c in command_names() {
        assert!(crate::contract::COMMANDS.contains(c), "{c}");
        assert_eq!(crate::contract::lane_of(c), Some("L3"), "{c}");
    }
}

/// A real server, only when one is installed (`typescript-language-server`): skipped silently otherwise.
#[test]
fn real_typescript_server_when_installed() {
    let d = temp_dir("e");
    if servers::command_for("typescript", &d).is_err() {
        return;
    }
    let lsp = Lsp::new(d.join("settings.json"), Lsp::real_launcher(d.clone()));
    let f = d.join("a.ts");
    std::fs::write(&f, "const order = { id: 1 };\norder.").unwrap();
    let items = lsp.complete(&f.to_string_lossy(), 1, 6).unwrap();
    assert!(items.iter().any(|i| i.label == "id"));
    lsp.stop_all();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn first_java_question_downloads_in_the_background_then_a_blocked_download_can_be_replaced_by_a_zip() {
    let d = temp_dir("j");
    let events: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
    let (log, starts) = (Arc::new(Mutex::new(vec![])), Arc::new(Mutex::new(0)));
    let launcher: Launcher = {
        let (log, starts) = (log.clone(), starts.clone());
        Arc::new(move |_, _| {
            *starts.lock().unwrap() += 1;
            Ok(fake_client(log.clone()))
        })
    };
    // a blocked network: nothing listens on port 1
    let lsp = Lsp::new(d.join("settings.json"), launcher).manage_java(d.clone(), "http://127.0.0.1:1/jdtls.tar.gz", java::JDTLS_SHA256);
    let sink = events.clone();
    lsp.set_event_sink(Arc::new(move |n, v| sink.lock().unwrap().push((n.into(), v))));
    let f = d.join("A.java");
    std::fs::write(&f, "class A {}").unwrap();
    let p = f.to_string_lossy().to_string();
    assert_eq!(lsp.hover(&p, 0, 0).unwrap_err(), EditorError::LanguageHelper("engine.lsp.downloading".into()));
    assert_eq!(*starts.lock().unwrap(), 0, "no server starts before the helper is installed");
    for _ in 0..50 {
        if lsp.status().iter().any(|s| s.language == "java" && s.state == "failed") {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let st = lsp.status().into_iter().find(|s| s.language == "java").unwrap();
    assert_eq!((st.state.as_str(), st.detail.as_deref()), ("failed", Some("engine.lsp.downloadFailed")));
    assert!(events.lock().unwrap().iter().any(|(n, v)| n == "lsp_state" && v["detail"] == "engine.lsp.downloading:0"));

    // the owner chooses a file: a wrong one is refused, a right one installs and Java starts
    let bad = d.join("bad.zip");
    std::fs::write(&bad, "x").unwrap();
    assert_eq!(
        handle(&lsp, None, "lsp_install", &json!({"language":"java","archive":bad.to_string_lossy(),"acceptDifferent":true})),
        Err(EditorError::LanguageHelper("engine.lsp.badArchive".into()))
    );
    let good = d.join("jdtls.zip");
    let mut w = zip::ZipWriter::new(std::fs::File::create(&good).unwrap());
    w.start_file("plugins/org.eclipse.equinox.launcher_1.jar", zip::write::SimpleFileOptions::default()).unwrap();
    w.write_all(b"jar").unwrap();
    w.finish().unwrap();
    // a file whose hash differs from the pinned one: warned first, installed when the owner insists
    assert_eq!(
        handle(&lsp, None, "lsp_install", &json!({"language":"java","archive":good.to_string_lossy()})),
        Err(EditorError::LanguageHelper("engine.lsp.hashDiffers".into()))
    );
    handle(&lsp, None, "lsp_install", &json!({"language":"java","archive":good.to_string_lossy(),"acceptDifferent":true})).unwrap();
    assert!(lsp.hover(&p, 0, 0).is_ok());
    assert_eq!(*starts.lock().unwrap(), 1);
    lsp.stop_all();
    let _ = std::fs::remove_dir_all(&d);
}

/// Real Eclipse JDT LS. Ignored by default: run with `HANA_JDTLS_DATA=<data folder holding jdtls/> HANA_JDTLS_PROJECT=<gradle project> HANA_JDTLS_FILE=<a .java file> cargo test -p editor-core real_jdtls -- --ignored`.
#[test]
#[ignore]
fn real_jdtls_gives_completion_in_a_gradle_project() {
    let data = PathBuf::from(std::env::var("HANA_JDTLS_DATA").expect("HANA_JDTLS_DATA"));
    let file = std::env::var("HANA_JDTLS_FILE").expect("HANA_JDTLS_FILE");
    let lsp = Lsp::new(data.join("settings.json"), Lsp::real_launcher(data.clone()));
    let t = std::time::Instant::now();
    // the first answers can be "slow" while jdtls imports the project: ask again until it answers (at most 3 minutes)
    // `HANA_JDTLS_LINE` / `HANA_JDTLS_COL` (0-based), `HANA_JDTLS_EXPECT` (a label that must be in the list), `HANA_JDTLS_WAIT` (seconds)
    let env_n = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or(d);
    let (line, col, wait) = (env_n("HANA_JDTLS_LINE", 3) as u32, env_n("HANA_JDTLS_COL", 10) as u32, env_n("HANA_JDTLS_WAIT", 180));
    let expect = std::env::var("HANA_JDTLS_EXPECT").ok();
    let items = loop {
        let got = lsp.complete(&file, line, col);
        match &got {
            Ok(i) if !i.is_empty() && expect.as_ref().is_none_or(|e| i.iter().any(|x| x.label.starts_with(e.as_str()))) => {
                break got.unwrap()
            }
            Err(e) if *e != EditorError::LanguageHelper("engine.lsp.slow".into()) => panic!("{e:?}"),
            _ => {}
        }
        if t.elapsed() > Duration::from_secs(wait) {
            let last: Vec<String> = got.map(|i| i.iter().take(8).map(|x| x.label.clone()).collect()).unwrap_or_default();
            panic!("jdtls never answered as expected; last items: {last:?}; problems: {:?}", lsp.problems());
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    eprintln!("jdtls first answer after {:?}, {} items, state {:?}", t.elapsed(), items.len(), lsp.status());
    assert!(!items.is_empty());
    lsp.stop_all();
}

#[test]
fn answers_use_project_relative_paths_and_leave_outside_paths_alone() {
    let v = json!([{"path":"/work/svc/src/A.java","line":1},{"files":[{"path":"/work/svc/b/B.java"},{"path":"/jdk/src/String.java"}]}]);
    let r = relativize(v, Path::new("/work/svc"));
    assert_eq!(r[0]["path"], "src/A.java");
    assert_eq!(r[1]["files"][0]["path"], "b/B.java");
    assert_eq!(r[1]["files"][1]["path"], "/jdk/src/String.java");
}

#[test]
fn core_commands_take_project_relative_paths_and_refuse_paths_outside_the_folder() {
    let d = temp_dir("core");
    let proj = d.join("proj");
    std::fs::create_dir_all(proj.join("src/main/resources")).unwrap();
    std::fs::create_dir_all(proj.join("build/resources/main/META-INF")).unwrap();
    std::fs::write(
        proj.join("build/resources/main/META-INF/spring-configuration-metadata.json"),
        r#"{"properties":[{"name":"acme.retry.max","type":"java.lang.Integer","description":"Retries."}]}"#,
    )
    .unwrap();
    std::fs::write(proj.join("build.gradle"), "").unwrap();
    std::fs::write(proj.join("src/main/resources/application.properties"), "acme.re").unwrap();
    let core = crate::handlers::Core::new(d.join("data"));
    core.handle("open_folder", &json!({"path": proj.to_string_lossy()})).unwrap();
    let items = core.handle("lsp_complete", &json!({"path": "src/main/resources/application.properties", "line": 0, "col": 7})).unwrap();
    assert_eq!(items[0]["label"], "acme.retry.max");
    let err = core.handle("lsp_hover", &json!({"path": "../../etc/passwd", "line": 0, "col": 0})).unwrap_err();
    assert!(matches!(err, EditorError::NotFound(_)), "{err:?}");
    let _ = std::fs::remove_dir_all(&d);
}
