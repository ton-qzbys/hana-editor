//! JavaScript / TypeScript debugging with js-debug (the adapter of VS Code) on the private Node. We start its DAP server on a free
//! port; it launches (or attaches to) the program itself, and asks for extra connections for each target (`startDebugging`), which
//! the session manager answers on the same port.
use super::{adapters, Backend, OpenCtx, Opened, Transport};
use crate::contract::DebugStartRequest;
use crate::error::EditorError;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub struct NodeBackend {
    pub mirror: Option<String>,
}

/// `node` on the PATH (the project's own Node), if there is one.
pub fn node_on_path() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) { &["node.exe"] } else { &["node"] };
    std::env::split_paths(&std::env::var_os("PATH")?).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// The js-debug launch / attach configuration (what VS Code's `pwa-node` type takes).
pub fn configuration(req: &DebugStartRequest, root: &Path, runtime: Option<&Path>) -> Result<serde_json::Value, EditorError> {
    let skip = json!(["<node_internals>/**"]);
    match req.kind.as_str() {
        "node" => {
            let script = req.script.as_deref().ok_or_else(|| EditorError::Internal("engine.debug.badRequest".into()))?;
            let program = super::to_abs(root, script);
            if !program.is_file() {
                return Err(EditorError::NotFound(script.into()));
            }
            let mut c = json!({
                "type": "pwa-node", "request": "launch", "name": "Hana Editor",
                "program": program.to_string_lossy(), "cwd": root.to_string_lossy(),
                "console": "internalConsole", "outputCapture": "std", "sourceMaps": true, "skipFiles": skip,
                "resolveSourceMapLocations": ["**", "!**/node_modules/**"]
            });
            if let Some(r) = runtime {
                c["runtimeExecutable"] = json!(r.to_string_lossy());
            }
            Ok(c)
        }
        _ => {
            let port = req.port.ok_or_else(|| EditorError::Internal("engine.debug.badRequest".into()))?;
            Ok(json!({
                "type": "pwa-node", "request": "attach", "name": "Hana Editor", "address": "127.0.0.1", "port": port,
                "cwd": root.to_string_lossy(), "sourceMaps": true, "skipFiles": skip,
                "resolveSourceMapLocations": ["**", "!**/node_modules/**"]
            }))
        }
    }
}

impl Backend for NodeBackend {
    fn open(&self, ctx: &OpenCtx, req: &DebugStartRequest) -> Result<Opened, EditorError> {
        let progress = |pct: u64| (ctx.progress)(Some(format!("engine.debug.downloading:{pct}")));
        let private_node = adapters::ensure_node(&ctx.data_dir, self.mirror.as_deref(), &progress)?;
        adapters::ensure_js_debug(&ctx.data_dir, self.mirror.as_deref(), &progress)?;
        (ctx.progress)(None);
        let server = adapters::js_debug_server(&ctx.data_dir).ok_or_else(|| EditorError::Internal("engine.lsp.installFailed".into()))?;
        // the program runs on the project's own Node when there is one, else on the private one
        let own = node_on_path();
        let config = configuration(req, &ctx.root, if own.is_some() { None } else { Some(&private_node) })?;
        let port = super::java::free_port()?;
        let mut cmd = Command::new(&private_node);
        cmd.arg(&server)
            .arg(port.to_string())
            .arg("127.0.0.1")
            .current_dir(&ctx.root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: never a console window on the user's screen
        }
        let child: Arc<Mutex<Option<Child>>> =
            Arc::new(Mutex::new(Some(cmd.spawn().map_err(|e| EditorError::Internal(format!("engine.debug.adapterFailed:{e}")))?)));
        let killer = child.clone();
        let kill = move || {
            if let Some(mut c) = killer.lock().unwrap().take() {
                let _ = c.kill();
                let _ = c.wait();
            }
        };
        let transport = match Transport::tcp(port, Duration::from_secs(30), &ctx.cancel) {
            Ok(t) => t,
            Err(e) => {
                kill();
                return Err(EditorError::Internal(format!("engine.debug.adapterFailed:{e}")));
            }
        };
        Ok(Opened {
            transport,
            adapter_id: "pwa-node".into(),
            request: if req.kind == "node" { "launch" } else { "attach" },
            args: config,
            name: String::new(),
            run_id: None,
            child_port: Some(port),
            on_end: Some(Box::new(kill)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launch_and_attach_configurations() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("src")).unwrap();
        std::fs::write(d.path().join("src/app.js"), "1").unwrap();
        let launch = DebugStartRequest { kind: "node".into(), script: Some("src/app.js".into()), ..Default::default() };
        let c = configuration(&launch, d.path(), None).unwrap();
        assert_eq!(c["request"], "launch");
        assert!(c["program"].as_str().unwrap().ends_with("app.js"));
        assert!(c.get("runtimeExecutable").is_none());
        let c = configuration(&launch, d.path(), Some(Path::new("/p/node"))).unwrap();
        assert_eq!(c["runtimeExecutable"], "/p/node");
        let missing = DebugStartRequest { kind: "node".into(), script: Some("nope.js".into()), ..Default::default() };
        assert!(matches!(configuration(&missing, d.path(), None), Err(EditorError::NotFound(_))));
        let attach = DebugStartRequest { kind: "attach_node".into(), port: Some(9229), ..Default::default() };
        let c = configuration(&attach, d.path(), None).unwrap();
        assert_eq!((c["request"].as_str().unwrap(), c["port"].as_u64().unwrap()), ("attach", 9229));
    }
}
