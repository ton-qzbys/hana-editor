//! Review 1, bug 3: a bare `Command::new` opens a console window on Windows. Every spawn goes through `proc::quiet`.
use std::path::Path;

fn scan(dir: &Path, bad: &mut Vec<String>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            scan(&p, bad);
        } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("proc.rs") {
            let text = std::fs::read_to_string(&p).unwrap();
            // unit tests (after `#[cfg(test)]`) may call git directly: they never run on the user's screen
            let code = text.split("#[cfg(test)]").next().unwrap();
            for (i, l) in code.lines().enumerate() {
                if l.contains("Command::new(") && !l.trim_start().starts_with("//") {
                    bad.push(format!("{}:{}: {}", p.display(), i + 1, l.trim()));
                }
            }
        }
    }
}

#[test]
fn every_process_goes_through_proc_quiet() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut bad = vec![];
    scan(&root.join("src"), &mut bad);
    scan(&root.join("../../src-tauri/src"), &mut bad);
    assert!(bad.is_empty(), "use crate::proc::quiet instead of a bare Command::new:\n{}", bad.join("\n"));
}
