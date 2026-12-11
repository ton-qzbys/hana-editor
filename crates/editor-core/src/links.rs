//! `hanaeditor://open?v=1&path=&line=&col=` links (contract v1, hana-ui `docs/integration.md` section 5). The shell takes the
//! link text in (command line, a second start forwarded by the single-instance plugin, or macOS open-url) and puts it in the
//! [`Inbox`]; the UI takes them with `take_open_links` and opens what they name. A link only reads: it never runs anything.
//! A bare link (`open?v=1`) just brings the window forward. A path must be inside a folder the Editor already knows.
use crate::contract::OpenLink;
use crate::known::KnownFolders;
use std::path::Path;
use std::sync::Mutex;

/// The whole link is at most this long (contract rule).
pub const MAX_LEN: usize = 2048;
const KEEP: usize = 4;

#[derive(Default)]
pub struct Inbox(Mutex<Vec<String>>);

impl Inbox {
    pub fn push(&self, link: String) {
        let mut q = self.0.lock().unwrap_or_else(|e| e.into_inner());
        q.push(link);
        let extra = q.len().saturating_sub(KEEP);
        q.drain(..extra);
    }
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// A command-line argument or opened URL that is a `hanaeditor:` link and not too long; anything else is ignored.
pub fn accept(raw: &str) -> Option<String> {
    let t = raw.trim();
    let scheme = t.get(..11)?;
    (scheme.eq_ignore_ascii_case("hanaeditor:") && t.len() <= MAX_LEN).then(|| t.to_string())
}

fn decode(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Reads one link. `error` on the result is a words key (`engine.link*`) when the link cannot be opened.
pub fn parse(link: &str, known: &KnownFolders) -> OpenLink {
    let fail = |key: &str| OpenLink { path: None, line: None, col: None, error: Some(key.into()) };
    let rest = match link.get(..11) {
        Some(s) if s.eq_ignore_ascii_case("hanaeditor:") => &link[11..],
        _ => return fail("engine.linkBad"),
    };
    let rest = rest.trim_start_matches('/');
    let Some(query) = rest.strip_prefix("open").map(|r| r.trim_start_matches('?')) else { return fail("engine.linkBad") };
    let (mut v, mut path, mut line, mut col) = (None::<u32>, None::<String>, None::<u32>, None::<u32>);
    for pair in query.split('&').filter(|p| !p.is_empty()) {
        let (k, val) = pair.split_once('=').unwrap_or((pair, ""));
        let Some(val) = decode(val) else { return fail("engine.linkBad") };
        match k {
            "v" => v = val.parse().ok(),
            "path" => path = Some(val),
            "line" => line = val.parse().ok().filter(|n| *n >= 1),
            "col" => col = val.parse().ok().filter(|n| *n >= 1),
            _ => {} // unknown keys are ignored (contract rule)
        }
    }
    match v {
        Some(1) => {}
        Some(n) if n > 1 => return fail("engine.linkNewer"),
        _ => return fail("engine.linkBad"),
    }
    let ok = OpenLink { path: None, line, col, error: None };
    let Some(path) = path.filter(|p| !p.is_empty()) else { return OpenLink { line: None, col: None, ..ok } };
    if known.root_of(Path::new(&path)).is_none() {
        return fail("engine.linkUnknownFolder");
    }
    OpenLink { path: Some(path), ..ok }
}

fn enc(v: &str) -> String {
    let mut out = String::new();
    for b in v.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The link the Editor puts in a hand-off. `None` when the path is over 253 characters or the link over 2,048 (contract caps).
pub fn build(path: &str, line: Option<u32>, col: Option<u32>) -> Option<String> {
    if path.chars().count() > 253 {
        return None;
    }
    let mut l = format!("hanaeditor://open?v=1&path={}", enc(path));
    if let Some(n) = line {
        l.push_str(&format!("&line={n}"));
        if let Some(c) = col {
            l.push_str(&format!("&col={c}"));
        }
    }
    (l.len() <= MAX_LEN).then_some(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> KnownFolders {
        let k = KnownFolders::default();
        k.add(Path::new("/work/order-service"));
        k
    }

    #[test]
    fn builds_and_reads_back_a_link_with_thai_and_spaces() {
        let p = "/work/order-service/src/ใบสั่ง ซื้อ.java";
        let k = KnownFolders::default();
        k.add(Path::new("/work/order-service"));
        let l = build(p, Some(24), Some(5)).unwrap();
        assert!(l.starts_with("hanaeditor://open?v=1&path=%2Fwork%2Forder-service"));
        let o = parse(&l, &k);
        assert_eq!((o.path.as_deref(), o.line, o.col, o.error), (Some(p), Some(24), Some(5), None));
    }

    #[test]
    fn a_bare_link_only_brings_the_window_forward() {
        let o = parse("hanaeditor://open?v=1", &known());
        assert_eq!(o, OpenLink { path: None, line: None, col: None, error: None });
    }

    #[test]
    fn unknown_folder_newer_version_and_junk_are_named() {
        let k = known();
        assert_eq!(parse("hanaeditor://open?v=1&path=%2Fetc%2Fpasswd", &k).error.as_deref(), Some("engine.linkUnknownFolder"));
        assert_eq!(
            parse("hanaeditor://open?v=1&path=%2Fwork%2Forder-service%2F..%2Fx", &k).error.as_deref(),
            Some("engine.linkUnknownFolder")
        );
        assert_eq!(parse("hanaeditor://open?v=2", &k).error.as_deref(), Some("engine.linkNewer"));
        assert_eq!(parse("hanaeditor://nope", &k).error.as_deref(), Some("engine.linkBad"));
        assert_eq!(parse("hanaeditor://open?v=1&path=%ZZ", &k).error.as_deref(), Some("engine.linkBad"));
        // unknown keys are ignored
        assert_eq!(
            parse("hanaeditor://open?v=1&x=1&path=%2Fwork%2Forder-service%2FA.java", &k).path.as_deref(),
            Some("/work/order-service/A.java")
        );
    }

    #[test]
    fn inbox_keeps_the_newest_and_accept_checks_the_scheme() {
        let i = Inbox::default();
        for n in 0..6 {
            i.push(format!("hanaeditor://open?v=1&line={n}"));
        }
        let got = i.take();
        assert_eq!(got.len(), KEEP);
        assert!(got[0].ends_with("line=2") && i.take().is_empty());
        assert!(accept("HanaEditor://open?v=1").is_some());
        assert!(accept("hanabase://open?v=1").is_none());
        assert!(accept(&format!("hanaeditor://{}", "a".repeat(MAX_LEN))).is_none());
    }
}
