//! Takes secret-looking strings out of text before an AI sees it (cell values, Redis values), copied from Hana Lens.
//! A guard rail, not a guarantee: it knows common key shapes and `name=value` pairs, nothing more.
use regex::Regex;
use std::sync::OnceLock;

pub const HIDDEN: &str = "[hidden]";

fn patterns() -> &'static [(Regex, &'static str)] {
    static P: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    P.get_or_init(|| {
        let r = |p: &str, rep: &'static str| (Regex::new(p).expect("scrub pattern"), rep);
        vec![
            // whole private key blocks
            r(r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(-----END [A-Z ]*PRIVATE KEY-----|$)", HIDDEN),
            // Authorization headers and bearer tokens
            r(r"(?i)\b(bearer|basic)\s+[A-Za-z0-9._~+/=-]{8,}", "$1 [hidden]"),
            // JSON web tokens
            r(r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{4,}\.[A-Za-z0-9_-]*", HIDDEN),
            // well-known key prefixes
            r(r"\b(gldt|glpat|ghp|gho|ghu|ghs|github_pat|xox[baprs]|sk|pk|rk)[-_][A-Za-z0-9_-]{16,}", HIDDEN),
            r(r"\b(AKIA|ASIA)[0-9A-Z]{16}\b", HIDDEN),
            r(r"\bAIza[0-9A-Za-z_-]{30,}", HIDDEN),
            // user:password@host in a URL
            r(r"(?i)\b([a-z][a-z0-9+.-]*://)[^/\s:@]+:[^/\s@]+@", "$1[hidden]@"),
            // Azure style connection strings
            r(r"(?i)\b(AccountKey|SharedAccessKey|SharedAccessSignature|Password|Pwd)=[^;\s]+", "$1=[hidden]"),
            // name=value / name: value where the name says it is a secret
            r(
                r#"(?i)\b((?:[a-z0-9_.-]*)(?:password|passwd|secret|token|api[_-]?key|apikey|access[_-]?key|private[_-]?key|credential|authorization)[a-z0-9_.-]*)(["']?\s*[=:]\s*)(\[hidden\]|"[^"]*"|'[^']*'|[^\s,;&}\]]+)"#,
                "$1$2[hidden]",
            ),
        ]
    })
}

/// The text with every secret-looking part replaced by `[hidden]`.
pub fn scrub(text: &str) -> String {
    let mut out = text.to_string();
    for (re, rep) in patterns() {
        if re.is_match(&out) {
            out = re.replace_all(&out, *rep).into_owned();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_the_common_shapes() {
        for (input, secret) in [
            ("Authorization: Bearer abcdef0123456789xyz", "abcdef0123456789xyz"),
            ("token eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.c2lnbmF0dXJl end", "eyJhbGciOiJIUzI1NiJ9"),
            ("using key gldt-ABCDEFGHIJKLMNOPQRSTUV", "ABCDEFGHIJKLMNOPQRSTUV"),
            ("key ghp_abcdefghijklmnopqrstuvwxyz0123456789", "abcdefghijklmnopqrstuvwxyz0123456789"),
            ("aws AKIAIOSFODNN7EXAMPLE here", "AKIAIOSFODNN7EXAMPLE"),
            ("connect postgres://admin:hunter2pass@db.internal/app", "hunter2pass"),
            ("DefaultEndpointsProtocol=https;AccountKey=Zm9vYmFyYmF6cXV4;EndpointSuffix=x", "Zm9vYmFyYmF6cXV4"),
            ("DB_PASSWORD=s3cr3t!value next", "s3cr3t!value"),
            (r#"{"api_key": "abc123def456"}"#, "abc123def456"),
            ("client_secret: 'topsecretvalue'", "topsecretvalue"),
            ("-----BEGIN RSA PRIVATE KEY-----\nMIIEow\n-----END RSA PRIVATE KEY-----", "MIIEow"),
        ] {
            let out = scrub(input);
            assert!(!out.contains(secret), "{input:?} -> {out:?}");
            assert!(out.contains(HIDDEN), "{input:?} -> {out:?}");
        }
    }

    #[test]
    fn leaves_ordinary_lines_alone() {
        for line in [
            "2026-11-30T02:10:03Z INFO export finished rows=1200 took=3.2s",
            "ERROR failed to connect to db.internal:5432: timeout",
            "token count is 12",
            "GET /api/orders/42 200 12ms",
        ] {
            assert_eq!(scrub(line), line);
        }
    }

    #[test]
    fn keeps_the_name_so_the_line_still_reads() {
        assert_eq!(scrub("password=abc123 user=bob"), "password=[hidden] user=bob");
    }
}
