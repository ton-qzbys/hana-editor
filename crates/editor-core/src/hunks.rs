//! Harness hunks: reading the unified-diff text of a hunk and reverting it in a file ("ไม่รับ" = write the revert into the
//! thread's worktree; Harness sees the file again at its next step). A hunk that no longer matches the file (the user or
//! the agent changed those lines since) is never forced: the revert says `engine.hunkMoved` and the file stays as it is.
use crate::contract::DiffLine;
use crate::error::EditorError;

/// The lines of a hunk's text. `@@` headers and `\ No newline` marks are dropped; an empty line is an empty context line.
pub fn parse(text: &str) -> Vec<DiffLine> {
    let mut out = Vec::new();
    for l in text.split('\n') {
        let l = l.strip_suffix('\r').unwrap_or(l);
        if l.starts_with("@@") || l.starts_with('\\') {
            continue;
        }
        let (kind, rest) = match l.chars().next() {
            Some('+') => ("add", &l[1..]),
            Some('-') => ("remove", &l[1..]),
            Some(' ') => ("context", &l[1..]),
            _ => ("context", l),
        };
        out.push(DiffLine { kind: kind.into(), text: rest.into() });
    }
    while out.last().is_some_and(|l| l.kind == "context" && l.text.is_empty()) {
        out.pop();
    }
    out
}

/// A stable id for a hunk: FNV-1a of its path and text (the Harness id is used when it sends one).
pub fn id_of(path: &str, text: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in path.bytes().chain([0]).chain(text.bytes()) {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn side(lines: &[DiffLine], drop: &str) -> Vec<String> {
    lines.iter().filter(|l| l.kind != drop).map(|l| l.text.clone()).collect()
}

/// `content` with the hunk undone: the lines the hunk produced (context + added) become the lines it replaced
/// (context + removed). `new_start` is the 1-based first line of the hunk in the file.
pub fn revert(content: &str, lines: &[DiffLine], new_start: u32) -> Result<String, EditorError> {
    let crlf = content.contains("\r\n");
    let ends_nl = content.ends_with('\n');
    let body: Vec<&str> = content.strip_suffix('\n').unwrap_or(content).split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
    let (now, before) = (side(lines, "remove"), side(lines, "add"));
    let at = locate(&body, &now, new_start as usize).ok_or_else(|| EditorError::Harness("engine.hunkMoved".into()))?;
    let mut out: Vec<String> = body.iter().map(|s| s.to_string()).collect();
    out.splice(at..at + now.len(), before);
    let nl = if crlf { "\r\n" } else { "\n" };
    let mut s = out.join(nl);
    if ends_nl && !s.is_empty() {
        s.push_str(nl);
    }
    Ok(s)
}

/// Where the block `now` sits: at the line the hunk says, else the only place in the file it matches.
fn locate(body: &[&str], now: &[String], new_start: usize) -> Option<usize> {
    let matches_at = |i: usize| i + now.len() <= body.len() && body[i..i + now.len()].iter().zip(now).all(|(a, b)| *a == b.as_str());
    if now.is_empty() {
        // a pure removal with no context: put the lines back after line `new_start`
        return (new_start <= body.len()).then_some(new_start);
    }
    let hint = new_start.saturating_sub(1);
    if matches_at(hint) {
        return Some(hint);
    }
    let all: Vec<usize> = (0..body.len()).filter(|&i| matches_at(i)).collect();
    (all.len() == 1).then(|| all[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    const HUNK: &str = "@@ -25,3 +25,4 @@\n     public create() {\n-        var order = s.create(req);\n+        var order = s.create(req.toCommand());\n+        log(order);\n     }\n";

    #[test]
    fn parses_a_hunk_text() {
        let l = parse(HUNK);
        let kinds: Vec<&str> = l.iter().map(|l| l.kind.as_str()).collect();
        assert_eq!(kinds, ["context", "remove", "add", "add", "context"]);
        assert_eq!(l[1].text, "        var order = s.create(req);");
    }

    fn file() -> String {
        ["class A {", "    public create() {", "        var order = s.create(req.toCommand());", "        log(order);", "    }", "}"]
            .join("\n")
            + "\n"
    }

    #[test]
    fn reverts_at_the_hinted_line() {
        let out = revert(&file(), &parse(HUNK), 2).unwrap();
        assert_eq!(out, "class A {\n    public create() {\n        var order = s.create(req);\n    }\n}\n");
    }

    #[test]
    fn finds_a_moved_hunk_when_there_is_one_place() {
        let out = revert(&file(), &parse(HUNK), 40).unwrap();
        assert!(out.contains("s.create(req);") && !out.contains("log(order)"));
    }

    #[test]
    fn refuses_when_the_lines_changed() {
        let changed = file().replace("log(order);", "audit(order);");
        assert_eq!(revert(&changed, &parse(HUNK), 2), Err(EditorError::Harness("engine.hunkMoved".into())));
    }

    #[test]
    fn keeps_crlf_and_the_last_line() {
        let crlf = file().replace('\n', "\r\n");
        let out = revert(&crlf, &parse(HUNK), 2).unwrap();
        assert!(out.contains("\r\n") && !out.replace("\r\n", "").contains('\n') && out.ends_with("}\r\n"));
        let no_nl = file().trim_end().to_string();
        assert!(!revert(&no_nl, &parse(HUNK), 2).unwrap().ends_with('\n'));
    }

    #[test]
    fn a_pure_addition_is_removed_and_a_pure_removal_comes_back() {
        let add = parse("@@ -1,0 +2,1 @@\n+  added();\n");
        assert_eq!(revert("a\n  added();\nb\n", &add, 2).unwrap(), "a\nb\n");
        let rem = parse("@@ -2,1 +1,0 @@\n-  gone();\n");
        assert_eq!(revert("a\nb\n", &rem, 1).unwrap(), "a\n  gone();\nb\n");
    }

    #[test]
    fn ids_are_stable_and_differ_by_text() {
        assert_eq!(id_of("a", "x"), id_of("a", "x"));
        assert_ne!(id_of("a", "x"), id_of("a", "y"));
    }
}
