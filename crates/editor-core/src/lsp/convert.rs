//! LSP JSON ⇄ contract types. Lines and columns are 0-based, columns count UTF-16 units (what CodeMirror and LSP both use).
use crate::contract::{CodeAction, CompletionItem, DocSymbol, FileEdit, HierarchyItem, HoverInfo, Location, Problem, TextEdit, TextEdits};
use serde_json::Value;
use std::path::Path;

pub fn path_to_uri(path: &str) -> String {
    let p = path.replace('\\', "/");
    let mut out = String::from("file://");
    if !p.starts_with('/') {
        out.push('/');
    }
    for b in p.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' | b':' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

pub fn uri_to_path(uri: &str) -> String {
    let rest = uri.strip_prefix("file://").unwrap_or(uri);
    let mut bytes = Vec::new();
    let raw = rest.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' && i + 2 < raw.len() {
            if let Ok(v) = u8::from_str_radix(&String::from_utf8_lossy(&raw[i + 1..i + 3]), 16) {
                bytes.push(v);
                i += 3;
                continue;
            }
        }
        bytes.push(raw[i]);
        i += 1;
    }
    let s = String::from_utf8_lossy(&bytes).to_string();
    // "/C:/x" → "C:/x"
    let b = s.as_bytes();
    if b.len() > 2 && b[0] == b'/' && b[2] == b':' {
        s[1..].to_string()
    } else {
        s
    }
}

pub fn language_id(path: &str) -> &'static str {
    match Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "java" => "java",
        "ts" => "typescript",
        "tsx" => "typescriptreact",
        "js" | "mjs" | "cjs" => "javascript",
        "jsx" => "javascriptreact",
        "html" | "htm" => "html",
        "css" => "css",
        "scss" => "scss",
        "less" => "less",
        "json" => "json",
        "properties" => "properties",
        _ => "plaintext",
    }
}

/// The helper (server family) that answers a file: "java" | "typescript" | "html" | "css", or `None` (no helper).
pub fn helper_for(path: &str) -> Option<&'static str> {
    match language_id(path) {
        "java" => Some("java"),
        "typescript" | "typescriptreact" | "javascript" | "javascriptreact" => Some("typescript"),
        "html" => Some("html"),
        "css" | "scss" | "less" => Some("css"),
        _ => None,
    }
}

pub fn kind_name(k: u64) -> &'static str {
    match k {
        1 => "text",
        2 => "method",
        3 => "function",
        4 => "constructor",
        5 => "field",
        6 => "variable",
        7 => "class",
        8 => "interface",
        9 => "module",
        10 => "property",
        11 => "unit",
        12 => "value",
        13 => "enum",
        14 => "keyword",
        15 => "snippet",
        16 => "color",
        17 => "file",
        18 => "reference",
        19 => "folder",
        20 => "enum_member",
        21 => "constant",
        22 => "struct",
        23 => "event",
        24 => "operator",
        25 => "type_parameter",
        _ => "text",
    }
}

fn markup_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Object(o) => o.get("value").and_then(Value::as_str).unwrap_or("").to_string(),
        Value::Array(a) => a.iter().map(markup_text).filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n"),
        _ => String::new(),
    }
}

pub fn completions(v: &Value) -> Vec<CompletionItem> {
    let items = if v.is_array() { v.as_array() } else { v["items"].as_array() };
    items
        .map(|a| {
            a.iter()
                .take(200)
                .map(|i| {
                    let label = i["label"].as_str().unwrap_or("").to_string();
                    let doc = markup_text(&i["documentation"]);
                    CompletionItem {
                        insert: i["textEdit"]["newText"].as_str().or(i["insertText"].as_str()).unwrap_or(&label).to_string(),
                        kind: kind_name(i["kind"].as_u64().unwrap_or(1)).into(),
                        detail: i["detail"].as_str().or(i["labelDetails"]["detail"].as_str()).map(str::to_string),
                        doc: doc.lines().find(|l| !l.trim().is_empty()).map(|l| l.trim().to_string()),
                        label,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn hover(v: &Value) -> Option<HoverInfo> {
    let text = markup_text(&v["contents"]);
    (!text.trim().is_empty()).then_some(HoverInfo { text })
}

fn one_location(v: &Value) -> Option<Location> {
    let uri = v["uri"].as_str().or(v["targetUri"].as_str())?;
    let start = if v["range"].is_object() { &v["range"]["start"] } else { &v["targetSelectionRange"]["start"] };
    Some(Location { path: uri_to_path(uri), line: start["line"].as_u64()? as u32, col: start["character"].as_u64()? as u32 })
}

pub fn locations(v: &Value) -> Vec<Location> {
    match v {
        Value::Array(a) => a.iter().filter_map(one_location).collect(),
        Value::Object(_) => one_location(v).into_iter().collect(),
        _ => vec![],
    }
}

fn text_edits(list: &Value) -> Vec<TextEdit> {
    list.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|e| {
                    Some(TextEdit {
                        line: e["range"]["start"]["line"].as_u64()? as u32,
                        col: e["range"]["start"]["character"].as_u64()? as u32,
                        end_line: e["range"]["end"]["line"].as_u64()? as u32,
                        end_col: e["range"]["end"]["character"].as_u64()? as u32,
                        new_text: e["newText"].as_str()?.to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// A `WorkspaceEdit` (both `changes` and `documentChanges` shapes).
pub fn workspace_edit(v: &Value) -> TextEdits {
    let mut files = Vec::new();
    if let Some(ch) = v["changes"].as_object() {
        for (uri, list) in ch {
            files.push(FileEdit { path: uri_to_path(uri), edits: text_edits(list) });
        }
    }
    if let Some(dc) = v["documentChanges"].as_array() {
        for d in dc {
            if let Some(uri) = d["textDocument"]["uri"].as_str() {
                files.push(FileEdit { path: uri_to_path(uri), edits: text_edits(&d["edits"]) });
            }
        }
    }
    files.retain(|f| !f.edits.is_empty());
    TextEdits { files }
}

/// `textDocument/documentSymbol` (nested `DocumentSymbol[]` or flat `SymbolInformation[]`) as one flat list in reading order.
pub fn doc_symbols(v: &Value) -> Vec<DocSymbol> {
    fn walk(list: &[Value], depth: u32, out: &mut Vec<DocSymbol>) {
        for s in list {
            let (range, sel) = if s["location"].is_object() {
                (&s["location"]["range"], &s["location"]["range"])
            } else {
                (&s["range"], if s["selectionRange"].is_object() { &s["selectionRange"] } else { &s["range"] })
            };
            let n = |v: &Value| v.as_u64().map(|x| x as u32);
            if let (Some(line), Some(col), Some(end_line), Some(end_col)) =
                (n(&sel["start"]["line"]), n(&sel["start"]["character"]), n(&range["end"]["line"]), n(&range["end"]["character"]))
            {
                out.push(DocSymbol {
                    name: s["name"].as_str().unwrap_or("").to_string(),
                    kind: kind_name(s["kind"].as_u64().map(symbol_kind).unwrap_or(1)).into(),
                    detail: s["detail"].as_str().filter(|d| !d.is_empty()).map(str::to_string),
                    depth,
                    start_line: n(&range["start"]["line"]).unwrap_or(line),
                    line,
                    col,
                    end_line,
                    end_col,
                });
            }
            if let Some(c) = s["children"].as_array() {
                walk(c, depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    if let Some(a) = v.as_array() {
        walk(a, 0, &mut out);
    }
    out
}

/// LSP `SymbolKind` numbers differ from `CompletionItemKind`; map them onto the same names the UI already has icons for.
fn symbol_kind(k: u64) -> u64 {
    match k {
        2..=4 => 9,  // module / namespace / package
        5 | 23 => 7, // class / struct
        6 => 2,      // method
        7 | 8 => 5,  // property / field
        9 => 4,      // constructor
        10 => 13,    // enum
        11 => 8,     // interface
        12 => 3,     // function
        13 => 6,     // variable
        14 => 21,    // constant
        22 => 20,    // enum member
        26 => 25,    // type parameter
        _ => 1,
    }
}

/// The workspace edit of one code action: its `edit`, or the edit jdtls wraps in a `java.apply.workspaceEdit` command.
pub fn action_edit(c: &Value) -> Option<&Value> {
    if c["edit"].is_object() {
        return Some(&c["edit"]);
    }
    let cmd = if c["command"].is_object() { &c["command"] } else { c };
    if cmd["command"].as_str() == Some("java.apply.workspaceEdit") {
        return cmd["arguments"].as_array().and_then(|a| a.first()).filter(|e| e.is_object());
    }
    None
}

/// `CodeAction[]` of the helper (other server commands are left out: this client runs none).
pub fn code_actions(v: &Value) -> Vec<CodeAction> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter(|c| c["title"].is_string())
                .filter_map(|c| {
                    let e = action_edit(c)?;
                    Some(CodeAction {
                        title: c["title"].as_str().unwrap_or("").to_string(),
                        kind: c["kind"].as_str().map(str::to_string),
                        preferred: c["isPreferred"].as_bool().unwrap_or(false),
                        edits: workspace_edit(e),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// One item of a call or type hierarchy answer (`from` / `to` wrappers of call hierarchy are looked through).
pub fn hierarchy_items(v: &Value, wrapper: Option<&str>) -> Vec<HierarchyItem> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    let it = match wrapper {
                        Some(w) => &x[w],
                        None => x,
                    };
                    let start = &it["selectionRange"]["start"];
                    Some(HierarchyItem {
                        name: it["name"].as_str()?.to_string(),
                        detail: it["detail"].as_str().filter(|d| !d.is_empty()).map(str::to_string),
                        kind: kind_name(symbol_kind(it["kind"].as_u64().unwrap_or(1))).into(),
                        path: uri_to_path(it["uri"].as_str()?),
                        line: start["line"].as_u64()? as u32,
                        col: start["character"].as_u64()? as u32,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn file_edits(path: &str, list: &Value) -> TextEdits {
    let edits = text_edits(list);
    TextEdits { files: if edits.is_empty() { vec![] } else { vec![FileEdit { path: path.into(), edits }] } }
}

pub fn problems(uri: &str, list: &[Value]) -> Vec<Problem> {
    list.iter()
        .map(|d| Problem {
            path: uri_to_path(uri),
            line: d["range"]["start"]["line"].as_u64().unwrap_or(0) as u32,
            col: d["range"]["start"]["character"].as_u64().unwrap_or(0) as u32,
            severity: match d["severity"].as_u64().unwrap_or(1) {
                1 => "error",
                2 => "warning",
                _ => "info",
            }
            .into(),
            message: d["message"].as_str().unwrap_or("").to_string(),
            source: d["source"].as_str().map(str::to_string),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn uri_round_trip_with_spaces_thai_and_drive_letters() {
        let u = path_to_uri("C:\\Users\\ต้น อ่อน\\a b.java");
        assert!(u.starts_with("file:///C:/Users/%E0"));
        assert_eq!(uri_to_path(&u), "C:/Users/ต้น อ่อน/a b.java");
        assert_eq!(uri_to_path("file:///home/x/y.ts"), "/home/x/y.ts");
        assert_eq!(path_to_uri("/home/x/y.ts"), "file:///home/x/y.ts");
    }

    #[test]
    fn completion_hover_and_locations_map() {
        let c = completions(
            &json!({"items":[{"label":"findById","kind":2,"detail":"Optional<Order>","documentation":{"kind":"markdown","value":"\nFinds one.\nMore"}}]}),
        );
        assert_eq!((c[0].kind.as_str(), c[0].insert.as_str(), c[0].doc.as_deref()), ("method", "findById", Some("Finds one.")));
        assert_eq!(hover(&json!({"contents":["a",{"language":"java","value":"b"}]})).unwrap().text, "a\n\nb");
        assert!(hover(&json!({"contents":""})).is_none());
        let l = locations(&json!([{"targetUri":"file:///a/B.java","targetSelectionRange":{"start":{"line":3,"character":4}}}]));
        assert_eq!((l[0].path.as_str(), l[0].line, l[0].col), ("/a/B.java", 3, 4));
    }

    #[test]
    fn workspace_edits_and_problems_map() {
        let e = workspace_edit(
            &json!({"documentChanges":[{"textDocument":{"uri":"file:///a.ts"},"edits":[{"range":{"start":{"line":1,"character":2},"end":{"line":1,"character":5}},"newText":"x"}]}]}),
        );
        assert_eq!(e.files[0].edits[0].new_text, "x");
        let p = problems("file:///a.ts", &[json!({"severity":2,"message":"m","range":{"start":{"line":0,"character":1}},"source":"ts"})]);
        assert_eq!((p[0].severity.as_str(), p[0].col), ("warning", 1));
    }
}
