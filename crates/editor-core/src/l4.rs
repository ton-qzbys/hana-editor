//! L4 state and handlers for the Java commands: the project root it works in, the user's Java choice per project, the event sink.
//! Run and test live in `run.rs` and `junit.rs`; they hang their state off `L4` too.
use crate::contract::{GradleTask, JavaOverview, RunInfo, Service, TestResult, TestResultEvent, TestRunInfo};
use crate::error::EditorError;
use crate::jdk::{self, Env};
use crate::junit;
use crate::run::{Kind, Spec};
use crate::services;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Sends one event (contract `EVENTS` name + payload) to the UI. The shell sets it; tests collect.
pub type EventSink = Arc<dyn Fn(&str, Value) + Send + Sync>;

pub struct L4 {
    pub data_dir: PathBuf,
    pub root: Mutex<Option<PathBuf>>,
    pub env: Mutex<Env>,
    pub sink: crate::run::Sink,
    pub runs: crate::run::Runs,
}

impl L4 {
    pub fn new(data_dir: PathBuf) -> L4 {
        L4 { data_dir, root: Mutex::new(None), env: Mutex::new(Env::real()), sink: Default::default(), runs: Default::default() }
    }

    pub fn emit(&self, name: &str, payload: Value) {
        crate::run::emit(&self.sink, name, payload);
    }

    pub fn root(&self) -> Result<PathBuf, EditorError> {
        self.root.lock().unwrap().clone().ok_or_else(|| EditorError::Internal("engine.noProject".into()))
    }

    fn file(&self, name: &str) -> PathBuf {
        self.data_dir.join(name)
    }

    /// Small `{ key: value }` files in the data folder (Java choice per project, profile choice per service).
    pub fn load_map(&self, name: &str) -> BTreeMap<String, Value> {
        std::fs::read_to_string(self.file(name)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save_map(&self, name: &str, map: &BTreeMap<String, Value>) -> Result<(), EditorError> {
        std::fs::create_dir_all(&self.data_dir).map_err(|e| EditorError::Settings(e.to_string()))?;
        let tmp = self.file(&format!("{name}.tmp"));
        std::fs::write(&tmp, serde_json::to_string_pretty(map).unwrap_or_default()).map_err(|e| EditorError::Settings(e.to_string()))?;
        std::fs::rename(&tmp, self.file(name)).map_err(|e| EditorError::Settings(e.to_string()))
    }

    pub fn saved_java(&self, root: &Path) -> Option<String> {
        self.load_map("java-projects.json").get(&root.to_string_lossy().to_string()).and_then(|v| v.as_str()).map(String::from)
    }

    /// The one Java of the open project: the user's choice, else the one the Gradle files ask for.
    pub fn project_java(&self) -> Option<String> {
        let root = self.root.lock().unwrap().clone()?;
        let jdks = jdk::discover(&self.env.lock().unwrap());
        let wants = jdk::wanted_in(&root).map(|(n, _)| n);
        jdk::overview(jdks, wants, self.saved_java(&root).as_deref(), None).project_java
    }

    pub fn list_services(&self) -> Result<Vec<Service>, EditorError> {
        let root = self.root()?;
        let chosen = self.load_map("run-choices.json");
        let mut out = services::discover(&root);
        for s in &mut out {
            s.chosen = chosen.get(&s.id).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            if let Some((_, run)) = self.runs.running(&s.id, Kind::Run) {
                if let Some(p) = run.lock().unwrap().port {
                    s.port = Some(p);
                }
            }
        }
        Ok(out)
    }

    /// Starts `gradlew bootRun` for a service with the project's Java and the chosen profiles (`.env` + `.env.<profile>` as its environment).
    pub fn run_service(&self, service_id: &str, profiles: Vec<String>) -> Result<RunInfo, EditorError> {
        self.run_service_with(service_id, profiles, &[])
    }

    /// Like `run_service`, with more Gradle arguments (the debugger adds `--init-script`).
    pub fn run_service_with(&self, service_id: &str, profiles: Vec<String>, extra: &[String]) -> Result<RunInfo, EditorError> {
        let root = self.root()?;
        let service =
            services::discover(&root).into_iter().find(|s| s.id == service_id).ok_or_else(|| EditorError::NotFound(service_id.into()))?;
        if self.runs.running(&service.id, Kind::Run).is_some() {
            return Err(EditorError::Internal("engine.alreadyRunning".into()));
        }
        let spec = self.gradle_spec(&root, &service, "bootRun", extra, profiles.clone(), Kind::Run)?;
        let mut map = self.load_map("run-choices.json");
        map.insert(service.id.clone(), json!(profiles));
        self.save_map("run-choices.json", &map)?;
        Ok(RunInfo { run_id: self.runs.start(&self.sink, spec)? })
    }

    /// The Gradle process for a service: wrapper in the Gradle root, task `:module:<task>`, the project's Java, the profile env.
    pub fn gradle_spec(
        &self,
        root: &Path,
        service: &Service,
        task: &str,
        extra: &[String],
        profiles: Vec<String>,
        kind: Kind,
    ) -> Result<Spec, EditorError> {
        let (gradle_dir, module) = services::gradle_target(root, Path::new(&service.path));
        if jdk::wanted_in(root).is_some() && self.project_java().is_none() {
            return Err(EditorError::Java("engine.javaMissing".into()));
        }
        let mut args = vec![format!("{module}:{task}"), "--console=plain".to_string()];
        args.extend(extra.iter().cloned());
        Ok(Spec {
            service_id: service.id.clone(),
            kind,
            program: services::gradle_program(&gradle_dir),
            cwd: gradle_dir,
            args,
            env: services::env_for(Path::new(&service.path), root, &profiles),
            java_home: self.project_java().map(PathBuf::from),
            profiles,
            on_exit: None,
        })
    }

    /// The Gradle tasks of a service: from the cache while the build files are the same, else `gradlew :module:tasks --all` (a few
    /// seconds, quiet process, the project's Java). `refresh` asks Gradle again.
    pub fn gradle_tasks(&self, service_id: &str, refresh: bool) -> Result<Vec<GradleTask>, EditorError> {
        let root = self.root()?;
        let service =
            services::discover(&root).into_iter().find(|s| s.id == service_id).ok_or_else(|| EditorError::NotFound(service_id.into()))?;
        let spec = self.gradle_spec(&root, &service, "tasks", &["--all".to_string()], vec![], Kind::Run)?;
        let fp = crate::gradle_tasks::fingerprint(&[&spec.cwd, Path::new(&service.path)]);
        let mut cache = self.load_map("gradle-tasks.json");
        if !refresh {
            if let Some(c) = cache.get(&service.id) {
                if c["fingerprint"] == json!(fp) {
                    if let Ok(t) = serde_json::from_value::<Vec<GradleTask>>(c["tasks"].clone()) {
                        return Ok(t);
                    }
                }
            }
        }
        let out = crate::run::command_for(&spec)
            .stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| EditorError::Java(format!("engine.gradleStart:{e}")))?;
        let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        let tasks = crate::gradle_tasks::parse(&text);
        if tasks.is_empty() {
            let why = text.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string();
            return Err(EditorError::Java(format!("engine.gradleTasksFailed:{why}")));
        }
        cache.insert(service.id.clone(), json!({ "fingerprint": fp, "tasks": tasks }));
        let _ = self.save_map("gradle-tasks.json", &cache);
        Ok(tasks)
    }

    /// Runs one Gradle task of a service; its output is a run like the others (`task:<service>:<task>`), shown in the Run tab.
    pub fn run_gradle_task(&self, service_id: &str, task: &str) -> Result<RunInfo, EditorError> {
        let root = self.root()?;
        if task.is_empty() || !task.chars().all(|c| c.is_alphanumeric() || matches!(c, ':' | '.' | '-' | '_')) {
            return Err(EditorError::Internal("engine.gradleBadTask".into()));
        }
        let service =
            services::discover(&root).into_iter().find(|s| s.id == service_id).ok_or_else(|| EditorError::NotFound(service_id.into()))?;
        let id = format!("task:{}:{}", service.id, task);
        if self.runs.running(&id, Kind::Run).is_some() {
            return Err(EditorError::Internal("engine.alreadyRunning".into()));
        }
        let chosen = self
            .load_map("run-choices.json")
            .get(&service.id)
            .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
            .unwrap_or_default();
        let mut spec = self.gradle_spec(&root, &service, task, &[], chosen, Kind::Run)?;
        spec.service_id = id;
        Ok(RunInfo { run_id: self.runs.start(&self.sink, spec)? })
    }

    /// `gradlew :module:test [--tests X]...`; when it ends the JUnit XML of this run is read and sent as `test_result` events.
    pub fn run_tests(&self, service_id: &str, filters: Vec<String>) -> Result<TestRunInfo, EditorError> {
        self.run_tests_with(service_id, filters, &[])
    }

    /// Like `run_tests`, with more Gradle arguments (the debugger adds `--init-script`).
    pub fn run_tests_with(&self, service_id: &str, filters: Vec<String>, more: &[String]) -> Result<TestRunInfo, EditorError> {
        let root = self.root()?;
        let service =
            services::discover(&root).into_iter().find(|s| s.id == service_id).ok_or_else(|| EditorError::NotFound(service_id.into()))?;
        if self.runs.running(&service.id, Kind::Test).is_some() {
            return Err(EditorError::Internal("engine.alreadyRunning".into()));
        }
        let chosen = self
            .load_map("run-choices.json")
            .get(&service.id)
            .and_then(|v| serde_json::from_value::<Vec<String>>(v.clone()).ok())
            .unwrap_or_default();
        let mut extra: Vec<String> = more.to_vec();
        for f in &filters {
            extra.push("--tests".to_string());
            extra.push(f.clone());
        }
        let mut spec = self.gradle_spec(&root, &service, "test", &extra, chosen, Kind::Test)?;
        let since = std::time::SystemTime::now() - std::time::Duration::from_secs(2);
        let (svc_path, root2) = (PathBuf::from(&service.path), root.clone());
        spec.on_exit = Some(Box::new(move |state, sink| {
            let results = junit::read_results(&svc_path, &root2, since);
            let id = {
                let mut st = state.lock().unwrap();
                st.results = results.clone();
                st.run_id.clone()
            };
            let n = results.len();
            for (i, result) in results.into_iter().enumerate() {
                crate::run::emit(sink, "test_result", json!(TestResultEvent { run_id: id.clone(), result, finished: i + 1 == n }));
            }
        }));
        Ok(TestRunInfo { run_id: self.runs.start(&self.sink, spec)? })
    }

    pub fn test_results(&self, run_id: &str) -> Result<Vec<TestResult>, EditorError> {
        Ok(self.runs.get(run_id).ok_or_else(|| EditorError::NotFound(run_id.into()))?.lock().unwrap().results.clone())
    }

    /// Runs again only the tests that failed in `run_id`.
    pub fn rerun_failed(&self, run_id: &str) -> Result<TestRunInfo, EditorError> {
        let (service_id, failed) = {
            let s = self.runs.get(run_id).ok_or_else(|| EditorError::NotFound(run_id.into()))?;
            let s = s.lock().unwrap();
            (s.service_id.clone(), s.results.iter().filter(|r| r.status == "failed").cloned().collect::<Vec<_>>())
        };
        if failed.is_empty() {
            return Err(EditorError::Internal("engine.noFailedTests".into()));
        }
        self.run_tests(&service_id, junit::filters_for(&failed))
    }

    /// What `editor_state` and the run/test MCP tools need from L4 when the window has not said it: the newest run ids and the services
    /// with their state. The window's own `publish_state` (same keys) wins.
    pub fn state_hints(&self) -> Value {
        let mut out = json!({});
        if let Some(id) = self.runs.last(Kind::Run) {
            out["lastRunId"] = json!(id);
        }
        if let Some(id) = self.runs.last(Kind::Test) {
            out["lastTestRunId"] = json!(id);
        }
        if let Ok(list) = self.list_services() {
            out["services"] = json!(list
                .iter()
                .map(|s| json!({ "id": s.id, "name": s.name, "port": s.port, "profiles": s.chosen, "running": self.runs.running(&s.id, Kind::Run).is_some() }))
                .collect::<Vec<_>>());
        }
        out
    }

    pub fn java_overview(&self) -> Result<JavaOverview, EditorError> {
        let jdks = jdk::discover(&self.env.lock().unwrap());
        let root = self.root.lock().unwrap().clone();
        let (wants, saved) = match &root {
            Some(r) => (jdk::wanted_in(r).map(|(n, _)| n), self.saved_java(r)),
            None => (None, None),
        };
        Ok(jdk::overview(jdks, wants, saved.as_deref(), jdk::outside_terminal_version()))
    }

    pub fn set_project_java(&self, jdk_path: &str) -> Result<JavaOverview, EditorError> {
        let root = self.root()?;
        if !jdk::discover(&self.env.lock().unwrap()).iter().any(|j| j.path == jdk_path) {
            return Err(EditorError::Java("engine.javaUnknown".into()));
        }
        let mut map = self.load_map("java-projects.json");
        map.insert(root.to_string_lossy().into_owned(), json!(jdk_path));
        self.save_map("java-projects.json", &map)?;
        self.java_overview()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_is_remembered_per_project() {
        let d = std::env::temp_dir().join(format!("hana-editor-l4-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let jh = d.join("jdks").join("temurin-17");
        std::fs::create_dir_all(jh.join("bin")).unwrap();
        std::fs::write(jh.join("bin").join(if cfg!(windows) { "java.exe" } else { "java" }), "").unwrap();
        std::fs::write(jh.join("release"), "JAVA_VERSION=\"17.0.1\"\nIMPLEMENTOR=\"Eclipse Adoptium\"\n").unwrap();
        let proj = d.join("proj");
        std::fs::create_dir_all(&proj).unwrap();
        let l4 = L4::new(d.join("data"));
        *l4.env.lock().unwrap() = Env { java_home: Some(jh.clone()), ..Default::default() };
        assert_eq!(l4.set_project_java(&jh.to_string_lossy()), Err(EditorError::Internal("engine.noProject".into())));
        *l4.root.lock().unwrap() = Some(proj.clone());
        assert_eq!(l4.set_project_java("/nope"), Err(EditorError::Java("engine.javaUnknown".into())));
        let o = l4.set_project_java(&jh.to_string_lossy()).unwrap();
        assert_eq!(o.project_java.as_deref(), Some(jh.to_string_lossy().as_ref()));
        assert_eq!(l4.saved_java(&proj).as_deref(), Some(jh.to_string_lossy().as_ref()));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn tests_run_reads_xml_sends_events_and_reruns_only_failed() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("hana-editor-l4t-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let svc = d.join("svc");
        std::fs::create_dir_all(svc.join("src/main/resources")).unwrap();
        std::fs::write(d.join("build.gradle"), "plugins { id 'org.springframework.boot' }").unwrap();
        // a fake wrapper: records its arguments and writes one failing and one passing test
        let script = d.join("gradlew");
        std::fs::write(&script, "#!/bin/sh\necho \"args: $@\"\nmkdir -p build/test-results/test\ncat > build/test-results/test/TEST-a.B.xml <<'X'\n<testsuite><testcase name=\"ok()\" classname=\"a.B\" time=\"0.1\"/><testcase name=\"bad()\" classname=\"a.B\" time=\"0.2\"><failure message=\"expected: &lt;1&gt; but was: &lt;2&gt;\">at a.B.bad(B.java:7)</failure></testcase></testsuite>\nX\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let l4 = L4::new(d.join("data"));
        *l4.env.lock().unwrap() = Env::default();
        *l4.root.lock().unwrap() = Some(d.clone());
        let events: Arc<Mutex<Vec<(String, Value)>>> = Default::default();
        let ev = events.clone();
        *l4.sink.lock().unwrap() = Some(Arc::new(move |n: &str, p: Value| ev.lock().unwrap().push((n.into(), p))));
        let wait = |id: &str| {
            let t0 = std::time::Instant::now();
            while l4.runs.get(id).unwrap().lock().unwrap().exited.is_none() {
                assert!(t0.elapsed().as_secs() < 10, "test run did not end");
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        };
        let first = l4.run_tests(".", vec!["a.B".into()]).unwrap();
        wait(&first.run_id);
        let r = l4.test_results(&first.run_id).unwrap();
        assert_eq!((r.len(), r[0].status.as_str(), r[1].status.as_str(), r[0].expected.as_deref()), (2, "failed", "passed", Some("1")));
        let log = l4.runs.log(&first.run_id, 0).unwrap();
        assert!(log.lines.iter().any(|l| l.text == "args: :test --console=plain --tests a.B"), "{:?}", log.lines);
        assert_eq!(events.lock().unwrap().iter().filter(|(n, p)| n == "test_result" && p["finished"] == true).count(), 1);
        let again = l4.rerun_failed(&first.run_id).unwrap();
        wait(&again.run_id);
        let log = l4.runs.log(&again.run_id, 0).unwrap();
        assert!(log.lines.iter().any(|l| l.text.ends_with("--tests a.B.bad")), "{:?}", log.lines);
        let none = l4.run_tests(".", vec![]).unwrap();
        wait(&none.run_id);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[cfg(unix)]
    #[test]
    fn gradle_tasks_come_from_gradle_once_and_a_task_runs_as_its_own_run() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("hana-editor-l4g-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("build.gradle"), "plugins { id 'org.springframework.boot' }").unwrap();
        let script = d.join("gradlew");
        // counts how often Gradle was asked in a file; `tasks` prints a list, any other task echoes its arguments
        std::fs::write(&script, "#!/bin/sh\nif [ \"$1\" = \":tasks\" ]; then echo x >> asked.txt; printf 'Build tasks\\n-----------\\nbootJar - Builds the jar.\\n\\nOther tasks\\n-----------\\nbootBuildImage\\n'; else echo \"ran: $@\"; fi\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let l4 = L4::new(d.join("data"));
        *l4.env.lock().unwrap() = Env::default();
        *l4.root.lock().unwrap() = Some(d.clone());
        let a = l4.gradle_tasks(".", false).unwrap();
        assert_eq!((a.len(), a[0].name.as_str(), a[0].group.as_str(), a[1].name.as_str()), (2, "bootJar", "Build", "bootBuildImage"));
        assert_eq!(l4.gradle_tasks(".", false).unwrap(), a);
        assert_eq!(std::fs::read_to_string(d.join("asked.txt")).unwrap().lines().count(), 1, "second call is from the cache");
        l4.gradle_tasks(".", true).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("asked.txt")).unwrap().lines().count(), 2);
        assert_eq!(l4.run_gradle_task(".", "bad name"), Err(EditorError::Internal("engine.gradleBadTask".into())));
        let r = l4.run_gradle_task(".", "bootJar").unwrap();
        let t0 = std::time::Instant::now();
        while l4.runs.get(&r.run_id).unwrap().lock().unwrap().exited.is_none() {
            assert!(t0.elapsed().as_secs() < 10);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        let log = l4.runs.log(&r.run_id, 0).unwrap();
        assert!(log.lines.iter().any(|l| l.text == "ran: :bootJar --console=plain"), "{:?}", log.lines);
        assert_eq!(l4.runs.get(&r.run_id).unwrap().lock().unwrap().service_id, "task:.:bootJar");
        let _ = std::fs::remove_dir_all(&d);
    }
}
