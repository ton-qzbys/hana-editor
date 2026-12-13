//! Java debugging: the program runs under Gradle with a JDWP agent that listens on a free port (an init script adds it to `bootRun`
//! and to every `test` task, so nothing in the project changes), the Java helper (jdtls) loads the java-debug plugin and starts a
//! DAP server for us (`vscode.java.startDebugSession`), and we `attach` that server to the JVM. This is how VS Code does it too.
use super::{adapters, Backend, OpenCtx, Opened, Transport};
use crate::contract::DebugStartRequest;
use crate::error::EditorError;
use crate::l4::L4;
use crate::lsp::Lsp;
use serde_json::json;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct JavaBackend {
    pub lsp: Arc<Lsp>,
    pub l4: Arc<L4>,
    pub mirror: Option<String>,
}

pub fn free_port() -> Result<u16, EditorError> {
    let l = std::net::TcpListener::bind("127.0.0.1:0").map_err(|_| EditorError::Internal("engine.debug.noPort".into()))?;
    l.local_addr().map(|a| a.port()).map_err(|_| EditorError::Internal("engine.debug.noPort".into()))
}

/// The Gradle init script: `-agentlib:jdwp` on `bootRun` and on the test JVM, waiting for the debugger (`suspend=y`).
pub fn init_script(port: u16) -> String {
    format!(
        "// written by Hana Editor for one debug session\n\
         allprojects {{\n\
         \x20   tasks.withType(JavaExec).configureEach {{ task ->\n\
         \x20       if (task.name == 'bootRun') {{ task.jvmArgs('-agentlib:jdwp=transport=dt_socket,server=y,suspend=y,address=127.0.0.1:{port}') }}\n\
         \x20   }}\n\
         \x20   tasks.withType(Test).configureEach {{ task ->\n\
         \x20       task.jvmArgs('-agentlib:jdwp=transport=dt_socket,server=y,suspend=y,address=127.0.0.1:{port}')\n\
         \x20       task.outputs.upToDateWhen {{ false }}\n\
         \x20       task.testLogging.showStandardStreams = true\n\
         \x20   }}\n\
         }}\n"
    )
}

/// The Gradle arguments that turn debugging on for one session.
pub fn gradle_args(script: &Path) -> Vec<String> {
    vec!["--init-script".into(), script.to_string_lossy().replace('\\', "/")]
}

fn download_progress(ctx: &OpenCtx) -> impl Fn(u64) + '_ {
    move |pct| (ctx.progress)(Some(format!("engine.debug.downloading:{pct}")))
}

impl JavaBackend {
    /// Waits until the JVM says it listens (the Gradle log line), or the run ends / the user cancels.
    fn wait_for_jvm(&self, ctx: &OpenCtx, run_id: &str) -> Result<(), EditorError> {
        let (mut from, t0) = (0u64, Instant::now());
        loop {
            if ctx.cancel.load(Ordering::SeqCst) {
                let _ = self.l4.runs.stop(run_id);
                return Err(EditorError::Cancelled);
            }
            if let Ok(chunk) = self.l4.runs.log(run_id, from) {
                from = chunk.next;
                if chunk.lines.iter().any(|l| l.text.contains("Listening for transport dt_socket")) {
                    return Ok(());
                }
            }
            let ended = self.l4.runs.get(run_id).and_then(|r| r.lock().unwrap().exited);
            if let Some(code) = ended {
                return Err(EditorError::Internal(format!("engine.debug.programEnded:{code}")));
            }
            if t0.elapsed() > Duration::from_secs(900) {
                let _ = self.l4.runs.stop(run_id);
                return Err(EditorError::Internal("engine.debug.programSlow".into()));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    /// Asks the Java helper for a DAP server port, waiting while the helper downloads / imports.
    fn dap_port(&self, ctx: &OpenCtx) -> Result<u16, EditorError> {
        let t0 = Instant::now();
        let mut restarted = false;
        loop {
            if ctx.cancel.load(Ordering::SeqCst) {
                return Err(EditorError::Cancelled);
            }
            match self.lsp.java_execute(&ctx.root, "vscode.java.startDebugSession", vec![], Duration::from_secs(180)) {
                Ok(v) => {
                    return v.as_u64().map(|p| p as u16).ok_or_else(|| EditorError::Internal("engine.debug.adapterFailed:no port".into()))
                }
                Err(EditorError::LanguageHelper(k)) if k == "engine.lsp.downloading" => {
                    (ctx.progress)(Some("engine.lsp.downloading".into()))
                }
                // the helper started before the plugin was there: restart it once so it loads the plugin
                Err(EditorError::LanguageHelper(k)) if k == "engine.debug.bundleMissing" && !restarted => {
                    restarted = true;
                    self.lsp.stop_named("java");
                }
                Err(e) => return Err(e),
            }
            if t0.elapsed() > Duration::from_secs(1200) {
                return Err(EditorError::Internal("engine.lsp.slow".into()));
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}

impl Backend for JavaBackend {
    fn open(&self, ctx: &OpenCtx, req: &DebugStartRequest) -> Result<Opened, EditorError> {
        // 1. the plugin the Java helper loads
        let plugin = adapters::ensure_java_bundle(&ctx.data_dir, self.mirror.as_deref(), &download_progress(ctx))?;
        let jdk = adapters::ensure_debug_jdk(&ctx.data_dir, self.mirror.as_deref(), &download_progress(ctx))?;
        if plugin || jdk {
            // a helper that is already running started without the plugin or on the JRE: it restarts to pick them up
            self.lsp.stop_named("java");
        }
        (ctx.progress)(None);
        // 2. the DAP server inside the Java helper: first, because the helper may have to download and import the project, and the
        //    program should not sit waiting for a debugger meanwhile
        (ctx.progress)(Some("engine.debug.javaStarting".into()));
        let dap = self.dap_port(ctx)?;
        // 3. the program, listening for a debugger
        let (port, run_id): (u16, Option<String>) = match req.kind.as_str() {
            "attach_java" => (req.port.ok_or_else(|| EditorError::Internal("engine.debug.badRequest".into()))?, None),
            kind => {
                let service = req.service_id.clone().ok_or_else(|| EditorError::Internal("engine.debug.badRequest".into()))?;
                let port = free_port()?;
                let script = ctx.data_dir.join("debug").join(format!("debug-{port}.gradle"));
                std::fs::create_dir_all(script.parent().unwrap()).map_err(|_| EditorError::Internal("engine.debug.noPort".into()))?;
                std::fs::write(&script, init_script(port)).map_err(|_| EditorError::Internal("engine.debug.noPort".into()))?;
                let args = gradle_args(&script);
                let id = if kind == "test" {
                    self.l4.run_tests_with(&service, req.filter.iter().cloned().collect(), &args)?.run_id
                } else {
                    self.l4.run_service_with(&service, req.profiles.clone(), &args)?.run_id
                };
                (ctx.on_run)(id.clone());
                (ctx.progress)(Some("engine.debug.building".into()));
                let waited = self.wait_for_jvm(ctx, &id);
                let _ = std::fs::remove_file(&script);
                if let Err(e) = waited {
                    return Err(e);
                }
                (port, Some(id))
            }
        };
        let transport = Transport::tcp(dap, Duration::from_secs(15), &ctx.cancel)
            .map_err(|e| EditorError::Internal(format!("engine.debug.adapterFailed:{e}")))?;
        (ctx.progress)(Some("engine.debug.attaching".into()));
        let runs = self.l4.runs.clone();
        let stop_id = run_id.clone();
        Ok(Opened {
            transport,
            adapter_id: "java".into(),
            request: "attach",
            args: json!({"type": "java", "request": "attach", "name": "Hana Editor", "hostName": "127.0.0.1", "port": port, "timeout": 60000}),
            name: String::new(),
            run_id,
            child_port: None,
            on_end: Some(Box::new(move || {
                if let Some(id) = stop_id {
                    let _ = runs.stop(&id);
                }
            })),
        })
    }

    fn keep_alive(&self) {
        self.lsp.touch("java");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_init_script_names_the_port_and_both_task_kinds() {
        let s = init_script(5123);
        assert!(s.contains("127.0.0.1:5123") && s.contains("bootRun") && s.contains("withType(Test)") && s.contains("suspend=y"));
        assert_eq!(s.matches("address=127.0.0.1:5123").count(), 2);
        assert_eq!(
            gradle_args(Path::new("C:\\data\\debug\\a.gradle")),
            vec!["--init-script".to_string(), "C:/data/debug/a.gradle".to_string()]
        );
    }

    #[test]
    fn a_free_port_can_be_bound_again() {
        let p = free_port().unwrap();
        assert!(std::net::TcpListener::bind(("127.0.0.1", p)).is_ok());
    }
}
