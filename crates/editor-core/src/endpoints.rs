//! B6: the Spring endpoints of the open folder, read from the source with a light parser (no helper needed, so it works while the
//! Java helper is still loading and costs a few milliseconds). Read-only: nothing here writes into the project.
use crate::contract::Endpoint;
use crate::services;
use regex::Regex;
use std::path::Path;
use std::sync::OnceLock;

fn re(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).unwrap())
}

/// Every `.java` file below `dir` (build output, hidden folders and `node_modules` left out), sorted.
fn java_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() {
                if !name.starts_with('.') && name != "build" && name != "node_modules" && name != "out" {
                    stack.push(p);
                }
            } else if name.ends_with(".java") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

/// The string literals of an annotation's arguments that name the path: `"/a"`, `value = "/a"`, `path = {"/a", "/b"}`. Other
/// arguments (`produces = "application/json"`, `headers = ...`) are not paths.
fn paths_in(args: &str) -> Vec<String> {
    static LIT: OnceLock<Regex> = OnceLock::new();
    static NAMED: OnceLock<Regex> = OnceLock::new();
    let lit = re(&LIT, r#""([^"]*)""#);
    let named = re(&NAMED, r#"(?s)\b(value|path)\s*=\s*(\{[^}]*\}|"[^"]*")"#);
    if let Some(c) = named.captures(args) {
        return lit.captures_iter(&c[2]).map(|m| m[1].to_string()).collect();
    }
    // a bare first argument: `@GetMapping("/a")` or `@GetMapping({"/a", "/b"})`
    let first = args.trim_start();
    if first.starts_with('"') || first.starts_with('{') {
        let upto = if first.starts_with('{') {
            first.find('}').map(|i| i + 1).unwrap_or(first.len())
        } else {
            first[1..].find('"').map(|i| i + 2).unwrap_or(first.len())
        };
        return lit.captures_iter(&first[..upto]).map(|m| m[1].to_string()).collect();
    }
    vec![]
}

/// `/a` + `/b/` → `/a/b`; an empty path is `/`.
pub fn join(base: &str, path: &str) -> String {
    let mut out = String::new();
    for part in [base, path] {
        for seg in part.split('/').filter(|s| !s.is_empty()) {
            out.push('/');
            out.push_str(seg);
        }
    }
    if out.is_empty() {
        "/".into()
    } else {
        out
    }
}

/// The HTTP methods named by `@RequestMapping(method = RequestMethod.GET)` / `method = {GET, POST}`; empty = any.
fn request_methods(args: &str) -> Vec<String> {
    static M: OnceLock<Regex> = OnceLock::new();
    static W: OnceLock<Regex> = OnceLock::new();
    let Some(c) = re(&M, r"(?s)\bmethod\s*=\s*(\{[^}]*\}|[\w.]+)").captures(args) else { return vec![] };
    re(&W, r"\b(GET|POST|PUT|DELETE|PATCH|HEAD|OPTIONS)\b").captures_iter(&c[1]).map(|m| m[1].to_string()).collect()
}

/// The endpoints of one Java source file: `service` is only copied into the result. A file without `@RestController` / `@Controller`
/// has none.
pub fn parse_file(text: &str, file: &str, service_id: &str, service_name: &str) -> Vec<Endpoint> {
    static CTRL: OnceLock<Regex> = OnceLock::new();
    static CLASS: OnceLock<Regex> = OnceLock::new();
    static ANN: OnceLock<Regex> = OnceLock::new();
    static METHOD: OnceLock<Regex> = OnceLock::new();
    if !re(&CTRL, r"@(?:Rest)?Controller\b").is_match(text) {
        return vec![];
    }
    let class = re(&CLASS, r"(?m)^[^\S\n]*(?:public\s+|abstract\s+|final\s+)*(?:class|interface)\s+\w+");
    let Some(cm) = class.find(text) else { return vec![] };
    let ann = re(&ANN, r"@(Get|Post|Put|Delete|Patch|Request)Mapping\b(?:\s*\(([^)]*)\))?");
    // class level: the last @RequestMapping before the class keyword (annotations of the class sit after the imports)
    let head = &text[..cm.start()];
    let head = head.rfind(';').map(|i| &head[i + 1..]).unwrap_or(head);
    let base = ann
        .captures_iter(head)
        .filter(|c| &c[1] == "Request")
        .last()
        .map(|c| paths_in(c.get(2).map(|m| m.as_str()).unwrap_or("")).into_iter().next().unwrap_or_default())
        .unwrap_or_default();
    let method_re =
        re(&METHOD, r"^(?:\s*@\w+(?:\([^)]*\))?)*\s*(?:(?:public|protected|private|static|final|default)\s+)*[^;{(=@]*?\b(\w+)\s*\(");
    let mut out = vec![];
    for c in ann.captures_iter(&text[cm.end()..]) {
        let whole = c.get(0).unwrap();
        let start = cm.end() + whole.start();
        let line_start = text[..start].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let before = text[line_start..start].trim_start();
        if before.starts_with("//") || before.starts_with('*') || before.starts_with("/*") {
            continue;
        }
        let args = c.get(2).map(|m| m.as_str()).unwrap_or("");
        let methods: Vec<String> = match &c[1] {
            "Request" => {
                let m = request_methods(args);
                if m.is_empty() {
                    vec!["ANY".into()]
                } else {
                    m
                }
            }
            kind => vec![kind.to_uppercase()],
        };
        let mut paths = paths_in(args);
        if paths.is_empty() {
            paths.push(String::new());
        }
        let after = &text[cm.end() + whole.end()..];
        let handler = method_re.captures(after).map(|m| m[1].to_string()).unwrap_or_default();
        let line = text[..start].matches('\n').count() as u32 + 1;
        for p in &paths {
            for m in &methods {
                out.push(Endpoint {
                    service_id: service_id.into(),
                    service_name: service_name.into(),
                    method: m.clone(),
                    path: join(&base, p),
                    file: file.into(),
                    line,
                    handler: handler.clone(),
                });
            }
        }
    }
    out
}

/// The endpoints of every service of the folder, grouped by service, then path, then method.
pub fn list(root: &Path) -> Vec<Endpoint> {
    let mut out = vec![];
    for s in services::discover(root) {
        let src = Path::new(&s.path).join("src/main/java");
        for f in java_files(&src) {
            let Ok(text) = std::fs::read_to_string(&f) else { continue };
            let rel =
                f.strip_prefix(root).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_else(|_| f.to_string_lossy().into_owned());
            out.extend(parse_file(&text, &rel, &s.id, &s.name));
        }
    }
    out.sort_by(|a, b| (&a.service_id, &a.path, &a.method).cmp(&(&b.service_id, &b.path, &b.method)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORDER: &str = r#"package com.acme.order.api;

import org.springframework.web.bind.annotation.*;

@RestController
@RequestMapping("/api/orders")
public class OrderController {

    @GetMapping
    public List<Order> list() { return null; }

    @GetMapping("/{id}")
    public Order get(@PathVariable Long id) { return null; }

    // @DeleteMapping("/old")
    @PostMapping(value = "/", consumes = "application/json")
    @ResponseStatus(HttpStatus.CREATED)
    public Order create(@RequestBody Order o) { return null; }

    @RequestMapping(path = {"/a", "/b"}, method = {RequestMethod.PUT, RequestMethod.PATCH})
    ResponseEntity<Void> touch() { return null; }

    @RequestMapping("/any")
    void anything() {}
}
"#;

    #[test]
    fn reads_class_base_methods_paths_handlers_and_lines() {
        let e = parse_file(ORDER, "order/src/main/java/OrderController.java", "order", "order");
        let got: Vec<_> = e.iter().map(|x| format!("{} {} {} {}", x.method, x.path, x.handler, x.line)).collect();
        assert_eq!(
            got,
            vec![
                "GET /api/orders list 9",
                "GET /api/orders/{id} get 12",
                "POST /api/orders create 16",
                "PUT /api/orders/a touch 20",
                "PATCH /api/orders/a touch 20",
                "PUT /api/orders/b touch 20",
                "PATCH /api/orders/b touch 20",
                "ANY /api/orders/any anything 23",
            ]
        );
    }

    #[test]
    fn a_class_without_a_controller_annotation_has_none() {
        assert!(parse_file("class A { @GetMapping(\"/x\") void f() {} }", "A.java", "s", "s").is_empty());
    }

    #[test]
    fn controller_without_class_mapping_and_paths_join_cleanly() {
        let src = "@Controller\nclass C {\n  @GetMapping(\"health\")\n  String h() { return \"\"; }\n}\n";
        let e = parse_file(src, "C.java", "s", "s");
        assert_eq!((e[0].path.as_str(), e[0].handler.as_str()), ("/health", "h"));
        assert_eq!(join("/a/", "/b//c/"), "/a/b/c");
        assert_eq!(join("", ""), "/");
    }

    #[test]
    fn list_walks_every_service_and_sorts() {
        let r = std::env::temp_dir().join(format!("hana-editor-endpoints-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        for (svc, port) in [("order-service", 8081), ("pay-service", 8082)] {
            let d = r.join(svc);
            std::fs::create_dir_all(d.join("src/main/java/x")).unwrap();
            std::fs::create_dir_all(d.join("src/main/resources")).unwrap();
            std::fs::write(d.join("build.gradle"), "plugins { id 'org.springframework.boot' }").unwrap();
            std::fs::write(d.join("src/main/resources/application.properties"), format!("server.port={port}")).unwrap();
        }
        std::fs::write(r.join("settings.gradle"), "include 'order-service', 'pay-service'").unwrap();
        std::fs::write(r.join("order-service/src/main/java/x/C.java"), ORDER).unwrap();
        std::fs::write(
            r.join("pay-service/src/main/java/x/P.java"),
            "@RestController\nclass P {\n @PostMapping(\"/pay\")\n void pay() {}\n}\n",
        )
        .unwrap();
        let e = list(&r);
        assert_eq!(e.len(), 9);
        assert_eq!((e[0].service_name.as_str(), e[0].file.as_str()), ("order-service", "order-service/src/main/java/x/C.java"));
        assert_eq!((e[8].service_id.as_str(), e[8].path.as_str(), e[8].method.as_str()), ("pay-service", "/pay", "POST"));
        let _ = std::fs::remove_dir_all(&r);
    }
}
