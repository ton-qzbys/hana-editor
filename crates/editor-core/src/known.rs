//! The folders the Editor knows (open or recent projects). A `hanaeditor://` link and a hand-off may only name a path inside
//! one of them. Lane L1 calls `add` when a folder is opened or read from the recent list; until it lands the list is empty.
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

#[derive(Default)]
pub struct KnownFolders(Mutex<Vec<PathBuf>>);

/// A path with `.` removed and `..` rejected (`None`), without touching the disk: the file may not exist yet.
pub fn clean(p: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => return None,
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    Some(out)
}

fn same(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        a.to_string_lossy().to_lowercase().replace('\\', "/") == b.to_string_lossy().to_lowercase().replace('\\', "/")
    } else {
        a == b
    }
}

/// `path` relative to `root` when it is inside it, compared the way the system compares paths.
fn inside(root: &Path, path: &Path) -> Option<PathBuf> {
    let (rc, pc): (Vec<_>, Vec<_>) = (root.components().collect(), path.components().collect());
    if pc.len() < rc.len() || !rc.iter().zip(&pc).all(|(a, b)| same(Path::new(a.as_os_str()), Path::new(b.as_os_str()))) {
        return None;
    }
    Some(pc[rc.len()..].iter().map(|c| c.as_os_str()).collect())
}

impl KnownFolders {
    pub fn add(&self, folder: &Path) {
        if let Some(f) = clean(folder) {
            let mut v = self.0.lock().unwrap_or_else(|e| e.into_inner());
            if !v.iter().any(|k| same(k, &f)) {
                v.push(f);
            }
        }
    }

    /// The known folder that holds `path` (the deepest one) and the path inside it.
    pub fn root_of(&self, path: &Path) -> Option<(PathBuf, PathBuf)> {
        let p = clean(path)?;
        let v = self.0.lock().unwrap_or_else(|e| e.into_inner());
        v.iter().filter_map(|r| inside(r, &p).map(|rel| (r.clone(), rel))).max_by_key(|(r, _)| r.components().count())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_folder_and_refuses_outside_and_dotdot() {
        let k = KnownFolders::default();
        k.add(Path::new("/work/order-service"));
        let (root, rel) = k.root_of(Path::new("/work/order-service/src/A.java")).unwrap();
        assert_eq!((root, rel), (PathBuf::from("/work/order-service"), PathBuf::from("src/A.java")));
        assert!(k.root_of(Path::new("/work/order-service-2/A.java")).is_none());
        assert!(k.root_of(Path::new("/work/order-service/../secret")).is_none());
        assert!(k.root_of(Path::new("/etc/passwd")).is_none());
    }
}
