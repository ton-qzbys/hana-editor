//! L4: the Spring Boot services of the open folder and their profiles. Read-only: nothing here writes into the project.
use crate::contract::Service;
use regex::Regex;
use std::path::{Path, PathBuf};

fn read(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok()
}

pub fn settings_gradle(dir: &Path) -> Option<String> {
    read(&dir.join("settings.gradle")).or_else(|| read(&dir.join("settings.gradle.kts")))
}

pub fn build_script(dir: &Path) -> Option<String> {
    read(&dir.join("build.gradle")).or_else(|| read(&dir.join("build.gradle.kts")))
}

pub fn is_boot(dir: &Path) -> bool {
    build_script(dir).map(|s| s.contains("org.springframework.boot") || s.contains("spring-boot")).unwrap_or(false)
}

/// Module names from `include 'a', 'b'` / `include("a")` / `include(":a:b")` (every quoted name after an `include`).
pub fn included_modules(settings: &str) -> Vec<String> {
    let line = Regex::new(r#"(?m)^\s*include\s*\(?([^\n)]*)"#).unwrap();
    let quoted = Regex::new(r#"["']([^"']+)["']"#).unwrap();
    let mut out = vec![];
    for l in line.captures_iter(settings) {
        for q in quoted.captures_iter(&l[1]) {
            let name = q[1].trim_start_matches(':').to_string();
            if !name.is_empty() && !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// `server.port` from `application.properties` or a simple `application.yml`.
pub fn read_port(service: &Path) -> Option<u16> {
    let res = service.join("src/main/resources");
    if let Some(t) = read(&res.join("application.properties")) {
        for l in t.lines() {
            if let Some(v) = l.trim().strip_prefix("server.port") {
                if let Some(p) = v.trim_start().strip_prefix(['=', ':']).and_then(|x| x.trim().parse().ok()) {
                    return Some(p);
                }
            }
        }
    }
    for n in ["application.yml", "application.yaml"] {
        if let Some(t) = read(&res.join(n)) {
            let mut in_server = false;
            for l in t.lines() {
                if !l.starts_with(' ') && !l.starts_with('\t') {
                    in_server = l.trim_end().trim_end_matches(':') == "server" && l.trim_end().ends_with(':');
                } else if in_server {
                    if let Some(v) = l.trim().strip_prefix("port:") {
                        return v.trim().parse().ok();
                    }
                }
            }
        }
    }
    None
}

/// Profiles of a service: `application-<p>.(properties|yml|yaml)` in its resources and `.env.<p>` in the service folder or the project root.
pub fn profiles_of(service: &Path, root: &Path) -> Vec<String> {
    let mut found = std::collections::BTreeSet::new();
    if let Ok(rd) = std::fs::read_dir(service.join("src/main/resources")) {
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some(rest) = name.strip_prefix("application-") {
                for ext in [".properties", ".yml", ".yaml"] {
                    if let Some(p) = rest.strip_suffix(ext) {
                        found.insert(p.to_string());
                    }
                }
            }
        }
    }
    for dir in [service, root] {
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                if let Some(p) = e.file_name().to_string_lossy().strip_prefix(".env.") {
                    if !p.is_empty() && !p.contains('.') {
                        found.insert(p.to_string());
                    }
                }
            }
        }
    }
    found.into_iter().collect()
}

/// `KEY=value` lines of an env file (comments, `export `, quotes handled).
pub fn parse_env(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            let (k, v) = l.strip_prefix("export ").unwrap_or(l).split_once('=')?;
            let v = v.trim();
            let v = if v.len() >= 2 && ((v.starts_with('"') && v.ends_with('"')) || (v.starts_with('\'') && v.ends_with('\''))) {
                &v[1..v.len() - 1]
            } else {
                v
            };
            Some((k.trim().to_string(), v.to_string()))
        })
        .collect()
}

/// The env a run gets from `.env` and `.env.<profile>` (service folder first, then the project root; later profiles win).
pub fn env_for(service: &Path, root: &Path, profiles: &[String]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let mut put = |text: Option<String>| {
        for (k, v) in parse_env(&text.unwrap_or_default()) {
            out.retain(|(x, _)| *x != k);
            out.push((k, v));
        }
    };
    for dir in [root, service] {
        put(read(&dir.join(".env")));
        for p in profiles {
            put(read(&dir.join(format!(".env.{p}"))));
        }
    }
    out
}

fn relative_id(root: &Path, dir: &Path) -> String {
    match dir.strip_prefix(root) {
        Ok(r) if r.as_os_str().is_empty() => ".".into(),
        Ok(r) => r.to_string_lossy().replace('\\', "/"),
        Err(_) => dir.to_string_lossy().into_owned(),
    }
}

fn service_at(root: &Path, dir: PathBuf) -> Service {
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Service {
        id: relative_id(root, &dir),
        name,
        port: read_port(&dir),
        profiles: profiles_of(&dir, root),
        chosen: vec![],
        path: dir.to_string_lossy().into_owned(),
    }
}

/// The Spring Boot services under `root`: the Gradle modules of `settings.gradle`, else the root itself, else boot folders one level down
/// (a folder holding several microservices, each with its own Gradle build).
pub fn discover(root: &Path) -> Vec<Service> {
    let mut out: Vec<Service> = vec![];
    if let Some(s) = settings_gradle(root) {
        for m in included_modules(&s) {
            let dir = root.join(m.replace(':', "/"));
            if dir.is_dir() && is_boot(&dir) {
                out.push(service_at(root, dir));
            }
        }
    }
    if out.is_empty() && is_boot(root) {
        out.push(service_at(root, root.to_path_buf()));
    }
    if out.is_empty() {
        let mut dirs: Vec<PathBuf> =
            std::fs::read_dir(root).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
        dirs.sort();
        for d in dirs {
            if !d.file_name().map(|n| n.to_string_lossy().starts_with('.')).unwrap_or(false) && is_boot(&d) {
                out.push(service_at(root, d));
            }
        }
    }
    out
}

/// Where Gradle runs for a service and its project path: the nearest folder (service, then up to `root`) with a `settings.gradle`,
/// and `:a:b` for a module below it (empty for the root build).
pub fn gradle_target(root: &Path, service: &Path) -> (PathBuf, String) {
    let mut dir = service.to_path_buf();
    loop {
        if settings_gradle(&dir).is_some() {
            let rel = service.strip_prefix(&dir).map(|r| r.to_string_lossy().replace(['\\', '/'], ":")).unwrap_or_default();
            return (dir, if rel.is_empty() { String::new() } else { format!(":{rel}") });
        }
        match dir.parent() {
            Some(p) if dir != root && dir.starts_with(root) => dir = p.to_path_buf(),
            _ => return (service.to_path_buf(), String::new()),
        }
    }
}

/// The wrapper in `dir` (`gradlew` / `gradlew.bat`), else plain `gradle` from PATH.
pub fn gradle_program(dir: &Path) -> PathBuf {
    let w = dir.join(if cfg!(windows) { "gradlew.bat" } else { "gradlew" });
    if w.exists() {
        w
    } else {
        PathBuf::from(if cfg!(windows) { "gradle.bat" } else { "gradle" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hana-editor-svc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn boot(dir: &Path, port: Option<u16>, profiles: &[&str]) {
        std::fs::create_dir_all(dir.join("src/main/resources")).unwrap();
        std::fs::write(dir.join("build.gradle"), "plugins { id 'org.springframework.boot' version '3.2.0' }").unwrap();
        if let Some(p) = port {
            std::fs::write(dir.join("src/main/resources/application.properties"), format!("spring.application.name=x\nserver.port={p}\n"))
                .unwrap();
        }
        for p in profiles {
            std::fs::write(dir.join(format!("src/main/resources/application-{p}.properties")), "").unwrap();
        }
    }

    #[test]
    fn modules_from_every_include_style() {
        let s = "rootProject.name = 'x'\ninclude 'order-service', 'payment-service'\ninclude(\"notify\")\ninclude ':libs:common'\n";
        assert_eq!(included_modules(s), vec!["order-service", "payment-service", "notify", "libs:common"]);
    }

    #[test]
    fn multi_module_project_lists_boot_modules_with_profiles_and_ports() {
        let r = temp("multi");
        std::fs::write(r.join("settings.gradle"), "include 'order-service', 'common'").unwrap();
        boot(&r.join("order-service"), Some(8081), &["local", "sit", "uat"]);
        std::fs::create_dir_all(r.join("common")).unwrap();
        std::fs::write(r.join("common/build.gradle"), "plugins { id 'java-library' }").unwrap();
        std::fs::write(r.join(".env.local"), "A=1").unwrap();
        std::fs::write(r.join(".env.mock-payment"), "A=1").unwrap();
        let s = discover(&r);
        assert_eq!(s.len(), 1);
        assert_eq!((s[0].id.as_str(), s[0].port), ("order-service", Some(8081)));
        assert_eq!(s[0].profiles, vec!["local", "mock-payment", "sit", "uat"]);
        let (dir, task) = gradle_target(&r, &r.join("order-service"));
        assert_eq!((dir, task.as_str()), (r.clone(), ":order-service"));
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn single_service_root_and_folder_of_microservices() {
        let r = temp("single");
        boot(&r, None, &["dev"]);
        let s = discover(&r);
        assert_eq!((s.len(), s[0].id.as_str(), s[0].port), (1, ".", None));
        assert_eq!(gradle_target(&r, &r), (r.clone(), String::new()));
        let m = temp("micro");
        boot(&m.join("a"), Some(1), &[]);
        boot(&m.join("b"), Some(2), &[]);
        std::fs::create_dir_all(m.join("docs")).unwrap();
        let ids: Vec<_> = discover(&m).into_iter().map(|s| s.id).collect();
        assert_eq!(ids, vec!["a", "b"]);
        assert_eq!(gradle_target(&m, &m.join("a")), (m.join("a"), String::new()));
        let _ = std::fs::remove_dir_all(&r);
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn yml_port_and_env_files() {
        let r = temp("yml");
        std::fs::create_dir_all(r.join("src/main/resources")).unwrap();
        std::fs::write(r.join("src/main/resources/application.yml"), "spring:\n  port: 1\nserver:\n  port: 9090\n").unwrap();
        assert_eq!(read_port(&r), Some(9090));
        assert_eq!(
            parse_env("# c\nA=1\nexport B=\"two words\"\n\nC='x'"),
            vec![("A".into(), "1".into()), ("B".into(), "two words".into()), ("C".into(), "x".into())]
        );
        std::fs::write(r.join(".env"), "A=base\nB=base").unwrap();
        std::fs::write(r.join(".env.sit"), "B=sit").unwrap();
        let env = env_for(&r, &r, &["sit".into()]);
        assert!(env.contains(&("A".into(), "base".into())) && env.contains(&("B".into(), "sit".into())));
        let _ = std::fs::remove_dir_all(&r);
    }
}
