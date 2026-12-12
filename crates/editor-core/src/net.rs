//! Outgoing downloads behind a company network: the proxy from `HTTPS_PROXY` / `HTTP_PROXY` / `ALL_PROXY` (any case) with `NO_PROXY`,
//! on Windows else the system (Internet Options) proxy, and the CA certificates the operating system trusts (a company proxy
//! re-signs TLS with its own CA; the `native-certs` feature of ureq reads the OS store, on Linux `SSL_CERT_FILE` too).
//! NOT supported: a proxy auto-config script (`AutoConfigURL`) and a proxy that asks for NTLM / Kerberos sign-in.
use std::time::Duration;

fn env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .or_else(|| std::env::var(name.to_ascii_lowercase()).ok())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// Does `NO_PROXY` (comma separated: `*`, host, `.suffix`, `host:port`) say this host goes direct?
pub fn no_proxy_matches(list: &str, host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    list.split([',', ';', ' ']).map(|t| t.trim().to_ascii_lowercase()).filter(|t| !t.is_empty()).any(|t| {
        let t = t.split(':').next().unwrap_or("").trim_start_matches("*.").trim_start_matches('.').to_string();
        t == "*" || (!t.is_empty() && (host == t || host.ends_with(&format!(".{t}"))))
    })
}

/// The proxy to use for `https://<host>/…` (or http), as `http://host:port` text, or None for a direct connection.
pub fn proxy_for(https: bool, host: &str) -> Option<String> {
    proxy_from(&env, https, host).or_else(|| system_proxy(https, host)).map(|p| if p.contains("://") { p } else { format!("http://{p}") })
}

/// The environment part of [`proxy_for`], with the variable lookup passed in (tests). `Some("")` never happens; direct = None.
fn proxy_from(get: &dyn Fn(&str) -> Option<String>, https: bool, host: &str) -> Option<String> {
    if get("NO_PROXY").is_some_and(|np| no_proxy_matches(&np, host)) {
        return None;
    }
    if https {
        get("HTTPS_PROXY").or_else(|| get("ALL_PROXY"))
    } else {
        get("HTTP_PROXY").or_else(|| get("ALL_PROXY"))
    }
}

/// `(ProxyEnable, ProxyServer, ProxyOverride)` text → the proxy for this host. The server is `host:port` or `http=h:p;https=h:p;…`;
/// the override is `;`-separated host patterns (`*.corp;10.*;<local>`).
pub fn parse_wininet(enable: bool, server: &str, over: &str, https: bool, host: &str) -> Option<String> {
    if !enable || server.trim().is_empty() {
        return None;
    }
    let skip = over.split(';').map(|t| t.trim().to_ascii_lowercase()).filter(|t| !t.is_empty()).any(|t| {
        if t == "<local>" {
            return !host.contains('.');
        }
        match t.split_once('*') {
            None => host.eq_ignore_ascii_case(&t),
            Some((a, b)) => {
                let h = host.to_ascii_lowercase();
                (a.is_empty() || h.starts_with(a)) && (b.is_empty() || h.ends_with(b))
            }
        }
    });
    if skip {
        return None;
    }
    let want = if https { "https" } else { "http" };
    if !server.contains('=') {
        return Some(server.trim().to_string());
    }
    let mut any = None;
    for part in server.split(';') {
        if let Some((scheme, addr)) = part.split_once('=') {
            if scheme.trim().eq_ignore_ascii_case(want) {
                return Some(addr.trim().to_string());
            }
            if any.is_none() && !scheme.trim().eq_ignore_ascii_case("ftp") && !scheme.trim().eq_ignore_ascii_case("socks") {
                any = Some(addr.trim().to_string());
            }
        }
    }
    any
}

/// The value of a registry entry out of `reg query` output (`    Name    REG_SZ    value`).
pub fn reg_value(output: &str, name: &str) -> Option<String> {
    output.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        (it.next()? == name).then(|| {
            let _kind = it.next();
            it.collect::<Vec<_>>().join(" ")
        })
    })
}

#[cfg(windows)]
fn system_proxy(https: bool, host: &str) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let q = |name: &str| {
        let out = std::process::Command::new("reg")
            .args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings", "/v", name])
            .creation_flags(0x0800_0000)
            .output()
            .ok()?;
        reg_value(&String::from_utf8_lossy(&out.stdout), name)
    };
    let enable = q("ProxyEnable").is_some_and(|v| v == "0x1" || v == "1");
    parse_wininet(enable, &q("ProxyServer")?, &q("ProxyOverride").unwrap_or_default(), https, host)
}

#[cfg(not(windows))]
fn system_proxy(_https: bool, _host: &str) -> Option<String> {
    None
}

/// An HTTP agent for downloads: the proxy for `sample_url`'s host, the OS trust store (ureq `native-certs`), sane timeouts.
pub fn agent(sample_url: &str) -> ureq::Agent {
    let https = sample_url.starts_with("https");
    let host = sample_url.split("://").nth(1).unwrap_or("").split(['/', ':']).next().unwrap_or("");
    agent_via(proxy_for(https, host))
}

/// The same agent with the proxy given (`http://host:port`, optionally `user:pass@`).
pub fn agent_via(proxy: Option<String>) -> ureq::Agent {
    let mut b =
        ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(30)).try_proxy_from_env(false);
    if let Some(p) = proxy {
        if let Ok(proxy) = ureq::Proxy::new(&p) {
            b = b.proxy(proxy);
        }
    }
    b.build()
}

/// JVM options that give a Java program (jdtls, and Gradle's daemon) the same proxy, only when one is set for the downloads of
/// build tools (`repo.maven.apache.org`).
pub fn java_proxy_options() -> Vec<String> {
    let Some(p) = proxy_for(true, "repo.maven.apache.org") else { return vec![] };
    let rest = p.split("://").nth(1).unwrap_or(&p);
    let hostport = rest.rsplit('@').next().unwrap_or(rest).trim_end_matches('/');
    let (host, port) =
        hostport.rsplit_once(':').map(|(h, p)| (h.to_string(), p.to_string())).unwrap_or((hostport.to_string(), "80".into()));
    let mut o = vec![
        format!("-Dhttps.proxyHost={host}"),
        format!("-Dhttps.proxyPort={port}"),
        format!("-Dhttp.proxyHost={host}"),
        format!("-Dhttp.proxyPort={port}"),
    ];
    if let Some(np) = env("NO_PROXY") {
        let hosts: Vec<String> = np
            .split(',')
            .map(|t| t.trim())
            .filter(|t| !t.is_empty() && *t != "*")
            .map(|t| if let Some(s) = t.strip_prefix('.') { format!("*.{s}") } else { t.to_string() })
            .collect();
        if !hosts.is_empty() {
            o.push(format!("-Dhttp.nonProxyHosts={}", hosts.join("|")));
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_proxy_lists_match_hosts_suffixes_and_star() {
        assert!(no_proxy_matches("localhost,127.0.0.1,.corp.example", "api.corp.example"));
        assert!(no_proxy_matches("corp.example", "corp.example"));
        assert!(no_proxy_matches("*", "anything.com"));
        assert!(no_proxy_matches("*.corp.example:8080", "a.corp.example"));
        assert!(!no_proxy_matches("corp.example", "evilcorp.example"));
        assert!(!no_proxy_matches("", "x.com"));
    }

    #[test]
    fn the_windows_internet_options_proxy_is_read_per_scheme_with_its_exceptions() {
        let s = "http=ph:8080;https=ps:8443;ftp=f:21";
        assert_eq!(parse_wininet(true, s, "", true, "github.com").as_deref(), Some("ps:8443"));
        assert_eq!(parse_wininet(true, s, "", false, "github.com").as_deref(), Some("ph:8080"));
        assert_eq!(parse_wininet(true, "proxy.corp:3128", "", true, "x.com").as_deref(), Some("proxy.corp:3128"));
        assert_eq!(parse_wininet(false, "proxy.corp:3128", "", true, "x.com"), None);
        assert_eq!(parse_wininet(true, "p:1", "*.corp;10.*;<local>", true, "git.corp"), None);
        assert_eq!(parse_wininet(true, "p:1", "*.corp;10.*;<local>", true, "10.1.2.3"), None);
        assert_eq!(parse_wininet(true, "p:1", "<local>", true, "intranet"), None);
        assert_eq!(parse_wininet(true, "p:1", "*.corp", true, "github.com").as_deref(), Some("p:1"));
        let out = "\nHKEY_CURRENT_USER\\Software\\...\\Internet Settings\n    ProxyServer    REG_SZ    proxy.corp:3128\n";
        assert_eq!(reg_value(out, "ProxyServer").as_deref(), Some("proxy.corp:3128"));
        assert_eq!(reg_value("    ProxyEnable    REG_DWORD    0x1\n", "ProxyEnable").as_deref(), Some("0x1"));
    }

    #[test]
    fn the_proxy_comes_from_the_environment_unless_no_proxy_says_direct() {
        let vars = |pairs: &'static [(&str, &str)]| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string());
        let e = vars(&[("HTTPS_PROXY", "http://p:3128"), ("NO_PROXY", "localhost,.corp.example")]);
        assert_eq!(proxy_from(&e, true, "github.com").as_deref(), Some("http://p:3128"));
        assert_eq!(proxy_from(&e, true, "git.corp.example"), None);
        assert_eq!(proxy_from(&e, false, "github.com"), None, "no HTTP_PROXY set");
        assert_eq!(proxy_from(&vars(&[("ALL_PROXY", "q:1")]), false, "x.com").as_deref(), Some("q:1"));
    }

    #[test]
    fn a_download_goes_through_a_proxy() {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let seen = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let s2 = seen.clone();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = l.accept() {
                let mut b = [0u8; 2048];
                let n = s.read(&mut b).unwrap_or(0);
                *s2.lock().unwrap() = String::from_utf8_lossy(&b[..n]).to_string();
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");
            }
        });
        let body = agent_via(Some(format!("http://127.0.0.1:{port}")))
            .get("http://download.example.test/x")
            .call()
            .unwrap()
            .into_string()
            .unwrap();
        assert_eq!(body, "ok");
        assert!(seen.lock().unwrap().starts_with("GET http://download.example.test/x"), "the proxy got the absolute-form request");
    }
}
