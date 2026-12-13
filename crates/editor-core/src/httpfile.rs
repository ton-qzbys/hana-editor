//! B6: `.http` / `.rest` request files: find them, read their requests, fill `{{variables}}` (file variables, then the profile's
//! `.env` / `application-<profile>.properties`, then `baseUrl` / `host` / `port` of the service) and send one request.
//! Sending is the only thing here that touches the network; nothing writes into the project.
use crate::contract::{HttpFile, HttpHeader, HttpRequestInfo, HttpResponse, HttpSend, Service};
use crate::error::EditorError;
use crate::services;
use std::io::Read;
use std::path::Path;
use std::time::Instant;

/// A response body longer than this is cut (and says so).
pub const MAX_BODY: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parsed {
    pub vars: Vec<(String, String)>,
    pub requests: Vec<Req>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Req {
    pub name: String,
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
    /// 1-based line of the request line.
    pub line: u32,
}

const METHODS: &[&str] = &["GET", "POST", "PUT", "DELETE", "PATCH", "HEAD", "OPTIONS"];

fn request_line(l: &str) -> Option<(String, String)> {
    let mut parts = l.split_whitespace();
    let first = parts.next()?;
    if METHODS.contains(&first.to_uppercase().as_str()) {
        let url = parts.next()?;
        return Some((first.to_uppercase(), url.to_string()));
    }
    // a bare URL is a GET
    if first.starts_with("http://") || first.starts_with("https://") || first.starts_with("{{") {
        return Some(("GET".into(), first.to_string()));
    }
    None
}

/// Requests are separated by `###` lines (the text after `###` names the request, as does `# @name x`); `@name = value` lines are
/// variables of the file; `#` and `//` lines are comments; the body starts after the first blank line below the headers.
pub fn parse(text: &str) -> Parsed {
    let mut out = Parsed::default();
    let mut block: Vec<(u32, &str)> = vec![];
    let mut title = String::new();
    let flush = |block: &mut Vec<(u32, &str)>, title: &mut String, out: &mut Parsed| {
        let mut name = std::mem::take(title);
        let mut req: Option<Req> = None;
        let mut in_body = false;
        for (no, l) in block.drain(..) {
            let t = l.trim();
            match &mut req {
                None => {
                    if let Some(rest) = t.strip_prefix('#').or_else(|| t.strip_prefix("//")) {
                        if let Some(n) = rest.trim().strip_prefix("@name") {
                            name = n.trim_start_matches([' ', '=']).trim().to_string();
                        }
                    } else if let Some(v) = t.strip_prefix('@') {
                        if let Some((k, v)) = v.split_once('=') {
                            out.vars.push((k.trim().to_string(), v.trim().to_string()));
                        }
                    } else if let Some((method, url)) = request_line(t) {
                        req = Some(Req { name: name.clone(), method, url, line: no, ..Default::default() });
                    }
                }
                Some(r) => {
                    if in_body {
                        r.body.push_str(l);
                        r.body.push('\n');
                    } else if t.is_empty() {
                        in_body = true;
                    } else if t.starts_with('#') || t.starts_with("//") {
                    } else if let Some((k, v)) = t.split_once(':') {
                        r.headers.push((k.trim().to_string(), v.trim().to_string()));
                    }
                }
            }
        }
        if let Some(mut r) = req {
            r.body = r.body.trim_end().to_string();
            if r.name.is_empty() {
                r.name = format!("{} {}", r.method, r.url);
            }
            out.requests.push(r);
        }
    };
    for (i, l) in text.lines().enumerate() {
        if l.trim_start().starts_with("###") {
            flush(&mut block, &mut title, &mut out);
            title = l.trim_start().trim_start_matches('#').trim().to_string();
        } else {
            block.push((i as u32 + 1, l));
        }
    }
    flush(&mut block, &mut title, &mut out);
    out
}

/// Every `.http` / `.rest` file of the folder (build output, hidden folders and `node_modules` left out) with its requests.
pub fn find(root: &Path) -> Vec<HttpFile> {
    let mut out = vec![];
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                if !name.starts_with('.') && !["build", "node_modules", "out", "target", "dist"].contains(&name.as_str()) {
                    stack.push(p);
                }
            } else if name.ends_with(".http") || name.ends_with(".rest") {
                let Ok(text) = std::fs::read_to_string(&p) else { continue };
                let requests = parse(&text)
                    .requests
                    .into_iter()
                    .enumerate()
                    .map(|(i, r)| HttpRequestInfo { index: i as u32, name: r.name, method: r.method, url: r.url, line: r.line })
                    .collect();
                let path = p
                    .strip_prefix(root)
                    .map(|r| r.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|_| p.to_string_lossy().into_owned());
                out.push(HttpFile { path, requests });
            }
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// `key=value` / `key: value` lines of a `.properties` file (comments skipped).
pub fn parse_properties(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') || l.starts_with('!') {
                return None;
            }
            let i = l.find(['=', ':'])?;
            Some((l[..i].trim().to_string(), l[i + 1..].trim().to_string()))
        })
        .collect()
}

/// The variables a request can use for a service and profile, lowest priority first: `baseUrl` / `host` / `port`, the properties
/// of the service (`application.properties`, then `application-<profile>.properties`), then `.env` + `.env.<profile>`.
pub fn profile_vars(root: &Path, service: Option<&Service>, profile: Option<&str>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let put = |out: &mut Vec<(String, String)>, k: String, v: String| {
        out.retain(|(x, _)| *x != k);
        out.push((k, v));
    };
    let mut port = service.and_then(|s| s.port);
    let mut props = vec![];
    if let Some(s) = service {
        let res = Path::new(&s.path).join("src/main/resources");
        let mut names = vec!["application.properties".to_string()];
        if let Some(p) = profile {
            names.push(format!("application-{p}.properties"));
        }
        for n in names {
            if let Ok(t) = std::fs::read_to_string(res.join(n)) {
                props.extend(parse_properties(&t));
            }
        }
        if let Some((_, v)) = props.iter().rev().find(|(k, _)| k == "server.port") {
            port = v.parse().ok().or(port);
        }
    }
    put(&mut out, "host".into(), "localhost".into());
    if let Some(p) = port {
        put(&mut out, "port".into(), p.to_string());
        put(&mut out, "baseUrl".into(), format!("http://localhost:{p}"));
    }
    for (k, v) in props {
        put(&mut out, k, v);
    }
    let profiles: Vec<String> = profile.map(|p| vec![p.to_string()]).unwrap_or_default();
    let dir = service.map(|s| std::path::PathBuf::from(&s.path)).unwrap_or_else(|| root.to_path_buf());
    for (k, v) in services::env_for(&dir, root, &profiles) {
        put(&mut out, k, v);
    }
    out
}

fn uuid() -> String {
    let mut b = [0u8; 16];
    let _ = getrandom::fill(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

/// Fills every `{{name}}`; `file` variables win over `profile` ones; a variable may use another (up to 5 levels). The names that
/// have no value come back in the error.
pub fn fill(text: &str, file: &[(String, String)], profile: &[(String, String)]) -> Result<String, Vec<String>> {
    let lookup = |name: &str| -> Option<String> {
        match name {
            "$uuid" | "$guid" => return Some(uuid()),
            "$timestamp" => {
                return Some(
                    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0).to_string(),
                )
            }
            "$randomInt" => {
                let mut b = [0u8; 4];
                let _ = getrandom::fill(&mut b);
                return Some((u32::from_le_bytes(b) % 1000).to_string());
            }
            _ => {}
        }
        file.iter().rev().chain(profile.iter().rev()).find(|(k, _)| k == name).map(|(_, v)| v.clone())
    };
    let mut cur = text.to_string();
    let mut missing: Vec<String> = vec![];
    for _ in 0..5 {
        let mut next = String::new();
        let mut rest = cur.as_str();
        let mut changed = false;
        while let Some(i) = rest.find("{{") {
            let Some(j) = rest[i..].find("}}") else { break };
            next.push_str(&rest[..i]);
            let name = rest[i + 2..i + j].trim();
            match lookup(name) {
                Some(v) => {
                    next.push_str(&v);
                    changed = true;
                }
                None => {
                    if !missing.iter().any(|m| m == name) {
                        missing.push(name.to_string());
                    }
                    next.push_str(&rest[i..i + j + 2]);
                }
            }
            rest = &rest[i + j + 2..];
        }
        next.push_str(rest);
        cur = next;
        if !changed || !cur.contains("{{") {
            break;
        }
    }
    // a name that was missing at first may have come from a variable's value
    let still: Vec<String> = missing.into_iter().filter(|m| cur.contains(&format!("{{{{{m}}}}}"))).collect();
    if still.is_empty() {
        Ok(cur)
    } else {
        Err(still)
    }
}

fn agent_for(url: &str) -> ureq::Agent {
    let host = url.split("://").nth(1).unwrap_or("").split(['/', ':']).next().unwrap_or("");
    if host == "localhost" || host == "127.0.0.1" || host == "::1" || host.is_empty() {
        crate::net::agent_via(None)
    } else {
        crate::net::agent(url)
    }
}

/// Reads the request a `HttpSend` names: a saved file's request by index, or the text itself (a draft).
fn pick(root: &Path, req: &HttpSend) -> Result<(Parsed, Req), EditorError> {
    let text = match (&req.text, &req.path) {
        (Some(t), _) => t.clone(),
        (None, Some(p)) => {
            let abs = root.join(p);
            std::fs::read_to_string(&abs).map_err(|_| EditorError::NotFound(p.clone()))?
        }
        _ => return Err(EditorError::Internal("engine.httpNoRequest".into())),
    };
    let parsed = parse(&text);
    let r = parsed
        .requests
        .get(req.index.unwrap_or(0) as usize)
        .cloned()
        .ok_or_else(|| EditorError::Internal("engine.httpNoRequest".into()))?;
    Ok((parsed, r))
}

/// Sends one request. `service` and `profile` choose the variables.
pub fn send(root: &Path, service: Option<&Service>, req: &HttpSend) -> Result<HttpResponse, EditorError> {
    let (parsed, r) = pick(root, req)?;
    let profile = profile_vars(root, service, req.profile.as_deref());
    let mut missing: Vec<String> = vec![];
    let mut fill_one = |text: &str| -> String {
        match fill(text, &parsed.vars, &profile) {
            Ok(v) => v,
            Err(m) => {
                for n in m {
                    if !missing.contains(&n) {
                        missing.push(n);
                    }
                }
                String::new()
            }
        }
    };
    let url = fill_one(&r.url);
    let body = fill_one(&r.body);
    let headers: Vec<(String, String)> = r.headers.iter().map(|(k, v)| (k.clone(), fill_one(v))).collect();
    if !missing.is_empty() {
        return Err(EditorError::Internal(format!("engine.httpVars:{}", missing.join(", "))));
    }
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err(EditorError::Internal(format!("engine.httpBadUrl:{url}")));
    }
    let mut call = agent_for(&url).request(&r.method, &url);
    for (k, v) in &headers {
        call = call.set(k, v);
    }
    let started = Instant::now();
    let result = if body.is_empty() { call.call() } else { call.send_string(&body) };
    let resp = match result {
        Ok(r) => r,
        Err(ureq::Error::Status(_, r)) => r,
        Err(e) => return Err(EditorError::Internal(format!("engine.httpFailed:{e}"))),
    };
    let (status, status_text) = (resp.status(), resp.status_text().to_string());
    let mut out_headers = vec![];
    for name in resp.headers_names() {
        for v in resp.all(&name) {
            out_headers.push(HttpHeader { name: name.clone(), value: v.to_string() });
        }
    }
    let mut buf = vec![];
    let _ = resp.into_reader().take(MAX_BODY as u64 + 1).read_to_end(&mut buf);
    let truncated = buf.len() > MAX_BODY;
    buf.truncate(MAX_BODY);
    Ok(HttpResponse {
        method: r.method,
        url,
        status,
        status_text,
        headers: out_headers,
        size: buf.len() as u64,
        body: String::from_utf8_lossy(&buf).into_owned(),
        truncated,
        millis: started.elapsed().as_millis() as u64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};

    const FILE: &str = "@token = abc\n@host2 = {{baseUrl}}\n\n### list orders\nGET {{baseUrl}}/api/orders HTTP/1.1\nAccept: application/json\n\n### create\n# @name make\nPOST {{host2}}/api/orders\nContent-Type: application/json\nAuthorization: Bearer {{token}}\n\n{\n  \"customer\": \"c1\"\n}\n\n###\nhttp://localhost:1/x\n";

    #[test]
    fn parses_variables_names_headers_and_bodies() {
        let p = parse(FILE);
        assert_eq!(p.vars, vec![("token".into(), "abc".into()), ("host2".into(), "{{baseUrl}}".into())]);
        assert_eq!(p.requests.len(), 3);
        assert_eq!((p.requests[0].name.as_str(), p.requests[0].method.as_str(), p.requests[0].line), ("list orders", "GET", 5));
        assert_eq!(p.requests[0].headers, vec![("Accept".to_string(), "application/json".to_string())]);
        assert_eq!(p.requests[1].name, "make");
        assert_eq!(p.requests[1].headers.len(), 2);
        assert_eq!(p.requests[1].body, "{\n  \"customer\": \"c1\"\n}");
        assert_eq!((p.requests[2].method.as_str(), p.requests[2].name.as_str()), ("GET", "GET http://localhost:1/x"));
    }

    #[test]
    fn variables_chain_and_missing_ones_are_named() {
        let p = parse(FILE);
        let prof = vec![("baseUrl".to_string(), "http://localhost:8081".to_string())];
        assert_eq!(fill("{{host2}}/a/{{token}}", &p.vars, &prof).unwrap(), "http://localhost:8081/a/abc");
        assert_eq!(fill("{{nope}} {{token}} {{other}}", &p.vars, &prof), Err(vec!["nope".into(), "other".into()]));
        assert!(fill("{{$uuid}}", &[], &[]).unwrap().len() == 36);
    }

    #[test]
    fn profile_vars_come_from_properties_and_env_with_the_profile_last() {
        let r = std::env::temp_dir().join(format!("hana-editor-http-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        let res = r.join("src/main/resources");
        std::fs::create_dir_all(&res).unwrap();
        std::fs::write(r.join("build.gradle"), "plugins { id 'org.springframework.boot' }").unwrap();
        std::fs::write(res.join("application.properties"), "server.port=8081\napp.name=x").unwrap();
        std::fs::write(res.join("application-sit.properties"), "server.port=9091").unwrap();
        std::fs::write(r.join(".env.sit"), "API_KEY=k1").unwrap();
        let svc = services::discover(&r).remove(0);
        let v = profile_vars(&r, Some(&svc), Some("sit"));
        let get = |k: &str| v.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone());
        assert_eq!(get("baseUrl").as_deref(), Some("http://localhost:9091"));
        assert_eq!((get("app.name").as_deref(), get("API_KEY").as_deref()), (Some("x"), Some("k1")));
        assert_eq!(profile_vars(&r, Some(&svc), None).iter().find(|(k, _)| k == "port").unwrap().1, "8081");
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn finds_files_and_sends_to_a_local_server() {
        let r = std::env::temp_dir().join(format!("hana-editor-http2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(r.join("http")).unwrap();
        std::fs::create_dir_all(r.join("node_modules/x")).unwrap();
        std::fs::write(r.join("node_modules/x/a.http"), "GET http://x/").unwrap();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::fs::write(r.join("http/o.http"), format!("### one\nPOST http://localhost:{port}/api/{{{{id}}}}\nX-A: {{{{token}}}}\n\nhello"))
            .unwrap();
        let files = find(&r);
        assert_eq!((files.len(), files[0].path.as_str(), files[0].requests[0].name.as_str()), (1, "http/o.http", "one"));
        let server = std::thread::spawn(move || {
            let (mut s, _) = listener.accept().unwrap();
            let mut rd = BufReader::new(s.try_clone().unwrap());
            let mut seen = String::new();
            let mut len = 0;
            loop {
                let mut l = String::new();
                rd.read_line(&mut l).unwrap();
                if l.trim().is_empty() {
                    break;
                }
                if let Some(v) = l.to_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
                seen.push_str(&l);
            }
            let mut body = vec![0; len];
            rd.read_exact(&mut body).unwrap();
            seen.push_str(&String::from_utf8(body).unwrap());
            s.write_all(
                b"HTTP/1.1 404 Not Found\r\nContent-Type: application/json\r\nContent-Length: 10\r\nConnection: close\r\n\r\n{\"e\":\"no\"}",
            )
            .unwrap();
            seen
        });
        // the variables are missing first: the error names them
        let ask = HttpSend { path: Some("http/o.http".into()), index: Some(0), text: None, profile: None, service_id: None };
        assert_eq!(send(&r, None, &ask), Err(EditorError::Internal("engine.httpVars:id, token".into())));
        std::fs::write(r.join(".env"), "id=7\ntoken=t").unwrap();
        let resp = send(&r, None, &ask).unwrap();
        assert_eq!((resp.status, resp.status_text.as_str(), resp.body.as_str()), (404, "Not Found", "{\"e\":\"no\"}"));
        assert!(resp.headers.iter().any(|h| h.name.to_lowercase() == "content-type"));
        let seen = server.join().unwrap();
        assert!(seen.starts_with("POST /api/7 HTTP/1.1") && seen.to_lowercase().contains("x-a: t") && seen.ends_with("hello"), "{seen}");
        assert!(send(&r, None, &HttpSend { text: Some("GET http://127.0.0.1:1/".into()), ..ask.clone() })
            .unwrap_err()
            .to_string()
            .contains("httpFailed"));
        let _ = std::fs::remove_dir_all(&r);
    }
}
