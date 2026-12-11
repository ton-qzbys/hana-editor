//! L4 state and handlers for the Java commands: the project root it works in, the user's Java choice per project, the event sink.
//! Run and test live in `run.rs` and `junit.rs`; they hang their state off `L4` too.
use crate::contract::{JavaOverview, RunInfo, Service};
use crate::error::EditorError;
use crate::jdk::{self, Env};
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
        let root = self.root()?;
        let service =
            services::discover(&root).into_iter().find(|s| s.id == service_id).ok_or_else(|| EditorError::NotFound(service_id.into()))?;
        if self.runs.running(&service.id, Kind::Run).is_some() {
            return Err(EditorError::Internal("engine.alreadyRunning".into()));
        }
        let spec = self.gradle_spec(&root, &service, "bootRun", &[], profiles.clone(), Kind::Run)?;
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
}
