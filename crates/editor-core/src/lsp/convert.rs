//! LSP JSON ⇄ contract types. Lines and columns are 0-based, columns count UTF-16 units (what CodeMirror and LSP both use).
use crate::contract::{CompletionItem, FileEdit, HoverInfo, Location, Problem, TextEdit, TextEdits};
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
