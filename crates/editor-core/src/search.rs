//! L2 Search and replace: the in-memory file index, Ctrl P fuzzy file names, project text search (Match case / Whole word /
//! Regex), replace with a per-file preview and one undo for a whole project replace, the light symbol outline (Java / TypeScript,
//! no language server needed) and the palette's command list. Everything works on paths relative to the open folder (forward
//! slashes) and never reads or writes outside it. Notes: `docs/areas/search.md`.
use crate::contract::{
    CommandInfo, FileHit, IndexProgress, ReplaceChange, ReplaceFile, ReplacePreview, ReplaceRequest, SymbolHit, TextHit, TextSearchRequest,
    UndoToken,
};
use crate::error::EditorError;
use globset::{Glob, GlobSet, GlobSetBuilder};
use grep_regex::RegexMatcherBuilder;
use grep_searcher::{sinks::UTF8, BinaryDetection, SearcherBuilder};
use ignore::WalkBuilder;
use regex::Regex;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Folders no search or index ever enters (besides what `.gitignore` says): git's own, dependencies, Harness worktrees.
const SKIP_DIRS: &[&str] = &[".git", "node_modules", ".hana-worktrees"];
/// A file bigger than this is not searched or replaced in (and a binary file never).
const MAX_FILE: u64 = 5 * 1024 * 1024;
/// Longest line text sent back for a hit.
const MAX_LINE_CHARS: usize = 400;
/// The index is rebuilt when older than this, in case the file watcher (L1) did not tell.
const INDEX_TTL: Duration = Duration::from_secs(10);
const DEFAULT_LIMIT: usize = 1000;

/// `(key, English)` words this lane's errors use; `words.rs` lists them too.
pub const BAD_PATTERN: &str = "engine.badPattern";
pub const REPLACE_CHANGED: &str = "engine.replaceFileChanged";

pub struct Index {
    pub root: PathBuf,
    pub files: Vec<String>,
    built: Instant,
    symbols: Mutex<Option<Arc<Vec<SymbolHit>>>>,
}

impl Index {
    pub fn from_paths(root: PathBuf, files: Vec<String>) -> Index {
        Index { root, files, built: Instant::now(), symbols: Mutex::new(None) }
    }

    /// Walks the folder (honours `.gitignore` also without a `.git` folder, shows dot files such as `.env`).
    pub fn build(root: &Path) -> Index {
        let mut files = Vec::new();
        let walker = WalkBuilder::new(root)
            .hidden(false)
            .git_global(false)
            .require_git(false)
            .follow_links(false)
            .filter_entry(|e| !(e.file_type().is_some_and(|t| t.is_dir()) && SKIP_DIRS.contains(&e.file_name().to_string_lossy().as_ref())))
            .build();
        for entry in walker.flatten() {
            if !entry.file_type().is_some_and(|t| t.is_file()) {
                continue;
            }
            if let Ok(rel) = entry.path().strip_prefix(root) {
                files.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
        files.sort();
        Index::from_paths(root.to_path_buf(), files)
    }
}

struct Backup {
    path: PathBuf,
    original: Vec<u8>,
    written: Vec<u8>,
}

/// Emits an event by contract name with a JSON payload (the shell wires it to Tauri events; tests leave it empty).
pub type Emitter = Arc<dyn Fn(&str, serde_json::Value) + Send + Sync>;

#[derive(Default)]
pub struct Search {
    index: Mutex<Option<Arc<Index>>>,
    running: Mutex<HashMap<String, Arc<AtomicBool>>>,
    undo: Mutex<HashMap<String, Vec<Backup>>>,
    undo_seq: AtomicUsize,
    emitter: Mutex<Option<Emitter>>,
}

impl Search {
    pub fn set_emitter(&self, e: Emitter) {
        *self.emitter.lock().unwrap() = Some(e);
    }

    /// The folder changed, or a file was created / deleted / renamed: the next search walks it again.
    pub fn invalidate(&self) {
        *self.index.lock().unwrap() = None;
    }

    fn emit_progress(&self, p: IndexProgress) {
        if let Some(e) = self.emitter.lock().unwrap().as_ref() {
            e("index_progress", serde_json::to_value(p).unwrap_or_default());
        }
    }

    pub fn index(&self, root: &Path) -> Arc<Index> {
        let mut g = self.index.lock().unwrap();
        if let Some(i) = g.as_ref() {
            if i.root == root && i.built.elapsed() < INDEX_TTL {
                return i.clone();
            }
        }
        let i = Arc::new(Index::build(root));
        *g = Some(i.clone());
        i
    }

    // ---- Ctrl P
    pub fn search_files(&self, root: &Path, query: &str, limit: usize) -> Vec<FileHit> {
        let idx = self.index(root);
        fuzzy_files(&idx.files, query, if limit == 0 { 50 } else { limit })
    }

    // ---- text search
    pub fn search_text(&self, root: &Path, req: &TextSearchRequest) -> Result<Vec<TextHit>, EditorError> {
        if req.query.is_empty() {
            return Ok(vec![]);
        }
        let pattern = build_pattern(req)?;
        let matcher = RegexMatcherBuilder::new().build(&pattern).map_err(|e| EditorError::BadPattern(clean(&e.to_string())))?;
        let idx = self.index(root);
        let files = filter_files(&idx.files, req.include.as_deref(), req.exclude.as_deref())?;
        let limit = if req.limit == 0 { DEFAULT_LIMIT } else { req.limit as usize };
        let cancel = Arc::new(AtomicBool::new(false));
        if !req.search_id.is_empty() {
            self.running.lock().unwrap().insert(req.search_id.clone(), cancel.clone());
        }
        let total = files.len() as u64;
        let sid = Some(req.search_id.clone()).filter(|s| !s.is_empty());
        self.emit_progress(IndexProgress { search_id: sid.clone(), done: 0, total, finished: false });

        let found = AtomicUsize::new(0);
        let done = AtomicUsize::new(0);
        let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(1, 8);
        let chunk = files.len().div_ceil(workers).max(1);
        let mut per_file: Vec<(usize, Vec<TextHit>)> = Vec::new();
        std::thread::scope(|s| {
            let handles: Vec<_> = files
                .chunks(chunk)
                .enumerate()
                .map(|(ci, part)| {
                    let (matcher, cancel, found, done, sid) = (&matcher, &cancel, &found, &done, &sid);
                    s.spawn(move || {
                        let mut out = Vec::new();
                        let mut searcher = SearcherBuilder::new().line_number(true).binary_detection(BinaryDetection::quit(0)).build();
                        for (i, rel) in part.iter().enumerate() {
                            if cancel.load(Ordering::Relaxed) || found.load(Ordering::Relaxed) >= limit {
                                break;
                            }
                            let abs = root.join(rel);
                            if std::fs::metadata(&abs).map(|m| m.len() > MAX_FILE).unwrap_or(true) {
                                continue;
                            }
                            let mut hits = Vec::new();
                            let _ = searcher.search_path(
                                matcher,
                                &abs,
                                UTF8(|n, line| {
                                    let text = line.trim_end_matches(['\n', '\r']);
                                    let col = first_match_col(matcher, text);
                                    hits.push(TextHit { path: rel.clone(), line: n as u32, col, text: cut(text) });
                                    Ok(found.fetch_add(1, Ordering::Relaxed) + 1 < limit)
                                }),
                            );
                            if !hits.is_empty() {
                                out.push((ci * chunk + i, hits));
                            }
                            let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                            if d % 200 == 0 {
                                self.emit_progress(IndexProgress { search_id: sid.clone(), done: d as u64, total, finished: false });
                            }
                        }
                        out
                    })
                })
                .collect();
            for h in handles {
                per_file.extend(h.join().unwrap_or_default());
            }
        });
        if !req.search_id.is_empty() {
            self.running.lock().unwrap().remove(&req.search_id);
        }
        self.emit_progress(IndexProgress { search_id: sid, done: total, total, finished: true });
        if cancel.load(Ordering::Relaxed) {
            return Err(EditorError::Cancelled);
        }
        per_file.sort_by_key(|(i, _)| *i);
        let mut hits: Vec<TextHit> = per_file.into_iter().flat_map(|(_, h)| h).collect();
        hits.truncate(limit);
        Ok(hits)
    }

    pub fn cancel_search(&self, search_id: &str) {
        if let Some(c) = self.running.lock().unwrap().get(search_id) {
            c.store(true, Ordering::Relaxed);
        }
    }

    // ---- replace
    pub fn replace_preview(&self, root: &Path, req: &ReplaceRequest) -> Result<ReplacePreview, EditorError> {
        let re = Regex::new(&build_pattern(&req.search)?).map_err(|e| EditorError::BadPattern(clean(&e.to_string())))?;
        let mut files = Vec::new();
        for rel in self.replace_targets(root, req)? {
            let Some(text) = read_text(&root.join(&rel)) else { continue };
            let changes = changes_of(&re, &text, &req.replacement, req.search.regex);
            if !changes.is_empty() {
                files.push(ReplaceFile { path: rel, changes });
            }
        }
        Ok(ReplacePreview { files })
    }

    pub fn replace_apply(&self, root: &Path, req: &ReplaceRequest) -> Result<UndoToken, EditorError> {
        let re = Regex::new(&build_pattern(&req.search)?).map_err(|e| EditorError::BadPattern(clean(&e.to_string())))?;
        let mut backups: Vec<Backup> = Vec::new();
        for rel in self.replace_targets(root, req)? {
            let abs = root.join(&rel);
            let Ok(original) = std::fs::read(&abs) else { continue };
            let Some(text) = decode(&original) else { continue };
            let new = apply_text(&re, &text, &req.replacement, req.search.regex);
            if new == text {
                continue;
            }
            let written = new.into_bytes();
            if let Err(e) = write_atomic(&abs, &written) {
                // one failed file undoes the ones already written: a project replace is all or nothing
                for b in backups.iter().rev() {
                    let _ = write_atomic(&b.path, &b.original);
                }
                return Err(EditorError::File(format!("{rel}: {e}")));
            }
            backups.push(Backup { path: abs, original, written });
        }
        let token = format!("replace-{}", self.undo_seq.fetch_add(1, Ordering::Relaxed) + 1);
        self.undo.lock().unwrap().insert(token.clone(), backups);
        Ok(UndoToken(token))
    }

    /// Puts every file of the replace back, but only the ones nobody changed since (a changed file is left alone and the call
    /// says so, so a later edit is never lost).
    pub fn undo_replace(&self, token: &UndoToken) -> Result<(), EditorError> {
        let Some(backups) = self.undo.lock().unwrap().remove(&token.0) else {
            return Err(EditorError::NotFound("engine.undoGone".into()));
        };
        let mut skipped = false;
        for b in backups.iter().rev() {
            if std::fs::read(&b.path).map(|now| now == b.written).unwrap_or(false) {
                write_atomic(&b.path, &b.original).map_err(|e| EditorError::File(e.to_string()))?;
            } else {
                skipped = true;
            }
        }
        if skipped {
            return Err(EditorError::File(REPLACE_CHANGED.into()));
        }
        Ok(())
    }

    fn replace_targets(&self, root: &Path, req: &ReplaceRequest) -> Result<Vec<String>, EditorError> {
        if req.search.query.is_empty() {
            return Ok(vec![]);
        }
        let idx = self.index(root);
        let all = filter_files(&idx.files, req.search.include.as_deref(), req.search.exclude.as_deref())?;
        Ok(match &req.paths {
            Some(p) => {
                let wanted: std::collections::BTreeSet<&str> = p.iter().map(|s| s.as_str()).collect();
                all.into_iter().filter(|f| wanted.contains(f.as_str())).collect()
            }
            None => all,
        })
    }

    // ---- symbols
    pub fn search_symbols(&self, root: &Path, query: &str, limit: usize) -> Vec<SymbolHit> {
        let idx = self.index(root);
        let syms = {
            let mut g = idx.symbols.lock().unwrap();
            g.get_or_insert_with(|| Arc::new(scan_symbols(&idx))).clone()
        };
        let limit = if limit == 0 { 50 } else { limit };
        if query.is_empty() {
            return syms.iter().take(limit).cloned().collect();
        }
        let mut scored: Vec<(f64, &SymbolHit)> = syms.iter().filter_map(|s| fuzzy(query, &s.name).map(|(sc, _)| (sc, s))).collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.name.len().cmp(&b.1.name.len())));
        scored.into_iter().take(limit).map(|(_, s)| s.clone()).collect()
    }
}

/// `path` (relative, from the UI) joined to the root, refused when it leaves the folder.
pub fn inside(root: &Path, rel: &str) -> Result<PathBuf, EditorError> {
    let p = Path::new(rel);
    if p.is_absolute() || p.components().any(|c| matches!(c, Component::ParentDir | Component::Prefix(_) | Component::RootDir)) {
        return Err(EditorError::NotFound("engine.outsideProject".into()));
    }
    Ok(root.join(p))
}

// ---- pattern helpers
fn clean(s: &str) -> String {
    s.lines().last().unwrap_or(s).trim().to_string()
}

/// One regex source for the search and the replace, so they never disagree.
pub fn build_pattern(req: &TextSearchRequest) -> Result<String, EditorError> {
    let mut p = if req.regex { req.query.clone() } else { regex::escape(&req.query) };
    if req.whole_word {
        p = format!(r"\b(?:{p})\b");
    }
    if !req.match_case {
        p = format!("(?i){p}");
    }
    // a bad expression is told now, in one clear kind, not as a late search failure
    Regex::new(&p).map_err(|e| EditorError::BadPattern(clean(&e.to_string())))?;
    Ok(p)
}

fn first_match_col(matcher: &grep_regex::RegexMatcher, line: &str) -> u32 {
    use grep_matcher::Matcher;
    match matcher.find(line.as_bytes()) {
        Ok(Some(m)) => (line[..m.start()].encode_utf16().count() + 1) as u32,
        _ => 1,
    }
}

fn cut(s: &str) -> String {
    if s.chars().count() <= MAX_LINE_CHARS {
        s.to_string()
    } else {
        s.chars().take(MAX_LINE_CHARS).collect()
    }
}

fn globs(spec: &str) -> Result<GlobSet, EditorError> {
    let mut b = GlobSetBuilder::new();
    for g in spec.split(',').map(str::trim).filter(|g| !g.is_empty()) {
        // "*.java" means in any folder; "src/**" and "**/test/**" work as written
        let with_any = if g.contains('/') { g.to_string() } else { format!("**/{g}") };
        b.add(Glob::new(&with_any).map_err(|e| EditorError::BadPattern(e.to_string()))?);
        if let Some(dir) = g.strip_suffix('/') {
            b.add(Glob::new(&format!("{dir}/**")).map_err(|e| EditorError::BadPattern(e.to_string()))?);
        }
    }
    b.build().map_err(|e| EditorError::BadPattern(e.to_string()))
}

fn filter_files(all: &[String], include: Option<&str>, exclude: Option<&str>) -> Result<Vec<String>, EditorError> {
    let inc = include.filter(|s| !s.trim().is_empty()).map(globs).transpose()?;
    let exc = exclude.filter(|s| !s.trim().is_empty()).map(globs).transpose()?;
    Ok(all
        .iter()
        .filter(|f| inc.as_ref().is_none_or(|g| g.is_match(f.as_str())) && exc.as_ref().is_none_or(|g| !g.is_match(f.as_str())))
        .cloned()
        .collect())
}

fn decode(bytes: &[u8]) -> Option<String> {
    if bytes.len() as u64 > MAX_FILE || bytes.contains(&0) {
        return None;
    }
    String::from_utf8(bytes.to_vec()).ok()
}

fn read_text(path: &Path) -> Option<String> {
    decode(&std::fs::read(path).ok()?)
}

fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("{}.hana-tmp", path.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default()));
    std::fs::write(&tmp, bytes)?;
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&tmp, meta.permissions());
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// The replaced text of one line (its line ending is kept by the caller).
fn replace_line(re: &Regex, line: &str, replacement: &str, expand: bool) -> String {
    if expand {
        re.replace_all(line, replacement).into_owned()
    } else {
        re.replace_all(line, regex::NoExpand(replacement)).into_owned()
    }
}

fn split_end(line: &str) -> (&str, &str) {
    let body = line.trim_end_matches(['\n', '\r']);
    (body, &line[body.len()..])
}

fn changes_of(re: &Regex, text: &str, replacement: &str, expand: bool) -> Vec<ReplaceChange> {
    let mut out = Vec::new();
    for (i, raw) in text.split_inclusive('\n').enumerate() {
        let (body, _) = split_end(raw);
        if re.is_match(body) {
            let after = replace_line(re, body, replacement, expand);
            if after != body {
                out.push(ReplaceChange { line: i as u32 + 1, before: cut(body), after: cut(&after) });
            }
        }
    }
    out
}

fn apply_text(re: &Regex, text: &str, replacement: &str, expand: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for raw in text.split_inclusive('\n') {
        let (body, end) = split_end(raw);
        out.push_str(&replace_line(re, body, replacement, expand));
        out.push_str(end);
    }
    out
}

// ---- fuzzy
fn is_boundary(prev: char, c: char) -> bool {
    matches!(prev, '/' | '.' | '_' | '-' | ' ') || (prev.is_lowercase() && c.is_uppercase())
}

/// Subsequence match of `query` in `text` with the best score and the matched character positions. Letters are compared case
/// insensitively; bonuses for a run of letters, a word start, a camel hump and the file name; a small cost per skipped letter.
pub fn fuzzy(query: &str, text: &str) -> Option<(f64, Vec<u32>)> {
    let q: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).flat_map(|c| c.to_lowercase()).collect();
    if q.is_empty() {
        return Some((0.0, vec![]));
    }
    let t: Vec<char> = text.chars().collect();
    if q.len() > t.len() {
        return None;
    }
    let tl: Vec<char> = t.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let name_start = t.iter().rposition(|c| *c == '/').map(|i| i + 1).unwrap_or(0);
    const NEG: i32 = i32::MIN / 2;
    let (n, m) = (q.len(), t.len());
    // best[i][j]: best score with q[i] matched exactly at t[j]; from[i][j]: where q[i-1] was
    let mut best = vec![NEG; n * m];
    let mut from = vec![usize::MAX; n * m];
    for i in 0..n {
        let mut run_best = NEG; // best of row i-1 over positions before j-1 (minus gap cost)
        let mut run_at = usize::MAX;
        for j in i..m {
            if i > 0 && j >= 1 && best[(i - 1) * m + (j - 1)] > NEG {
                // the candidate "q[i-1] at j-1" becomes available for j; gaps cost one point per skipped letter
                run_best = run_best.saturating_sub(1);
                if best[(i - 1) * m + (j - 1)] >= run_best {
                    run_best = best[(i - 1) * m + (j - 1)];
                    run_at = j - 1;
                }
            } else if i > 0 {
                run_best = run_best.saturating_sub(1);
            }
            if tl[j] != q[i] {
                continue;
            }
            let mut bonus = 0;
            if j == 0 || is_boundary(t[j - 1], t[j]) {
                bonus += 8;
            }
            if j >= name_start {
                bonus += 3;
                if j == name_start {
                    bonus += 6;
                }
            }
            if i == 0 {
                best[j] = 1 + bonus - (j.min(20) as i32) / 4;
            } else if run_at != usize::MAX {
                let adjacent = run_at + 1 == j;
                let v = run_best + 1 + bonus + if adjacent { 6 } else { 0 };
                best[i * m + j] = v;
                from[i * m + j] = run_at;
            }
        }
    }
    let (mut j, mut top) = (usize::MAX, NEG);
    for jj in 0..m {
        let v = best[(n - 1) * m + jj];
        if v > top || (v == top && v > NEG && jj > j) {
            top = v;
            j = jj;
        }
    }
    if top <= NEG {
        return None;
    }
    let mut pos = vec![0u32; n];
    let mut jj = j;
    for i in (0..n).rev() {
        pos[i] = jj as u32;
        if i > 0 {
            jj = from[i * m + jj];
        }
    }
    // shorter paths first when letters tie, an exact file name above all
    let shorter = -((m as i32) / 8);
    let exact = if tl[name_start..].iter().collect::<String>() == q.iter().collect::<String>() { 40 } else { 0 };
    Some(((top + shorter + exact) as f64, pos))
}

pub fn fuzzy_files(files: &[String], query: &str, limit: usize) -> Vec<FileHit> {
    if query.trim().is_empty() {
        return files.iter().take(limit).map(|p| FileHit { path: p.clone(), score: 0.0, matched: vec![] }).collect();
    }
    let mut hits: Vec<FileHit> =
        files.iter().filter_map(|p| fuzzy(query, p).map(|(score, matched)| FileHit { path: p.clone(), score, matched })).collect();
    hits.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.path.len().cmp(&b.path.len())).then(a.path.cmp(&b.path)));
    hits.truncate(limit);
    hits
}

// ---- symbols (light outline, no language server)
const NOT_TYPES: &[&str] = &["return", "new", "else", "throw", "case", "package", "import", "assert", "yield"];
const NOT_NAMES: &[&str] = &["if", "for", "while", "switch", "catch", "synchronized", "return", "new", "super", "this", "try"];

struct Rules {
    java_type: Regex,
    java_method: Regex,
    ts_type: Regex,
    ts_function: Regex,
    ts_const: Regex,
}

fn rules() -> Rules {
    Rules {
        java_type: Regex::new(r"^\s*(?:@\w+(?:\([^)]*\))?\s+)*(?:(?:public|protected|private|abstract|final|static|sealed|non-sealed|strictfp)\s+)*(class|interface|enum|record|@interface)\s+(\w+)").unwrap(),
        java_method: Regex::new(r"^\s+(?:@\w+(?:\([^)]*\))?\s+)*(?:(?:public|protected|private|static|final|abstract|synchronized|default|native)\s+)*(?:<[^>]+>\s+)?([\w.]+(?:<[^>]*>)?(?:\[\])*)\s+(\w+)\s*\(").unwrap(),
        ts_type: Regex::new(r"^\s*(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:abstract\s+)?(class|interface|enum|type)\s+(\w+)").unwrap(),
        ts_function: Regex::new(r"^\s*(?:export\s+)?(?:default\s+)?(?:async\s+)?function\s*\*?\s*(\w+)").unwrap(),
        ts_const: Regex::new(r"^\s*export\s+(?:default\s+)?(?:const|let)\s+(\w+)\s*(?::[^=]+)?=\s*(?:async\s*)?(?:\(|<|function|\w+\s*=>)").unwrap(),
    }
}

fn scan_symbols(idx: &Index) -> Vec<SymbolHit> {
    let r = rules();
    let mut out = Vec::new();
    for rel in &idx.files {
        let ext = rel.rsplit('.').next().unwrap_or("");
        let java = ext == "java";
        if !(java || matches!(ext, "ts" | "tsx" | "js" | "jsx" | "mjs")) {
            continue;
        }
        let abs = idx.root.join(rel);
        if std::fs::metadata(&abs).map(|m| m.len() > MAX_FILE / 5).unwrap_or(true) {
            continue;
        }
        let Some(text) = read_text(&abs) else { continue };
        let mut in_block_comment = false;
        for (i, line) in text.lines().enumerate() {
            let tr = line.trim_start();
            if in_block_comment {
                if tr.contains("*/") {
                    in_block_comment = false;
                }
                continue;
            }
            if tr.starts_with("/*") && !tr.contains("*/") {
                in_block_comment = true;
                continue;
            }
            if tr.starts_with("//") || tr.starts_with('*') {
                continue;
            }
            let hit = |name: &str, kind: &str| SymbolHit {
                name: name.to_string(),
                kind: kind.to_string(),
                path: rel.clone(),
                line: i as u32 + 1,
            };
            if java {
                if let Some(c) = r.java_type.captures(line) {
                    out.push(hit(&c[2], c[1].trim_start_matches('@')));
                } else if let Some(c) = r.java_method.captures(line) {
                    if !NOT_TYPES.contains(&&c[1]) && !NOT_NAMES.contains(&&c[2]) && !c[1].ends_with('.') {
                        out.push(hit(&c[2], "method"));
                    }
                }
            } else if let Some(c) = r.ts_type.captures(line) {
                out.push(hit(&c[2], &c[1]));
            } else if let Some(c) = r.ts_function.captures(line) {
                out.push(hit(&c[1], "function"));
            } else if let Some(c) = r.ts_const.captures(line) {
                out.push(hit(&c[1], "function"));
            }
        }
    }
    out
}

// ---- the palette's commands
/// Every command of the palette (Ctrl Shift P). `label` is a UI catalog key (`command.<id>`) the UI translates; `keys` are the
/// default (VS Code) combos in hana-ui's "Mod+Shift+P" notation. The keymaps of lane L8 replace the keys; the ids stay.
pub fn list_commands() -> Vec<CommandInfo> {
    const LIST: &[(&str, &[&str])] = &[
        ("open_file", &["Mod+P"]),
        ("search_everywhere", &["Shift+Shift"]),
        ("search_text", &["Mod+Shift+F"]),
        ("go_to_symbol", &["Mod+T"]),
        ("command_palette", &["Mod+Shift+P"]),
        ("replace_in_file", &["Mod+H"]),
        ("replace_in_project", &["Mod+Shift+H"]),
        ("save", &["Mod+S"]),
        ("close_tab", &["Mod+W"]),
        ("toggle_sidebar", &["Mod+B"]),
        ("toggle_bottom_panel", &["Mod+J"]),
        ("open_settings", &["Mod+,"]),
        ("show_files", &["Mod+Shift+E"]),
    ];
    LIST.iter()
        .map(|(id, keys)| CommandInfo {
            id: id.to_string(),
            label: format!("command.{id}"),
            keys: keys.iter().map(|k| k.to_string()).collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests;
