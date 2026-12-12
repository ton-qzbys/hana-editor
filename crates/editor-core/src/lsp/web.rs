//! The web helpers (TypeScript/JavaScript, HTML, CSS) on a PC with nothing installed: a PRIVATE Node runtime (pinned Node LTS from
//! nodejs.org, SHA-256 from its `SHASUMS256.txt`) that ALWAYS runs them, even when the PC has Node (never on PATH, never used by the
//! terminal, Run or project scripts), plus pinned npm packages fetched as registry tarballs (sha512 integrity from the lock) and
//! unpacked by us: no `npm install`, no postinstall scripts. The package list is `web_lock.rs`, resolved ahead of time.
//! If the project has `node_modules/typescript`, tsserver uses that one, else the bundled TypeScript.
use super::java::{download, Asset, Kind};
use std::io::Read;
use std::path::{Path, PathBuf};

pub struct Pkg {
    pub path: &'static str,
    pub url: &'static str,
    pub integrity: &'static str,
}

pub use super::web_lock::PKGS;

/// Bump when `PKGS` changes: a new folder, the old one is left alone (it is only disk).
pub const BUNDLE_ID: &str = "1";
pub const NODE_VERSION: &str = "26.15.0";

macro_rules! node {
    ($file:literal, $sha:literal) => {
        Asset { url: concat!("https://nodejs.org/dist/v26.15.0/", $file), sha256: $sha }
    };
}
/// The pinned Node archive for this platform (Windows x64 zip; the others tar.gz).
pub fn node_asset() -> Asset {
    if cfg!(windows) {
        node!("node-v26.15.0-win-x64.zip", "879421a4c4fc4c77a55c8e12ac1e1dadb3c4d4a52292d89d86a853468ba97f53")
    } else if cfg!(target_os = "macos") {
        if cfg!(target_arch = "aarch64") {
            node!("node-v26.15.0-darwin-arm64.tar.gz", "6de622de10ad1bd66a25d6d5d9cef09aafc9b9985a79e83dfa0d52f0c93be406")
        } else {
            node!("node-v26.15.0-darwin-x64.tar.gz", "4cb7bb2d4757f21159359588d340a77df31c6055af4948e0891de910474f7f06")
        }
    } else if cfg!(target_arch = "aarch64") {
        node!("node-v26.15.0-linux-arm64.tar.gz", "7fee839b2ac4e5f1ed4cf56c2e484b317e9ca8e06b7829fa10ba465a98251e67")
    } else {
        node!("node-v26.15.0-linux-x64.tar.gz", "a531f5c08156828506cb0db029ef0ed4c4411482a2961763bcb1408ff2dbc0c0")
    }
}

/// The pinned Node archive of every platform, for the helper manifest and the site mirror.
pub fn node_assets() -> Vec<(&'static str, Asset)> {
    vec![
        ("windows", node!("node-v26.15.0-win-x64.zip", "879421a4c4fc4c77a55c8e12ac1e1dadb3c4d4a52292d89d86a853468ba97f53")),
        ("linux", node!("node-v26.15.0-linux-x64.tar.gz", "a531f5c08156828506cb0db029ef0ed4c4411482a2961763bcb1408ff2dbc0c0")),
        ("linux", node!("node-v26.15.0-linux-arm64.tar.gz", "7fee839b2ac4e5f1ed4cf56c2e484b317e9ca8e06b7829fa10ba465a98251e67")),
        ("mac", node!("node-v26.15.0-darwin-x64.tar.gz", "4cb7bb2d4757f21159359588d340a77df31c6055af4948e0891de910474f7f06")),
        ("mac", node!("node-v26.15.0-darwin-arm64.tar.gz", "6de622de10ad1bd66a25d6d5d9cef09aafc9b9985a79e83dfa0d52f0c93be406")),
    ]
}

pub fn node_dir(data: &Path, version: &str) -> PathBuf {
    data.join("lsp-runtime").join(format!("node-{version}"))
}
pub fn web_dir(data: &Path, id: &str) -> PathBuf {
    data.join("lsp-web").join(id)
}

/// `node` / `node.exe` inside an unpacked Node archive (`<folder>/bin/node`, on Windows `<folder>/node.exe`), a few levels down.
pub fn find_node(dir: &Path) -> Option<PathBuf> {
    fn walk(d: &Path, depth: u32) -> Option<PathBuf> {
        let candidates = if cfg!(windows) { vec![d.join("node.exe")] } else { vec![d.join("bin").join("node")] };
        if let Some(c) = candidates.into_iter().find(|c| c.is_file()) {
            return Some(c);
        }
        if depth == 0 {
            return None;
        }
        std::fs::read_dir(d).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).find_map(|p| walk(&p, depth - 1))
    }
    walk(dir, 2)
}

/// The private Node: the pinned one, else one the owner chose by hand.
pub fn node_exe(data: &Path) -> Option<PathBuf> {
    find_node(&node_dir(data, NODE_VERSION)).or_else(|| find_node(&node_dir(data, "custom")))
}

const COMPLETE: &str = ".complete";

/// The folder of the helpers' `node_modules` parent when the bundle is whole (pinned, else hand-chosen).
pub fn web_root(data: &Path) -> Option<PathBuf> {
    [BUNDLE_ID, "custom"].iter().map(|id| web_dir(data, id)).find(|d| d.join(COMPLETE).is_file())
}

pub fn node_installed(data: &Path) -> bool {
    node_exe(data).is_some()
}
pub fn web_installed(data: &Path) -> bool {
    web_root(data).is_some()
}
/// Both parts are there: every web helper can start.
pub fn installed(data: &Path) -> bool {
    node_installed(data) && web_installed(data)
}

/// Is this package already unpacked (same integrity)?
pub fn pkg_present(data: &Path, p: &Pkg) -> bool {
    let d = web_dir(data, BUNDLE_ID).join(p.path);
    std::fs::read_to_string(d.join(".hana-integrity")).is_ok_and(|s| s.trim() == p.integrity)
}

fn b64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// `sha512-<base64>` of a file (npm's integrity text).
pub fn sri512(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha512};
    let mut f = std::fs::File::open(path)?;
    let (mut h, mut buf) = (Sha512::new(), vec![0u8; 64 * 1024]);
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(format!("sha512-{}", b64(&h.finalize())))
}

/// Download and check the integrity: a file that does not match is deleted and answers `engine.lsp.hashMismatch`.
pub fn download_verified_sri(url: &str, dest: &Path, integrity: &str, progress: &dyn Fn(u64, Option<u64>)) -> Result<(), &'static str> {
    download(url, dest, progress).map_err(|_| "engine.lsp.downloadFailed")?;
    match sri512(dest) {
        Ok(h) if h == integrity => Ok(()),
        _ => {
            let _ = std::fs::remove_file(dest);
            Err("engine.lsp.hashMismatch")
        }
    }
}

/// Unpack an npm tarball (`package/…`) into `<bundle>/<pkg.path>`, without its first folder, refusing paths that leave the folder.
pub fn install_pkg(tgz: &Path, data: &Path, p: &Pkg) -> Result<(), &'static str> {
    let dest = web_dir(data, BUNDLE_ID).join(p.path);
    let tmp = dest.with_extension("new");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|_| "engine.lsp.installFailed")?;
    let file = std::fs::File::open(tgz).map_err(|_| "engine.lsp.installFailed")?;
    let mut a = tar::Archive::new(flate2::read::GzDecoder::new(file));
    let fail = |tmp: &Path| {
        let _ = std::fs::remove_dir_all(tmp);
        "engine.lsp.badArchive"
    };
    for e in a.entries().map_err(|_| fail(&tmp))? {
        let mut e = e.map_err(|_| fail(&tmp))?;
        if !(e.header().entry_type().is_file() || e.header().entry_type().is_dir()) {
            continue;
        }
        let path = e.path().map_err(|_| fail(&tmp))?.into_owned();
        let mut comps = path.components();
        comps.next();
        let rel: PathBuf = comps.collect();
        if rel.as_os_str().is_empty() {
            continue;
        }
        if rel.components().any(|c| !matches!(c, std::path::Component::Normal(_))) {
            return Err(fail(&tmp));
        }
        let out = tmp.join(&rel);
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).map_err(|_| "engine.lsp.installFailed")?;
        }
        e.unpack(&out).map_err(|_| fail(&tmp))?;
    }
    std::fs::write(tmp.join(".hana-integrity"), p.integrity).map_err(|_| "engine.lsp.installFailed")?;
    let _ = std::fs::remove_dir_all(&dest);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|_| "engine.lsp.installFailed")?;
    }
    std::fs::rename(&tmp, &dest).map_err(|_| "engine.lsp.installFailed")
}

/// After every package of the bundle is in place.
pub fn mark_complete(data: &Path) -> Result<(), &'static str> {
    std::fs::write(web_dir(data, BUNDLE_ID).join(COMPLETE), BUNDLE_ID).map_err(|_| "engine.lsp.installFailed")
}

/// "Choose a zip" for the web helpers: Node (official `.zip` / `.tar.gz`) or a bundle with a `node_modules` folder holding the helpers.
pub fn install_node(archive: &Path, data: &Path, pinned: bool) -> Result<(), &'static str> {
    let dir = node_dir(data, if pinned { NODE_VERSION } else { "custom" });
    super::java::install_archive_as(archive, &dir, Kind::Node)?;
    prune_node(&dir);
    Ok(())
}

/// The helpers need only the `node` program: drop npm, corepack, headers and docs (half of the disk) from the private copy.
fn prune_node(dir: &Path) {
    let Some(node) = find_node(dir) else { return };
    let top = if cfg!(windows) { node.parent() } else { node.parent().and_then(|b| b.parent()) };
    let Some(top) = top else { return };
    for name in ["lib", "include", "share", "node_modules"] {
        let _ = std::fs::remove_dir_all(top.join(name));
    }
    if let Ok(rd) = std::fs::read_dir(top) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_ascii_lowercase();
            if ["npm", "npx", "corepack", "npm.cmd", "npx.cmd", "corepack.cmd", "npm.ps1", "npx.ps1", "install_tools.bat"]
                .contains(&n.as_str())
            {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    if !cfg!(windows) {
        for n in ["npm", "npx", "corepack"] {
            let _ = std::fs::remove_file(top.join("bin").join(n));
        }
    }
}
pub fn install_bundle(archive: &Path, data: &Path, pinned: bool) -> Result<(), &'static str> {
    let dir = web_dir(data, if pinned { BUNDLE_ID } else { "custom" });
    super::java::install_archive_as(archive, &dir, Kind::Web)?;
    std::fs::write(dir.join(COMPLETE), "custom").map_err(|_| "engine.lsp.installFailed")
}
pub fn install_any(archive: &Path, data: &Path, pinned: bool) -> Result<Kind, &'static str> {
    match super::java::archive_kind(archive) {
        Some(Kind::Node) => install_node(archive, data, pinned).map(|_| Kind::Node),
        Some(Kind::Web) => install_bundle(archive, data, false).map(|_| Kind::Web),
        _ => Err("engine.lsp.badArchive"),
    }
}

/// `(node, arguments)` that start a web helper, and the TypeScript server options for `initialize`.
pub fn command_for(helper: &str, data: &Path, root: &Path) -> Result<(PathBuf, Vec<String>, Option<serde_json::Value>), &'static str> {
    let node = node_exe(data).ok_or("engine.lsp.webMissing")?;
    let web = web_root(data).ok_or("engine.lsp.webMissing")?.join("node_modules");
    let script = match helper {
        "typescript" => web.join("typescript-language-server").join("lib").join("cli.mjs"),
        "html" => web.join("vscode-langservers-extracted").join("bin").join("vscode-html-language-server"),
        "css" => web.join("vscode-langservers-extracted").join("bin").join("vscode-css-language-server"),
        _ => return Err("engine.lsp.noHelper"),
    };
    if !script.is_file() {
        return Err("engine.lsp.webMissing");
    }
    let init = (helper == "typescript").then(|| {
        let project = root.join("node_modules").join("typescript").join("lib").join("tsserver.js");
        let path = if project.is_file() { project } else { web.join("typescript").join("lib").join("tsserver.js") };
        serde_json::json!({"tsserver": {"path": path.to_string_lossy()}})
    });
    Ok((node, vec![script.to_string_lossy().into(), "--stdio".into()], init))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integrity_text_is_npms_sha512_base64() {
        let d = std::env::temp_dir().join(format!("hana-editor-web-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a"), b"abc").unwrap();
        // sha512("abc") in base64
        assert_eq!(
            sri512(&d.join("a")).unwrap(),
            "sha512-3a81oZNherrMQXNJriBBMRLm+k6JqX6iCp7u5ktV05ohkpkqJ0/BqDa6PCOj/uu9RU1EI2Q86A4qmslPpUyknw=="
        );
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn lock_is_pinned_and_complete() {
        assert!(PKGS.iter().all(|p| p.url.starts_with("https://registry.npmjs.org/") && p.integrity.starts_with("sha512-")));
        for need in
            ["typescript-language-server", "typescript", "vscode-langservers-extracted", "vscode-uri", "vscode-html-languageservice"]
        {
            assert!(PKGS.iter().any(|p| p.path == format!("node_modules/{need}")), "{need}");
        }
        assert!(node_asset().url.contains(NODE_VERSION) && node_asset().sha256.len() == 64);
    }

    #[test]
    fn a_package_unpacks_without_its_first_folder_and_refuses_paths_that_escape() {
        let d = std::env::temp_dir().join(format!("hana-editor-web2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mk = |name: &str, entries: &[(&str, &[u8])]| {
            let path = d.join(name);
            let gz = flate2::write::GzEncoder::new(std::fs::File::create(&path).unwrap(), flate2::Compression::fast());
            let mut b = tar::Builder::new(gz);
            for (n, data) in entries {
                let mut h = tar::Header::new_gnu();
                h.set_size(data.len() as u64);
                h.set_mode(0o644);
                h.set_cksum();
                b.append_data(&mut h, n, *data).unwrap();
            }
            b.finish().unwrap();
            path
        };
        let pkg = Pkg { path: "node_modules/x", url: "u", integrity: "sha512-x" };
        let ok = mk("ok.tgz", &[("package/package.json", b"{}"), ("package/lib/a.js", b"1")]);
        install_pkg(&ok, &d, &pkg).unwrap();
        let root = web_dir(&d, BUNDLE_ID).join("node_modules/x");
        assert!(root.join("package.json").is_file() && root.join("lib/a.js").is_file());
        assert!(pkg_present(&d, &pkg));
        // a hand-made tar with `..` in the path: append_data refuses it, so write the name into the header by hand
        let bad = d.join("bad.tgz");
        {
            let gz = flate2::write::GzEncoder::new(std::fs::File::create(&bad).unwrap(), flate2::Compression::fast());
            let mut b = tar::Builder::new(gz);
            let mut h = tar::Header::new_gnu();
            h.set_size(1);
            h.set_mode(0o644);
            let name = b"package/../../evil.txt";
            h.as_old_mut().name[..name.len()].copy_from_slice(name);
            h.set_cksum();
            b.append(&h, &b"x"[..]).unwrap();
            b.finish().unwrap();
        }
        assert_eq!(install_pkg(&bad, &d, &pkg), Err("engine.lsp.badArchive"));
        assert!(!d.join("lsp-web/evil.txt").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_command_always_uses_the_private_node_and_prefers_the_projects_typescript() {
        let d = std::env::temp_dir().join(format!("hana-editor-web3-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let node = if cfg!(windows) {
            node_dir(&d, NODE_VERSION).join("node-v/node.exe")
        } else {
            node_dir(&d, NODE_VERSION).join("node-v/bin/node")
        };
        std::fs::create_dir_all(node.parent().unwrap()).unwrap();
        std::fs::write(&node, "").unwrap();
        let web = web_dir(&d, BUNDLE_ID);
        for f in [
            "typescript-language-server/lib/cli.mjs",
            "vscode-langservers-extracted/bin/vscode-html-language-server",
            "vscode-langservers-extracted/bin/vscode-css-language-server",
            "typescript/lib/tsserver.js",
        ] {
            std::fs::create_dir_all(web.join("node_modules").join(f).parent().unwrap()).unwrap();
            std::fs::write(web.join("node_modules").join(f), "").unwrap();
        }
        let root = d.join("proj");
        std::fs::create_dir_all(&root).unwrap();
        assert_eq!(command_for("html", &d, &root), Err("engine.lsp.webMissing"), "not complete yet");
        mark_complete(&d).unwrap();
        assert!(installed(&d));
        let (exe, args, init) = command_for("typescript", &d, &root).unwrap();
        assert_eq!(exe, node);
        assert!(args[0].ends_with("cli.mjs") && args[1] == "--stdio");
        assert!(init.unwrap()["tsserver"]["path"].as_str().unwrap().contains("lsp-web"), "bundled TypeScript without one in the project");
        std::fs::create_dir_all(root.join("node_modules/typescript/lib")).unwrap();
        std::fs::write(root.join("node_modules/typescript/lib/tsserver.js"), "").unwrap();
        let init = command_for("typescript", &d, &root).unwrap().2.unwrap();
        assert!(init["tsserver"]["path"].as_str().unwrap().contains("proj"), "the project's own TypeScript");
        assert!(command_for("html", &d, &root).unwrap().2.is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
