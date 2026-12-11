//! L4 state and handlers for the Java commands: the project root it works in, the user's Java choice per project, the event sink.
//! Run and test live in `run.rs` and `junit.rs`; they hang their state off `L4` too.
use crate::contract::JavaOverview;
use crate::error::EditorError;
use crate::jdk::{self, Env};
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
    pub sink: Mutex<Option<EventSink>>,
    pub runs: crate::run::Runs,
}

impl L4 {
    pub fn new(data_dir: PathBuf) -> L4 {
        L4 { data_dir, root: Mutex::new(None), env: Mutex::new(Env::real()), sink: Mutex::new(None), runs: Default::default() }
    }

    pub fn emit(&self, name: &str, payload: Value) {
        if let Some(s) = self.sink.lock().unwrap().as_ref() {
            s(name, payload);
        }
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
