//! The Java helper: Eclipse JDT LS, downloaded once into the data folder, run by a PRIVATE Java runtime the Editor downloads next to
//! it (Eclipse Temurin JRE 25, like vscode-java's embedded JRE), so the helper never depends on which Java is installed. The
//! project's own Java (the L4 chip) is only the project runtime and Gradle's Java, passed in `initializationOptions`. Lombok is a
//! `-javaagent` when the project uses it.
use crate::jdk;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// One pinned milestone of Eclipse JDT LS (never "latest") and its SHA-256 (the `.sha256` file next to it on download.eclipse.org).
/// 1.62 and newer need Java 25 to start, which the private runtime below is. Update the pins together with the Settings line
/// (`settings.helpers.javaVersion` in the i18n catalogs) and `docs/areas/language-helpers.md`.
pub const JDTLS_VERSION: &str = "1.64.0";
pub const JDTLS_URL: &str = "https://download.eclipse.org/jdtls/milestones/1.64.0/jdt-language-server-1.64.0-202612071418.tar.gz";
pub const JDTLS_SHA256: &str = "3621cbc4649c676873676bfde8bcf07bf3ed08da19e04bd98ab8aff5debdf6fd";

/// The private runtime: Eclipse Temurin JRE 25, one pinned build per platform from the Adoptium GitHub release, with the SHA-256
/// Adoptium publishes in the `.sha256.txt` file beside each archive.
pub const RUNTIME_VERSION: &str = "25.0.5+8";
pub struct Asset {
    pub url: &'static str,
    pub sha256: &'static str,
}
macro_rules! jre {
    ($file:literal, $sha:literal) => {
        Asset { url: concat!("https://github.com/adoptium/temurin25-binaries/releases/download/jdk-25.0.5%2B8/", $file), sha256: $sha }
    };
}
pub fn runtime_asset() -> Asset {
    if cfg!(windows) {
        jre!("OpenJDK25U-jre_x64_windows_hotspot_25.0.5_8.zip", "da78d54a2fcdbba1e92d5e3f07dd30236f96297891c4a21a781c3f38f5c0beae")
    } else if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            jre!("OpenJDK25U-jre_aarch64_mac_hotspot_25.0.5_8.tar.gz", "72ebd76b502c849e88dea39afae51baf5f82f2b5b1b6389c28ea707b20451bce")
        } else {
            jre!("OpenJDK25U-jre_x64_mac_hotspot_25.0.5_8.tar.gz", "806902c796c670969b7b27df73b8f0fe0924a61bd65083aa53064115e49cab2d")
        }
    } else if cfg!(target_arch = "aarch64") {
        jre!("OpenJDK25U-jre_aarch64_linux_hotspot_25.0.5_8.tar.gz", "963931723891302ebb2687178532c3d793d71e2577cd058061c7efb396140a86")
    } else {
        jre!("OpenJDK25U-jre_x64_linux_hotspot_25.0.5_8.tar.gz", "6fac98f0c8202efc3135a9e9e42aa61963ec42d1c5cbb40caf231e7b14a24ef6")
    }
}

macro_rules! jdk {
    ($file:literal, $sha:literal) => {
        Asset { url: concat!("https://github.com/adoptium/temurin25-binaries/releases/download/jdk-25.0.5%2B8/", $file), sha256: $sha }
    };
}
/// The full JDK build of the same Temurin release, for Debug: java-debug needs `jdk.jdi`, which the JRE build does not have.
/// Downloaded on the first debug session only (about 80 MB more than the JRE); once it is there the Java helper runs on it.
pub fn jdk_asset() -> Asset {
    jdk_assets()
        .into_iter()
        .find(|(p, a)| {
            *p == if cfg!(windows) {
                "windows"
            } else if cfg!(target_os = "macos") {
                "mac"
            } else {
                "linux"
            } && a.url.contains(if cfg!(target_arch = "aarch64") { "_aarch64_" } else { "_x64_" })
        })
        .map(|(_, a)| a)
        .unwrap_or_else(|| jdk_assets().remove(1).1)
}

/// The pinned JDK of every platform, for the helper manifest and the site mirror.
pub fn jdk_assets() -> Vec<(&'static str, Asset)> {
    vec![
        (
            "windows",
            jdk!("OpenJDK25U-jdk_x64_windows_hotspot_25.0.5_8.zip", "636bdc13dc649ddc7d5921c5c7d23cca6e44fd19d662b45cc9c02135a6c96c42"),
        ),
        (
            "linux",
            jdk!("OpenJDK25U-jdk_x64_linux_hotspot_25.0.5_8.tar.gz", "68982529869257d0ee6b824ec5aa270ff8b118bb438670da0b97ebdab178d7fb"),
        ),
        (
            "linux",
            jdk!(
                "OpenJDK25U-jdk_aarch64_linux_hotspot_25.0.5_8.tar.gz",
                "bb5b2ded252f21c6090cf780b0a408ad0d83bbb557e702955643557f13231880"
            ),
        ),
        ("mac", jdk!("OpenJDK25U-jdk_x64_mac_hotspot_25.0.5_8.tar.gz", "32cd4d2151c91aa00d0fc911edfd05245ed40fa6b1aa894d5f35c928cd67a59d")),
        (
            "mac",
            jdk!("OpenJDK25U-jdk_aarch64_mac_hotspot_25.0.5_8.tar.gz", "36dc14d797aaff6d89aab302cd053fdba6207dfdcf772052fa7b023a94b0e857"),
        ),
    ]
}

/// `<data>/jdtls-runtime/jdk-25.0.5_8/`: the JDK that Debug downloads.
pub fn jdk_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("jdtls-runtime").join(format!("jdk-{}", RUNTIME_VERSION.replace('+', "_")))
}

/// The debug JDK's `java`, when it is installed.
pub fn jdk_java(data_dir: &Path) -> Option<PathBuf> {
    find_java(&jdk_dir(data_dir))
}

/// The pinned runtime of every platform with its platform name, for the helper manifest and the site mirror.
pub fn runtime_assets() -> Vec<(&'static str, Asset)> {
    vec![
        (
            "windows",
            jre!("OpenJDK25U-jre_x64_windows_hotspot_25.0.5_8.zip", "da78d54a2fcdbba1e92d5e3f07dd30236f96297891c4a21a781c3f38f5c0beae"),
        ),
        (
            "linux",
            jre!("OpenJDK25U-jre_x64_linux_hotspot_25.0.5_8.tar.gz", "6fac98f0c8202efc3135a9e9e42aa61963ec42d1c5cbb40caf231e7b14a24ef6"),
        ),
        (
            "linux",
            jre!(
                "OpenJDK25U-jre_aarch64_linux_hotspot_25.0.5_8.tar.gz",
                "963931723891302ebb2687178532c3d793d71e2577cd058061c7efb396140a86"
            ),
        ),
        ("mac", jre!("OpenJDK25U-jre_x64_mac_hotspot_25.0.5_8.tar.gz", "806902c796c670969b7b27df73b8f0fe0924a61bd65083aa53064115e49cab2d")),
        (
            "mac",
            jre!("OpenJDK25U-jre_aarch64_mac_hotspot_25.0.5_8.tar.gz", "72ebd76b502c849e88dea39afae51baf5f82f2b5b1b6389c28ea707b20451bce"),
        ),
    ]
}

/// What an archive holds: the helper itself or a Java runtime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Jdtls,
    Runtime,
    /// A Node runtime (the web helpers).
    Node,
    /// A folder with `node_modules/` holding the web helpers.
    Web,
}

pub fn install_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("jdtls")
}

/// The launcher jar inside an installed JDT LS, if it is installed.
pub fn launcher_jar(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir.join("plugins")).ok()?.flatten().map(|e| e.path()).find(|p| {
        p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("org.eclipse.equinox.launcher_") && n.ends_with(".jar"))
    })
}

/// `<data>/jdtls-runtime/<version>/`; a runtime the owner chose by hand (another build) goes to `custom`.
pub fn runtime_dir(data_dir: &Path, version: &str) -> PathBuf {
    data_dir.join("jdtls-runtime").join(version.replace('+', "_"))
}

/// The `java` program inside an unpacked runtime (`bin/java`, or `Contents/Home/bin/java` on a Mac), searched a few levels down.
pub fn find_java(dir: &Path) -> Option<PathBuf> {
    let exe = if cfg!(windows) { "java.exe" } else { "java" };
    fn walk(d: &Path, exe: &str, depth: u32) -> Option<PathBuf> {
        let direct = d.join("bin").join(exe);
        if direct.is_file() {
            return Some(direct);
        }
        if depth == 0 {
            return None;
        }
        std::fs::read_dir(d).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).find_map(|p| walk(&p, exe, depth - 1))
    }
    walk(dir, exe, 3)
}

/// The private runtime's `java`: the debug JDK when Debug has downloaded it (it can do everything the JRE can, and Debug needs it),
/// else the pinned JRE, else one the owner chose by hand.
pub fn runtime_java(data_dir: &Path) -> Option<PathBuf> {
    jdk_java(data_dir)
        .or_else(|| find_java(&runtime_dir(data_dir, RUNTIME_VERSION)))
        .or_else(|| find_java(&runtime_dir(data_dir, "custom")))
}

/// Installs the debug JDK from an archive into its own folder.
pub fn install_jdk(archive: &Path, data_dir: &Path) -> Result<(), &'static str> {
    install_archive_as(archive, &jdk_dir(data_dir), Kind::Runtime)
}

/// The pinned helper (or one the owner chose by hand) is unpacked. An install from before this version has no marker and counts as
/// missing, so the pinned one is downloaded over it; the old workspace folders stay and are harmless.
pub fn jdtls_installed(data_dir: &Path) -> bool {
    let dir = install_dir(data_dir);
    launcher_jar(&dir).is_some()
        && matches!(std::fs::read_to_string(dir.join(".hana-version")).as_deref().map(str::trim), Ok(v) if v == JDTLS_VERSION || v == "custom")
}

pub fn runtime_installed(data_dir: &Path) -> bool {
    runtime_java(data_dir).is_some()
}

/// Both parts are there: the Java helper can start.
pub fn installed(data_dir: &Path) -> bool {
    jdtls_installed(data_dir) && runtime_installed(data_dir)
}

/// Download `url` to `dest`, telling `progress(done, total)` as it goes.
pub fn download(url: &str, dest: &Path, progress: &dyn Fn(u64, Option<u64>)) -> Result<(), String> {
    let resp = crate::net::agent(url).get(url).call().map_err(|e| e.to_string())?;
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

/// SHA-256 of some bytes, lower-case hex (tests).
#[cfg(test)]
pub fn sha256_bytes(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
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

/// The names inside an archive (`.zip` or `.tar.gz`), or None when it cannot be read.
pub(super) fn entry_names(archive: &Path) -> Option<Vec<String>> {
    let file = std::fs::File::open(archive).ok()?;
    if archive.to_string_lossy().to_ascii_lowercase().ends_with(".zip") {
        let z = zip::ZipArchive::new(file).ok()?;
        Some(z.file_names().map(String::from).collect())
    } else {
        let mut a = tar::Archive::new(flate2::read::GzDecoder::new(file));
        let mut names = vec![];
        for e in a.entries().ok()? {
            names.push(e.ok()?.path().ok()?.to_string_lossy().replace('\\', "/"));
        }
        Some(names)
    }
}

/// Is this the helper (`plugins/org.eclipse.equinox.launcher_*.jar`) or a Java runtime (`<folder>/bin/java`)? None = neither.
pub fn archive_kind(archive: &Path) -> Option<Kind> {
    let names = entry_names(archive)?;
    if names.iter().any(|n| n.starts_with("plugins/org.eclipse.equinox.launcher_") && n.ends_with(".jar")) {
        return Some(Kind::Jdtls);
    }
    // the Windows archive has `bin/java.exe`, the others `bin/java`; the check after unpacking is the real one
    if names.iter().any(|n| n.ends_with("bin/java") || n.ends_with("bin/java.exe")) {
        return Some(Kind::Runtime);
    }
    let n = |s: &str| s.trim_start_matches("./").to_string();
    if names.iter().any(|x| n(x).starts_with("node_modules/typescript-language-server/")) {
        return Some(Kind::Web);
    }
    // official Node archives: `node-vX-<os>/bin/node` (Unix) or `node-vX-win-x64/node.exe`
    if names.iter().any(|x| x.ends_with("/bin/node") || x.ends_with("/node.exe") || x == "node.exe") {
        return Some(Kind::Node);
    }
    None
}

pub(crate) fn unpack(archive: &Path, tmp: &Path) -> Result<(), ()> {
    let file = std::fs::File::open(archive).map_err(|_| ())?;
    if archive.to_string_lossy().to_ascii_lowercase().ends_with(".zip") {
        zip::ZipArchive::new(file).and_then(|mut z| z.extract(tmp)).map_err(|_| ())
    } else {
        tar::Archive::new(flate2::read::GzDecoder::new(file)).unpack(tmp).map_err(|_| ())
    }
}

/// Unpack a `.tar.gz` or `.zip` into `dest` (replacing what was there). `kind` says what it must hold: the helper (`plugins/org.eclipse.equinox.launcher_*.jar`)
/// or a Java runtime (a `bin/java` inside).
pub fn install_archive_as(archive: &Path, dest: &Path, kind: Kind) -> Result<(), &'static str> {
    let tmp = dest.with_extension("new");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|_| "engine.lsp.installFailed")?;
    let ok = unpack(archive, &tmp).is_ok()
        && match kind {
            Kind::Jdtls => launcher_jar(&tmp).is_some(),
            Kind::Runtime => find_java(&tmp).is_some(),
            Kind::Node => super::web::find_node(&tmp).is_some(),
            Kind::Web => tmp.join("node_modules/typescript-language-server/package.json").is_file(),
        };
    if !ok {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err("engine.lsp.badArchive");
    }
    let _ = std::fs::remove_dir_all(dest);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|_| "engine.lsp.installFailed")?;
    }
    std::fs::rename(&tmp, dest).map_err(|_| "engine.lsp.installFailed")
}

/// The helper from an archive; marks it as the pinned version (`pinned`) or as one the owner chose (`custom`).
pub fn install_jdtls(archive: &Path, data_dir: &Path, pinned: bool) -> Result<(), &'static str> {
    let dir = install_dir(data_dir);
    install_archive_as(archive, &dir, Kind::Jdtls)?;
    std::fs::write(dir.join(".hana-version"), if pinned { JDTLS_VERSION } else { "custom" }).map_err(|_| "engine.lsp.installFailed")
}

/// The private runtime from an archive, into the pinned folder (`pinned`) or `custom`.
pub fn install_runtime(archive: &Path, data_dir: &Path, pinned: bool) -> Result<(), &'static str> {
    install_archive_as(archive, &runtime_dir(data_dir, if pinned { RUNTIME_VERSION } else { "custom" }), Kind::Runtime)
}

/// Install either kind by looking inside the archive; a wrong file answers `engine.lsp.badArchive`.
pub fn install_any(archive: &Path, data_dir: &Path, pinned: bool) -> Result<Kind, &'static str> {
    match archive_kind(archive) {
        Some(Kind::Jdtls) => install_jdtls(archive, data_dir, pinned).map(|_| Kind::Jdtls),
        Some(Kind::Runtime) => install_runtime(archive, data_dir, pinned).map(|_| Kind::Runtime),
        _ => Err("engine.lsp.badArchive"),
    }
}

/// The project's Java (the L4 chip: the user's saved choice, else what the build files ask for) as `(home, major)`, if there is one.
/// It is the Java for Gradle and for the project's own compile settings, never the Java that runs the helper.
pub fn project_java(data_dir: &Path, root: &Path, env: &jdk::Env) -> Option<(String, u32)> {
    let saved: Option<String> = std::fs::read_to_string(data_dir.join("java-projects.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v[root.to_string_lossy().to_string()].as_str().map(String::from));
    let jdks = jdk::discover(env);
    let home = jdk::overview(jdks.clone(), jdk::wanted_in(root).map(|(n, _)| n), saved.as_deref(), None).project_java?;
    let major = jdks.iter().find(|j| j.path == home).and_then(|j| jdk::major(&j.version)).unwrap_or(0);
    Some((home, major))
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
pub fn launch(data_dir: &Path, root: &Path, lombok: Option<&Path>) -> Option<(PathBuf, Vec<String>)> {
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
    // behind a proxy the helper's own downloads (Maven Central through Gradle) need it too: only when one is set
    args.extend(crate::net::java_proxy_options());
    args.extend([
        "-jar".into(),
        jar.to_string_lossy().into(),
        "-configuration".into(),
        dir.join(config_dir_name()).to_string_lossy().into(),
        "-data".into(),
        workspace.to_string_lossy().into(),
    ]);
    Some((runtime_java(data_dir)?, args))
}

/// The name JDT LS gives a Java of this major version (`JavaSE-1.8`, `JavaSE-17`).
pub fn runtime_name(major: u32) -> String {
    if major <= 8 {
        "JavaSE-1.8".into()
    } else {
        format!("JavaSE-{major}")
    }
}

/// `initializationOptions` for `initialize`: Gradle import on, Lombok support on. The project's Java is both Gradle's Java and the
/// project runtime (`java.configuration.runtimes`), so a Java 8, 11, 17 or 21 project compiles against its own libraries while the
/// private runtime runs the helper.
pub fn init_options(project_java: Option<&(String, u32)>, gradle_jvm_args: &[String]) -> Value {
    let mut gradle = json!({"enabled": true});
    if !gradle_jvm_args.is_empty() {
        gradle["jvmArguments"] = json!(gradle_jvm_args.join(" "));
    }
    let mut java = json!({
        "jdt": {"ls": {"lombokSupport": {"enabled": true}}},
        "configuration": {"updateBuildConfiguration": "automatic"},
        "autobuild": {"enabled": true}
    });
    if let Some((home, major)) = project_java {
        gradle["java"] = json!({"home": home});
        if *major >= 8 {
            java["configuration"]["runtimes"] = json!([{"name": runtime_name(*major), "path": home, "default": true}]);
        }
    }
    java["import"] = json!({"gradle": gradle});
    json!({"settings": {"java": java}})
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
        install_jdtls(&tgz, &d, true).unwrap();
        assert!(jdtls_installed(&d));
        assert_eq!(archive_kind(&tgz), Some(Kind::Jdtls));

        let d2 = temp("install2");
        let z = d2.join("a.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&z).unwrap());
        w.start_file("plugins/org.eclipse.equinox.launcher_9.jar", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(b"jar").unwrap();
        w.finish().unwrap();
        install_any(&z, &d2, false).unwrap();
        assert!(jdtls_installed(&d2), "a file the owner chose counts as installed");

        let bad = d2.join("bad.zip");
        std::fs::write(&bad, "nope").unwrap();
        assert_eq!(install_any(&bad, &d2, false), Err("engine.lsp.badArchive"));
        assert_eq!(install_archive_as(&bad, &d2.join("x"), Kind::Runtime), Err("engine.lsp.badArchive"));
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

    fn make_runtime_tar_gz(path: &Path) {
        let gz = flate2::write::GzEncoder::new(std::fs::File::create(path).unwrap(), flate2::Compression::fast());
        let mut b = tar::Builder::new(gz);
        let data = b"#!/bin/sh\n";
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(0o755);
        h.set_cksum();
        let name = if cfg!(windows) { "jdk-25.0.5+8-jre/bin/java.exe" } else { "jdk-25.0.5+8-jre/bin/java" };
        b.append_data(&mut h, name, &data[..]).unwrap();
        b.finish().unwrap();
    }

    #[test]
    fn the_private_runtime_installs_next_to_the_helper_and_launches_it() {
        let d = temp("launch");
        let (tgz, jre) = (d.join("a.tar.gz"), d.join("r.tar.gz"));
        make_tar_gz(&tgz);
        make_runtime_tar_gz(&jre);
        assert_eq!(archive_kind(&jre), Some(Kind::Runtime));
        install_any(&tgz, &d, true).unwrap();
        assert!(!installed(&d), "the helper alone is not enough");
        assert!(launch(&d, Path::new("/p/svc"), None).is_none(), "no runtime, no launch");
        assert_eq!(install_any(&jre, &d, true), Ok(Kind::Runtime));
        assert!(installed(&d));
        assert!(runtime_java(&d).unwrap().starts_with(d.join("jdtls-runtime").join("25.0.5_8")));
        let (exe, args) = launch(&d, Path::new("/p/svc"), Some(Path::new("/g/lombok.jar"))).unwrap();
        assert_eq!(exe, runtime_java(&d).unwrap());
        assert!(args.contains(&"-javaagent:/g/lombok.jar".to_string()));
        assert!(args.iter().any(|a| a.contains("jdtls-workspaces")));
        assert!(args.iter().any(|a| a.contains("config_")));
        assert!(launch(&temp("none"), Path::new("/p"), None).is_none());
        // an install from before the pin (no marker) counts as missing; the old workspaces stay
        std::fs::remove_file(install_dir(&d).join(".hana-version")).unwrap();
        assert!(!jdtls_installed(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_project_java_is_passed_as_the_project_runtime_and_gradle_java() {
        let none = init_options(None, &[]);
        assert!(none["settings"]["java"]["configuration"].get("runtimes").is_none());
        let o = init_options(Some(&("/jdk/17".into(), 17)), &["-Dhttps.proxyHost=p".to_string(), "-Dhttps.proxyPort=3128".to_string()]);
        assert_eq!(o["settings"]["java"]["configuration"]["runtimes"][0]["name"], "JavaSE-17");
        assert_eq!(o["settings"]["java"]["configuration"]["runtimes"][0]["path"], "/jdk/17");
        assert_eq!(o["settings"]["java"]["import"]["gradle"]["java"]["home"], "/jdk/17");
        assert_eq!(o["settings"]["java"]["import"]["gradle"]["jvmArguments"], "-Dhttps.proxyHost=p -Dhttps.proxyPort=3128");
        assert!(none["settings"]["java"]["import"]["gradle"].get("jvmArguments").is_none());
        assert_eq!(runtime_name(8), "JavaSE-1.8");
        assert_eq!(runtime_name(11), "JavaSE-11");
        assert!(runtime_asset().url.contains("25.0.5") && runtime_asset().sha256.len() == 64);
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
