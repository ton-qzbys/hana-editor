//! The AI over MCP server (L7) end to end on 127.0.0.1: key, Origin, initialize, tools, a new key, off closes the port, a busy
//! port, and the whole path through `Core` (settings, key store, `editor.json` port).
use editor_core::handlers::Core;
use editor_core::mcp::{KeyStore, MemoryKeyStore};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn http(port: u16, headers: &[(&str, &str)], body: &str) -> (u16, String) {
    let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let mut req = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    let status: u16 = out.split(' ').nth(1).unwrap().parse().unwrap();
    (status, out.split("\r\n\r\n").nth(1).unwrap_or("").to_string())
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn core(name: &str, store: Arc<MemoryKeyStore>) -> Arc<Core> {
    let d = std::env::temp_dir().join(format!("hana-editor-mcp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let c = Arc::new(Core::with_key_store(d, Some(store)));
    let opened = Arc::new(Mutex::new(Vec::<Value>::new()));
    let o = opened.clone();
    c.set_event_sink(Arc::new(move |name, v| o.lock().unwrap().push(json!({"event": name, "payload": v}))));
    c.attach();
    c
}

fn rpc(id: u32, method: &str, params: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string()
}

// Core's handlers block on the server's runtime, so the test calls them from a plain thread.
fn on_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::spawn(f).join().unwrap()
}

#[test]
fn off_by_default_then_on_with_a_key_then_off_closes_the_port() {
    let store = Arc::new(MemoryKeyStore::default());
    let c = core("a", store.clone());
    let st = c.handle("mcp_status", &json!({})).unwrap();
    assert_eq!((st["enabled"].as_bool(), st["listening"].as_bool(), st["key"].is_null()), (Some(false), Some(false), true));
    assert!(c.l7.port().is_none());
    // choose a free port, then switch on
    let port = free_port();
    let mut s = c.handle("get_settings", &json!({})).unwrap();
    s["mcp_port"] = json!(port);
    c.handle("save_settings", &json!({"settings": s})).unwrap();
    let st = on_thread({
        let c = c.clone();
        move || c.handle("mcp_set_enabled", &json!({"enabled": true})).unwrap()
    });
    assert_eq!(st["listening"], true, "{st}");
    assert_eq!(c.l7.port(), Some(port));
    let key = st["key"].as_str().unwrap().to_string();
    assert!(key.starts_with("hek_") && key.len() == 68);
    assert_eq!(store.get().unwrap().as_deref(), Some(key.as_str()), "the key lives in the store");
    assert!(!std::fs::read_to_string(c.data_dir.join("settings.json")).unwrap().contains(&key), "never in settings.json");

    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    rt.block_on(async {
        let auth = format!("Bearer {key}");
        // no key / wrong key / a web page's Origin are refused
        assert_eq!(http(port, &[], &rpc(1, "ping", json!({}))).await.0, 401);
        assert_eq!(http(port, &[("Authorization", "Bearer hek_wrong")], &rpc(1, "ping", json!({}))).await.0, 401);
        assert_eq!(http(port, &[("Authorization", &auth), ("Origin", "https://evil.example")], &rpc(1, "ping", json!({}))).await.0, 403);
        // initialize + tools/list
        let (code, body) = http(port, &[("Authorization", &auth)], &rpc(1, "initialize", json!({"protocolVersion": "2025-06-18"}))).await;
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!((code, v["result"]["serverInfo"]["name"].as_str()), (200, Some("Hana Editor")));
        let (_, body) = http(port, &[("Authorization", &auth)], &rpc(2, "tools/list", json!({}))).await;
        let v: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["result"]["tools"].as_array().unwrap().len(), 9);
        // a call: editor_state with nothing published says no project
        let (_, body) =
            http(port, &[("Authorization", &auth)], &rpc(3, "tools/call", json!({"name": "editor_state", "arguments": {}}))).await;
        assert!(body.contains("No project is open"), "{body}");
        // a run that does not exist answers in words, not a crash (test results are built by lane L4)
        let (_, body) = http(
            port,
            &[("Authorization", &auth)],
            &rpc(4, "tools/call", json!({"name": "editor_test_results", "arguments": {"runId": "t-1"}})),
        )
        .await;
        assert!(body.contains("not found: t-1") && body.contains("\"isError\":true"), "{body}");
        // actions are refused while the setting is off
        let (_, body) =
            http(port, &[("Authorization", &auth)], &rpc(5, "tools/call", json!({"name": "editor_run", "arguments": {"serviceId": "x"}})))
                .await;
        assert!(body.contains("not allowed"), "{body}");
        // a notification gets 202
        let n = json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string();
        assert_eq!(http(port, &[("Authorization", &auth)], &n).await.0, 202);
    });
    // published state shows up, open reaches the window, the log lists the calls in Bangkok time
    c.handle(
        "publish_state",
        &json!({"state": {"project": "/work/order", "openFiles": [{"path": "a", "unsaved": true}, {"path": "b"}], "languageServers": 1}}),
    )
    .unwrap();
    assert_eq!(c.l7.status_counts()["unsaved"], 1);
    assert_eq!(c.l7.status_counts()["openFiles"], 2);
    let log = c.handle("mcp_read_log", &json!({"days": 1})).unwrap();
    assert!(log.as_array().unwrap().len() >= 3 && log[0]["when"].as_str().unwrap().len() == 19, "{log}");
    // a new key refuses the old one
    let new = on_thread({
        let c = c.clone();
        move || c.handle("mcp_new_key", &json!({})).unwrap()
    });
    assert!(new.as_str().unwrap().starts_with("hek_") && new != json!(key));
    rt.block_on(async {
        assert_eq!(http(port, &[("Authorization", &format!("Bearer {key}"))], &rpc(1, "ping", json!({}))).await.0, 401);
    });
    // off: the port is closed when the call returns
    let st = on_thread({
        let c = c.clone();
        move || c.handle("mcp_set_enabled", &json!({"enabled": false})).unwrap()
    });
    assert_eq!(st["listening"], false);
    assert!(c.l7.port().is_none());
    assert!(std::net::TcpStream::connect(("127.0.0.1", port)).is_err(), "off means off");
    let _ = std::fs::remove_dir_all(&c.data_dir);
}

#[test]
fn a_busy_port_is_reported_not_crashed() {
    let c = core("busy", Arc::new(MemoryKeyStore::default()));
    let hold = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = hold.local_addr().unwrap().port();
    let mut s = c.handle("get_settings", &json!({})).unwrap();
    s["mcp_port"] = json!(port);
    c.handle("save_settings", &json!({"settings": s})).unwrap();
    let st = on_thread({
        let c = c.clone();
        move || c.handle("mcp_set_enabled", &json!({"enabled": true})).unwrap()
    });
    assert_eq!(st["listening"], false);
    assert_eq!(st["problem"], format!("port_busy:{port}"));
    let _ = std::fs::remove_dir_all(&c.data_dir);
}
