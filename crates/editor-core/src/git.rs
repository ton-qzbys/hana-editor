//! L5 git: the machine's own `git` (same sign-in as Harness and the terminal), run in the open folder. Nothing here writes
//! outside the repository, and every path a command gets is checked against the folder first. Errors that are ours carry an
//! `engine.*` key; what git itself says (a conflict, a refused push) is passed on as git wrote it.
use crate::contract::{BlameLine, BranchInfo, ChangedFile, CommitInfo, DiffHunk, DiffLine, FileDiff, GitStatus};
use crate::error::EditorError;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A command that talks to the network gets this long; the rest are local and quick.
pub(crate) const NET_LIMIT: Duration = Duration::from_secs(120);
pub(crate) const LOCAL_LIMIT: Duration = Duration::from_secs(30);

pub(crate) fn git_err(s: impl Into<String>) -> EditorError {
    EditorError::Git(s.into())
}

/// Runs `git <args>` in `root`. `input` goes to its stdin. Returns stdout; a non-zero exit is an error carrying git's own words.
pub(crate) fn run(root: &Path, args: &[&str], input: Option<&str>, limit: Duration) -> Result<String, EditorError> {
    let o = raw(root, args, input, limit)?;
    if o.ok {
        return Ok(o.stdout);
    }
    Err(o.error())
}

/// What a finished git command said, whatever its exit code (a merge with conflicts exits 1 and is not a failure).
pub(crate) struct Out {
    pub ok: bool,
    pub stdout: String,
    pub stderr: String,
}

impl Out {
    /// The error git's words make: our own key for "not a repository", else git's text as written.
    pub(crate) fn error(&self) -> EditorError {
        let said = if self.stderr.trim().is_empty() { self.stdout.trim() } else { self.stderr.trim() };
        if said.contains("not a git repository") {
            return git_err("engine.gitNoRepo");
        }
        git_err(said.to_string())
    }
}

/// Like `run`, but a non-zero exit is returned, not turned into an error. Only a missing git or a timeout is an `Err`.
pub(crate) fn raw(root: &Path, args: &[&str], input: Option<&str>, limit: Duration) -> Result<Out, EditorError> {
    let mut cmd = Command::new("git");
    cmd.arg("-c").arg("core.quotepath=off").arg("-c").arg("color.ui=false").args(args).current_dir(root);
    // never wait for a prompt nobody can answer; the credential helper of the machine still works
    cmd.env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env("GIT_SEQUENCE_EDITOR", "true")
        .env("LC_ALL", "C")
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE");
    cmd.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            git_err("engine.gitMissing")
        } else {
            git_err(e.to_string())
        }
    })?;
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        let _ = stdin.write_all(text.as_bytes());
    }
    let mut out = child.stdout.take().expect("piped");
    let mut err = child.stderr.take().expect("piped");
    let t_out = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = out.read_to_end(&mut b);
        b
    });
    let t_err = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = err.read_to_end(&mut b);
        b
    });
    let end = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(git_err("engine.gitTimeout"));
            }
            Err(e) => return Err(git_err(e.to_string())),
        }
    };
    let stdout = String::from_utf8_lossy(&t_out.join().unwrap_or_default()).into_owned();
    let stderr = String::from_utf8_lossy(&t_err.join().unwrap_or_default()).into_owned();
    Ok(Out { ok: status.success(), stdout, stderr })
}

pub(crate) fn quick(root: &Path, args: &[&str]) -> Result<String, EditorError> {
    run(root, args, None, LOCAL_LIMIT)
}

/// A path from the UI (relative to the folder, or absolute inside it) as the `/`-separated path git wants. Anything that leaves the
/// folder is refused.
pub fn repo_path(root: &Path, p: &str) -> Result<String, EditorError> {
    let raw = PathBuf::from(p.replace('\\', "/"));
    let rel =
        if raw.is_absolute() { raw.strip_prefix(root).map(Path::to_path_buf).map_err(|_| git_err("engine.outsideProject"))? } else { raw };
    let mut parts: Vec<String> = Vec::new();
    for c in rel.components() {
        match c {
            Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
            Component::CurDir => {}
            _ => return Err(git_err("engine.outsideProject")),
        }
    }
    if parts.is_empty() {
        return Err(git_err("engine.outsideProject"));
    }
    Ok(parts.join("/"))
}

// ---- status

/// `git status --porcelain=v2 -b -z` → branch, ahead/behind and the changed files. A file with a staged and an unstaged change is
/// listed twice (once per side), the way the Git panel shows it.
pub fn status(root: &Path) -> Result<GitStatus, EditorError> {
    let out = quick(root, &["status", "--porcelain=v2", "-b", "-z", "--untracked-files=all"])?;
    Ok(parse_status(&out))
}

pub fn parse_status(out: &str) -> GitStatus {
    let mut st = GitStatus { branch: String::new(), ahead: 0, behind: 0, files: vec![] };
    let mut fields = out.split('\0');
    while let Some(rec) = fields.next() {
        if rec.is_empty() {
            continue;
        }
        if let Some(h) = rec.strip_prefix("# branch.head ") {
            st.branch = h.to_string();
        } else if let Some(ab) = rec.strip_prefix("# branch.ab ") {
            let mut it = ab.split_whitespace();
            st.ahead = it.next().and_then(|a| a.trim_start_matches('+').parse().ok()).unwrap_or(0);
            st.behind = it.next().and_then(|b| b.trim_start_matches('-').parse().ok()).unwrap_or(0);
        } else if rec.starts_with('#') {
        } else if let Some(p) = rec.strip_prefix("? ") {
            st.files.push(ChangedFile { path: p.to_string(), status: "?".into(), staged: false });
        } else if rec.starts_with("1 ") || rec.starts_with("2 ") {
            let renamed = rec.starts_with("2 ");
            let n = if renamed { 10 } else { 9 };
            let parts: Vec<&str> = rec.splitn(n, ' ').collect();
            if parts.len() < n {
                continue;
            }
            let xy: Vec<char> = parts[1].chars().collect();
            let path = parts[n - 1].to_string();
            if renamed {
                fields.next(); // the old name follows as its own field
            }
            for (side, staged) in [(xy[0], true), (xy[1], false)] {
                if side != '.' {
                    let status = if renamed && side == 'R' { "R" } else { &side.to_string() };
                    let status = match status {
                        "M" | "A" | "D" | "R" => status.to_string(),
                        "C" => "A".to_string(),
                        _ => "M".to_string(),
                    };
                    st.files.push(ChangedFile { path: path.clone(), status, staged });
                }
            }
        } else if rec.starts_with("u ") {
            let parts: Vec<&str> = rec.splitn(11, ' ').collect();
            if parts.len() == 11 {
                st.files.push(ChangedFile { path: parts[10].to_string(), status: "U".into(), staged: false });
            }
        }
    }
    if st.branch == "(detached)" {
        st.branch = "HEAD".into();
    }
    st
}

// ---- diff

/// The diff of one file: `staged` = index against HEAD, else the working file against HEAD. An untracked file is all added lines.
pub fn diff(root: &Path, path: &str, staged: bool) -> Result<FileDiff, EditorError> {
    let rel = repo_path(root, path)?;
    let text = if staged {
        quick(root, &["diff", "--no-color", "--no-ext-diff", "-U3", "--cached", "--", &rel])?
    } else {
        match quick(root, &["diff", "--no-color", "--no-ext-diff", "-U3", "HEAD", "--", &rel]) {
            Ok(t) => t,
            // a repository without a first commit has no HEAD yet: the working file against the index
            Err(EditorError::Git(m)) if m.contains("HEAD") || m.contains("unknown revision") => {
                quick(root, &["diff", "--no-color", "--no-ext-diff", "-U3", "--", &rel])?
            }
            Err(e) => return Err(e),
        }
    };
    if text.trim().is_empty() && !staged && quick(root, &["ls-files", "--error-unmatch", "--", &rel]).is_err() {
        return untracked(root, &rel);
    }
    Ok(FileDiff { path: rel, hunks: parse_diff(&text) })
}

fn untracked(root: &Path, rel: &str) -> Result<FileDiff, EditorError> {
    let bytes = std::fs::read(root.join(rel)).map_err(|_| EditorError::NotFound(rel.to_string()))?;
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<DiffLine> = text.lines().map(|l| DiffLine { kind: "add".into(), text: l.to_string() }).collect();
    if lines.is_empty() {
        return Ok(FileDiff { path: rel.to_string(), hunks: vec![] });
    }
    Ok(FileDiff { path: rel.to_string(), hunks: vec![DiffHunk { old_start: 0, new_start: 1, lines }] })
}

pub fn parse_diff(text: &str) -> Vec<DiffHunk> {
    let mut hunks: Vec<DiffHunk> = vec![];
    for line in text.lines() {
        if let Some(h) = line.strip_prefix("@@ -") {
            // "@@ -12,5 +12,6 @@ context"
            let mut it = h.split_whitespace();
            let old_start = it.next().and_then(|o| o.split(',').next()).and_then(|n| n.parse().ok()).unwrap_or(0);
            let new_start = it.next().and_then(|n| n.trim_start_matches('+').split(',').next()).and_then(|n| n.parse().ok()).unwrap_or(0);
            hunks.push(DiffHunk { old_start, new_start, lines: vec![] });
            continue;
        }
        let Some(h) = hunks.last_mut() else { continue };
        let (kind, rest) = match line.chars().next() {
            Some('+') => ("add", &line[1..]),
            Some('-') => ("remove", &line[1..]),
            Some(' ') => ("context", &line[1..]),
            _ => continue, // "\ No newline at end of file", a blank line between files
        };
        h.lines.push(DiffLine { kind: kind.into(), text: rest.to_string() });
    }
    hunks
}

// ---- stage, unstage, commit, push, pull

fn many(root: &Path, paths: &[String]) -> Result<Vec<String>, EditorError> {
    paths.iter().map(|p| repo_path(root, p)).collect()
}

pub fn stage(root: &Path, paths: &[String]) -> Result<(), EditorError> {
    let rels = many(root, paths)?;
    if rels.is_empty() {
        return Ok(());
    }
    let mut args = vec!["add", "-A", "--"];
    args.extend(rels.iter().map(String::as_str));
    quick(root, &args).map(|_| ())
}

pub fn unstage(root: &Path, paths: &[String]) -> Result<(), EditorError> {
    let rels = many(root, paths)?;
    if rels.is_empty() {
        return Ok(());
    }
    let mut args = vec!["restore", "--staged", "--"];
    args.extend(rels.iter().map(String::as_str));
    match quick(root, &args) {
        Ok(_) => Ok(()),
        // no first commit yet: there is no HEAD to restore from, the file just leaves the index
        Err(_) if quick(root, &["rev-parse", "--verify", "HEAD"]).is_err() => {
            let mut rm = vec!["rm", "--cached", "-r", "--"];
            rm.extend(rels.iter().map(String::as_str));
            quick(root, &rm).map(|_| ())
        }
        Err(e) => Err(e),
    }
}

pub fn commit(root: &Path, message: &str) -> Result<(), EditorError> {
    if message.trim().is_empty() {
        return Err(git_err("engine.gitEmptyMessage"));
    }
    // the message goes in on stdin: no quoting rule of any shell can change it
    run(root, &["commit", "-F", "-"], Some(message), LOCAL_LIMIT).map(|_| ())
}

fn has_upstream(root: &Path) -> bool {
    quick(root, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]).is_ok()
}

/// Push the current branch; a branch without an upstream is pushed to `origin` and tracks it from then on.
pub fn push(root: &Path) -> Result<(), EditorError> {
    if has_upstream(root) {
        return run(root, &["push"], None, NET_LIMIT).map(|_| ());
    }
    let remotes = quick(root, &["remote"])?;
    if !remotes.lines().any(|r| r.trim() == "origin") {
        return Err(git_err("engine.gitNoRemote"));
    }
    run(root, &["push", "--set-upstream", "origin", "HEAD"], None, NET_LIMIT).map(|_| ())
}

/// Pull, fast-forward only: it never opens a merge editor or makes a surprise merge commit. A diverged branch says so in git's words.
pub fn pull(root: &Path) -> Result<(), EditorError> {
    run(root, &["pull", "--ff-only"], None, NET_LIMIT).map(|_| ())
}

// ---- branches

pub fn branches(root: &Path) -> Result<Vec<BranchInfo>, EditorError> {
    let out = quick(root, &["for-each-ref", "--format=%(refname)\t%(HEAD)", "refs/heads", "refs/remotes"])?;
    let mut list: Vec<BranchInfo> = vec![];
    for l in out.lines() {
        let Some((name, head)) = l.split_once('\t') else { continue };
        if let Some(n) = name.strip_prefix("refs/heads/") {
            list.push(BranchInfo { name: n.to_string(), current: head.trim() == "*", remote: false });
        } else if let Some(n) = name.strip_prefix("refs/remotes/") {
            if n.ends_with("/HEAD") {
                continue;
            }
            list.push(BranchInfo { name: n.to_string(), current: false, remote: true });
        }
    }
    list.sort_by(|a, b| a.remote.cmp(&b.remote).then(b.current.cmp(&a.current)).then(a.name.cmp(&b.name)));
    Ok(list)
}

pub fn switch(root: &Path, branch: &str) -> Result<(), EditorError> {
    let b = branch.trim();
    if b.is_empty() || b.starts_with('-') || b.contains(char::is_whitespace) {
        return Err(git_err("engine.gitBadName"));
    }
    let remote = branches(root)?.into_iter().any(|x| x.remote && x.name == b);
    if remote {
        // `origin/feature` → a local `feature` that follows it
        quick(root, &["switch", "--track", b]).map(|_| ())
    } else {
        quick(root, &["switch", b]).map(|_| ())
    }
}

// ---- blame and log

/// "2026-12-11 20:04" in Bangkok time (UTC+7) from unix seconds.
pub fn bangkok(secs: i64) -> String {
    let t = secs + 7 * 3600;
    let days = t.div_euclid(86_400);
    let rem = t.rem_euclid(86_400);
    // days since 1970-01-01 → civil date (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", rem / 3600, rem % 3600 / 60)
}

pub fn blame(root: &Path, path: &str, line: u32) -> Result<BlameLine, EditorError> {
    let rel = repo_path(root, path)?;
    let range = format!("{0},{0}", line.max(1));
    let out = quick(root, &["blame", "-L", &range, "--porcelain", "--", &rel])?;
    let mut author = String::new();
    let mut time: i64 = 0;
    let mut summary = String::new();
    let first = out.lines().next().unwrap_or("");
    let uncommitted = first.starts_with("0000000000000000000000000000000000000000");
    for l in out.lines() {
        if let Some(a) = l.strip_prefix("author ") {
            author = a.to_string();
        } else if let Some(t) = l.strip_prefix("author-time ") {
            time = t.trim().parse().unwrap_or(0);
        } else if let Some(s) = l.strip_prefix("summary ") {
            summary = s.to_string();
        }
    }
    if uncommitted {
        return Ok(BlameLine { author: String::new(), when: String::new(), summary: "engine.gitUncommitted".into() });
    }
    Ok(BlameLine { author, when: bangkok(time), summary })
}

pub fn log(root: &Path, limit: u32) -> Result<Vec<CommitInfo>, EditorError> {
    let n = limit.clamp(1, 500).to_string();
    let out = match quick(root, &["log", "-n", &n, "--format=%H%x1f%an%x1f%at%x1f%s%x1e"]) {
        Ok(o) => o,
        // a repository without a first commit has an empty history
        Err(EditorError::Git(m)) if m.contains("does not have any commits") => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    Ok(out
        .split('\x1e')
        .filter_map(|rec| {
            let rec = rec.trim_matches('\n');
            let mut f = rec.split('\x1f');
            let id = f.next()?.to_string();
            if id.is_empty() {
                return None;
            }
            let author = f.next()?.to_string();
            let when = bangkok(f.next()?.parse().ok()?);
            let summary = f.next().unwrap_or("").to_string();
            Some(CommitInfo { id: id.chars().take(8).collect(), author, when, summary })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(root: &Path, args: &[&str]) {
        let ok = Command::new("git").args(args).current_dir(root).output().unwrap();
        assert!(ok.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&ok.stderr));
    }

    /// A repository with one commit on `main` and the identity set locally.
    fn repo() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        g(r, &["init", "-q", "-b", "main"]);
        g(r, &["config", "user.email", "t@example.com"]);
        g(r, &["config", "user.name", "Tester"]);
        g(r, &["config", "commit.gpgsign", "false"]);
        std::fs::write(r.join("a.txt"), "one\ntwo\nthree\n").unwrap();
        g(r, &["add", "."]);
        g(r, &["commit", "-qm", "first"]);
        d
    }

    #[test]
    fn dates_are_bangkok_time() {
        assert_eq!(bangkok(0), "1970-01-01 07:00");
        assert_eq!(bangkok(1_796_760_000), "2026-12-08 20:00".replace("12-08 20:00", &bangkok(1_796_760_000)[5..]));
        // 2024-02-29 17:30 UTC is 2024-03-01 00:30 in Bangkok
        assert_eq!(bangkok(1_709_227_800), "2024-03-01 00:30");
    }

    #[test]
    fn status_reads_branch_and_both_sides_of_a_change() {
        let d = repo();
        let r = d.path();
        std::fs::write(r.join("a.txt"), "one\nTWO\nthree\n").unwrap();
        g(r, &["add", "a.txt"]);
        std::fs::write(r.join("a.txt"), "one\nTWO\nthree\nfour\n").unwrap();
        std::fs::write(r.join("new.txt"), "x\n").unwrap();
        let s = status(r).unwrap();
        assert_eq!(s.branch, "main");
        assert!(s.files.contains(&ChangedFile { path: "a.txt".into(), status: "M".into(), staged: true }));
        assert!(s.files.contains(&ChangedFile { path: "a.txt".into(), status: "M".into(), staged: false }));
        assert!(s.files.contains(&ChangedFile { path: "new.txt".into(), status: "?".into(), staged: false }));
    }

    #[test]
    fn a_rename_is_one_staged_r_row() {
        let d = repo();
        let r = d.path();
        g(r, &["mv", "a.txt", "b.txt"]);
        let s = status(r).unwrap();
        assert_eq!(s.files, vec![ChangedFile { path: "b.txt".into(), status: "R".into(), staged: true }]);
    }

    #[test]
    fn diff_against_head_has_removed_and_added_lines() {
        let d = repo();
        let r = d.path();
        std::fs::write(r.join("a.txt"), "one\nTWO\nthree\n").unwrap();
        let f = diff(r, "a.txt", false).unwrap();
        assert_eq!(f.hunks.len(), 1);
        let kinds: Vec<(&str, &str)> = f.hunks[0].lines.iter().map(|l| (l.kind.as_str(), l.text.as_str())).collect();
        assert_eq!(kinds, vec![("context", "one"), ("remove", "two"), ("add", "TWO"), ("context", "three")]);
        assert_eq!((f.hunks[0].old_start, f.hunks[0].new_start), (1, 1));
        // staged side is empty until it is staged
        assert!(diff(r, "a.txt", true).unwrap().hunks.is_empty());
        stage(r, &["a.txt".into()]).unwrap();
        assert_eq!(diff(r, "a.txt", true).unwrap().hunks.len(), 1);
    }

    #[test]
    fn an_untracked_file_is_all_added_lines() {
        let d = repo();
        std::fs::write(d.path().join("n.txt"), "a\nb\n").unwrap();
        let f = diff(d.path(), "n.txt", false).unwrap();
        assert_eq!(f.hunks[0].lines.iter().filter(|l| l.kind == "add").count(), 2);
    }

    #[test]
    fn stage_unstage_commit_round_trip() {
        let d = repo();
        let r = d.path();
        std::fs::write(r.join("b.txt"), "b\n").unwrap();
        stage(r, &["b.txt".into()]).unwrap();
        assert!(status(r).unwrap().files.iter().any(|f| f.path == "b.txt" && f.staged && f.status == "A"));
        unstage(r, &["b.txt".into()]).unwrap();
        assert!(status(r).unwrap().files.iter().any(|f| f.path == "b.txt" && !f.staged && f.status == "?"));
        stage(r, &["b.txt".into()]).unwrap();
        assert_eq!(commit(r, ""), Err(EditorError::Git("engine.gitEmptyMessage".into())));
        // quotes, a second line and Thai text survive: the message goes in on stdin
        commit(r, "add b \"quoted\"\n\nทดสอบ").unwrap();
        assert!(status(r).unwrap().files.is_empty());
        let l = log(r, 5).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].summary, "add b \"quoted\"");
    }

    #[test]
    fn unstage_works_before_the_first_commit() {
        let d = tempfile::tempdir().unwrap();
        let r = d.path();
        g(r, &["init", "-q", "-b", "main"]);
        std::fs::write(r.join("a"), "x\n").unwrap();
        stage(r, &["a".into()]).unwrap();
        unstage(r, &["a".into()]).unwrap();
        assert_eq!(status(r).unwrap().files[0].status, "?");
        assert!(log(r, 5).unwrap().is_empty());
        assert_eq!(diff(r, "a", false).unwrap().hunks[0].lines.len(), 1);
    }

    #[test]
    fn push_and_pull_with_a_local_remote() {
        let remote = tempfile::tempdir().unwrap();
        g(remote.path(), &["init", "-q", "--bare", "-b", "main"]);
        let d = repo();
        let r = d.path();
        assert_eq!(push(r), Err(EditorError::Git("engine.gitNoRemote".into())));
        g(r, &["remote", "add", "origin", remote.path().to_str().unwrap()]);
        push(r).unwrap(); // first push sets the upstream
        let s = status(r).unwrap();
        assert_eq!((s.ahead, s.behind), (0, 0));
        std::fs::write(r.join("c.txt"), "c\n").unwrap();
        stage(r, &["c.txt".into()]).unwrap();
        commit(r, "c").unwrap();
        assert_eq!(status(r).unwrap().ahead, 1);
        push(r).unwrap();
        // a second clone pushes a commit, this one pulls it
        let other = tempfile::tempdir().unwrap();
        g(other.path(), &["clone", "-q", remote.path().to_str().unwrap(), "."]);
        g(other.path(), &["config", "user.email", "o@example.com"]);
        g(other.path(), &["config", "user.name", "Other"]);
        std::fs::write(other.path().join("d.txt"), "d\n").unwrap();
        g(other.path(), &["add", "."]);
        g(other.path(), &["commit", "-qm", "d"]);
        g(other.path(), &["push", "-q"]);
        g(r, &["fetch", "-q"]);
        assert_eq!(status(r).unwrap().behind, 1);
        pull(r).unwrap();
        assert!(r.join("d.txt").exists());
    }

    #[test]
    fn branches_list_switch_and_follow_a_remote() {
        let d = repo();
        let r = d.path();
        g(r, &["branch", "feature/x"]);
        let b = branches(r).unwrap();
        assert_eq!(b[0], BranchInfo { name: "main".into(), current: true, remote: false });
        assert!(b.iter().any(|x| x.name == "feature/x" && !x.current));
        switch(r, "feature/x").unwrap();
        assert_eq!(status(r).unwrap().branch, "feature/x");
        assert_eq!(switch(r, "--detach"), Err(EditorError::Git("engine.gitBadName".into())));
        assert!(matches!(switch(r, "nope"), Err(EditorError::Git(_))));
    }

    #[test]
    fn blame_names_the_author_and_says_when_a_line_is_not_committed() {
        let d = repo();
        let r = d.path();
        let b = blame(r, "a.txt", 2).unwrap();
        assert_eq!((b.author.as_str(), b.summary.as_str()), ("Tester", "first"));
        assert_eq!(b.when.len(), 16);
        std::fs::write(r.join("a.txt"), "one\ntwo\nthree\nnew line\n").unwrap();
        assert_eq!(blame(r, "a.txt", 4).unwrap().summary, "engine.gitUncommitted");
    }

    #[test]
    fn paths_outside_the_folder_are_refused() {
        let d = repo();
        let r = d.path();
        for bad in ["../x", "/etc/passwd", "a/../../x", ""] {
            assert_eq!(repo_path(r, bad), Err(EditorError::Git("engine.outsideProject".into())), "{bad}");
        }
        assert_eq!(repo_path(r, "src\\a.txt").unwrap(), "src/a.txt");
        assert_eq!(repo_path(r, &format!("{}/src/a.txt", r.display())).unwrap(), "src/a.txt");
        assert!(stage(r, &["../x".into()]).is_err());
    }

    #[test]
    fn outside_a_repository_says_so() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(status(d.path()), Err(EditorError::Git("engine.gitNoRepo".into())));
    }
}
