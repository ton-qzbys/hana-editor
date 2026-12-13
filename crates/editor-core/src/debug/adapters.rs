//! The two debug adapters, pinned like the language helpers: never "latest", checked by SHA-256, tried on our site's mirror first and
//! at the original address second (`lsp::mirror`). Both are small: the java-debug plugin is one 3 MB jar that the Java helper loads,
//! and js-debug (the adapter of VS Code) is a 1.2 MB archive that runs on the private Node the web helpers already use.
use crate::error::EditorError;
use crate::lsp::{java, mirror, web};
use std::path::{Path, PathBuf};

pub const JAVA_DEBUG_VERSION: &str = "0.53.1";
pub const JAVA_DEBUG_URL: &str =
    "https://repo1.maven.org/maven2/com/microsoft/java/com.microsoft.java.debug.plugin/0.53.1/com.microsoft.java.debug.plugin-0.53.1.jar";
pub const JAVA_DEBUG_SHA256: &str = "4f4778d452a6a0665536f43ce4e32403a24be6593336b80dc85a322912859e24";

pub const JS_DEBUG_VERSION: &str = "1.117.0";
pub const JS_DEBUG_URL: &str = "https://github.com/microsoft/vscode-js-debug/releases/download/v1.117.0/js-debug-dap-v1.117.0.tar.gz";
pub const JS_DEBUG_SHA256: &str = "ad8d04ede9d4b75cc290fd5438a65047a06f786d04f604b6112485b36f090772";

fn dir(data: &Path) -> PathBuf {
    data.join("debug")
}

/// The java-debug plugin jar, when it is installed (the Java helper loads it as an OSGi bundle at its start).
pub fn java_bundle(data: &Path) -> Option<PathBuf> {
    let jar = dir(data)
        .join(format!("java-debug-{JAVA_DEBUG_VERSION}"))
        .join(format!("com.microsoft.java.debug.plugin-{JAVA_DEBUG_VERSION}.jar"));
    jar.is_file().then_some(jar)
}

/// `dapDebugServer.js` of the installed js-debug.
pub fn js_debug_server(data: &Path) -> Option<PathBuf> {
    let f = dir(data).join(format!("js-debug-{JS_DEBUG_VERSION}")).join("js-debug").join("src").join("dapDebugServer.js");
    f.is_file().then_some(f)
}

fn fetch(
    data: &Path,
    mirror_base: Option<&str>,
    url: &str,
    sha256: &str,
    file: &str,
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<PathBuf, EditorError> {
    let dest = dir(data).join("downloads").join(file);
    mirror::download_chain(&mirror::addresses(mirror_base, url), &dest, &mirror::Check::Hex(sha256.into()), progress)
        .map_err(|(key, hosts)| EditorError::Internal(if hosts.is_empty() { key.to_string() } else { format!("{key}:{hosts}") }))?;
    Ok(dest)
}

/// Installs the java-debug jar when it is missing. `Ok(true)` = it was installed now (a running Java helper must restart to load it).
pub fn ensure_java_bundle(data: &Path, mirror_base: Option<&str>, progress: &dyn Fn(u64)) -> Result<bool, EditorError> {
    if java_bundle(data).is_some() {
        return Ok(false);
    }
    let jar = fetch(data, mirror_base, JAVA_DEBUG_URL, JAVA_DEBUG_SHA256, "java-debug.jar", &|d, t| {
        progress(d * 100 / t.unwrap_or(d.max(1)).max(1))
    })?;
    let to = dir(data).join(format!("java-debug-{JAVA_DEBUG_VERSION}"));
    std::fs::create_dir_all(&to).map_err(|_| EditorError::Internal("engine.lsp.installFailed".into()))?;
    std::fs::rename(&jar, to.join(format!("com.microsoft.java.debug.plugin-{JAVA_DEBUG_VERSION}.jar")))
        .or_else(|_| std::fs::copy(&jar, to.join(format!("com.microsoft.java.debug.plugin-{JAVA_DEBUG_VERSION}.jar"))).map(|_| ()))
        .map_err(|_| EditorError::Internal("engine.lsp.installFailed".into()))?;
    Ok(true)
}

/// The private JDK (also the Java helper's runtime; java-debug needs `jdk.jdi`). Normally the first Java file has downloaded it
/// already; it is fetched here only when the owner chose a runtime by hand. `Ok(true)` = installed now, so a running helper must restart.
pub fn ensure_debug_jdk(data: &Path, mirror_base: Option<&str>, progress: &dyn Fn(u64)) -> Result<bool, EditorError> {
    if java::jdk_java(data).is_some() {
        return Ok(false);
    }
    let asset = java::jdk_asset();
    let file = if asset.url.ends_with(".zip") { "jdk.zip" } else { "jdk.tar.gz" };
    let archive = fetch(data, mirror_base, asset.url, asset.sha256, file, &|d, t| progress(d * 100 / t.unwrap_or(d.max(1)).max(1)))?;
    let r = java::install_jdk(&archive, data);
    let _ = std::fs::remove_file(&archive);
    r.map_err(|k| EditorError::Internal(k.into()))?;
    Ok(true)
}

/// Installs js-debug when it is missing.
pub fn ensure_js_debug(data: &Path, mirror_base: Option<&str>, progress: &dyn Fn(u64)) -> Result<(), EditorError> {
    if js_debug_server(data).is_some() {
        return Ok(());
    }
    let tgz = fetch(data, mirror_base, JS_DEBUG_URL, JS_DEBUG_SHA256, "js-debug.tar.gz", &|d, t| {
        progress(d * 100 / t.unwrap_or(d.max(1)).max(1))
    })?;
    let to = dir(data).join(format!("js-debug-{JS_DEBUG_VERSION}"));
    let tmp = to.with_extension("new");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|_| EditorError::Internal("engine.lsp.installFailed".into()))?;
    let ok = java::unpack(&tgz, &tmp).is_ok() && tmp.join("js-debug").join("src").join("dapDebugServer.js").is_file();
    let _ = std::fs::remove_file(&tgz);
    if !ok {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(EditorError::Internal("engine.lsp.installFailed".into()));
    }
    let _ = std::fs::remove_dir_all(&to);
    std::fs::rename(&tmp, &to).map_err(|_| EditorError::Internal("engine.lsp.installFailed".into()))
}

/// The private Node (shared with the web helpers); downloaded here when only the debugger needs it.
pub fn ensure_node(data: &Path, mirror_base: Option<&str>, progress: &dyn Fn(u64)) -> Result<PathBuf, EditorError> {
    if let Some(n) = web::node_exe(data) {
        return Ok(n);
    }
    let asset = web::node_asset();
    let file = if asset.url.ends_with(".zip") { "node.zip" } else { "node.tar.gz" };
    let archive = fetch(data, mirror_base, asset.url, asset.sha256, file, &|d, t| progress(d * 100 / t.unwrap_or(d.max(1)).max(1)))?;
    let r = web::install_node(&archive, data, true);
    let _ = std::fs::remove_file(&archive);
    r.map_err(|k| EditorError::Internal(k.into()))?;
    web::node_exe(data).ok_or_else(|| EditorError::Internal("engine.lsp.installFailed".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pins_are_real_hashes_of_the_right_shape() {
        for h in [JAVA_DEBUG_SHA256, JS_DEBUG_SHA256] {
            assert_eq!(h.len(), 64);
            assert!(h.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        }
        assert!(JAVA_DEBUG_URL.contains(JAVA_DEBUG_VERSION) && JS_DEBUG_URL.contains(JS_DEBUG_VERSION));
    }

    #[test]
    fn nothing_is_installed_in_an_empty_data_folder() {
        let d = tempfile::tempdir().unwrap();
        assert!(java_bundle(d.path()).is_none() && js_debug_server(d.path()).is_none());
    }
}
