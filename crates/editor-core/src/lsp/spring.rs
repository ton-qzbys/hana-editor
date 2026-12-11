//! Spring `application*.properties` completion and hover from `spring-configuration-metadata.json`: the project's own build
//! output (annotation processor) plus the `spring-boot*` jars in the Gradle cache. No language server, no Java: a plain index.
use crate::contract::{CompletionItem, HoverInfo};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Debug, Clone, PartialEq)]
pub struct Prop {
    pub name: String,
    pub ty: String,
    pub description: String,
    pub default: Option<String>,
    /// Allowed values from `hints` (enums, "true"/"false" for booleans are added when completing).
    pub values: Vec<String>,
}

const METADATA: &str = "META-INF/spring-configuration-metadata.json";

pub fn is_spring_properties(path: &str) -> bool {
    let name = Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.ends_with(".properties") && (name.starts_with("application") || name.starts_with("bootstrap"))
}

pub fn parse_metadata(text: &str) -> Vec<Prop> {
    let Ok(v) = serde_json::from_str::<Value>(text) else { return vec![] };
    let mut hints: HashMap<String, Vec<String>> = HashMap::new();
    for h in v["hints"].as_array().into_iter().flatten() {
        let vals: Vec<String> = h["values"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x["value"].as_str().map(str::to_string).or_else(|| x["value"].as_bool().map(|b| b.to_string())))
            .collect();
        if let Some(n) = h["name"].as_str() {
            hints.insert(n.to_string(), vals);
        }
    }
    v["properties"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let name = p["name"].as_str()?.to_string();
            Some(Prop {
                ty: p["type"].as_str().unwrap_or("").rsplit('.').next().unwrap_or("").to_string(),
                description: p["description"].as_str().unwrap_or("").to_string(),
                default: p["defaultValue"]
                    .as_str()
                    .map(str::to_string)
                    .or_else(|| p["defaultValue"].as_bool().map(|b| b.to_string()))
                    .or_else(|| p["defaultValue"].as_i64().map(|n| n.to_string())),
                values: hints.get(&name).cloned().unwrap_or_default(),
                name,
            })
        })
        .collect()
}

fn read_from_jar(jar: &Path) -> Option<String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(jar).ok()?).ok()?;
    let mut f = z.by_name(METADATA).ok()?;
    let mut s = String::new();
    f.read_to_string(&mut s).ok()?;
    Some(s)
}

/// Every metadata file that applies to a project root: its own build output, then the newest `spring-boot*` jar of each artifact.
pub fn load_index(root: &Path, gradle_home: &Path) -> Vec<Prop> {
    let mut props: HashMap<String, Prop> = HashMap::new();
    let mut add = |list: Vec<Prop>| {
        for p in list {
            props.entry(p.name.clone()).or_insert(p);
        }
    };
    // the project's own (annotation processor output), up to two folders deep
    let mut dirs = vec![root.to_path_buf()];
    if let Ok(rd) = std::fs::read_dir(root) {
        dirs.extend(rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    }
    for d in &dirs {
        for rel in ["build/resources/main", "build/classes/java/main"] {
            if let Ok(t) = std::fs::read_to_string(d.join(rel).join(METADATA)) {
                add(parse_metadata(&t));
            }
        }
    }
    // Gradle cache: org.springframework.boot/<artifact>/<version>/<hash>/<artifact>-<version>.jar
    let base = gradle_home.join("caches/modules-2/files-2.1/org.springframework.boot");
    for art in std::fs::read_dir(base).into_iter().flatten().flatten() {
        let mut versions: Vec<PathBuf> = std::fs::read_dir(art.path()).into_iter().flatten().flatten().map(|e| e.path()).collect();
        versions.sort_by_key(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().split(['.', '-']).map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>())
                .unwrap_or_default()
        });
        let Some(newest) = versions.last() else { continue };
        for h in std::fs::read_dir(newest).into_iter().flatten().flatten() {
            for j in std::fs::read_dir(h.path()).into_iter().flatten().flatten().map(|e| e.path()) {
                let n = j.to_string_lossy();
                if n.ends_with(".jar") && !n.ends_with("-sources.jar") && !n.ends_with("-javadoc.jar") {
                    if let Some(t) = read_from_jar(&j) {
                        add(parse_metadata(&t));
                    }
                }
            }
        }
    }
    let mut out: Vec<Prop> = props.into_values().collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

type Cache = Mutex<HashMap<(PathBuf, PathBuf), Arc<Vec<Prop>>>>;
static CACHE: OnceLock<Cache> = OnceLock::new();

/// The index of a project, loaded once per process (a new dependency shows after a restart).
pub fn index_for(root: &Path, gradle_home: &Path) -> Arc<Vec<Prop>> {
    let cache = CACHE.get_or_init(Default::default);
    let key = (root.to_path_buf(), gradle_home.to_path_buf());
    if let Some(i) = cache.lock().unwrap().get(&key) {
        return i.clone();
    }
    let i = Arc::new(load_index(root, gradle_home));
    cache.lock().unwrap().insert(key, i.clone());
    i
}

/// Byte offset in `line` for a UTF-16 column.
fn byte_at(line: &str, col: u32) -> usize {
    let (mut units, mut at) = (0u32, 0usize);
    for (i, c) in line.char_indices() {
        if units >= col {
            return i;
        }
        units += c.len_utf16() as u32;
        at = i + c.len_utf8();
    }
    at.min(line.len())
}

fn first_line(s: &str) -> Option<String> {
    let t = s.split(['\n']).next().unwrap_or("").trim();
    (!t.is_empty()).then(|| t.to_string())
}

pub fn complete(index: &[Prop], line: &str, col: u32) -> Vec<CompletionItem> {
    let upto = &line[..byte_at(line, col)];
    if upto.trim_start().starts_with('#') || upto.trim_start().starts_with('!') {
        return vec![];
    }
    if let Some(eq) = upto.find(['=', ':']) {
        // value: what is typed after the key
        let key = upto[..eq].trim();
        let typed = upto[eq + 1..].trim_start();
        let Some(p) = index.iter().find(|p| p.name == key) else { return vec![] };
        let mut vals = p.values.clone();
        if p.ty == "Boolean" || p.ty == "boolean" {
            vals = vec!["true".into(), "false".into()];
        }
        if let Some(d) = &p.default {
            if !vals.contains(d) {
                vals.insert(0, d.clone());
            }
        }
        return vals
            .into_iter()
            .filter(|v| v.to_ascii_lowercase().starts_with(&typed.to_ascii_lowercase()))
            .map(|v| CompletionItem {
                label: v.clone(),
                kind: "value".into(),
                detail: Some(p.ty.clone()),
                doc: first_line(&p.description),
                insert: v,
            })
            .collect();
    }
    let typed = upto.trim_start().to_ascii_lowercase();
    let mut hits: Vec<(bool, &Prop)> = index
        .iter()
        .filter_map(|p| {
            let n = p.name.to_ascii_lowercase();
            if n.starts_with(&typed) {
                Some((true, p))
            } else if typed.len() >= 2 && n.contains(&typed) {
                Some((false, p))
            } else {
                None
            }
        })
        .collect();
    hits.sort_by_key(|(starts, p)| (!*starts, p.name.clone()));
    hits.into_iter()
        .take(100)
        .map(|(_, p)| CompletionItem {
            label: p.name.clone(),
            kind: "property".into(),
            detail: Some(p.ty.clone()),
            doc: first_line(&p.description),
            insert: p.name.clone(),
        })
        .collect()
}

pub fn hover(index: &[Prop], line: &str) -> Option<HoverInfo> {
    let key = line.split(['=', ':']).next()?.trim();
    let p = index.iter().find(|p| p.name == key)?;
    let mut text = format!("{} ({})", p.name, p.ty);
    if !p.description.is_empty() {
        text.push_str(&format!("\n\n{}", p.description));
    }
    if let Some(d) = &p.default {
        text.push_str(&format!("\n\nDefault: {d}"));
    }
    Some(HoverInfo { text })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const META: &str = r#"{"properties":[
      {"name":"server.port","type":"java.lang.Integer","description":"Server HTTP port.\nSecond line.","defaultValue":8080},
      {"name":"spring.jpa.show-sql","type":"java.lang.Boolean","description":"Whether to enable logging of SQL statements.","defaultValue":false},
      {"name":"spring.jpa.hibernate.ddl-auto","type":"java.lang.String","description":"DDL mode."},
      {"name":"logging.level.root","type":"java.lang.String"}],
      "hints":[{"name":"spring.jpa.hibernate.ddl-auto","values":[{"value":"none"},{"value":"validate"},{"value":"update"}]}]}"#;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hana-editor-spring-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn keys_values_and_hover_come_from_the_metadata() {
        let idx = parse_metadata(META);
        assert_eq!(idx.len(), 4);
        let c = complete(&idx, "spring.jpa.sh", 13);
        assert_eq!((c[0].label.as_str(), c[0].kind.as_str(), c[0].detail.as_deref()), ("spring.jpa.show-sql", "property", Some("Boolean")));
        assert_eq!(complete(&idx, "server.port", 11)[0].doc.as_deref(), Some("Server HTTP port."));
        // contains-match when the prefix is not the start
        assert!(complete(&idx, "ddl", 3).iter().any(|i| i.label == "spring.jpa.hibernate.ddl-auto"));
        // values: booleans, hints, default
        let v: Vec<String> = complete(&idx, "spring.jpa.show-sql=t", 21).into_iter().map(|i| i.label).collect();
        assert_eq!(v, vec!["true"]);
        let v: Vec<String> = complete(&idx, "spring.jpa.hibernate.ddl-auto=", 30).into_iter().map(|i| i.label).collect();
        assert_eq!(v, vec!["none", "validate", "update"]);
        assert_eq!(complete(&idx, "server.port=", 12)[0].label, "8080");
        assert!(complete(&idx, "# server", 8).is_empty());
        assert!(hover(&idx, "server.port=9000").unwrap().text.contains("Default: 8080"));
        assert!(hover(&idx, "nope=1").is_none());
    }

    #[test]
    fn thai_comment_column_counts_utf16() {
        let idx = parse_metadata(META);
        // "ก" is one UTF-16 unit but three bytes; a key typed after it still completes
        assert_eq!(complete(&idx, "กserver.po", 10).len(), 0);
        assert_eq!(complete(&idx, "server.po", 9)[0].label, "server.port");
        assert_eq!(byte_at("กข", 1), "ก".len());
    }

    #[test]
    fn index_reads_project_build_output_and_the_gradle_cache_jar() {
        let root = temp("root");
        let g = temp("gradle");
        std::fs::create_dir_all(root.join("svc/build/resources/main/META-INF")).unwrap();
        std::fs::write(
            root.join("svc/build/resources/main").join(METADATA),
            r#"{"properties":[{"name":"acme.limit","type":"java.lang.Integer"}]}"#,
        )
        .unwrap();
        let jar_dir = g.join("caches/modules-2/files-2.1/org.springframework.boot/spring-boot-autoconfigure/3.2.0/h");
        std::fs::create_dir_all(&jar_dir).unwrap();
        let mut w = zip::ZipWriter::new(std::fs::File::create(jar_dir.join("spring-boot-autoconfigure-3.2.0.jar")).unwrap());
        w.start_file(METADATA, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(META.as_bytes()).unwrap();
        w.finish().unwrap();
        let idx = index_for(&root, &g);
        let names: Vec<&str> = idx.iter().map(|p| p.name.as_str()).collect();
        assert!(names.contains(&"acme.limit") && names.contains(&"server.port"), "{names:?}");
        assert!(is_spring_properties("/p/src/main/resources/application-dev.properties"));
        assert!(!is_spring_properties("/p/messages.properties"));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&g);
    }
}
