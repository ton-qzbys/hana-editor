//! Which program answers which language, where to find it, and how to start it. A program that is not there is not an error:
//! the state is "missing" with a `words` key that says what to install (Settings › Language helpers shows it).
use super::rpc::Client;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

/// The four helper families, in the order Settings shows them.
pub const HELPERS: &[&str] = &["java", "typescript", "html", "css"];

/// Find a program by name in the project's `node_modules/.bin` (when `root` is given) and on `PATH`; on Windows tries the
/// `.cmd` / `.exe` / `.bat` forms npm leaves behind.
pub fn find_program(name: &str, root: Option<&Path>) -> Option<PathBuf> {
    let exts: &[&str] = if cfg!(windows) { &[".cmd", ".exe", ".bat", ""] } else { &[""] };
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(r) = root {
        dirs.push(r.join("node_modules").join(".bin"));
    }
    if let Some(p) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&p));
    }
    dirs.iter().flat_map(|d| exts.iter().map(move |e| d.join(format!("{name}{e}")))).find(|p| p.is_file())
}

/// The folder a file belongs to for its helper: the nearest ancestor with a project marker, else the file's own folder.
pub fn project_root(helper: &str, file: &Path) -> PathBuf {
    let markers: &[&str] = match helper {
        "java" => &["settings.gradle", "settings.gradle.kts", "build.gradle", "build.gradle.kts", "pom.xml"],
        _ => &["tsconfig.json", "package.json", ".git"],
    };
    let mut dir = file.parent();
    // for Gradle the outermost settings file wins (a multi-module build is one workspace)
    let mut found: Option<PathBuf> = None;
    while let Some(d) = dir {
        if markers.iter().any(|m| d.join(m).exists()) {
            found = Some(d.to_path_buf());
            if helper != "java" {
                break;
            }
        }
        dir = d.parent();
    }
    found.unwrap_or_else(|| file.parent().unwrap_or(file).to_path_buf())
}

/// `(program, args)` for a helper, or the `words` key why it cannot start.
pub fn command_for(helper: &str, root: &Path) -> Result<(PathBuf, Vec<String>), &'static str> {
    match helper {
        "typescript" => {
            if find_program("node", None).is_none() {
                return Err("engine.lsp.nodeMissing");
            }
            find_program("typescript-language-server", Some(root)).map(|p| (p, vec!["--stdio".into()])).ok_or("engine.lsp.tsMissing")
        }
        "html" => {
            find_program("vscode-html-language-server", Some(root)).map(|p| (p, vec!["--stdio".into()])).ok_or("engine.lsp.htmlMissing")
        }
        "css" => find_program("vscode-css-language-server", Some(root)).map(|p| (p, vec!["--stdio".into()])).ok_or("engine.lsp.cssMissing"),
        _ => Err("engine.lsp.javaMissing"),
    }
}

/// Start the process and wrap its stdio in a [`Client`].
pub fn spawn(program: &Path, args: &[String], cwd: &Path, env: &[(String, String)]) -> Result<Arc<Client>, String> {
    let mut cmd = Command::new(program);
    cmd.args(args).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: never a console flash on the owner's screen
    }
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let stdin = child.stdin.take().ok_or("no stdin")?;
    let stdout = child.stdout.take().ok_or("no stdout")?;
    Ok(Client::new(stdout, stdin, Some(child)))
}

/// Memory of a process in MB (Linux `/proc`, Windows `tasklist`, Mac `ps`); `None` when the system will not say.
pub fn process_ram_mb(pid: u32) -> Option<f64> {
    if cfg!(target_os = "linux") {
        let s = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        let kb: f64 = s.lines().find(|l| l.starts_with("VmRSS:"))?.split_whitespace().nth(1)?.parse().ok()?;
        return Some(kb / 1024.0);
    }
    if cfg!(windows) {
        let out = Command::new("tasklist").args(["/FI", &format!("PID eq {pid}"), "/FO", "CSV", "/NH"]).output().ok()?;
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        let mem = text.split("\",\"").nth(4)?.trim_end_matches(['"', '\r', '\n', ' ']).replace([',', ' ', 'K'], "");
        return mem.parse::<f64>().ok().map(|k| k / 1024.0);
    }
    let out = Command::new("ps").args(["-o", "rss=", "-p", &pid.to_string()]).output().ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().ok().map(|k| k / 1024.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_is_the_nearest_marker_or_the_outermost_gradle_settings() {
        let d = std::env::temp_dir().join(format!("hana-editor-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let sub = d.join("svc/src/main/java/a");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(d.join("settings.gradle"), "").unwrap();
        std::fs::write(d.join("svc/build.gradle"), "").unwrap();
        std::fs::write(d.join("svc/package.json"), "{}").unwrap();
        let f = sub.join("A.java");
        assert_eq!(project_root("java", &f), d);
        assert_eq!(project_root("typescript", &f), d.join("svc"));
        assert_eq!(project_root("css", &d.join("zzz/none.css")), d.join("zzz"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn missing_programs_say_why() {
        let none = std::env::temp_dir().join("hana-editor-no-root");
        assert_eq!(command_for("java", &none).unwrap_err(), "engine.lsp.javaMissing");
        if find_program("vscode-html-language-server", None).is_none() {
            assert_eq!(command_for("html", &none).unwrap_err(), "engine.lsp.htmlMissing");
        }
    }
}
