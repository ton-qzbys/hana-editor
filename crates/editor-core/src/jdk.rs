//! L4: finding the JDKs on the machine, what a Gradle project asks for, and the one Java the project uses.
//! Pure functions over an `Env` snapshot so the tests need no real JDK; `Env::real()` reads the machine.
use crate::contract::{JavaOverview, JavaUse, Jdk};
use regex::Regex;
use std::path::{Path, PathBuf};
use std::process::Command;

/// What discovery looks at: the environment of the machine, copied so a test can fake it.
#[derive(Debug, Clone, Default)]
pub struct Env {
    pub java_home: Option<PathBuf>,
    pub path_dirs: Vec<PathBuf>,
    pub home: Option<PathBuf>,
    /// `C:\Program Files`, `C:\Program Files (x86)` (Windows), or `/usr/lib/jvm` style roots.
    pub vendor_roots: Vec<PathBuf>,
}

impl Env {
    pub fn real() -> Env {
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from);
        let mut vendor_roots = vec![];
        if cfg!(windows) {
            for v in ["ProgramFiles", "ProgramFiles(x86)"] {
                if let Some(p) = std::env::var_os(v) {
                    let p = PathBuf::from(p);
                    for sub in
                        ["Java", "Eclipse Adoptium", "Microsoft", "Zulu", "Amazon Corretto", "BellSoft", "Semeru", "Eclipse Foundation"]
                    {
                        vendor_roots.push(p.join(sub));
                    }
                }
            }
        } else {
            vendor_roots.push(PathBuf::from("/usr/lib/jvm"));
            vendor_roots.push(PathBuf::from("/Library/Java/JavaVirtualMachines"));
        }
        Env {
            java_home: std::env::var_os("JAVA_HOME").map(PathBuf::from),
            path_dirs: std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default(),
            home,
            vendor_roots,
        }
    }
}

fn java_exe(home: &Path) -> PathBuf {
    home.join("bin").join(if cfg!(windows) { "java.exe" } else { "java" })
}

/// `17.0.11` → 17, `1.8.0_392` → 8, `21` → 21.
pub fn major(version: &str) -> Option<u32> {
    let mut parts = version.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty());
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        parts.next()?.parse().ok()
    } else {
        Some(first)
    }
}

fn release_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=').map(|v| v.trim().trim_matches('"').to_string()))
}

/// Reads a JDK folder's `release` file. `None` when it has no `bin/java` or no readable version.
pub fn read_jdk(home: &Path) -> Option<Jdk> {
    if !java_exe(home).exists() {
        return None;
    }
    let text = std::fs::read_to_string(home.join("release")).ok()?;
    let version = release_value(&text, "JAVA_VERSION")?;
    let implementor = release_value(&text, "IMPLEMENTOR").unwrap_or_default();
    Some(Jdk { path: home.to_string_lossy().into_owned(), version, vendor: vendor_name(&implementor, home) })
}

fn vendor_name(implementor: &str, home: &Path) -> String {
    let all = format!("{implementor} {}", home.to_string_lossy()).to_lowercase();
    for (needle, name) in [
        ("temurin", "Temurin"),
        ("adoptium", "Temurin"),
        ("oracle", "Oracle"),
        ("microsoft", "Microsoft"),
        ("zulu", "Zulu"),
        ("azul", "Zulu"),
        ("corretto", "Corretto"),
        ("amazon", "Corretto"),
        ("bellsoft", "Liberica"),
        ("liberica", "Liberica"),
        ("semeru", "Semeru"),
        ("openjdk", "OpenJDK"),
    ] {
        if all.contains(needle) {
            return name.into();
        }
    }
    if implementor.is_empty() {
        "JDK".into()
    } else {
        implementor.into()
    }
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default()
}

/// Every JDK found: JAVA_HOME, PATH, `~/.jdks`, `~/.gradle/jdks`, vendor folders, scoop, SDKMAN. Sorted by version, newest last; no duplicates.
pub fn discover(env: &Env) -> Vec<Jdk> {
    let mut homes: Vec<PathBuf> = vec![];
    if let Some(h) = &env.java_home {
        homes.push(h.clone());
    }
    for d in &env.path_dirs {
        if d.file_name().map(|n| n == "bin").unwrap_or(false) {
            if let Some(p) = d.parent() {
                homes.push(p.to_path_buf());
            }
        }
    }
    if let Some(home) = &env.home {
        for sub in [".jdks", ".gradle/jdks", ".sdkman/candidates/java"] {
            homes.extend(subdirs(&home.join(sub)));
        }
        for app in subdirs(&home.join("scoop").join("apps")) {
            if app
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase().contains("jdk") || n.to_string_lossy().contains("java"))
                .unwrap_or(false)
            {
                homes.push(app.join("current"));
            }
        }
    }
    for root in &env.vendor_roots {
        for d in subdirs(root) {
            homes.push(d.clone());
            homes.push(d.join("Contents").join("Home"));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut found: Vec<Jdk> = vec![];
    for h in homes {
        let key = std::fs::canonicalize(&h).unwrap_or(h.clone());
        if !seen.insert(key) {
            continue;
        }
        if let Some(j) = read_jdk(&h) {
            found.push(j);
        }
    }
    found.sort_by_key(|j| (major(&j.version).unwrap_or(0), j.path.clone()));
    found
}

/// The Java a Gradle project asks for (`build.gradle(.kts)`): toolchain language version, `jvmToolchain(n)`, source compatibility.
pub fn wanted_java(build_script: &str) -> Option<u32> {
    let pats = [
        r#"JavaLanguageVersion\s*\.\s*of\s*\(\s*["']?(\d+)"#,
        r#"jvmToolchain\s*\(\s*(\d+)"#,
        r#"JavaVersion\s*\.\s*VERSION_(?:1_)?(\d+)"#,
        r#"(?:sourceCompatibility|targetCompatibility)\s*=\s*["']?(?:1\.)?(\d+)"#,
        r#"(?:release|sourceCompatibility)\.set\(\s*(\d+)"#,
    ];
    for p in pats {
        if let Some(c) = Regex::new(p).ok()?.captures(build_script) {
            return c[1].parse().ok();
        }
    }
    None
}

/// Where the wish came from, for the card ("build.gradle › toolchain › languageVersion = 17").
pub fn wanted_in(root: &Path) -> Option<(u32, String)> {
    for name in ["build.gradle", "build.gradle.kts"] {
        if let Ok(text) = std::fs::read_to_string(root.join(name)) {
            if let Some(n) = wanted_java(&text) {
                return Some((n, name.to_string()));
            }
        }
    }
    None
}

/// The version `java -version` prints (to stderr): `openjdk version "11.0.20" ...` → `11.0.20`.
pub fn parse_java_version_output(text: &str) -> Option<String> {
    Regex::new(r#"version\s+"([^"]+)""#).ok()?.captures(text).map(|c| c[1].to_string())
}

/// What a terminal outside the app would run: `java -version` through PATH. `None` when there is no Java on PATH.
pub fn outside_terminal_version() -> Option<String> {
    let out = Command::new("java").arg("-version").output().ok()?;
    parse_java_version_output(&String::from_utf8_lossy(&out.stderr))
        .or_else(|| parse_java_version_output(&String::from_utf8_lossy(&out.stdout)))
}

/// The best installed JDK for a wish: the same major; else the lowest newer one; else none.
pub fn pick_for(jdks: &[Jdk], wants: u32) -> Option<&Jdk> {
    jdks.iter()
        .rfind(|j| major(&j.version) == Some(wants))
        .or_else(|| jdks.iter().filter(|j| major(&j.version).unwrap_or(0) > wants).min_by_key(|j| major(&j.version)))
}

/// Builds the overview. `saved` = the user's own choice for this project; `outside` = `java -version` on PATH.
pub fn overview(jdks: Vec<Jdk>, wants: Option<u32>, saved: Option<&str>, outside: Option<String>) -> JavaOverview {
    let chosen: Option<Jdk> = saved
        .and_then(|p| jdks.iter().find(|j| j.path == p).cloned())
        .or_else(|| wants.and_then(|w| pick_for(&jdks, w).cloned()))
        .or_else(|| if wants.is_none() { jdks.last().cloned() } else { None });
    let fits = |v: &str| wants.map(|w| major(v).map(|m| m >= w).unwrap_or(false)).unwrap_or(true);
    let mut uses = vec![];
    let project_java = chosen.as_ref().map(|j| j.path.clone());
    if let Some(j) = &chosen {
        let ok = fits(&j.version);
        for what in ["helper", "run", "gradle", "terminal"] {
            uses.push(JavaUse { what: what.into(), java: j.version.clone(), ok });
        }
    } else {
        for what in ["helper", "run", "gradle", "terminal"] {
            uses.push(JavaUse { what: what.into(), java: String::new(), ok: false });
        }
    }
    let same = |v: &str| chosen.as_ref().map(|j| major(&j.version) == major(v)).unwrap_or(false);
    match outside {
        Some(v) => uses.push(JavaUse { ok: same(&v) || (chosen.is_none() && fits(&v)), java: v, what: "outside_terminal".into() }),
        None => uses.push(JavaUse { what: "outside_terminal".into(), java: String::new(), ok: false }),
    }
    JavaOverview { jdks, project_java, wants: wants.map(|w| w.to_string()), uses }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_jdk(dir: &Path, name: &str, version: &str, implementor: &str) -> PathBuf {
        let home = dir.join(name);
        std::fs::create_dir_all(home.join("bin")).unwrap();
        std::fs::write(java_exe(&home), "").unwrap();
        std::fs::write(home.join("release"), format!("JAVA_VERSION=\"{version}\"\nIMPLEMENTOR=\"{implementor}\"\n")).unwrap();
        home
    }
    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hana-editor-jdk-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn majors() {
        assert_eq!(major("17.0.11"), Some(17));
        assert_eq!(major("1.8.0_392"), Some(8));
        assert_eq!(major("21"), Some(21));
        assert_eq!(major("x"), None);
    }

    #[test]
    fn wanted_java_reads_every_gradle_style() {
        assert_eq!(wanted_java("java { toolchain { languageVersion = JavaLanguageVersion.of(17) } }"), Some(17));
        assert_eq!(wanted_java("kotlin { jvmToolchain(21) }"), Some(21));
        assert_eq!(wanted_java("sourceCompatibility = '11'"), Some(11));
        assert_eq!(wanted_java("sourceCompatibility = JavaVersion.VERSION_1_8"), Some(8));
        assert_eq!(wanted_java("sourceCompatibility = JavaVersion.VERSION_17"), Some(17));
        assert_eq!(wanted_java("plugins { id 'java' }"), None);
    }

    #[test]
    fn java_version_output() {
        assert_eq!(parse_java_version_output("openjdk version \"11.0.20\" 2023-07-18\nOpenJDK Runtime"), Some("11.0.20".into()));
        assert_eq!(parse_java_version_output("nothing"), None);
    }

    #[test]
    fn discover_finds_every_place_without_duplicates() {
        let d = temp("disc");
        let home = d.join("user");
        let a = fake_jdk(&home.join(".jdks"), "temurin-17.0.11", "17.0.11", "Eclipse Adoptium");
        fake_jdk(&home.join(".gradle").join("jdks"), "jdk-21", "21.0.2", "Oracle Corporation");
        fake_jdk(&d.join("Program Files").join("Java"), "jdk-11", "11.0.20", "Oracle Corporation");
        fake_jdk(&home.join(".sdkman").join("candidates").join("java"), "8.0.392-zulu", "1.8.0_392", "Azul Systems");
        let env = Env {
            java_home: Some(a.clone()), // also found in ~/.jdks: must not repeat
            path_dirs: vec![a.join("bin")],
            home: Some(home),
            vendor_roots: vec![d.join("Program Files").join("Java")],
        };
        let found = discover(&env);
        let versions: Vec<_> = found.iter().map(|j| j.version.clone()).collect();
        assert_eq!(versions, vec!["1.8.0_392", "11.0.20", "17.0.11", "21.0.2"]);
        assert_eq!(found[2].vendor, "Temurin");
        assert_eq!(found[1].vendor, "Oracle");
        assert_eq!(found[0].vendor, "Zulu");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn overview_one_java_and_outside_mismatch() {
        let jdks = vec![
            Jdk { path: "/j/11".into(), version: "11.0.20".into(), vendor: "Oracle".into() },
            Jdk { path: "/j/17".into(), version: "17.0.11".into(), vendor: "Temurin".into() },
        ];
        let o = overview(jdks.clone(), Some(17), None, Some("11.0.20".into()));
        assert_eq!(o.project_java.as_deref(), Some("/j/17"));
        assert!(o.uses.iter().filter(|u| u.what != "outside_terminal").all(|u| u.ok));
        assert!(!o.uses.iter().find(|u| u.what == "outside_terminal").unwrap().ok);
        // the user's own choice wins
        let o = overview(jdks.clone(), Some(17), Some("/j/11"), Some("17.0.11".into()));
        assert_eq!(o.project_java.as_deref(), Some("/j/11"));
        assert!(!o.uses[0].ok, "11 does not satisfy a wish for 17");
        // a wish nobody satisfies leaves no Java and says so
        let o = overview(jdks, Some(21), None, None);
        assert_eq!(o.project_java, None);
        assert!(o.uses.iter().all(|u| !u.ok));
    }

    #[test]
    fn pick_prefers_the_same_major_then_the_next_one_up() {
        let j = |v: &str| Jdk { path: format!("/j/{v}"), version: v.into(), vendor: "x".into() };
        let jdks = vec![j("11.0.1"), j("17.0.1"), j("21.0.1")];
        assert_eq!(pick_for(&jdks, 17).unwrap().version, "17.0.1");
        assert_eq!(pick_for(&jdks, 18).unwrap().version, "21.0.1");
        assert!(pick_for(&jdks, 22).is_none());
    }
}
