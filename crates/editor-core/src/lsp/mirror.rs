//! Where the helper archives come from. Every archive (JDT LS, the Java runtime, Node.js, the npm packages) is tried first on OUR site
//! (`<MIRROR_BASE>helpers-<file name>`, one folder deep like the other downloads there) and then at its original source, because some
//! company networks block GitHub and others while the site (used for app updates) works. The mirror is trusted only through the pinned
//! hash: a file that does not match is dropped and the next address is tried, so a bad or replaced mirror file can never be installed.
//! An error names the hosts that failed (`engine.lsp.downloadFailed:<hosts>`).
use super::{java, web};
use serde_json::{json, Value};
use std::path::Path;

/// The download site of the Hana apps; the Editor's helper files live in `editor/` there (flat names `helpers-<file>`).
pub const MIRROR_BASE: &str = "https://hana-harness.cortexboxai.com/editor/";

/// How a downloaded file is checked: a SHA-256 in hex (jdtls, JRE, Node) or an npm integrity (`sha512-…`).
#[derive(Clone)]
pub enum Check {
    Hex(String),
    Sri(String),
}

/// The file name of an address (`…/dir/name.tgz?x` → `name.tgz`).
pub fn file_name(url: &str) -> String {
    url.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("").to_string()
}

/// `<base>helpers-<file name of the origin>`.
pub fn mirror_url(base: &str, origin: &str) -> String {
    format!("{base}helpers-{}", file_name(origin))
}

/// The host of an address, for messages (`https://a.b:8080/x` → `a.b`).
pub fn host_of(url: &str) -> String {
    url.split("://").nth(1).unwrap_or(url).split(['/', ':', '?']).next().unwrap_or("").to_string()
}

/// The addresses to try, in order: our mirror (when set), then the origin.
pub fn addresses(mirror: Option<&str>, origin: &str) -> Vec<String> {
    mirror.map(|m| mirror_url(m, origin)).into_iter().chain(std::iter::once(origin.to_string())).collect()
}

/// Download from the first address that gives a file with the right hash. On failure: the key of the LAST failure
/// (`engine.lsp.hashMismatch` when a file arrived but was wrong, else `engine.lsp.downloadFailed`) and the failed hosts, comma separated.
pub fn download_chain(
    urls: &[String],
    dest: &Path,
    check: &Check,
    progress: &dyn Fn(u64, Option<u64>),
) -> Result<(), (&'static str, String)> {
    let mut hosts: Vec<String> = vec![];
    let mut last = "engine.lsp.downloadFailed";
    for u in urls {
        let r = match check {
            Check::Hex(sha) => java::download_verified(u, dest, sha, progress),
            Check::Sri(i) => web::download_verified_sri(u, dest, i, progress),
        };
        match r {
            Ok(()) => return Ok(()),
            Err(key) => {
                last = key;
                let h = host_of(u);
                if !hosts.contains(&h) {
                    hosts.push(h);
                }
            }
        }
    }
    Err((last, hosts.join(",")))
}

/// Every pinned archive for `scripts/release.ps1` (`hana-editor --helpers-manifest`): what to fetch from its origin, how to check it,
/// and the mirror name it is uploaded under. `platform` is `windows`, `linux`, `mac` or `all`.
pub fn manifest() -> Value {
    let mut out: Vec<Value> = vec![];
    let mut add = |what: &str, platform: &str, url: &str, kind: &str, hash: &str| {
        out.push(json!({"what": what, "platform": platform, "url": url, "name": format!("helpers-{}", file_name(url)), "hashKind": kind, "hash": hash}));
    };
    add("jdtls", "all", java::JDTLS_URL, "sha256", java::JDTLS_SHA256);
    for (platform, a) in java::runtime_assets() {
        add("java-runtime", platform, a.url, "sha256", a.sha256);
    }
    for (platform, a) in web::node_assets() {
        add("node", platform, a.url, "sha256", a.sha256);
    }
    // B5: the two debug adapters (a jar and an archive, same on every platform)
    add("java-debug", "all", crate::debug::adapters::JAVA_DEBUG_URL, "sha256", crate::debug::adapters::JAVA_DEBUG_SHA256);
    add("js-debug", "all", crate::debug::adapters::JS_DEBUG_URL, "sha256", crate::debug::adapters::JS_DEBUG_SHA256);
    for (platform, a) in java::jdk_assets() {
        add("java-debug-runtime", platform, a.url, "sha256", a.sha256);
    }
    for p in web::PKGS {
        add("npm", "all", p.url, "sri512", p.integrity);
    }
    Value::Array(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn names_hosts_and_the_address_order() {
        assert_eq!(
            file_name("https://github.com/a/b/releases/download/jdk-25.0.5%2B8/OpenJDK25U-jre_x64_windows_hotspot_25.0.5_8.zip"),
            "OpenJDK25U-jre_x64_windows_hotspot_25.0.5_8.zip"
        );
        assert_eq!(
            mirror_url(MIRROR_BASE, "https://nodejs.org/dist/v26.15.0/node-v26.15.0-win-x64.zip"),
            "https://hana-harness.cortexboxai.com/editor/helpers-node-v26.15.0-win-x64.zip"
        );
        assert_eq!(host_of("https://registry.npmjs.org:443/x/-/x.tgz"), "registry.npmjs.org");
        let a = addresses(Some(MIRROR_BASE), "https://nodejs.org/dist/v1/n.zip");
        assert_eq!(a.len(), 2);
        assert!(a[0].starts_with("https://hana-harness.cortexboxai.com/") && a[1] == "https://nodejs.org/dist/v1/n.zip");
        assert_eq!(addresses(None, "https://x/y").len(), 1);
    }

    #[test]
    fn the_manifest_lists_every_pinned_archive_with_a_hash_and_a_flat_mirror_name() {
        let m = manifest();
        let list = m.as_array().unwrap();
        assert_eq!(list.len(), 1 + 5 + 5 + 2 + 5 + web::PKGS.len());
        for e in list {
            assert!(e["name"].as_str().unwrap().starts_with("helpers-") && !e["name"].as_str().unwrap().contains('/'));
            assert!(e["url"].as_str().unwrap().starts_with("https://"));
            assert!(!e["hash"].as_str().unwrap().is_empty());
        }
        let names: std::collections::HashSet<&str> = list.iter().map(|e| e["name"].as_str().unwrap()).collect();
        assert_eq!(names.len(), list.len(), "no two archives share a mirror name");
        assert!(list.iter().any(|e| e["platform"] == "windows" && e["what"] == "node"));
        assert!(list.iter().any(|e| e["platform"] == "windows" && e["what"] == "java-runtime"));
    }

    fn serve(status: &'static str, body: Vec<u8>) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = l.accept() {
                let mut b = [0u8; 1024];
                let _ = s.read(&mut b);
                let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(&body);
            }
        });
        format!("http://127.0.0.1:{port}/f.bin")
    }

    #[test]
    fn the_mirror_is_tried_first_then_the_origin_and_only_the_hash_decides() {
        let d = std::env::temp_dir().join(format!("hana-editor-mirror-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let good = b"the real archive".to_vec();
        let sha = java::sha256_bytes(&good);
        let check = Check::Hex(sha);
        // 1. mirror has it: the origin is never asked (its port is dead)
        let urls = vec![serve("200 OK", good.clone()), "http://127.0.0.1:1/never".to_string()];
        download_chain(&urls, &d.join("a"), &check, &|_, _| {}).unwrap();
        // 2. mirror has a WRONG file (replaced or broken): dropped, the origin gives the right one
        let urls = vec![serve("200 OK", b"tampered".to_vec()), serve("200 OK", good.clone())];
        download_chain(&urls, &d.join("b"), &check, &|_, _| {}).unwrap();
        assert_eq!(std::fs::read(d.join("b")).unwrap(), good);
        // 3. mirror says 404: the origin gives it
        let urls = vec![serve("404 Not Found", vec![]), serve("200 OK", good.clone())];
        download_chain(&urls, &d.join("c"), &check, &|_, _| {}).unwrap();
        // 4. both fail: the error names both hosts; a wrong file everywhere is a checksum error, not a network one
        let urls = vec!["http://127.0.0.1:1/a".to_string(), "http://localhost:1/b".to_string()];
        assert_eq!(
            download_chain(&urls, &d.join("d"), &check, &|_, _| {}),
            Err(("engine.lsp.downloadFailed", "127.0.0.1,localhost".to_string()))
        );
        let urls = vec![serve("200 OK", b"x".to_vec()), serve("200 OK", b"y".to_vec())];
        let e = download_chain(&urls, &d.join("e"), &check, &|_, _| {}).unwrap_err();
        assert_eq!(e.0, "engine.lsp.hashMismatch");
        assert!(!d.join("e").exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
