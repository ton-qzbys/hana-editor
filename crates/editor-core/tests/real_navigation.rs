//! Real helpers, end to end through `Core`: the questions behind Ctrl click, the code lens count, Go to implementation, the hover card,
//! quick fixes and the hierarchies, asked of a real Eclipse JDT LS (Java, on `tests/fixtures/spring-sample` plus a few files) and a
//! real typescript-language-server (a small TypeScript project). Both helpers are downloaded by the app's own download path (pinned
//! versions, the proxy of the environment) into `HANA_NAV_DATA` (default: a temp folder; reuse a folder to skip the download).
//! They need a network that reaches the helper downloads (and, for Java, the Gradle distribution and Maven Central), take minutes the
//! first time, and print every timing, so they are ignored by default:
//!
//!     HANA_NAV_DATA=/tmp/hana-nav-data cargo test -p editor-core --test real_navigation -- --ignored --nocapture --test-threads=1
//!
//! (`HANA_NAV_WAIT=<seconds>` changes how long a helper may take to answer the first time, default 420.)
use editor_core::handlers::Core;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let (p, name) = (e.path(), e.file_name());
        if name == "build" || name == ".gradle" {
            continue;
        }
        if p.is_dir() {
            copy_dir(&p, &to.join(&name));
        } else {
            std::fs::copy(&p, to.join(&name)).unwrap();
        }
    }
}

fn data_dir() -> PathBuf {
    let d = std::env::var("HANA_NAV_DATA")
        .map(PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir().join(format!("hana-editor-nav-data-{}", std::process::id())));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn wait_secs() -> u64 {
    std::env::var("HANA_NAV_WAIT").ok().and_then(|v| v.parse().ok()).unwrap_or(420)
}

fn is_slow(e: &editor_core::error::EditorError) -> bool {
    let s = format!("{e:?}");
    s.contains("engine.lsp.downloading") || s.contains("engine.lsp.slow") || s.contains("engine.lsp.stopped")
}

/// Ask `command` until the helper answers (it may still be downloading or importing) and `ok` accepts the answer.
fn ask_until(core: &Core, what: &str, command: &str, args: Value, ok: impl Fn(&Value) -> bool) -> (Value, Duration) {
    let t0 = Instant::now();
    loop {
        match core.handle(command, &args) {
            Ok(v) if ok(&v) => {
                eprintln!("  {what}: {:?} -> {}", t0.elapsed(), short(&v));
                return (v, t0.elapsed());
            }
            Ok(_) => {}
            Err(e) if is_slow(&e) => {}
            Err(e) => panic!("{what}: {command} failed: {e:?}"),
        }
        assert!(
            t0.elapsed() < Duration::from_secs(wait_secs()),
            "{what}: {command} never gave an accepted answer in {:?}; last problems: {:?}",
            t0.elapsed(),
            core.handle("list_problems", &json!({}))
        );
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn short(v: &Value) -> String {
    let s = v.to_string();
    if s.len() > 220 {
        format!("{}…", s.chars().take(220).collect::<String>())
    } else {
        s
    }
}

/// 0-based (line, col) of the `nth` (0-based) occurrence of `needle` in `text`, `offset` characters into the needle.
fn spot(text: &str, needle: &str, nth: usize, offset: usize) -> (u32, u32) {
    let mut seen = 0;
    for (i, l) in text.lines().enumerate() {
        let mut from = 0;
        while let Some(c) = l[from..].find(needle) {
            if seen == nth {
                return (i as u32, (l[..from + c].chars().count() + offset) as u32);
            }
            seen += 1;
            from += c + needle.len();
        }
    }
    panic!("`{needle}` #{nth} not in the file");
}

fn paths(v: &Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x["path"].as_str().map(str::to_string)).collect()).unwrap_or_default()
}

const GREETER: &str = "package com.acme.sample;\n\n/** Says hello. */\npublic interface Greeter {\n    /** Builds the greeting for one name. */\n    String greet(String name);\n}\n";
const POLITE: &str = "package com.acme.sample;\n\nimport org.springframework.stereotype.Service;\n\n@Service\npublic class PoliteGreeter implements Greeter {\n    @Override\n    public String greet(String name) {\n        return \"Good day, \" + name;\n    }\n}\n";
const CONTROLLER: &str = "package com.acme.sample;\n\nimport org.springframework.web.bind.annotation.GetMapping;\nimport org.springframework.web.bind.annotation.RestController;\n\n@RestController\npublic class GreetingController {\n    private final Greeter greeter;\n\n    public GreetingController(Greeter greeter) {\n        this.greeter = greeter;\n    }\n\n    @GetMapping(\"/greet\")\n    public String hello() {\n        return greeter.greet(\"Somchai\");\n    }\n}\n";
const UNUSED: &str =
    "package com.acme.sample;\n\nimport java.util.Map;\nimport java.util.List;\n\npublic class Unused {\n    List<String> names;\n}\n";
const BROKEN: &str = "package com.acme.sample;\n\npublic class Broken {\n    List<String> names;\n}\n";

#[test]
#[ignore = "real Eclipse JDT LS: downloads, Gradle import; run with --ignored"]
fn real_jdtls_answers_the_navigation_questions_on_the_spring_sample() {
    let root = std::env::temp_dir().join(format!("hana-editor-nav-java-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    copy_dir(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/spring-sample"), &root);
    let pkg = root.join("src/main/java/com/acme/sample");
    for (name, text) in [
        ("Greeter.java", GREETER),
        ("PoliteGreeter.java", POLITE),
        ("GreetingController.java", CONTROLLER),
        ("Broken.java", BROKEN),
        ("Unused.java", UNUSED),
    ] {
        std::fs::write(pkg.join(name), text).unwrap();
    }
    let core = Core::new(data_dir());
    core.handle("open_folder", &json!({ "path": root.to_string_lossy() })).unwrap();
    let rel = |n: &str| format!("src/main/java/com/acme/sample/{n}");
    let (ctl, greeter) = (rel("GreetingController.java"), rel("Greeter.java"));
    let t0 = Instant::now();
    eprintln!("jdtls on spring-sample:");

    // symbols: the first answer includes the download of the helper and its runtime, and the Gradle import
    let (syms, first) =
        ask_until(&core, "symbols of the controller (first answer, with downloads + import)", "lsp_symbols", json!({ "path": ctl }), |v| {
            v.as_array().is_some_and(|a| a.len() >= 3)
        });
    let names: Vec<&str> = syms.as_array().unwrap().iter().filter_map(|s| s["name"].as_str()).collect();
    assert!(names.contains(&"GreetingController") && names.iter().any(|n| n.starts_with("hello")), "{names:?}");
    // jdtls lists the package first (kind module), then the class with its whole range
    let class = syms.as_array().unwrap().iter().find(|s| s["name"] == "GreetingController").unwrap();
    assert!(class["kind"] == "class" && class["end_line"].as_u64().unwrap() > class["line"].as_u64().unwrap(), "{class}");

    // Ctrl click: the call `greeter.greet(` in the controller goes to the interface
    let ctl_text = CONTROLLER;
    let (l, c) = spot(ctl_text, "greeter.greet(", 0, 10);
    let (def, d) = ask_until(&core, "definition of greeter.greet", "lsp_definition", json!({ "path": ctl, "line": l, "col": c }), |v| {
        !v.as_array().unwrap().is_empty()
    });
    assert!(paths(&def).iter().any(|p| p.ends_with("Greeter.java")), "{def}");
    eprintln!("    ^ Ctrl click (warm): {d:?}");

    // the code lens count: usages of Greeter.greet (declaration in the interface)
    let (gl, gc) = spot(GREETER, "greet(", 0, 0);
    let (refs, _) = ask_until(
        &core,
        "references of Greeter.greet (code lens count)",
        "lsp_references",
        json!({ "path": greeter, "line": gl, "col": gc }),
        |v| !v.as_array().unwrap().is_empty(),
    );
    assert!(paths(&refs).iter().any(|p| p.ends_with("GreetingController.java")), "{refs}");

    // Go to implementation of the interface method
    let (imp, _) =
        ask_until(&core, "implementation of Greeter.greet", "lsp_implementation", json!({ "path": greeter, "line": gl, "col": gc }), |v| {
            !v.as_array().unwrap().is_empty()
        });
    assert!(paths(&imp).iter().any(|p| p.ends_with("PoliteGreeter.java")), "{imp}");
    // ... and of the interface itself (what the Spring jump asks for the type of an injected variable)
    let (tl, tc) = spot(CONTROLLER, "Greeter greeter;", 0, 0);
    let (imp_t, _) = ask_until(
        &core,
        "implementation of the injected type Greeter",
        "lsp_implementation",
        json!({ "path": ctl, "line": tl, "col": tc }),
        |v| !v.as_array().unwrap().is_empty(),
    );
    assert!(paths(&imp_t).iter().any(|p| p.ends_with("PoliteGreeter.java")), "{imp_t}");

    // hover card
    let (hover, _) = ask_until(&core, "hover on greet", "lsp_hover", json!({ "path": ctl, "line": l, "col": c }), |v| {
        v["text"].as_str().is_some_and(|t| t.contains("greet"))
    });
    eprintln!("    hover text starts: {:?}", hover["text"].as_str().unwrap().chars().take(120).collect::<String>());

    // quick fix: `List<String>` without an import offers the import
    let broken = rel("Broken.java");
    let (bl, bc) = spot(BROKEN, "List<", 0, 1);
    let (acts, _) = ask_until(
        &core,
        "quick fix for the missing import",
        "lsp_code_actions",
        json!({ "path": broken, "line": bl, "col": bc, "endLine": bl, "endCol": bc }),
        |v| v.as_array().unwrap().iter().any(|a| a["title"].as_str().is_some_and(|t| t.contains("(java.util)"))),
    );
    let fix = acts.as_array().unwrap().iter().find(|a| a["title"].as_str().unwrap().contains("(java.util)")).unwrap();
    assert!(fix["edits"]["files"][0]["edits"][0]["new_text"].as_str().unwrap().contains("import java.util.List"), "{fix}");

    // organize imports (the save step): the unused `Map` import goes
    let unused = rel("Unused.java");
    let (org, _) = ask_until(
        &core,
        "organize imports",
        "lsp_code_actions",
        json!({ "path": unused, "line": 0, "col": 0, "endLine": 7, "endCol": 1, "only": "source.organizeImports" }),
        |v| v.as_array().unwrap().iter().any(|a| a["kind"].as_str().is_some_and(|k| k.starts_with("source.organizeImports"))),
    );
    assert!(org.to_string().contains("new_text"), "{org}");

    // hierarchies: who calls greet, which classes extend / implement Greeter
    let (calls, _) = ask_until(
        &core,
        "incoming calls of Greeter.greet",
        "lsp_hierarchy",
        json!({ "path": greeter, "line": gl, "col": gc, "direction": "incoming" }),
        |v| !v.as_array().unwrap().is_empty(),
    );
    assert!(calls.as_array().unwrap().iter().any(|i| i["name"].as_str().is_some_and(|n| n.starts_with("hello"))), "{calls}");
    let (il, ic) = spot(GREETER, "Greeter {", 0, 0);
    let (subs, _) = ask_until(
        &core,
        "subtypes of Greeter",
        "lsp_hierarchy",
        json!({ "path": greeter, "line": il, "col": ic, "direction": "subtypes" }),
        |v| !v.as_array().unwrap().is_empty(),
    );
    assert!(subs.as_array().unwrap().iter().any(|i| i["name"] == "PoliteGreeter"), "{subs}");

    eprintln!("jdtls total {:?} (first answer {first:?})", t0.elapsed());
    let _ = core.handle("lsp_stop", &json!({ "language": "java" }));
    let _ = std::fs::remove_dir_all(&root);
}

const TS_UTIL: &str =
    "export function add(a: number, b: number): number {\n  return a + b;\n}\n\nexport interface Shape {\n  area(): number;\n}\n";
const TS_SQUARE: &str = "import { Shape } from './util';\n\nexport class Square implements Shape {\n  constructor(private side: number) {}\n  area(): number {\n    return this.side * this.side;\n  }\n}\n";
const TS_MAIN: &str = "import { add } from './util';\n\nexport const total = add(1, 2);\nexport const again = add(total, 3);\n";
const TS_NEEDS_IMPORT: &str = "export const x = add(4, 5);\n";

#[test]
#[ignore = "real typescript-language-server: downloads the private Node and the pinned packages; run with --ignored"]
fn real_typescript_server_answers_the_navigation_questions() {
    let root = std::env::temp_dir().join(format!("hana-editor-nav-ts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("package.json"), "{\"name\":\"nav-sample\"}").unwrap();
    std::fs::write(root.join("tsconfig.json"), "{\"compilerOptions\":{\"target\":\"ES2020\",\"module\":\"ESNext\",\"moduleResolution\":\"Bundler\",\"strict\":true},\"include\":[\"src\"]}").unwrap();
    for (n, t) in [("util.ts", TS_UTIL), ("square.ts", TS_SQUARE), ("main.ts", TS_MAIN), ("needs-import.ts", TS_NEEDS_IMPORT)] {
        std::fs::write(root.join("src").join(n), t).unwrap();
    }
    let core = Core::new(data_dir());
    core.handle("open_folder", &json!({ "path": root.to_string_lossy() })).unwrap();
    let t0 = Instant::now();
    eprintln!("typescript-language-server on a small project:");

    let (syms, first) =
        ask_until(&core, "symbols of main.ts (first answer, with downloads)", "lsp_symbols", json!({ "path": "src/main.ts" }), |v| {
            v.as_array().is_some_and(|a| !a.is_empty())
        });
    assert!(syms.as_array().unwrap().iter().any(|s| s["name"] == "total"), "{syms}");

    let (l, c) = spot(TS_MAIN, "add(1", 0, 1);
    let (def, d) = ask_until(&core, "definition of add", "lsp_definition", json!({ "path": "src/main.ts", "line": l, "col": c }), |v| {
        !v.as_array().unwrap().is_empty()
    });
    assert!(paths(&def).iter().any(|p| p.ends_with("util.ts")), "{def}");
    eprintln!("    ^ Ctrl click (warm): {d:?}");

    let (dl, dc) = spot(TS_UTIL, "add(", 0, 0);
    let (refs, _) = ask_until(
        &core,
        "references of add (code lens count)",
        "lsp_references",
        json!({ "path": "src/util.ts", "line": dl, "col": dc }),
        |v| v.as_array().unwrap().len() >= 2,
    );
    assert!(paths(&refs).iter().all(|p| p.ends_with("main.ts") || p.ends_with("needs-import.ts")), "{refs}");

    let (sl, sc) = spot(TS_UTIL, "area(", 0, 0);
    let (imp, _) = ask_until(
        &core,
        "implementation of Shape.area",
        "lsp_implementation",
        json!({ "path": "src/util.ts", "line": sl, "col": sc }),
        |v| !v.as_array().unwrap().is_empty(),
    );
    assert!(paths(&imp).iter().any(|p| p.ends_with("square.ts")), "{imp}");

    let (hover, _) = ask_until(&core, "hover on add", "lsp_hover", json!({ "path": "src/main.ts", "line": l, "col": c }), |v| {
        v["text"].as_str().is_some_and(|t| t.contains("add"))
    });
    eprintln!("    hover text starts: {:?}", hover["text"].as_str().unwrap().chars().take(100).collect::<String>());

    let (nl, nc) = spot(TS_NEEDS_IMPORT, "add(", 0, 1);
    let (acts, _) = ask_until(
        &core,
        "quick fix for the missing import",
        "lsp_code_actions",
        json!({ "path": "src/needs-import.ts", "line": nl, "col": nc, "endLine": nl, "endCol": nc + 2 }),
        |v| v.as_array().unwrap().iter().any(|a| a["title"].as_str().is_some_and(|t| t.to_lowercase().contains("import"))),
    );
    let fix = acts.as_array().unwrap().iter().find(|a| a["title"].as_str().unwrap().to_lowercase().contains("import")).unwrap();
    assert!(fix["edits"]["files"][0]["edits"][0]["new_text"].as_str().unwrap().contains("import"), "{fix}");

    let (calls, _) = ask_until(
        &core,
        "incoming calls of add",
        "lsp_hierarchy",
        json!({ "path": "src/util.ts", "line": dl, "col": dc, "direction": "incoming" }),
        |v| !v.as_array().unwrap().is_empty(),
    );
    assert!(!calls.as_array().unwrap().is_empty());
    eprintln!("typescript total {:?} (first answer {first:?})", t0.elapsed());
    let _ = core.handle("lsp_stop", &json!({ "language": "typescript" }));
    let _ = std::fs::remove_dir_all(&root);
}
