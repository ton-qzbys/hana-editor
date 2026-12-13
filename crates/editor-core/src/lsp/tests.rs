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
                "textDocument/implementation" => reply(
                    &mut w,
                    json!([{"targetUri":"file:///x/OrderImpl.java","targetSelectionRange":{"start":{"line":3,"character":13},"end":{"line":3,"character":22}}}]),
                ),
                "textDocument/documentSymbol" => reply(
                    &mut w,
                    json!([{"name":"Order","kind":5,"range":{"start":{"line":1,"character":0},"end":{"line":9,"character":1}},"selectionRange":{"start":{"line":1,"character":13},"end":{"line":1,"character":18}},
                      "children":[{"name":"total","kind":6,"detail":"()","range":{"start":{"line":3,"character":2},"end":{"line":5,"character":3}},"selectionRange":{"start":{"line":4,"character":9},"end":{"line":4,"character":14}}}]}]),
                ),
                "textDocument/codeAction" => reply(
                    &mut w,
                    json!([{"title":"Import java.util.List","kind":"quickfix","isPreferred":true,"edit":{"changes":{"file:///x/Order.java":[{"range":{"start":{"line":0,"character":0},"end":{"line":0,"character":0}},"newText":"import java.util.List;\n"}]}}},{"title":"Run server command","command":{"command":"x"}}]),
                ),
                "textDocument/prepareCallHierarchy" => reply(
                    &mut w,
                    json!([{"name":"total","kind":6,"uri":"file:///x/Order.java","range":{"start":{"line":4,"character":0},"end":{"line":4,"character":1}},"selectionRange":{"start":{"line":4,"character":9},"end":{"line":4,"character":14}}}]),
                ),
                "callHierarchy/incomingCalls" => reply(
                    &mut w,
                    json!([{"from":{"name":"create","kind":6,"detail":"OrderService","uri":"file:///x/OrderService.java","range":{"start":{"line":0,"character":0},"end":{"line":1,"character":0}},"selectionRange":{"start":{"line":7,"character":9},"end":{"line":7,"character":15}}},"fromRanges":[]}]),
                ),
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
    assert_eq!(lsp.implementation(&p, 0, 1).unwrap()[0], Location { path: "/x/OrderImpl.java".into(), line: 3, col: 13 });
    let syms = lsp.symbols(&p).unwrap();
    assert_eq!(
        (syms.len(), syms[0].kind.as_str(), syms[1].depth, syms[1].kind.as_str(), syms[1].start_line, syms[1].line),
        (2, "class", 1, "method", 3, 4)
    );
    let acts = lsp.code_actions(&p, 0, 0, 0, 3, "").unwrap();
    assert_eq!(acts.len(), 1, "an action without an edit is left out");
    assert!(acts[0].preferred && acts[0].edits.files[0].edits[0].new_text.starts_with("import "));
    let calls = lsp.hierarchy(&p, 4, 10, "incoming").unwrap();
    assert_eq!((calls[0].name.as_str(), calls[0].path.as_str(), calls[0].line), ("create", "/x/OrderService.java", 7));
    assert!(lsp.hierarchy(&p, 4, 10, "sideways").is_err());
    assert_eq!(*starts.lock().unwrap(), 1, "one server for every question");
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
/// Real web helpers on a FRESH data folder: the first question downloads the private Node and the pinned packages (through the proxy
/// of the environment), then TypeScript, HTML and CSS answer. Nothing from the PC's PATH is used (run it with Node hidden from PATH).
/// `HANA_WEB_DATA=<empty folder> cargo test -p editor-core real_web_helpers -- --ignored --nocapture`; `HANA_WEB_ARCHIVES=<node archive>,<bundle>` installs by file.
#[test]
#[ignore]
fn real_web_helpers_work_on_a_fresh_data_folder() {
    let data = PathBuf::from(std::env::var("HANA_WEB_DATA").expect("HANA_WEB_DATA"));
    let _ = std::fs::create_dir_all(&data);
    let proj = data.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join("package.json"), "{}").unwrap();
    std::fs::write(proj.join("a.ts"), "const order = { id: 1, name: 'x' };\norder.").unwrap();
    std::fs::write(proj.join("index.html"), "<!doctype html>\n<html>\n<body>\n<di").unwrap();
    std::fs::write(proj.join("s.css"), "a {\n  col").unwrap();
    let lsp = Lsp::new(data.join("settings.json"), Lsp::real_launcher(data.clone())).manage_java(
        data.clone(),
        java::JDTLS_URL,
        java::JDTLS_SHA256,
    );
    if let Ok(list) = std::env::var("HANA_WEB_ARCHIVES") {
        for a in list.split(',') {
            lsp.install_web_from(a, true).unwrap();
        }
    }
    let t0 = std::time::Instant::now();
    let ask = |file: &str, line: u32, col: u32, expect: &str| {
        let t = std::time::Instant::now();
        let f = proj.join(file).to_string_lossy().to_string();
        loop {
            match lsp.complete(&f, line, col) {
                Ok(items) if items.iter().any(|i| i.label.starts_with(expect)) => {
                    eprintln!(
                        "web {file}: first answer after {:?} (total {:?}), {} items, e.g. {:?}",
                        t.elapsed(),
                        t0.elapsed(),
                        items.len(),
                        items.iter().take(3).map(|i| i.label.clone()).collect::<Vec<_>>()
                    );
                    return;
                }
                Err(e)
                    if e != EditorError::LanguageHelper("engine.lsp.downloading".into())
                        && e != EditorError::LanguageHelper("engine.lsp.slow".into()) =>
                {
                    panic!("{file}: {e:?}")
                }
                _ => {}
            }
            assert!(t.elapsed() < Duration::from_secs(400), "{file}: never answered; {:?}", lsp.status());
            std::thread::sleep(Duration::from_millis(500));
        }
    };
    ask("a.ts", 1, 6, "id");
    ask("index.html", 3, 3, "div");
    ask("s.css", 1, 5, "color");
    let st: Vec<String> = lsp.status().iter().map(|s| format!("{} {} {:?} MB", s.language, s.state, s.ram_mb.map(|m| m.round()))).collect();
    eprintln!("web states: {st:?}");
    lsp.stop_all();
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
    let lsp = Lsp::new(d.join("settings.json"), launcher)
        .manage_java(d.clone(), "http://127.0.0.1:1/jdtls.tar.gz", java::JDTLS_SHA256)
        .with_runtime("http://127.0.0.1:1/runtime.zip", &"0".repeat(64));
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
    assert_eq!(
        (st.state.as_str(), st.detail.as_deref()),
        ("failed", Some("engine.lsp.downloadFailed:127.0.0.1")),
        "the failed host is named"
    );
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
    // the helper alone is not enough: the private Java runtime is still missing (its download is blocked too)
    assert_eq!(lsp.hover(&p, 0, 0).unwrap_err(), EditorError::LanguageHelper("engine.lsp.downloading".into()));
    for _ in 0..50 {
        if lsp.status().iter().any(|s| s.language == "java" && s.state == "failed") {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // the second archive is the runtime: the kind is read from inside the file
    let jre = d.join("jre.zip");
    let mut w = zip::ZipWriter::new(std::fs::File::create(&jre).unwrap());
    w.start_file("jdk-25-jre/bin/java.exe", zip::write::SimpleFileOptions::default()).unwrap();
    w.write_all(b"x").unwrap();
    w.start_file("jdk-25-jre/bin/java", zip::write::SimpleFileOptions::default()).unwrap();
    w.write_all(b"x").unwrap();
    w.finish().unwrap();
    handle(&lsp, None, "lsp_install", &json!({"language":"java","archive":jre.to_string_lossy(),"acceptDifferent":true})).unwrap();
    assert!(java::installed(&d));
    assert!(lsp.hover(&p, 0, 0).is_ok());
    assert_eq!(*starts.lock().unwrap(), 1);
    lsp.stop_all();
    let _ = std::fs::remove_dir_all(&d);
}

/// A tiny HTTP server for two files by path.
fn serve_files(files: Vec<(&'static str, Vec<u8>)>) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for _ in 0..files.len() {
            let Ok((mut s, _)) = l.accept() else { return };
            let mut b = [0u8; 2048];
            let n = s.read(&mut b).unwrap_or(0);
            let req = String::from_utf8_lossy(&b[..n]).to_string();
            let body = files.iter().find(|(p, _)| req.contains(p)).map(|(_, d)| d.clone()).unwrap_or_default();
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = s.write_all(&body);
        }
    });
    format!("http://127.0.0.1:{port}")
}

fn tar_gz_with(entries: &[(&str, u32)]) -> Vec<u8> {
    let mut out = vec![];
    {
        let gz = flate2::write::GzEncoder::new(&mut out, flate2::Compression::fast());
        let mut b = tar::Builder::new(gz);
        for (name, mode) in entries {
            let mut h = tar::Header::new_gnu();
            h.set_size(3);
            h.set_mode(*mode);
            h.set_cksum();
            b.append_data(&mut h, name, &b"jar"[..]).unwrap();
        }
        b.finish().unwrap();
    }
    out
}

#[test]
fn the_helper_archives_come_from_our_mirror_first_and_the_original_source_is_the_fallback() {
    let d = temp_dir("mirror");
    let jdtls = tar_gz_with(&[("plugins/org.eclipse.equinox.launcher_1.jar", 0o644)]);
    let jre = tar_gz_with(&[("jdk-25-jre/bin/java", 0o755), ("jdk-25-jre/bin/java.exe", 0o755)]);
    let (js, rs) = (java::sha256_bytes(&jdtls), java::sha256_bytes(&jre));
    // the mirror (flat `helpers-<file>` names) has the jdtls file but a WRONG runtime; the origin of the runtime is the fallback
    let mirror = serve_files(vec![("/helpers-jdtls.tar.gz", jdtls), ("/helpers-jre.tar.gz", b"replaced".to_vec())]);
    let origin = serve_files(vec![("/jre.tar.gz", jre)]);
    let lsp = Lsp::new(d.join("settings.json"), Arc::new(|_, _| Ok(fake_client(Arc::default()))))
        .manage_java(d.clone(), "http://127.0.0.1:1/jdtls.tar.gz", &js)
        .with_runtime(&format!("{origin}/jre.tar.gz"), &rs)
        .with_mirror(Some(&format!("{mirror}/")));
    let f = d.join("A.java");
    std::fs::write(&f, "class A {}").unwrap();
    let p = f.to_string_lossy().to_string();
    assert_eq!(lsp.hover(&p, 0, 0).unwrap_err(), EditorError::LanguageHelper("engine.lsp.downloading".into()));
    for _ in 0..100 {
        if java::installed(&d) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        java::installed(&d),
        "jdtls came from the mirror (its own address is dead), the runtime from the origin after the mirror's wrong file"
    );
    lsp.stop_all();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_first_java_question_downloads_the_helper_and_the_private_runtime_with_one_progress() {
    let d = temp_dir("both");
    let jdtls = tar_gz_with(&[("plugins/org.eclipse.equinox.launcher_1.jar", 0o644)]);
    let jre = tar_gz_with(&[("jdk-25-jre/bin/java", 0o755), ("jdk-25-jre/bin/java.exe", 0o755)]);
    let (js, rs) = (java::sha256_bytes(&jdtls), java::sha256_bytes(&jre));
    let base = serve_files(vec![("/jdtls.tar.gz", jdtls), ("/jre.tar.gz", jre)]);
    let events: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
    let starts = Arc::new(Mutex::new(0));
    let s2 = starts.clone();
    let launcher: Launcher = Arc::new(move |_, _| {
        *s2.lock().unwrap() += 1;
        Ok(fake_client(Arc::default()))
    });
    let lsp = Lsp::new(d.join("settings.json"), launcher)
        .manage_java(d.clone(), &format!("{base}/jdtls.tar.gz"), &js)
        .with_runtime(&format!("{base}/jre.tar.gz"), &rs);
    let sink = events.clone();
    lsp.set_event_sink(Arc::new(move |n, v| sink.lock().unwrap().push((n.into(), v))));
    let f = d.join("A.java");
    std::fs::write(&f, "class A {}").unwrap();
    let p = f.to_string_lossy().to_string();
    assert_eq!(lsp.hover(&p, 0, 0).unwrap_err(), EditorError::LanguageHelper("engine.lsp.downloading".into()));
    for _ in 0..100 {
        if java::installed(&d) && !lsp.status().iter().any(|s| s.language == "java" && s.state == "starting") {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(java::installed(&d), "both parts are unpacked and the helper is marked as the pinned version");
    assert!(java::runtime_java(&d).is_some());
    assert!(lsp.hover(&p, 0, 0).is_ok());
    assert_eq!(*starts.lock().unwrap(), 1);
    lsp.stop_all();
    let _ = std::fs::remove_dir_all(&d);
}

/// Real Eclipse JDT LS with the real downloads (the helper from download.eclipse.org and the private Java 25 runtime from the Adoptium
/// GitHub release) into `HANA_JDTLS_DATA` (an empty folder is fine, the first question downloads both). Ignored by default:
/// `HANA_JDTLS_DATA=<folder> HANA_JDTLS_FILE=<a .java file> [HANA_JDTLS_ROOT=<project folder> HANA_JDTLS_PROJECT_JAVA=<a JDK home>] cargo test -p editor-core real_jdtls -- --ignored --nocapture`.
/// `HANA_JDTLS_PROJECT_JAVA` plays the L4 chip (saved in `java-projects.json` for `HANA_JDTLS_ROOT`).
#[test]
#[ignore]
fn real_jdtls_gives_completion_in_a_gradle_project() {
    let data = PathBuf::from(std::env::var("HANA_JDTLS_DATA").expect("HANA_JDTLS_DATA"));
    let file = std::env::var("HANA_JDTLS_FILE").expect("HANA_JDTLS_FILE");
    let _ = std::fs::create_dir_all(&data);
    if let (Ok(root), Ok(home)) = (std::env::var("HANA_JDTLS_ROOT"), std::env::var("HANA_JDTLS_PROJECT_JAVA")) {
        std::fs::write(data.join("java-projects.json"), json!({ root: home }).to_string()).unwrap();
    }
    let lsp = Lsp::new(data.join("settings.json"), Lsp::real_launcher(data.clone())).manage_java(
        data.clone(),
        java::JDTLS_URL,
        java::JDTLS_SHA256,
    );
    // behind a proxy the app's own download cannot run (the cloud): `HANA_JDTLS_ARCHIVES=<helper archive>,<runtime archive>` installs both
    // through "choose a zip" with the pinned hash rules (a wrong file would answer hashDiffers here)
    if let Ok(list) = std::env::var("HANA_JDTLS_ARCHIVES") {
        for a in list.split(',') {
            lsp.install_java_from(a, false).unwrap();
        }
    }
    let t = std::time::Instant::now();
    let mut downloaded = None;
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
            Err(e)
                if *e != EditorError::LanguageHelper("engine.lsp.slow".into())
                    && *e != EditorError::LanguageHelper("engine.lsp.downloading".into()) =>
            {
                panic!("{e:?}")
            }
            _ => {}
        }
        if downloaded.is_none() && java::installed(&data) {
            downloaded = Some(t.elapsed());
        }
        if t.elapsed() > Duration::from_secs(wait) {
            let last: Vec<String> = got.map(|i| i.iter().take(8).map(|x| x.label.clone()).collect()).unwrap_or_default();
            panic!("jdtls never answered as expected; last items: {last:?}; problems: {:?}", lsp.problems());
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    let ram = lsp.status().iter().find(|s| s.language == "java").and_then(|s| s.ram_mb);
    eprintln!("jdtls downloads done after {downloaded:?}; first answer after {:?} (from the start), {} items, java helper RAM {ram:?} MB, state {:?}", t.elapsed(), items.len(), lsp.status());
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
