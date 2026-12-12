//! The Java helper: Eclipse JDT LS, downloaded once into the data folder, run with a Java ≥ 21 (the project's own Java when it
//! is new enough, else the lowest installed 21+), Lombok as a `-javaagent` when the project uses it, Gradle import with the
//! project's Java for the build.
use crate::jdk;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// One pinned milestone of Eclipse JDT LS (never "latest"). 1.61.0 is the NEWEST one that runs on Java 21 (found by real runs: 1.62 and 1.63 stop at start with `osgi.ee JavaSE 25`; 1.43 was the last for Java 17), and `MIN_JAVA` says 21: raise both together.
/// The file and its SHA-256 (the `.sha256` file next to it on download.eclipse.org).
/// Update both together, the Settings line (`settings.helpers.javaVersion` in the i18n catalogs) and `docs/areas/language-helpers.md`.
pub const JDTLS_VERSION: &str = "1.61.0";
pub const JDTLS_URL: &str = "https://download.eclipse.org/jdtls/milestones/1.61.0/jdt-language-server-1.61.0-202609031315.tar.gz";
pub const JDTLS_SHA256: &str = "338e7e73d61836651ba2453919a0d34fa763eb4e7c03342092309bffb8934c64";
pub const MIN_JAVA: u32 = 21;

pub fn install_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("jdtls")
}

/// The launcher jar inside an installed JDT LS, if it is installed.
pub fn launcher_jar(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir.join("plugins")).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("org.eclipse.equinox.launcher_") && n.ends_with(".jar"))
    })
}

pub fn installed(data_dir: &Path) -> bool {
    launcher_jar(&install_dir(data_dir)).is_some()
}

/// Download `url` to `dest`, telling `progress(done, total)` as it goes.
pub fn download(url: &str, dest: &Path, progress: &dyn Fn(u64, Option<u64>)) -> Result<(), String> {
    let resp = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(15))
        .timeout_read(std::time::Duration::from_secs(30))
        .build()
        .get(url)
        .call()
        .map_err(|e| e.to_string())?;
    let total = resp.header("Content-Length").and_then(|v| v.parse::<u64>().ok());
    let mut reader = resp.into_reader();
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut file = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let (mut buf, mut done) = (vec![0u8; 64 * 1024], 0u64);
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        done += n as u64;
        progress(done, total);
    }
    Ok(())
}

/// SHA-256 of a file, lower-case hex.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(path)?;
    let (mut h, mut buf) = (Sha256::new(), vec![0u8; 64 * 1024]);
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Download and check the hash: a file with the wrong hash is deleted and answers `engine.lsp.hashMismatch`.
pub fn download_verified(url: &str, dest: &Path, sha256: &str, progress: &dyn Fn(u64, Option<u64>)) -> Result<(), &'static str> {
    download(url, dest, progress).map_err(|_| "engine.lsp.downloadFailed")?;
    match sha256_file(dest) {
        Ok(h) if h.eq_ignore_ascii_case(sha256) => Ok(()),
        _ => {
            let _ = std::fs::remove_file(dest);
            Err("engine.lsp.hashMismatch")
        }
    }
}

/// Unpack a `.tar.gz` or `.zip` into `dest` (replacing what was there). The archive must hold `plugins/org.eclipse.equinox.launcher_*.jar`.
pub fn install_archive(archive: &Path, dest: &Path) -> Result<(), &'static str> {
    let tmp = dest.with_extension("new");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|_| "engine.lsp.installFailed")?;
    let name = archive.to_string_lossy().to_ascii_lowercase();
    let file = std::fs::File::open(archive).map_err(|_| "engine.lsp.installFailed")?;
    let unpacked = if name.ends_with(".zip") {
        zip::ZipArchive::new(file).and_then(|mut z| z.extract(&tmp)).map_err(|_| ())
    } else {
        tar::Archive::new(flate2::read::GzDecoder::new(file)).unpack(&tmp).map_err(|_| ())
    };
    if unpacked.is_err() || launcher_jar(&tmp).is_none() {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err("engine.lsp.badArchive");
    }
    let _ = std::fs::remove_dir_all(dest);
    std::fs::rename(&tmp, dest).map_err(|_| "engine.lsp.installFailed")
}

/// The Java that runs the helper: the project's Java when it is ≥ 21, else the lowest installed ≥ 21.
pub fn helper_java(data_dir: &Path, root: &Path, env: &jdk::Env) -> Option<PathBuf> {
    let jdks = jdk::discover(env);
    let saved: Option<String> = std::fs::read_to_string(data_dir.join("java-projects.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v[root.to_string_lossy().to_string()].as_str().map(String::from));
    let wants = jdk::wanted_in(root).map(|(n, _)| n);
    let overview = jdk::overview(jdks.clone(), wants, saved.as_deref(), None);
    if let Some(p) = overview.project_java {
        if jdks.iter().any(|j| j.path == p && jdk::major(&j.version).unwrap_or(0) >= MIN_JAVA) {
            return Some(PathBuf::from(p));
        }
    }
    jdk::pick_for(&jdks, MIN_JAVA).map(|j| PathBuf::from(&j.path))
}

/// The project's Java for Gradle itself (may be older than 21), if the user or the build files chose one.
pub fn project_java(data_dir: &Path, root: &Path, env: &jdk::Env) -> Option<String> {
    let saved: Option<String> = std::fs::read_to_string(data_dir.join("java-projects.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v[root.to_string_lossy().to_string()].as_str().map(String::from));
    jdk::overview(jdk::discover(env), jdk::wanted_in(root).map(|(n, _)| n), saved.as_deref(), None).project_java
}

fn config_dir_name() -> &'static str {
    if cfg!(windows) {
        "config_win"
    } else if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            "config_mac_arm"
        } else {
            "config_mac"
        }
    } else {
        "config_linux"
    }
}

/// `~/.gradle/caches/modules-2/files-2.1/org.projectlombok/lombok/<version>/<hash>/lombok-<version>.jar`, newest version.
pub fn lombok_jar(gradle_home: &Path) -> Option<PathBuf> {
    let base = gradle_home.join("caches/modules-2/files-2.1/org.projectlombok/lombok");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(base).ok()?.flatten().map(|e| e.path()).collect();
    versions.sort_by_key(|p| {
        p.file_name()
            .map(|n| n.to_string_lossy().split(['.', '-']).map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>())
            .unwrap_or_default()
    });
    for v in versions.iter().rev() {
        for h in std::fs::read_dir(v).ok()?.flatten() {
            if let Some(jar) = std::fs::read_dir(h.path())
                .ok()?
                .flatten()
                .map(|e| e.path())
                .find(|p| p.extension().is_some_and(|e| e == "jar") && !p.to_string_lossy().ends_with("-sources.jar"))
            {
                return Some(jar);
            }
        }
    }
    None
}

pub fn gradle_home() -> PathBuf {
    std::env::var_os("GRADLE_USER_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(|h| PathBuf::from(h).join(".gradle")))
        .unwrap_or_default()
}

/// Does the project (root and its direct sub-folders) mention Lombok in a Gradle build file?
pub fn uses_lombok(root: &Path) -> bool {
    let names = ["build.gradle", "build.gradle.kts"];
    let mut dirs = vec![root.to_path_buf()];
    if let Ok(rd) = std::fs::read_dir(root) {
        dirs.extend(rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()));
    }
    dirs.iter()
        .flat_map(|d| names.iter().map(move |n| d.join(n)))
        .any(|f| std::fs::read_to_string(f).is_ok_and(|s| s.to_ascii_lowercase().contains("lombok")))
}

/// `(java program, arguments)` that start JDT LS for a project.
pub fn launch(data_dir: &Path, root: &Path, java_home: &Path, lombok: Option<&Path>) -> Option<(PathBuf, Vec<String>)> {
    let dir = install_dir(data_dir);
    let jar = launcher_jar(&dir)?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(&root.to_string_lossy().to_string(), &mut h);
    let workspace = data_dir.join("jdtls-workspaces").join(format!("{:016x}", std::hash::Hasher::finish(&h)));
    let mut args: Vec<String> = [
        "-Declipse.application=org.eclipse.jdt.ls.core.id1",
        "-Dosgi.bundles.defaultStartLevel=4",
        "-Declipse.product=org.eclipse.jdt.ls.core.product",
        "-Dlog.level=WARNING",
        "-Xms64m",
        "-Xmx1g",
        "-XX:+UseSerialGC",
        "-XX:TieredStopAtLevel=1",
        "--add-modules=ALL-SYSTEM",
        "--add-opens",
        "java.base/java.util=ALL-UNNAMED",
        "--add-opens",
        "java.base/java.lang=ALL-UNNAMED",
    ]
    .map(String::from)
    .to_vec();
    if let Some(l) = lombok {
        args.push(format!("-javaagent:{}", l.display()));
    }
    args.extend([
        "-jar".into(),
        jar.to_string_lossy().into(),
        "-configuration".into(),
        dir.join(config_dir_name()).to_string_lossy().into(),
        "-data".into(),
        workspace.to_string_lossy().into(),
    ]);
    let exe = java_home.join("bin").join(if cfg!(windows) { "java.exe" } else { "java" });
    Some((exe, args))
}

/// `initializationOptions` for `initialize`: Gradle import on, Lombok support on, Gradle runs with the project's Java.
pub fn init_options(project_java: Option<&str>) -> Value {
    let mut gradle = json!({"enabled": true});
    if let Some(j) = project_java {
        gradle["java"] = json!({"home": j});
    }
    json!({"settings": {"java": {
        "import": {"gradle": gradle},
        "jdt": {"ls": {"lombokSupport": {"enabled": true}}},
        "configuration": {"updateBuildConfiguration": "automatic"},
        "autobuild": {"enabled": true}
    }}})
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hana-editor-java-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn make_tar_gz(path: &Path) {
        let gz = flate2::write::GzEncoder::new(std::fs::File::create(path).unwrap(), flate2::Compression::fast());
        let mut b = tar::Builder::new(gz);
        let data = b"jar";
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        b.append_data(&mut h, "plugins/org.eclipse.equinox.launcher_1.6.900.jar", &data[..]).unwrap();
        b.finish().unwrap();
    }

    #[test]
    fn installs_tar_gz_and_zip_and_refuses_a_wrong_archive() {
        let d = temp("install");
        let tgz = d.join("a.tar.gz");
        make_tar_gz(&tgz);
        install_archive(&tgz, &install_dir(&d)).unwrap();
        assert!(installed(&d));

        let d2 = temp("install2");
        let z = d2.join("a.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&z).unwrap());
        w.start_file("plugins/org.eclipse.equinox.launcher_9.jar", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"jar").unwrap();
        w.finish().unwrap();
        install_archive(&z, &install_dir(&d2)).unwrap();
        assert!(installed(&d2));

        let bad = d2.join("bad.zip");
        std::fs::write(&bad, "nope").unwrap();
        assert_eq!(install_archive(&bad, &d2.join("x")), Err("engine.lsp.badArchive"));
        assert!(!d2.join("x").exists());
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&d2);
    }

    #[test]
    fn download_reports_progress_from_a_local_server_and_fails_when_blocked() {
        let d = temp("dl");
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf);
                let body = vec![7u8; 200_000];
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(&body);
            }
        });
        let last = std::sync::Mutex::new((0u64, None));
        download(&format!("http://127.0.0.1:{port}/x.tar.gz"), &d.join("x.tar.gz"), &|a, b| *last.lock().unwrap() = (a, b)).unwrap();
        assert_eq!(*last.lock().unwrap(), (200_000, Some(200_000)));
        assert_eq!(std::fs::metadata(d.join("x.tar.gz")).unwrap().len(), 200_000);
        assert!(download("http://127.0.0.1:1/none", &d.join("y"), &|_, _| {}).is_err());
        // the same bytes: right hash passes, wrong hash deletes the file
        let sha = sha256_file(&d.join("x.tar.gz")).unwrap();
        assert_eq!(sha.len(), 64);
        let serve = |body: Vec<u8>| {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = l.local_addr().unwrap().port();
            std::thread::spawn(move || {
                if let Ok((mut s, _)) = l.accept() {
                    let mut b = [0u8; 1024];
                    let _ = s.read(&mut b);
                    let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = s.write_all(&body);
                }
            });
            format!("http://127.0.0.1:{port}/f")
        };
        assert!(download_verified(&serve(vec![7u8; 200_000]), &d.join("ok"), &sha, &|_, _| {}).is_ok());
        assert_eq!(
            download_verified(&serve(vec![7u8; 200_000]), &d.join("bad"), &"0".repeat(64), &|_, _| {}),
            Err("engine.lsp.hashMismatch")
        );
        assert!(!d.join("bad").exists(), "a file with the wrong hash is deleted");
        assert!(JDTLS_URL.contains(JDTLS_VERSION) && !JDTLS_URL.contains("snapshots") && !JDTLS_URL.contains("latest"));
        assert_eq!(JDTLS_SHA256.len(), 64);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn launch_line_has_lombok_workspace_and_config() {
        let d = temp("launch");
        let tgz = d.join("a.tar.gz");
        make_tar_gz(&tgz);
        install_archive(&tgz, &install_dir(&d)).unwrap();
        let (exe, args) = launch(&d, Path::new("/p/svc"), Path::new("/jdk17"), Some(Path::new("/g/lombok.jar"))).unwrap();
        assert!(exe.ends_with(if cfg!(windows) { "java.exe" } else { "java" }));
        assert!(args.contains(&"-javaagent:/g/lombok.jar".to_string()));
        assert!(args.iter().any(|a| a.contains("jdtls-workspaces")));
        assert!(args.iter().any(|a| a.contains("config_")));
        assert!(launch(&temp("none"), Path::new("/p"), Path::new("/j"), None).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn lombok_is_found_in_the_gradle_cache_newest_first_and_only_used_when_the_build_names_it() {
        let g = temp("gradle");
        for v in ["1.18.30", "1.18.32"] {
            let dir = g.join(format!("caches/modules-2/files-2.1/org.projectlombok/lombok/{v}/abc"));
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(format!("lombok-{v}.jar")), "").unwrap();
            std::fs::write(dir.join(format!("lombok-{v}-sources.jar")), "").unwrap();
        }
        assert!(lombok_jar(&g).unwrap().to_string_lossy().ends_with("lombok-1.18.32.jar"));
        let p = temp("proj");
        std::fs::create_dir_all(p.join("svc")).unwrap();
        std::fs::write(p.join("svc/build.gradle"), "dependencies { compileOnly 'org.projectlombok:lombok' }").unwrap();
        assert!(uses_lombok(&p));
        std::fs::write(p.join("svc/build.gradle"), "plugins { id 'java' }").unwrap();
        assert!(!uses_lombok(&p));
        let _ = std::fs::remove_dir_all(&g);
        let _ = std::fs::remove_dir_all(&p);
    }
}
