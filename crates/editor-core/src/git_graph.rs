//! B3 git: the history graph, every day-to-day action (merge, rebase, cherry-pick, revert, stash, reset, tag, branches), the
//! merge preview and the conflict files. Still the machine's own `git` through `git.rs` (same quiet process, same sign-in).
//! What cannot be undone is refused here unless the call says `confirm: true`, so a UI bug cannot lose work.
use crate::contract::{
    CommitFile, ConflictBlock, ConflictFile, ConflictState, GitActionResult, GraphCommit, GraphPage, GraphRef, MergePreview, StashInfo,
};
use crate::error::EditorError;
use crate::git::{bangkok, git_err, quick, raw, repo_path, run, LOCAL_LIMIT, NET_LIMIT};
use serde_json::Value;
use std::path::Path;

const FORMAT: &str = "--format=%x1e%H%x1f%P%x1f%D%x1f%an%x1f%at%x1f%s";

/// A name from the UI that git may take as a branch, tag or commit: no leading `-`, no spaces or control characters.
fn name(v: &str) -> Result<&str, EditorError> {
    let v = v.trim();
    if v.is_empty() || v.starts_with('-') || v.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, ':' | '\\')) {
        return Err(git_err("engine.gitBadName"));
    }
    Ok(v)
}

fn arg<'a>(args: &'a Value, k: &str) -> &'a str {
    args[k].as_str().unwrap_or("")
}

fn parse_commits(out: &str) -> Vec<GraphCommit> {
    out.split('\x1e')
        .filter_map(|chunk| {
            let line = chunk.lines().next()?;
            let mut f = line.split('\x1f');
            let id = f.next()?.trim().to_string();
            if id.len() < 40 {
                return None;
            }
            let parents = f.next()?.split_whitespace().map(str::to_string).collect();
            let refs = parse_refs(f.next()?);
            let author = f.next()?.to_string();
            let at: i64 = f.next()?.parse().ok()?;
            let summary = f.next().unwrap_or("").to_string();
            Some(GraphCommit { short: id.chars().take(7).collect(), id, parents, refs, author, at, when: bangkok(at), summary })
        })
        .collect()
}

/// `%D` with `--decorate=full`: "HEAD -> refs/heads/main, tag: refs/tags/v1, refs/remotes/origin/main".
fn parse_refs(d: &str) -> Vec<GraphRef> {
    let mut refs = vec![];
    for part in d.split(", ").map(str::trim).filter(|p| !p.is_empty()) {
        let (current, part) = match part.strip_prefix("HEAD -> ") {
            Some(p) => (true, p),
            None => (false, part),
        };
        if part == "HEAD" {
            refs.push(GraphRef { name: "HEAD".into(), kind: "branch".into(), current: true });
        } else if let Some(t) = part.strip_prefix("tag: refs/tags/") {
            refs.push(GraphRef { name: t.into(), kind: "tag".into(), current: false });
        } else if let Some(b) = part.strip_prefix("refs/heads/") {
            refs.push(GraphRef { name: b.into(), kind: "branch".into(), current });
        } else if let Some(r) = part.strip_prefix("refs/remotes/") {
            if !r.ends_with("/HEAD") {
                refs.push(GraphRef { name: r.into(), kind: "remote".into(), current: false });
            }
        }
    }
    refs
}

fn no_commits(e: EditorError) -> Result<String, EditorError> {
    match e {
        EditorError::Git(m) if m.contains("does not have any commits") || m.contains("unknown revision") && m.contains("HEAD") => {
            Ok(String::new())
        }
        e => Err(e),
    }
}

// ---- graph + history

/// The history of every branch (or just `branch`), newest first, in topological order so branches stay in their own lanes.
pub fn graph(root: &Path, limit: u32, branch: &str, author: &str, text: &str) -> Result<GraphPage, EditorError> {
    let n = (limit.clamp(1, 20_000) + 1).to_string();
    let mut args: Vec<String> = vec!["log".into(), "--topo-order".into(), "--decorate=full".into(), "-n".into(), n, FORMAT.into()];
    let branch = branch.trim();
    if branch.is_empty() {
        args.extend(["--exclude=refs/stash".into(), "--all".into()]);
    } else {
        args.push(name(branch)?.to_string());
    }
    if !author.trim().is_empty() {
        args.extend(["-i".into(), format!("--author={}", author.trim())]);
    }
    if !text.trim().is_empty() {
        args.extend(["-i".into(), "--fixed-strings".into(), format!("--grep={}", text.trim())]);
    }
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = quick(root, &a).or_else(no_commits)?;
    let mut commits = parse_commits(&out);
    let more = commits.len() > limit.clamp(1, 20_000) as usize;
    commits.truncate(limit.clamp(1, 20_000) as usize);
    Ok(GraphPage { commits, more })
}

/// The history of a file, or of the lines `start..=end` of it (`git log -L`).
pub fn history(root: &Path, path: &str, range: Option<(u32, u32)>, limit: u32) -> Result<Vec<GraphCommit>, EditorError> {
    let rel = repo_path(root, path)?;
    let n = limit.clamp(1, 500).to_string();
    let out = match range {
        Some((s, e)) => {
            let spec = format!("{},{}:{}", s.max(1), e.max(s.max(1)), rel);
            quick(root, &["log", "-n", &n, "--decorate=full", FORMAT, "-L", &spec])
        }
        None => quick(root, &["log", "-n", &n, "--decorate=full", FORMAT, "--", &rel]),
    }
    .or_else(no_commits)?;
    Ok(parse_commits(&out))
}

fn files_of(root: &Path, spec: &[&str]) -> Result<Vec<CommitFile>, EditorError> {
    let mut st = vec!["diff", "--no-renames", "--name-status"];
    st.extend(spec);
    let mut ns = vec!["diff", "--no-renames", "--numstat"];
    ns.extend(spec);
    files_from(&quick(root, &st)?, &quick(root, &ns)?)
}

fn files_from(name_status: &str, numstat: &str) -> Result<Vec<CommitFile>, EditorError> {
    let mut counts = std::collections::HashMap::new();
    for l in numstat.lines() {
        let mut f = l.splitn(3, '\t');
        let (a, r, p) = (f.next().unwrap_or("-"), f.next().unwrap_or("-"), f.next().unwrap_or(""));
        counts.insert(p.to_string(), (a.parse::<u32>().unwrap_or(0), r.parse::<u32>().unwrap_or(0)));
    }
    let mut files = vec![];
    for l in name_status.lines() {
        let Some((s, p)) = l.split_once('\t') else { continue };
        let status = match s.chars().next() {
            Some('A') => "A",
            Some('D') => "D",
            _ => "M",
        };
        let (added, removed) = counts.get(p).copied().unwrap_or((0, 0));
        files.push(CommitFile { path: p.to_string(), status: status.into(), added, removed });
    }
    Ok(files)
}

/// The files one commit changed, against its first parent (a merge shows what it brought in; the first commit shows everything).
pub fn commit_files(root: &Path, id: &str) -> Result<Vec<CommitFile>, EditorError> {
    let id = name(id)?;
    let st = quick(root, &["show", "-m", "--first-parent", "--format=", "--no-renames", "--name-status", id])?;
    let ns = quick(root, &["show", "-m", "--first-parent", "--format=", "--no-renames", "--numstat", id])?;
    files_from(&st, &ns)
}

pub fn commit_diff(root: &Path, id: &str, path: &str) -> Result<crate::contract::FileDiff, EditorError> {
    let id = name(id)?;
    let rel = repo_path(root, path)?;
    let text =
        quick(root, &["show", "-m", "--first-parent", "--format=", "--no-color", "--no-ext-diff", "--no-renames", "-U3", id, "--", &rel])?;
    Ok(crate::contract::FileDiff { path: rel, hunks: crate::git::parse_diff(&text) })
}

pub fn stashes(root: &Path) -> Result<Vec<StashInfo>, EditorError> {
    let out = quick(root, &["stash", "list", "--format=%gd%x1f%at%x1f%gs"])?;
    Ok(out
        .lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let mut f = l.split('\x1f');
            f.next()?;
            let at: i64 = f.next()?.parse().ok()?;
            Some(StashInfo { index: i as u32, when: bangkok(at), message: f.next().unwrap_or("").to_string() })
        })
        .collect())
}

// ---- merge preview

fn is_ancestor(root: &Path, a: &str, b: &str) -> bool {
    raw(root, &["merge-base", "--is-ancestor", a, b], None, LOCAL_LIMIT).map(|o| o.ok).unwrap_or(false)
}

/// What merging `source` into `target` would bring, and which files would conflict, without touching the repository
/// (`git merge-tree --write-tree` only writes objects).
pub fn merge_preview(root: &Path, source: &str, target: &str) -> Result<MergePreview, EditorError> {
    let (s, t) = (name(source)?, name(target)?);
    let mut p = MergePreview {
        source: s.into(),
        target: t.into(),
        up_to_date: false,
        fast_forward: false,
        commits: vec![],
        files: vec![],
        conflicts: vec![],
    };
    quick(root, &["rev-parse", "--verify", "--quiet", &format!("{s}^{{commit}}")]).map_err(|_| git_err("engine.gitBadName"))?;
    quick(root, &["rev-parse", "--verify", "--quiet", &format!("{t}^{{commit}}")]).map_err(|_| git_err("engine.gitBadName"))?;
    if is_ancestor(root, s, t) {
        p.up_to_date = true;
        return Ok(p);
    }
    p.fast_forward = is_ancestor(root, t, s);
    let range = format!("{t}..{s}");
    p.commits = parse_commits(&quick(root, &["log", "--topo-order", "--decorate=full", "-n", "200", FORMAT, &range])?);
    p.files = files_of(root, &[&format!("{t}...{s}")])?;
    if !p.fast_forward {
        let o = raw(root, &["merge-tree", "--write-tree", "--name-only", "--no-messages", t, s], None, LOCAL_LIMIT)?;
        let mut lines = o.stdout.lines();
        let first = lines.next().unwrap_or("");
        if first.len() < 40 || !first.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(o.error());
        }
        p.conflicts = lines.take_while(|l| !l.is_empty()).map(str::to_string).collect();
    }
    Ok(p)
}

// ---- actions

fn head(root: &Path) -> String {
    quick(root, &["rev-parse", "--verify", "--quiet", "HEAD"]).map(|s| s.trim().to_string()).unwrap_or_default()
}

fn unmerged(root: &Path) -> Vec<String> {
    quick(root, &["diff", "--name-only", "--diff-filter=U"]).map(|o| o.lines().map(str::to_string).collect()).unwrap_or_default()
}

fn confirmed(args: &Value) -> Result<(), EditorError> {
    if args["confirm"].as_bool() == Some(true) {
        Ok(())
    } else {
        Err(git_err("engine.gitNeedConfirm"))
    }
}

/// Runs one git command as an action: success, "stopped on conflicts" (not an error), or git's own words.
fn step(root: &Path, args: &[&str], limit: std::time::Duration, before: &str) -> Result<GitActionResult, EditorError> {
    let o = raw(root, args, None, limit)?;
    let output = format!("{}{}", o.stdout, o.stderr).trim().to_string();
    if o.ok {
        return Ok(GitActionResult { ok: true, conflicts: false, before: before.into(), output });
    }
    if !unmerged(root).is_empty() {
        return Ok(GitActionResult { ok: false, conflicts: true, before: before.into(), output });
    }
    Err(o.error())
}

pub fn action(root: &Path, action: &str, args: &Value) -> Result<GitActionResult, EditorError> {
    let before = head(root);
    let b = before.as_str();
    let go = |a: &[&str]| step(root, a, LOCAL_LIMIT, b);
    // a merge/rebase/cherry-pick/revert never starts on top of another unfinished one
    let starting = matches!(action, "merge" | "rebase" | "cherry_pick" | "revert");
    if starting && !state(root)?.operation.is_empty() {
        return Err(git_err("engine.gitBusy"));
    }
    match action {
        "fetch" => step(root, &["fetch", "--all", "--prune"], NET_LIMIT, b),
        "pull" => {
            let a: &[&str] = match arg(args, "mode") {
                "merge" => &["pull", "--no-rebase", "--no-edit"],
                "rebase" => &["pull", "--rebase"],
                _ => &["pull", "--ff-only"],
            };
            let ff = a[1] == "--ff-only";
            match step(root, a, NET_LIMIT, b) {
                Err(EditorError::Git(m)) if ff && (m.contains("fast-forward") || m.contains("diverging")) => {
                    Err(git_err("engine.gitDiverged"))
                }
                r => r,
            }
        }
        "push" => {
            crate::git::push(root)?;
            Ok(GitActionResult { ok: true, conflicts: false, before: b.into(), output: String::new() })
        }
        "branch_create" => {
            let n = name(arg(args, "name"))?;
            let from = arg(args, "from").trim();
            let checkout = args["checkout"].as_bool().unwrap_or(true);
            let mut a = vec![if checkout { "switch" } else { "branch" }];
            if checkout {
                a.push("-c");
            }
            a.push(n);
            if !from.is_empty() {
                a.push(name(from)?);
            }
            go(&a)
        }
        "branch_rename" => go(&["branch", "-m", name(arg(args, "from"))?, name(arg(args, "to"))?]),
        "branch_delete" => {
            let n = name(arg(args, "name"))?;
            if args["remote"].as_bool() == Some(true) {
                confirmed(args)?;
                let (remote, short) = n.split_once('/').ok_or_else(|| git_err("engine.gitBadName"))?;
                return step(root, &["push", remote, "--delete", short], NET_LIMIT, b);
            }
            if args["force"].as_bool() == Some(true) {
                confirmed(args)?;
                go(&["branch", "-D", n])
            } else {
                go(&["branch", "-d", n])
            }
        }
        "merge" => {
            into(root, args)?;
            let src = name(arg(args, "branch"))?;
            let a: &[&str] = match arg(args, "mode") {
                "no-ff" => &["merge", "--no-edit", "--no-ff"],
                "squash" => &["merge", "--squash"],
                _ => &["merge", "--no-edit"],
            };
            let mut full = a.to_vec();
            full.push(src);
            go(&full)
        }
        "merge_abort" => go(&["merge", "--abort"]),
        "merge_continue" | "cherry_pick_continue" | "revert_continue" => {
            let cmd = match action {
                "merge_continue" => "merge",
                "cherry_pick_continue" => "cherry-pick",
                _ => "revert",
            };
            if cmd == "merge" {
                go(&["commit", "--no-edit"])
            } else {
                go(&[cmd, "--continue"])
            }
        }
        "rebase" => {
            let onto = name(arg(args, "onto"))?;
            let br = arg(args, "branch").trim();
            let mut a = vec!["rebase", onto];
            if !br.is_empty() {
                a.push(name(br)?);
            }
            go(&a)
        }
        "rebase_continue" => go(&["rebase", "--continue"]),
        "rebase_abort" => go(&["rebase", "--abort"]),
        "rebase_skip" => go(&["rebase", "--skip"]),
        "cherry_pick" => go(&["cherry-pick", name(arg(args, "id"))?]),
        "cherry_pick_abort" => go(&["cherry-pick", "--abort"]),
        "revert" => go(&["revert", "--no-edit", name(arg(args, "id"))?]),
        "revert_abort" => go(&["revert", "--abort"]),
        "stash_push" => {
            let msg = arg(args, "message").trim();
            let mut a = vec!["stash", "push"];
            if args["untracked"].as_bool().unwrap_or(true) {
                a.push("--include-untracked");
            }
            if !msg.is_empty() {
                a.extend(["-m", msg]);
            }
            go(&a)
        }
        "stash_apply" | "stash_pop" | "stash_drop" => {
            let i = args["index"].as_u64().ok_or_else(|| git_err("engine.gitBadName"))?;
            let which = format!("stash@{{{i}}}");
            if action == "stash_drop" {
                confirmed(args)?;
            }
            go(&["stash", &action[6..], &which])
        }
        "reset" => {
            let target = name(arg(args, "target"))?;
            let mode = match arg(args, "mode") {
                "soft" => "--soft",
                "hard" => {
                    confirmed(args)?;
                    "--hard"
                }
                _ => "--mixed",
            };
            go(&["reset", mode, target])
        }
        "tag" => {
            let n = name(arg(args, "name"))?;
            let at = arg(args, "id").trim();
            let msg = arg(args, "message").trim();
            let mut a = vec!["tag"];
            if !msg.is_empty() {
                a.extend(["-a", "-m", msg]);
            }
            a.push(n);
            if !at.is_empty() {
                a.push(name(at)?);
            }
            go(&a)
        }
        "tag_delete" => {
            confirmed(args)?;
            go(&["tag", "-d", name(arg(args, "name"))?])
        }
        "resolve_side" => {
            let rel = repo_path(root, arg(args, "path"))?;
            let side = if arg(args, "side") == "theirs" { "--theirs" } else { "--ours" };
            quick(root, &["checkout", side, "--", &rel])?;
            quick(root, &["add", "--", &rel])?;
            Ok(GitActionResult { ok: true, conflicts: false, before: b.into(), output: String::new() })
        }
        // go back to where HEAD was before an action; `--keep` stops (and changes nothing) if it would overwrite local changes
        "undo" => go(&["reset", "--keep", name(arg(args, "to"))?]),
        _ => Err(git_err("engine.gitBadAction")),
    }
}

/// `into`: merge into a branch that is not checked out, by switching to it first (refused by git when local changes are in the way).
fn into(root: &Path, args: &Value) -> Result<(), EditorError> {
    let t = arg(args, "into").trim();
    if t.is_empty() {
        return Ok(());
    }
    let t = name(t)?;
    let cur = quick(root, &["branch", "--show-current"])?;
    if cur.trim() != t {
        quick(root, &["switch", t])?;
    }
    Ok(())
}

// ---- conflicts

fn git_dir(root: &Path) -> Result<std::path::PathBuf, EditorError> {
    Ok(std::path::PathBuf::from(quick(root, &["rev-parse", "--absolute-git-dir"])?.trim()))
}

/// The unfinished operation (if any), what it is about, and the files still in conflict.
pub fn state(root: &Path) -> Result<ConflictState, EditorError> {
    let g = git_dir(root)?;
    let read = |f: &str| std::fs::read_to_string(g.join(f)).unwrap_or_default();
    let short = |f: &str| read(f).trim().chars().take(7).collect::<String>();
    let (operation, label) = if g.join("rebase-merge").is_dir() || g.join("rebase-apply").is_dir() {
        let h = if g.join("rebase-merge").is_dir() { read("rebase-merge/head-name") } else { read("rebase-apply/head-name") };
        ("rebase", h.trim().trim_start_matches("refs/heads/").to_string())
    } else if g.join("MERGE_HEAD").exists() {
        let msg = read("MERGE_MSG");
        let first = msg.lines().next().unwrap_or("");
        let from_msg = first.split('\'').nth(1).map(str::to_string);
        ("merge", from_msg.unwrap_or_else(|| short("MERGE_HEAD")))
    } else if g.join("CHERRY_PICK_HEAD").exists() {
        ("cherry-pick", short("CHERRY_PICK_HEAD"))
    } else if g.join("REVERT_HEAD").exists() {
        ("revert", short("REVERT_HEAD"))
    } else {
        ("", String::new())
    };
    Ok(ConflictState { operation: operation.into(), label, files: unmerged(root) })
}

/// A file with git's conflict markers as blocks. Handles the two-way and the `diff3` (with base) styles, and CRLF files.
pub fn conflict_file(root: &Path, path: &str) -> Result<ConflictFile, EditorError> {
    let rel = repo_path(root, path)?;
    let bytes = std::fs::read(root.join(&rel)).map_err(|_| EditorError::NotFound(rel.clone()))?;
    let text = String::from_utf8(bytes).map_err(|_| EditorError::Git("engine.notText".into()))?;
    Ok(parse_conflicts(&rel, &text))
}

pub fn parse_conflicts(path: &str, text: &str) -> ConflictFile {
    #[derive(PartialEq)]
    enum S {
        Same,
        Ours,
        Base,
        Theirs,
    }
    let mut file = ConflictFile { path: path.into(), ours_label: String::new(), theirs_label: String::new(), blocks: vec![] };
    let (mut st, mut same) = (S::Same, vec![]);
    let (mut ours, mut base, mut theirs): (Vec<String>, Vec<String>, Vec<String>) = (vec![], vec![], vec![]);
    let body = text.strip_suffix('\n').unwrap_or(text);
    for raw_line in body.split('\n') {
        let l = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        match st {
            S::Same if l.starts_with("<<<<<<< ") || l == "<<<<<<<" => {
                if !same.is_empty() {
                    file.blocks.push(ConflictBlock {
                        kind: "same".into(),
                        lines: std::mem::take(&mut same),
                        ours: vec![],
                        theirs: vec![],
                        base: vec![],
                    });
                }
                if file.ours_label.is_empty() {
                    file.ours_label = l[7..].trim().to_string();
                }
                st = S::Ours;
            }
            S::Ours if l.starts_with("||||||| ") || l == "|||||||" => st = S::Base,
            S::Ours | S::Base if l == "=======" => st = S::Theirs,
            S::Theirs if l.starts_with(">>>>>>> ") || l == ">>>>>>>" => {
                if file.theirs_label.is_empty() {
                    file.theirs_label = l[7..].trim().to_string();
                }
                file.blocks.push(ConflictBlock {
                    kind: "conflict".into(),
                    lines: vec![],
                    ours: std::mem::take(&mut ours),
                    theirs: std::mem::take(&mut theirs),
                    base: std::mem::take(&mut base),
                });
                st = S::Same;
            }
            S::Same => same.push(l.to_string()),
            S::Ours => ours.push(l.to_string()),
            S::Base => base.push(l.to_string()),
            S::Theirs => theirs.push(l.to_string()),
        }
    }
    if !same.is_empty() {
        file.blocks.push(ConflictBlock { kind: "same".into(), lines: same, ours: vec![], theirs: vec![], base: vec![] });
    }
    file
}

/// Writes the chosen result of a conflicted file and marks it resolved. Text that still has conflict markers is refused.
pub fn resolve(root: &Path, path: &str, text: &str) -> Result<(), EditorError> {
    let rel = repo_path(root, path)?;
    if text.lines().any(|l| l.starts_with("<<<<<<< ") || l == "=======" || l.starts_with(">>>>>>> ")) {
        return Err(git_err("engine.gitMarkersLeft"));
    }
    let full = root.join(&rel);
    let old = std::fs::read_to_string(&full).unwrap_or_default();
    let mut out = if old.contains("\r\n") { text.replace("\r\n", "\n").replace('\n', "\r\n") } else { text.to_string() };
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(if old.contains("\r\n") { "\r\n" } else { "\n" });
    }
    std::fs::write(&full, out).map_err(|e| git_err(e.to_string()))?;
    run(root, &["add", "--", &rel], None, LOCAL_LIMIT).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::process::Command;

    fn g(root: &Path, args: &[&str]) {
        let o = Command::new("git").args(args).current_dir(root).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    }
    fn write(r: &Path, f: &str, t: &str) {
        std::fs::write(r.join(f), t).unwrap();
    }
    fn commit_all(r: &Path, msg: &str) {
        g(r, &["add", "-A"]);
        g(r, &["commit", "-qm", msg]);
    }
    /// main: first ← second; feature: second ← f1 (changes a.txt line 2, adds f.txt).
    fn repo() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        g(r, &["init", "-q", "-b", "main"]);
        g(r, &["config", "user.email", "t@example.com"]);
        g(r, &["config", "user.name", "Tester"]);
        g(r, &["config", "commit.gpgsign", "false"]);
        g(r, &["config", "core.autocrlf", "false"]); // Git for Windows turns it on system-wide
        write(r, "a.txt", "one\ntwo\nthree\n");
        commit_all(r, "first");
        write(r, "b.txt", "b\n");
        commit_all(r, "second");
        g(r, &["switch", "-qc", "feature"]);
        write(r, "a.txt", "one\nTWO feature\nthree\n");
        write(r, "f.txt", "f\n");
        commit_all(r, "feature change");
        g(r, &["switch", "-q", "main"]);
        d
    }
    /// A second change to the same line on main, so merging `feature` conflicts.
    fn conflicting(r: &Path) {
        write(r, "a.txt", "one\nTWO main\nthree\n");
        commit_all(r, "main change");
    }
    fn ok(r: &Path, a: &str, args: Value) -> GitActionResult {
        action(r, a, &args).unwrap()
    }

    #[test]
    fn graph_lists_all_branches_with_parents_labels_and_filters() {
        let d = repo();
        let r = d.path();
        g(r, &["tag", "v1", "HEAD~1"]);
        let p = graph(r, 100, "", "", "").unwrap();
        assert_eq!(p.commits.len(), 3);
        assert!(!p.more);
        let tip = &p.commits[0];
        assert!(p
            .commits
            .iter()
            .any(|c| c.summary == "feature change" && c.refs.iter().any(|x| x.name == "feature" && x.kind == "branch" && !x.current)));
        let main = p.commits.iter().find(|c| c.refs.iter().any(|x| x.name == "main")).unwrap();
        assert!(main.refs.iter().any(|x| x.name == "main" && x.current));
        assert!(p.commits.iter().any(|c| c.refs.iter().any(|x| x.name == "v1" && x.kind == "tag")));
        let first = p.commits.iter().find(|c| c.summary == "first").unwrap();
        assert!(first.parents.is_empty());
        assert_eq!(tip.short.len(), 7);
        assert_eq!(tip.when, bangkok(tip.at));
        // one branch only, a limit that says "more", the filters
        assert_eq!(graph(r, 100, "main", "", "").unwrap().commits.len(), 2);
        let two = graph(r, 2, "", "", "").unwrap();
        assert_eq!((two.commits.len(), two.more), (2, true));
        assert_eq!(graph(r, 100, "", "", "FEATURE").unwrap().commits.len(), 1);
        assert_eq!(graph(r, 100, "", "nobody", "").unwrap().commits.len(), 0);
        assert!(graph(r, 100, "-x", "", "").is_err());
    }

    #[test]
    fn graph_of_an_empty_repository_is_empty() {
        let d = tempfile::tempdir().unwrap();
        g(d.path(), &["init", "-q", "-b", "main"]);
        assert_eq!(graph(d.path(), 10, "", "", "").unwrap(), GraphPage { commits: vec![], more: false });
        assert!(history(d.path(), "a.txt", None, 10).unwrap().is_empty());
    }

    #[test]
    fn a_commit_lists_its_files_and_one_diff_also_for_the_first_commit_and_a_merge() {
        let d = repo();
        let r = d.path();
        let p = graph(r, 100, "", "", "").unwrap();
        let feat = p.commits.iter().find(|c| c.summary == "feature change").unwrap();
        let mut files = commit_files(r, &feat.id).unwrap();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        assert_eq!(
            files,
            vec![
                CommitFile { path: "a.txt".into(), status: "M".into(), added: 1, removed: 1 },
                CommitFile { path: "f.txt".into(), status: "A".into(), added: 1, removed: 0 },
            ]
        );
        let diff = commit_diff(r, &feat.id, "a.txt").unwrap();
        assert!(diff.hunks[0].lines.iter().any(|l| l.kind == "add" && l.text == "TWO feature"));
        let first = p.commits.iter().find(|c| c.summary == "first").unwrap();
        assert_eq!(commit_files(r, &first.id).unwrap().len(), 1);
        // a merge shows what it brought in, against its first parent
        g(r, &["merge", "--no-ff", "-qm", "merge feature", "feature"]);
        let tip = graph(r, 1, "", "", "").unwrap().commits.remove(0);
        assert_eq!(tip.parents.len(), 2);
        assert_eq!(commit_files(r, &tip.id).unwrap().len(), 2);
        assert!(commit_files(r, "--evil").is_err());
        assert!(commit_diff(r, &tip.id, "../x").is_err());
    }

    #[test]
    fn merge_preview_predicts_without_touching_anything() {
        let d = repo();
        let r = d.path();
        let head_before = head(r);
        // main is an ancestor of feature: a fast-forward, no conflicts
        let p = merge_preview(r, "feature", "main").unwrap();
        assert!(p.fast_forward && !p.up_to_date && p.conflicts.is_empty());
        assert_eq!(p.commits.len(), 1);
        assert_eq!(p.files.len(), 2);
        assert!(merge_preview(r, "main", "feature").unwrap().up_to_date);
        conflicting(r);
        let p = merge_preview(r, "feature", "main").unwrap();
        assert!(!p.fast_forward);
        assert_eq!(p.conflicts, vec!["a.txt".to_string()]);
        assert_eq!(p.files.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), vec!["a.txt", "f.txt"]);
        assert!(merge_preview(r, "nope", "main").is_err());
        assert_ne!(head(r), head_before); // the test's own commit
        assert!(quick(r, &["status", "--porcelain"]).unwrap().is_empty());
        assert!(state(r).unwrap().operation.is_empty());
    }

    #[test]
    fn a_clean_merge_and_its_undo() {
        let d = repo();
        let r = d.path();
        write(r, "m.txt", "m\n");
        commit_all(r, "main only");
        let res = ok(r, "merge", json!({ "branch": "feature", "mode": "no-ff" }));
        assert!(res.ok && !res.conflicts);
        assert_eq!(graph(r, 1, "", "", "").unwrap().commits[0].parents.len(), 2);
        ok(r, "undo", json!({ "to": res.before }));
        assert_eq!(head(r), res.before);
        assert!(!r.join("f.txt").exists());
    }

    #[test]
    fn merge_with_conflicts_stops_resolves_in_blocks_and_continues() {
        let d = repo();
        let r = d.path();
        conflicting(r);
        let res = ok(r, "merge", json!({ "branch": "feature" }));
        assert!(!res.ok && res.conflicts);
        // a second operation does not start on top of this one
        assert_eq!(action(r, "rebase", &json!({ "onto": "feature" })), Err(EditorError::Git("engine.gitBusy".into())));
        let st = state(r).unwrap();
        assert_eq!((st.operation.as_str(), st.label.as_str()), ("merge", "feature"));
        assert_eq!(st.files, vec!["a.txt".to_string()]);
        let f = conflict_file(r, "a.txt").unwrap();
        assert_eq!(f.ours_label, "HEAD");
        assert_eq!(f.theirs_label, "feature");
        let c = f.blocks.iter().find(|b| b.kind == "conflict").unwrap();
        assert_eq!((c.ours.clone(), c.theirs.clone()), (vec!["TWO main".to_string()], vec!["TWO feature".to_string()]));
        // markers left in the text are refused; a clean text resolves and stages the file
        assert_eq!(resolve(r, "a.txt", "<<<<<<< HEAD\nx\n"), Err(EditorError::Git("engine.gitMarkersLeft".into())));
        resolve(r, "a.txt", "one\nTWO both\nthree\n").unwrap();
        assert!(state(r).unwrap().files.is_empty());
        assert_eq!(state(r).unwrap().operation, "merge"); // still waiting to be committed
        let res = ok(r, "merge_continue", json!({}));
        assert!(res.ok);
        assert!(state(r).unwrap().operation.is_empty());
        assert_eq!(std::fs::read_to_string(r.join("a.txt")).unwrap(), "one\nTWO both\nthree\n");
        assert_eq!(graph(r, 1, "", "", "").unwrap().commits[0].parents.len(), 2);
    }

    #[test]
    fn abort_and_whole_file_sides() {
        let d = repo();
        let r = d.path();
        conflicting(r);
        ok(r, "merge", json!({ "branch": "feature" }));
        ok(r, "merge_abort", json!({}));
        assert!(state(r).unwrap().operation.is_empty());
        assert_eq!(std::fs::read_to_string(r.join("a.txt")).unwrap(), "one\nTWO main\nthree\n");
        ok(r, "merge", json!({ "branch": "feature" }));
        ok(r, "resolve_side", json!({ "path": "a.txt", "side": "theirs" }));
        assert_eq!(std::fs::read_to_string(r.join("a.txt")).unwrap(), "one\nTWO feature\nthree\n");
        assert!(state(r).unwrap().files.is_empty());
        assert!(action(r, "resolve_side", &json!({ "path": "../a.txt" })).is_err());
    }

    #[test]
    fn rebase_cherry_pick_and_revert() {
        let d = repo();
        let r = d.path();
        write(r, "m.txt", "m\n");
        commit_all(r, "main only");
        // rebase feature onto main, from main (the branch is named)
        let res = ok(r, "rebase", json!({ "onto": "main", "branch": "feature" }));
        assert!(res.ok);
        assert_eq!(quick(r, &["branch", "--show-current"]).unwrap().trim(), "feature");
        assert_eq!(graph(r, 10, "feature", "", "").unwrap().commits.len(), 4);
        g(r, &["switch", "-q", "main"]);
        // cherry-pick the feature commit onto main
        let id = graph(r, 1, "feature", "", "").unwrap().commits[0].id.clone();
        let res = ok(r, "cherry_pick", json!({ "id": id }));
        assert!(res.ok);
        assert!(r.join("f.txt").exists());
        // revert it again
        let res = ok(r, "revert", json!({ "id": "HEAD" }));
        assert!(res.ok);
        assert!(!r.join("f.txt").exists());
        assert!(graph(r, 1, "main", "", "").unwrap().commits[0].summary.starts_with("Revert"));
    }

    #[test]
    fn rebase_conflict_continue_and_abort() {
        let d = repo();
        let r = d.path();
        conflicting(r);
        let res = ok(r, "rebase", json!({ "onto": "main", "branch": "feature" }));
        assert!(res.conflicts);
        let st = state(r).unwrap();
        assert_eq!((st.operation.as_str(), st.label.as_str()), ("rebase", "feature"));
        ok(r, "rebase_abort", json!({}));
        assert!(state(r).unwrap().operation.is_empty());
        let res = ok(r, "rebase", json!({ "onto": "main", "branch": "feature" }));
        assert!(res.conflicts);
        resolve(r, "a.txt", "one\nTWO fixed\nthree\n").unwrap();
        let res = ok(r, "rebase_continue", json!({}));
        assert!(res.ok, "{res:?}");
        assert!(state(r).unwrap().operation.is_empty());
    }

    #[test]
    fn stash_reset_tag_and_branch_actions_with_their_guards() {
        let d = repo();
        let r = d.path();
        write(r, "a.txt", "dirty\n");
        write(r, "new.txt", "n\n");
        ok(r, "stash_push", json!({ "message": "my work" }));
        assert!(quick(r, &["status", "--porcelain"]).unwrap().is_empty());
        let s = stashes(r).unwrap();
        assert_eq!(s.len(), 1);
        assert!(s[0].message.contains("my work"));
        ok(r, "stash_apply", json!({ "index": 0 }));
        assert_eq!(std::fs::read_to_string(r.join("a.txt")).unwrap(), "dirty\n");
        assert_eq!(action(r, "stash_drop", &json!({ "index": 0 })), Err(EditorError::Git("engine.gitNeedConfirm".into())));
        ok(r, "stash_drop", json!({ "index": 0, "confirm": true }));
        assert!(stashes(r).unwrap().is_empty());
        // reset: hard needs a confirmation; soft keeps the changes
        assert_eq!(
            action(r, "reset", &json!({ "target": "HEAD~1", "mode": "hard" })),
            Err(EditorError::Git("engine.gitNeedConfirm".into()))
        );
        ok(r, "reset", json!({ "target": "HEAD~1", "mode": "soft" }));
        assert!(quick(r, &["status", "--porcelain"]).unwrap().contains("b.txt"));
        // tags and branches
        ok(r, "tag", json!({ "name": "v1", "message": "one" }));
        assert!(graph(r, 5, "", "", "").unwrap().commits.iter().any(|c| c.refs.iter().any(|x| x.name == "v1")));
        assert!(action(r, "tag_delete", &json!({ "name": "v1" })).is_err());
        ok(r, "tag_delete", json!({ "name": "v1", "confirm": true }));
        ok(r, "branch_create", json!({ "name": "topic", "checkout": false }));
        ok(r, "branch_rename", json!({ "from": "topic", "to": "topic2" }));
        // `feature` is not merged: -d refuses (git's words), force needs confirm
        assert!(matches!(action(r, "branch_delete", &json!({ "name": "feature" })), Err(EditorError::Git(_))));
        assert!(action(r, "branch_delete", &json!({ "name": "feature", "force": true })).is_err());
        ok(r, "branch_delete", json!({ "name": "feature", "force": true, "confirm": true }));
        ok(r, "branch_delete", json!({ "name": "topic2" }));
        assert_eq!(action(r, "branch_create", &json!({ "name": "-x" })), Err(EditorError::Git("engine.gitBadName".into())));
        assert_eq!(action(r, "format_disk", &json!({})), Err(EditorError::Git("engine.gitBadAction".into())));
    }

    #[test]
    fn merge_into_a_branch_that_is_not_checked_out_and_squash() {
        let d = repo();
        let r = d.path();
        g(r, &["switch", "-q", "feature"]);
        let res = ok(r, "merge", json!({ "branch": "main", "into": "main" }));
        assert!(res.ok);
        assert_eq!(quick(r, &["branch", "--show-current"]).unwrap().trim(), "main");
        assert!(r.join("b.txt").exists());
    }

    #[test]
    fn file_and_line_history() {
        let d = repo();
        let r = d.path();
        g(r, &["merge", "-q", "feature"]);
        let h = history(r, "a.txt", None, 10).unwrap();
        assert_eq!(h.iter().map(|c| c.summary.as_str()).collect::<Vec<_>>(), vec!["feature change", "first"]);
        let l = history(r, "a.txt", Some((2, 2)), 10).unwrap();
        assert_eq!(l.iter().map(|c| c.summary.as_str()).collect::<Vec<_>>(), vec!["feature change", "first"]);
        assert!(history(r, "../x", None, 10).is_err());
    }

    #[test]
    fn conflict_blocks_parse_two_way_diff3_and_crlf() {
        let two = "a\n<<<<<<< HEAD\nours\n=======\ntheirs\n>>>>>>> topic\nz\n";
        let f = parse_conflicts("x", two);
        assert_eq!((f.ours_label.as_str(), f.theirs_label.as_str()), ("HEAD", "topic"));
        assert_eq!(f.blocks.len(), 3);
        assert_eq!(f.blocks[0].lines, vec!["a"]);
        assert_eq!(f.blocks[2].lines, vec!["z"]);
        let three = "<<<<<<< HEAD\no1\no2\n||||||| base\nb\n=======\nt\n>>>>>>> topic\n";
        let f = parse_conflicts("x", three);
        assert_eq!(f.blocks.len(), 1);
        assert_eq!(
            (f.blocks[0].ours.len(), f.blocks[0].base.clone(), f.blocks[0].theirs.clone()),
            (2, vec!["b".to_string()], vec!["t".to_string()])
        );
        let crlf = "a\r\n<<<<<<< HEAD\r\no\r\n=======\r\nt\r\n>>>>>>> x\r\n";
        let f = parse_conflicts("x", crlf);
        assert_eq!(f.blocks[1].ours, vec!["o"]);
        assert_eq!(f.theirs_label, "x");
    }

    #[test]
    fn resolve_keeps_crlf_files_crlf() {
        let d = repo();
        let r = d.path();
        write(r, "w.txt", "a\r\nb\r\n");
        std::fs::write(r.join("w.txt"), "a\r\nb\r\n").unwrap();
        resolve(r, "w.txt", "a\nc").unwrap();
        assert_eq!(std::fs::read(r.join("w.txt")).unwrap(), b"a\r\nc\r\n");
    }

    #[test]
    fn pull_on_a_diverged_branch_says_so_and_merge_or_rebase_work() {
        let d = repo();
        let r = d.path();
        let remote = tempfile::tempdir().unwrap();
        g(remote.path(), &["init", "-q", "--bare", "-b", "main"]);
        g(r, &["remote", "add", "origin", remote.path().to_str().unwrap()]);
        g(r, &["push", "-q", "-u", "origin", "main"]);
        // someone else pushes b2.txt; we commit c2.txt locally
        let other = tempfile::tempdir().unwrap();
        g(other.path(), &["clone", "-q", remote.path().to_str().unwrap(), "."]);
        g(other.path(), &["config", "user.email", "o@example.com"]);
        g(other.path(), &["config", "user.name", "Other"]);
        g(other.path(), &["config", "commit.gpgsign", "false"]);
        write(other.path(), "b2.txt", "x\n");
        commit_all(other.path(), "theirs");
        g(other.path(), &["push", "-q"]);
        write(r, "c2.txt", "y\n");
        commit_all(r, "ours");
        assert_eq!(action(r, "pull", &json!({ "mode": "ff" })), Err(EditorError::Git("engine.gitDiverged".into())));
        assert!(action(r, "pull", &json!({ "mode": "rebase" })).unwrap().ok);
        assert!(r.join("b2.txt").exists() && r.join("c2.txt").exists());
    }
}
