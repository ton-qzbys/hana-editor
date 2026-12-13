//! The open folder (L1): path safety, the tree one level at a time (.gitignore aware), create / rename / delete with undo,
//! recent projects. Every path the UI sends is project-relative with `/` (an absolute path inside the project is accepted too);
//! anything that resolves outside the project answers `engine.outsideProject` and is never touched.
use crate::contract::{FileNode, ProjectInfo, RecentProject};
use crate::error::EditorError;
use crate::textio::io_error;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use std::path::{Component, Path, PathBuf};

const MAX_RECENT: usize = 20;
/// Deleted entries stay restorable for this long.
const TRASH_DAYS: u64 = 7;

pub struct Project {
    /// Canonical absolute root.
    pub root: PathBuf,
    pub name: String,
}

fn outside() -> EditorError {
    EditorError::NotFound("engine.outsideProject".into())
}

impl Project {
    pub fn open(path: &str) -> Result<Project, EditorError> {
        let p = Path::new(path);
        if path.is_empty() || !p.is_dir() {
            return Err(EditorError::NotFound(path.to_string()));
        }
        let root = dunce(std::fs::canonicalize(p).map_err(|e| io_error(e, path))?);
        let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| root.to_string_lossy().into_owned());
        Ok(Project { root, name })
    }

    pub fn info(&self) -> ProjectInfo {
        ProjectInfo { path: self.root.to_string_lossy().into_owned(), name: self.name.clone(), branch: None, java: None }
    }

    /// `(absolute, project-relative with "/")` for a path from the UI, or `outsideProject`.
    pub fn resolve(&self, given: &str) -> Result<(PathBuf, String), EditorError> {
        let p = Path::new(given);
        let rel_path: PathBuf =
            if p.is_absolute() { p.strip_prefix(&self.root).map_err(|_| outside())?.to_path_buf() } else { p.to_path_buf() };
        let mut parts: Vec<String> = vec![];
        for c in rel_path.components() {
            match c {
                Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
                Component::CurDir => {}
                _ => return Err(outside()), // "..", a drive or a root inside a relative path
            }
        }
        let abs = parts.iter().fold(self.root.clone(), |a, s| a.join(s));
        // a link inside the project that leads out of it: the deepest part that exists must still be inside
        let mut probe = abs.as_path();
        loop {
            if let Ok(c) = std::fs::canonicalize(probe) {
                if !dunce(c).starts_with(&self.root) {
                    return Err(outside());
                }
                break;
            }
            match probe.parent() {
                Some(up) => probe = up,
                None => return Err(outside()),
            }
        }
        Ok((abs, parts.join("/")))
    }

    /// One level of the tree: folders first, then files, each by name; `.git` is never shown, ignored entries are marked.
    pub fn list_dir(&self, given: &str) -> Result<Vec<FileNode>, EditorError> {
        let (abs, rel) = self.resolve(given)?;
        let matchers = self.matchers_for(&abs);
        let mut out = vec![];
        for e in std::fs::read_dir(&abs).map_err(|e| io_error(e, &rel))?.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name == ".git" {
                continue;
            }
            let is_dir = e.file_type().map(|t| t.is_dir() || (t.is_symlink() && e.path().is_dir())).unwrap_or(false);
            let ignored = is_ignored(&matchers, &e.path(), is_dir);
            out.push(FileNode {
                path: if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") },
                name,
                is_dir,
                git: None,
                ignored,
            });
        }
        out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        Ok(out)
    }

    /// The `.gitignore` files from the root down to `dir`, plus `.git/info/exclude`, deepest first.
    fn matchers_for(&self, dir: &Path) -> Vec<Gitignore> {
        let mut dirs = vec![];
        let mut cur = Some(dir);
        while let Some(d) = cur {
            if !d.starts_with(&self.root) {
                break;
            }
            dirs.push(d.to_path_buf());
            if d == self.root {
                break;
            }
            cur = d.parent();
        }
        let mut out = vec![];
        for d in &dirs {
            let f = d.join(".gitignore");
            if f.is_file() {
                let mut b = GitignoreBuilder::new(d);
                if b.add(&f).is_none() {
                    if let Ok(g) = b.build() {
                        out.push(g);
                    }
                }
            }
        }
        let exclude = self.root.join(".git").join("info").join("exclude");
        if exclude.is_file() {
            let mut b = GitignoreBuilder::new(&self.root);
            if b.add(&exclude).is_none() {
                if let Ok(g) = b.build() {
                    out.push(g);
                }
            }
        }
        out
    }

    pub fn create_entry(&self, given: &str, is_dir: bool) -> Result<(), EditorError> {
        let (abs, rel) = self.resolve(given)?;
        if rel.is_empty() {
            return Err(outside());
        }
        if abs.exists() {
            return Err(EditorError::File("engine.alreadyExists".into()));
        }
        if let Some(parent) = abs.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io_error(e, &rel))?;
        }
        if is_dir { std::fs::create_dir(&abs) } else { std::fs::File::create_new(&abs).map(|_| ()) }.map_err(|e| io_error(e, &rel))
    }

    pub fn rename_entry(&self, from: &str, to: &str) -> Result<(), EditorError> {
        let (a, ra) = self.resolve(from)?;
        let (b, rb) = self.resolve(to)?;
        if ra.is_empty() || rb.is_empty() {
            return Err(outside());
        }
        if !a.exists() {
            return Err(EditorError::NotFound(ra));
        }
        if b.exists() {
            return Err(EditorError::File("engine.alreadyExists".into()));
        }
        if let Some(parent) = b.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io_error(e, &rb))?;
        }
        std::fs::rename(&a, &b).map_err(|e| io_error(e, &ra))
    }

    /// Copy a file or a folder (with everything in it) to a new place inside the project; never overwrites.
    pub fn copy_entry(&self, from: &str, to: &str) -> Result<(), EditorError> {
        let (a, ra) = self.resolve(from)?;
        let (b, rb) = self.resolve(to)?;
        if ra.is_empty() || rb.is_empty() {
            return Err(outside());
        }
        if !a.exists() {
            return Err(EditorError::NotFound(ra));
        }
        if b.exists() {
            return Err(EditorError::File("engine.alreadyExists".into()));
        }
        if b.starts_with(&a) {
            return Err(EditorError::File("engine.copyIntoItself".into()));
        }
        if let Some(parent) = b.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io_error(e, &rb))?;
        }
        copy_tree(&a, &b).map_err(|e| io_error(e, &ra))
    }

    /// Move to the Editor's own trash in the data folder (so undo always works, also across drives); entries older than a week go.
    pub fn delete_entry(&self, data_dir: &Path, given: &str) -> Result<String, EditorError> {
        let (abs, rel) = self.resolve(given)?;
        if rel.is_empty() {
            return Err(outside());
        }
        if !abs.exists() {
            return Err(EditorError::NotFound(rel));
        }
        let trash = data_dir.join("trash");
        purge_old_trash(&trash);
        let id = format!("{:x}-{:x}", now_secs(), std::process::id() ^ (rel.len() as u32).wrapping_mul(2654435761));
        let slot = trash.join(&id);
        std::fs::create_dir_all(&slot).map_err(|e| io_error(e, &rel))?;
        let meta = serde_json::json!({ "root": self.root.to_string_lossy(), "rel": rel });
        std::fs::write(slot.join("meta.json"), meta.to_string()).map_err(|e| io_error(e, &rel))?;
        move_path(&abs, &slot.join("item")).map_err(|e| io_error(e, &rel))?;
        Ok(id)
    }

    pub fn undo_delete(&self, data_dir: &Path, token: &str) -> Result<(), EditorError> {
        if token.is_empty() || !token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(EditorError::NotFound(token.to_string()));
        }
        let slot = data_dir.join("trash").join(token);
        let meta: serde_json::Value = std::fs::read_to_string(slot.join("meta.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .ok_or_else(|| EditorError::NotFound(token.to_string()))?;
        if meta["root"].as_str() != Some(&self.root.to_string_lossy()) {
            return Err(outside());
        }
        let rel = meta["rel"].as_str().unwrap_or_default().to_string();
        let (abs, rel) = self.resolve(&rel)?;
        if abs.exists() {
            return Err(EditorError::File("engine.alreadyExists".into()));
        }
        if let Some(parent) = abs.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io_error(e, &rel))?;
        }
        move_path(&slot.join("item"), &abs).map_err(|e| io_error(e, &rel))?;
        let _ = std::fs::remove_dir_all(&slot);
        Ok(())
    }
}

fn is_ignored(matchers: &[Gitignore], path: &Path, is_dir: bool) -> bool {
    // the deepest .gitignore that has an opinion decides (a later `!pattern` can bring a file back)
    for g in matchers {
        let m = g.matched(path, is_dir);
        if m.is_ignore() {
            return true;
        }
        if m.is_whitelist() {
            return false;
        }
    }
    false
}

/// Rename, or copy + remove when the two places are on different drives.
fn move_path(from: &Path, to: &Path) -> std::io::Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    if from.is_dir() {
        copy_dir(from, to)?;
        std::fs::remove_dir_all(from)
    } else {
        std::fs::copy(from, to)?;
        std::fs::remove_file(from)
    }
}

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &target)?
        } else {
            std::fs::copy(e.path(), &target).map(|_| ())?
        }
    }
    Ok(())
}

fn purge_old_trash(trash: &Path) {
    let Ok(rd) = std::fs::read_dir(trash) else { return };
    for e in rd.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .map(|a| a.as_secs() > TRASH_DAYS * 86_400)
            .unwrap_or(false);
        if old {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// On Windows `canonicalize` gives `\\?\C:\...`; the UI and the tests want `C:\...`.
fn dunce(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => p,
    }
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// `2026-12-11T20:04:11+07:00`: Bangkok time, the only time ต้นอ่อน reads.
pub fn bangkok_iso(unix_secs: u64) -> String {
    let t = unix_secs + 7 * 3600;
    let (days, rem) = ((t / 86_400) as i64, t % 86_400);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}+07:00", rem / 3600, rem % 3600 / 60, rem % 60)
}

// ---- recent projects
fn recent_path(data_dir: &Path) -> PathBuf {
    data_dir.join("recent.json")
}

pub fn load_recent(data_dir: &Path) -> Vec<RecentProject> {
    std::fs::read_to_string(recent_path(data_dir)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_recent(data_dir: &Path, list: &[RecentProject]) -> Result<(), EditorError> {
    std::fs::create_dir_all(data_dir).map_err(|e| io_error(e, "recent.json"))?;
    let tmp = recent_path(data_dir).with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(list).unwrap_or_default()).map_err(|e| io_error(e, "recent.json"))?;
    std::fs::rename(&tmp, recent_path(data_dir)).map_err(|e| io_error(e, "recent.json"))
}

/// Add (or move to the front) a folder; at most 20 stay, and folders that no longer exist are dropped.
pub fn remember(data_dir: &Path, p: &ProjectInfo) -> Result<(), EditorError> {
    let mut list = load_recent(data_dir);
    list.retain(|r| r.path != p.path && Path::new(&r.path).is_dir());
    list.insert(0, RecentProject { path: p.path.clone(), name: p.name.clone(), opened_at: bangkok_iso(now_secs()) });
    list.truncate(MAX_RECENT);
    save_recent(data_dir, &list)
}

pub fn forget(data_dir: &Path, path: &str) -> Result<(), EditorError> {
    let mut list = load_recent(data_dir);
    list.retain(|r| r.path != path);
    save_recent(data_dir, &list)
}

/// Recursive copy; a link inside the tree is copied as the file it points to is not followed (links are skipped).
fn copy_tree(a: &Path, b: &Path) -> std::io::Result<()> {
    let meta = std::fs::symlink_metadata(a)?;
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    if meta.is_dir() {
        std::fs::create_dir(b)?;
        for e in std::fs::read_dir(a)? {
            let e = e?;
            copy_tree(&e.path(), &b.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(a, b).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hana-editor-proj-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn bangkok_time_is_utc_plus_7() {
        assert_eq!(bangkok_iso(0), "1970-01-01T07:00:00+07:00");
        assert_eq!(bangkok_iso(1_797_019_451), "2026-12-12T03:04:11+07:00");
    }

    #[test]
    fn paths_outside_the_project_are_refused() {
        let d = temp("out");
        std::fs::create_dir_all(d.join("p/src")).unwrap();
        std::fs::write(d.join("secret.txt"), "x").unwrap();
        let p = Project::open(d.join("p").to_str().unwrap()).unwrap();
        for bad in ["../secret.txt", "src/../../secret.txt", d.join("secret.txt").to_str().unwrap()] {
            assert_eq!(p.resolve(bad).unwrap_err(), outside(), "{bad}");
        }
        assert_eq!(p.resolve("src/./a.txt").unwrap().1, "src/a.txt");
        assert_eq!(p.resolve("").unwrap().1, "");
        let inside = p.root.join("src").join("b.txt");
        assert_eq!(p.resolve(inside.to_str().unwrap()).unwrap().1, "src/b.txt");
        assert!(matches!(p.create_entry("../x", false), Err(EditorError::NotFound(_))));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&d, d.join("p/link")).unwrap();
            assert_eq!(p.resolve("link/secret.txt").unwrap_err(), outside());
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn tree_is_sorted_hides_git_and_marks_ignored() {
        let d = temp("tree");
        let root = d.join("p");
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(root.join("build")).unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join(".gitignore"), "build/\n.env\n*.log\n").unwrap();
        for f in [".env", "README.md", "app.log", "Zed.txt"] {
            std::fs::write(root.join(f), "x").unwrap();
        }
        std::fs::write(root.join("src/.gitignore"), "gen/\n").unwrap();
        std::fs::create_dir_all(root.join("src/gen")).unwrap();
        let p = Project::open(root.to_str().unwrap()).unwrap();
        let top: Vec<_> = p.list_dir("").unwrap().into_iter().map(|n| (n.name, n.is_dir, n.ignored)).collect();
        assert_eq!(
            top,
            vec![
                ("build".into(), true, true),
                ("src".into(), true, false),
                (".env".into(), false, true),
                (".gitignore".into(), false, false),
                ("app.log".into(), false, true),
                ("README.md".into(), false, false),
                ("Zed.txt".into(), false, false),
            ]
        );
        let src = p.list_dir("src").unwrap();
        assert_eq!((src[0].path.as_str(), src[0].ignored), ("src/gen", true));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn copy_entry_copies_a_folder_and_never_overwrites() {
        let d = temp("copy");
        let root = d.join("proj");
        std::fs::create_dir_all(root.join("a/sub")).unwrap();
        std::fs::write(root.join("a/sub/x.txt"), "hello").unwrap();
        let p = Project::open(root.to_str().unwrap()).unwrap();
        p.copy_entry("a", "b").unwrap();
        assert_eq!(std::fs::read_to_string(root.join("b/sub/x.txt")).unwrap(), "hello");
        assert!(root.join("a/sub/x.txt").exists(), "the original stays");
        assert!(p.copy_entry("a", "b").is_err(), "no overwrite");
        assert!(p.copy_entry("a", "a/inside").is_err(), "not into itself");
        assert!(p.copy_entry("nope", "c").is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn create_rename_delete_and_undo() {
        let d = temp("ops");
        let data = d.join("data");
        let root = d.join("p");
        std::fs::create_dir_all(&root).unwrap();
        let p = Project::open(root.to_str().unwrap()).unwrap();
        p.create_entry("a/b/new.txt", false).unwrap();
        assert!(root.join("a/b/new.txt").is_file());
        assert_eq!(p.create_entry("a/b/new.txt", false), Err(EditorError::File("engine.alreadyExists".into())));
        p.create_entry("dir", true).unwrap();
        p.rename_entry("a/b/new.txt", "a/renamed.txt").unwrap();
        assert!(root.join("a/renamed.txt").is_file() && !root.join("a/b/new.txt").exists());
        std::fs::write(root.join("a/renamed.txt"), "keep me").unwrap();
        let token = p.delete_entry(&data, "a").unwrap();
        assert!(!root.join("a").exists());
        p.undo_delete(&data, &token).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("a/renamed.txt")).unwrap(), "keep me");
        assert!(matches!(p.undo_delete(&data, "../x"), Err(EditorError::NotFound(_))));
        assert!(matches!(p.delete_entry(&data, ""), Err(EditorError::NotFound(_))));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn recent_list_keeps_newest_first_and_forgets() {
        let d = temp("recent");
        let data = d.join("data");
        let mut paths = vec![];
        for n in ["one", "two"] {
            std::fs::create_dir_all(d.join(n)).unwrap();
            let p = Project::open(d.join(n).to_str().unwrap()).unwrap();
            remember(&data, &p.info()).unwrap();
            paths.push(p.info().path);
        }
        remember(&data, &Project::open(&paths[0]).unwrap().info()).unwrap();
        let l = load_recent(&data);
        assert_eq!(l.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["one", "two"]);
        assert!(l[0].opened_at.ends_with("+07:00"));
        forget(&data, &paths[0]).unwrap();
        assert_eq!(load_recent(&data).len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
