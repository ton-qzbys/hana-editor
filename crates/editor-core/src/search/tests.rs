use super::*;
use std::fs;

struct Tmp(PathBuf);
impl Tmp {
    fn new(name: &str) -> Tmp {
        let d = std::env::temp_dir().join(format!("hana-editor-s-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }
    fn write(&self, rel: &str, text: &str) {
        let p = self.0.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }
    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.0.join(rel)).unwrap()
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn demo(name: &str) -> Tmp {
    let t = Tmp::new(name);
    t.write("src/main/java/com/acme/order/api/OrderController.java", "package com.acme.order.api;\n\npublic class OrderController {\n    public ResponseEntity<OrderDto> getOrder(Long id) {\n        if (id == null) {\n            return null;\n        }\n        return service.find(id);\n    }\n}\n");
    t.write(
        "src/main/java/com/acme/order/service/OrderService.java",
        "public interface OrderService {\n    OrderDto create(CreateOrderCommand c);\n}\n",
    );
    t.write("src/main/resources/application-sit.properties", "logging.level.orderController=DEBUG\nserver.port=8081\n");
    t.write(".env", "ORDER_CONN_TIMEOUT=3000\nPORT=8080\n");
    t.write(".gitignore", "build/\nsecret.txt\n");
    t.write("build/out.txt", "orderController build output\n");
    t.write("secret.txt", "orderController secret\n");
    t.write("node_modules/x/index.js", "orderController\n");
    t.write(".git/config", "orderController\n");
    t.write(
        "web/app.ts",
        "export function loadOrders() {}\nexport const OrderList = (props: P) => null;\nexport interface OrderDto { id: number }\n",
    );
    t.write("ไทย/ข้อความ.txt", "สวัสดี ออเดอร์ 123\n");
    t
}

fn req(q: &str) -> TextSearchRequest {
    TextSearchRequest { query: q.into(), ..Default::default() }
}

#[test]
fn index_honours_gitignore_and_skips_git_and_node_modules_but_shows_dot_env() {
    let t = demo("idx");
    let idx = Index::build(&t.0);
    assert!(idx.files.contains(&".env".to_string()));
    assert!(idx.files.contains(&"src/main/java/com/acme/order/api/OrderController.java".to_string()));
    for gone in ["build/out.txt", "secret.txt", "node_modules/x/index.js", ".git/config"] {
        assert!(!idx.files.contains(&gone.to_string()), "{gone}");
    }
}

#[test]
fn ctrl_p_finds_by_letters_camel_humps_and_path_pieces() {
    let t = demo("fz");
    let s = Search::default();
    let top = |q: &str| s.search_files(&t.0, q, 5).first().map(|h| h.path.clone());
    assert_eq!(top("ordercon").as_deref(), Some("src/main/java/com/acme/order/api/OrderController.java"));
    assert_eq!(top("OC").as_deref(), Some("src/main/java/com/acme/order/api/OrderController.java"));
    assert_eq!(top("env").as_deref(), Some(".env"));
    assert_eq!(top("sit prop").as_deref(), Some("src/main/resources/application-sit.properties"));
    assert!(s.search_files(&t.0, "zzzq", 5).is_empty());
    let hit = &s.search_files(&t.0, "ordercon", 1)[0];
    assert_eq!(hit.matched.len(), 8);
}

#[test]
fn fuzzy_prefers_the_file_name_over_the_folder_and_exact_over_partial() {
    let files: Vec<String> =
        ["src/order/readme.md", "src/x/Order.java", "src/x/OrderController.java"].iter().map(|s| s.to_string()).collect();
    let hits = fuzzy_files(&files, "order", 3);
    assert_eq!(hits[0].path, "src/x/Order.java");
}

#[test]
fn ctrl_p_on_1000_files_is_under_20_ms() {
    let files: Vec<String> =
        (0..1000).map(|i| format!("services/svc{}/src/main/java/com/acme/pkg{}/Thing{}Controller.java", i % 20, i % 50, i)).collect();
    let _warm = fuzzy_files(&files, "thc", 20);
    let start = Instant::now();
    let hits = fuzzy_files(&files, "thing7ctrl", 20);
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    assert!(!hits.is_empty());
    // the plan's budget is 20 ms on the work PC; a debug build in CI gets 5x
    let budget = if cfg!(debug_assertions) { 100.0 } else { 20.0 };
    assert!(ms < budget, "{ms} ms");
}

#[test]
fn text_search_toggles_match_case_whole_word_and_regex() {
    let t = demo("txt");
    let s = Search::default();
    let n = |r: &TextSearchRequest| s.search_text(&t.0, r).unwrap();
    let hits = n(&req("ordercontroller"));
    assert!(hits.iter().any(|h| h.path == ".env" || h.path.ends_with("application-sit.properties")), "{hits:?}");
    assert!(hits.iter().any(|h| h.path.ends_with("OrderController.java")));
    assert!(!hits.iter().any(|h| h.path.contains("secret") || h.path.contains("node_modules") || h.path.starts_with(".git/")));
    // Match case: only the properties line (lower-case "orderController") and not "OrderController"
    let case = n(&TextSearchRequest { match_case: true, ..req("OrderController") });
    assert!(case.iter().all(|h| h.text.contains("OrderController")));
    // Whole word: "port" is not inside "PORT=8080"? it is a word there, but not in "server.port"? it is; "ort" is neither
    assert!(n(&TextSearchRequest { whole_word: true, ..req("ort") }).is_empty());
    assert!(!n(&TextSearchRequest { whole_word: true, ..req("port") }).is_empty());
    // Regex
    let re = n(&TextSearchRequest { regex: true, ..req(r"server\.port=(\d+)") });
    assert_eq!(re.len(), 1);
    assert_eq!((re[0].line, re[0].col), (2, 1));
    // a plain "(" is text unless Regex is on
    assert!(n(&req("(Long id)")).len() == 1);
    // Thai text, column counted in UTF-16 units
    let th = n(&req("ออเดอร์"));
    assert_eq!(th.len(), 1);
    assert_eq!(th[0].path, "ไทย/ข้อความ.txt");
    assert_eq!(th[0].col, 8);
}

#[test]
fn a_bad_expression_is_one_clear_error_and_include_exclude_filter_files() {
    let t = demo("bad");
    let s = Search::default();
    let e = s.search_text(&t.0, &TextSearchRequest { regex: true, ..req("(unclosed") }).unwrap_err();
    assert!(matches!(e, EditorError::BadPattern(_)), "{e:?}");
    let only_java = s.search_text(&t.0, &TextSearchRequest { include: Some("*.java".into()), ..req("order") }).unwrap();
    assert!(!only_java.is_empty() && only_java.iter().all(|h| h.path.ends_with(".java")));
    let no_java = s.search_text(&t.0, &TextSearchRequest { exclude: Some("*.java, web/".into()), ..req("order") }).unwrap();
    assert!(!no_java.is_empty() && no_java.iter().all(|h| !h.path.ends_with(".java") && !h.path.starts_with("web/")));
}

#[test]
fn limit_and_binary_files() {
    let t = demo("lim");
    t.write("blob.bin", "order\0\0order");
    let s = Search::default();
    let hits = s.search_text(&t.0, &TextSearchRequest { limit: 2, ..req("order") }).unwrap();
    assert_eq!(hits.len(), 2);
    assert!(!s.search_text(&t.0, &req("order")).unwrap().iter().any(|h| h.path == "blob.bin"));
}

#[test]
fn a_cancelled_search_says_cancelled() {
    let t = demo("cx");
    let s = Arc::new(Search::default());
    s.running.lock().unwrap().insert("x".into(), Arc::new(AtomicBool::new(true)));
    // cancel before it starts is overwritten by the new registration, so cancel from inside through the emitter
    let s2 = s.clone();
    s.set_emitter(Arc::new(move |_, v| {
        if v["finished"] == false {
            s2.cancel_search("c1");
        }
    }));
    let r = s.search_text(&t.0, &TextSearchRequest { search_id: "c1".into(), ..req("order") });
    assert_eq!(r, Err(EditorError::Cancelled));
}

#[test]
fn text_search_on_1000_files_is_under_300_ms() {
    let t = Tmp::new("perf");
    for i in 0..1000 {
        let body: String = (0..100).map(|l| format!("    private final Service svc{l} = new Service{i}(); // line {l}\n")).collect();
        t.write(&format!("svc{}/src/Thing{i}.java", i % 20), &body);
    }
    let s = Search::default();
    let _ = s.index(&t.0);
    let start = Instant::now();
    let hits = s.search_text(&t.0, &TextSearchRequest { match_case: true, ..req("Service999") }).unwrap();
    let ms = start.elapsed().as_secs_f64() * 1000.0;
    assert!(!hits.is_empty());
    let budget = if cfg!(debug_assertions) { 1500.0 } else { 300.0 };
    assert!(ms < budget, "{ms} ms");
}

fn rep(q: &str, to: &str) -> ReplaceRequest {
    ReplaceRequest { search: req(q), replacement: to.into(), paths: None }
}

#[test]
fn replace_preview_shows_every_change_and_writes_nothing() {
    let t = demo("rp");
    let s = Search::default();
    let p = s.replace_preview(&t.0, &rep("OrderDto", "OrderView")).unwrap();
    let paths: Vec<_> = p.files.iter().map(|f| f.path.as_str()).collect();
    assert!(paths.contains(&"src/main/java/com/acme/order/api/OrderController.java") && paths.contains(&"web/app.ts"));
    let c = p.files.iter().find(|f| f.path.ends_with("OrderController.java")).unwrap();
    assert_eq!(c.changes[0].line, 4);
    assert!(c.changes[0].before.contains("OrderDto") && c.changes[0].after.contains("OrderView"));
    assert!(t.read("web/app.ts").contains("OrderDto"));
}

#[test]
fn regex_replace_uses_groups_and_plain_replace_keeps_a_dollar_sign() {
    let t = demo("grp");
    let s = Search::default();
    let r = ReplaceRequest {
        search: TextSearchRequest { regex: true, ..req(r"server\.port=(\d+)") },
        replacement: "server.port=${1}9".into(),
        paths: None,
    };
    s.replace_apply(&t.0, &r).unwrap();
    assert!(t.read("src/main/resources/application-sit.properties").contains("server.port=80819"));
    let r = rep("PORT=8080", "PORT=$1");
    s.replace_apply(&t.0, &r).unwrap();
    assert!(t.read(".env").contains("PORT=$1"));
}

#[test]
fn project_replace_keeps_line_endings_only_touches_chosen_paths_and_one_undo_puts_all_back() {
    let t = demo("undo");
    t.write("crlf.txt", "OrderDto a\r\nno\r\nOrderDto b");
    let s = Search::default();
    let before_web = t.read("web/app.ts");
    let mut r = rep("OrderDto", "OrderView");
    r.paths = Some(vec!["crlf.txt".into(), "src/main/java/com/acme/order/service/OrderService.java".into()]);
    let token = s.replace_apply(&t.0, &r).unwrap();
    assert_eq!(t.read("crlf.txt"), "OrderView a\r\nno\r\nOrderView b");
    assert!(t.read("src/main/java/com/acme/order/service/OrderService.java").contains("OrderView create"));
    assert_eq!(t.read("web/app.ts"), before_web);
    s.undo_replace(&token).unwrap();
    assert_eq!(t.read("crlf.txt"), "OrderDto a\r\nno\r\nOrderDto b");
    assert!(t.read("src/main/java/com/acme/order/service/OrderService.java").contains("OrderDto create"));
    assert!(matches!(s.undo_replace(&token), Err(EditorError::NotFound(_))));
}

#[test]
fn undo_leaves_a_file_changed_since_and_says_so() {
    let t = demo("chg");
    let s = Search::default();
    let mut r = rep("OrderDto", "OrderView");
    r.paths = Some(vec!["web/app.ts".into(), "src/main/java/com/acme/order/service/OrderService.java".into()]);
    let token = s.replace_apply(&t.0, &r).unwrap();
    t.write("web/app.ts", "my own later edit\n");
    assert_eq!(s.undo_replace(&token), Err(EditorError::File(REPLACE_CHANGED.into())));
    assert_eq!(t.read("web/app.ts"), "my own later edit\n");
    assert!(t.read("src/main/java/com/acme/order/service/OrderService.java").contains("OrderDto create"));
}

#[test]
fn symbols_come_from_a_light_outline_without_a_language_server() {
    let t = demo("sym");
    let s = Search::default();
    let all = s.search_symbols(&t.0, "", 100);
    let has = |n: &str, k: &str| all.iter().any(|x| x.name == n && x.kind == k);
    assert!(has("OrderController", "class") && has("getOrder", "method") && has("OrderService", "interface") && has("create", "method"));
    assert!(has("loadOrders", "function") && has("OrderList", "function") && has("OrderDto", "interface"));
    assert!(!all.iter().any(|x| x.name == "find" || x.name == "if" || x.name == "return"), "{all:?}");
    let q = s.search_symbols(&t.0, "getord", 5);
    assert_eq!(q[0].name, "getOrder");
    assert_eq!(q[0].line, 4);
}

#[test]
fn paths_outside_the_folder_are_refused() {
    let root = Path::new("/p");
    assert!(inside(root, "src/a.java").is_ok());
    for bad in ["../x", "a/../../x", "/etc/passwd"] {
        assert_eq!(inside(root, bad), Err(EditorError::NotFound("engine.outsideProject".into())), "{bad}");
    }
}

#[test]
fn the_palette_list_has_ctrl_p_and_the_replace_keys() {
    let l = list_commands();
    assert_eq!(l.iter().find(|c| c.id == "replace_in_project").unwrap().keys, vec!["Mod+Shift+H"]);
    assert!(l.iter().all(|c| c.label == format!("command.{}", c.id)));
}
