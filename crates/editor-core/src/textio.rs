//! Reading and writing text files in their own encoding and line ending (L1). The editor always works on LF text; the file keeps
//! the encoding and line ending it had, so saving never rewrites a whole file's style.
use crate::contract::FileContent;
use crate::error::EditorError;
use std::path::Path;

/// A file of this size or more opens read-only in a plain view (the plan's rule).
pub const BIG_FILE_BYTES: u64 = 5 * 1024 * 1024;
/// Above this the file is not read at all (the words say so): a log of gigabytes would only freeze the window.
pub const MAX_READ_BYTES: u64 = 64 * 1024 * 1024;

pub const UTF8: &str = "UTF-8";
pub const UTF8_BOM: &str = "UTF-8 BOM";
pub const UTF16_LE: &str = "UTF-16 LE";
pub const UTF16_BE: &str = "UTF-16 BE";
pub const WIN1252: &str = "windows-1252";
pub const WIN874: &str = "windows-874";
/// The names the status bar and the encoding picker know.
pub const ENCODINGS: &[&str] = &[UTF8, UTF8_BOM, UTF16_LE, UTF16_BE, WIN1252, WIN874];

/// Bytes → (text with LF line endings, encoding name, "LF" | "CRLF").
pub fn decode(bytes: &[u8]) -> (String, &'static str, &'static str) {
    let (body, enc): (&[u8], &'static str) = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        (&bytes[3..], UTF8_BOM)
    } else if bytes.starts_with(&[0xFF, 0xFE]) {
        (&bytes[2..], UTF16_LE)
    } else if bytes.starts_with(&[0xFE, 0xFF]) {
        (&bytes[2..], UTF16_BE)
    } else {
        (bytes, UTF8)
    };
    let text = match enc {
        UTF16_LE | UTF16_BE => {
            let units: Vec<u16> = body
                .chunks(2)
                .filter(|c| c.len() == 2)
                .map(|c| if enc == UTF16_LE { u16::from_le_bytes([c[0], c[1]]) } else { u16::from_be_bytes([c[0], c[1]]) })
                .collect();
            String::from_utf16_lossy(&units)
        }
        _ => match std::str::from_utf8(body) {
            Ok(s) => s.to_string(),
            // not UTF-8: an old Thai file (Windows-874) when it has Thai bytes, else Western Windows-1252
            Err(_) => {
                // Thai letters come in runs of high bytes; Western accents stand alone between ASCII letters
                let (mut high, mut in_runs, mut run) = (0usize, 0usize, 0usize);
                for b in body.iter().chain(std::iter::once(&0u8)) {
                    if *b >= 0xA1 {
                        high += 1;
                        run += 1;
                    } else {
                        if run >= 3 {
                            in_runs += run;
                        }
                        run = 0;
                    }
                }
                let (name, e) =
                    if high > 0 && in_runs * 2 >= high { (WIN874, encoding_rs::WINDOWS_874) } else { (WIN1252, encoding_rs::WINDOWS_1252) };
                let (s, _, _) = e.decode(body);
                return finish(s.into_owned(), name);
            }
        },
    };
    finish(text, enc)
}

fn finish(text: String, enc: &'static str) -> (String, &'static str, &'static str) {
    let crlf = text.matches("\r\n").count();
    let lf = text.matches('\n').count() - crlf;
    if crlf > lf {
        (text.replace("\r\n", "\n"), enc, "CRLF")
    } else {
        (text, enc, "LF")
    }
}

/// LF text → bytes in `encoding` with `line_ending`. An unknown name writes UTF-8.
pub fn encode(text: &str, encoding: &str, line_ending: &str) -> Vec<u8> {
    let text = if line_ending == "CRLF" { text.replace("\r\n", "\n").replace('\n', "\r\n") } else { text.replace("\r\n", "\n") };
    match encoding {
        UTF8_BOM => [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
        UTF16_LE => [&[0xFF, 0xFE][..], &text.encode_utf16().flat_map(|u| u.to_le_bytes()).collect::<Vec<u8>>()].concat(),
        UTF16_BE => [&[0xFE, 0xFF][..], &text.encode_utf16().flat_map(|u| u.to_be_bytes()).collect::<Vec<u8>>()].concat(),
        WIN1252 => encoding_rs::WINDOWS_1252.encode(&text).0.into_owned(),
        WIN874 => encoding_rs::WINDOWS_874.encode(&text).0.into_owned(),
        _ => text.into_bytes(),
    }
}

/// Read a file for the editor. `rel` is the project-relative path the UI uses.
pub fn read(abs: &Path, rel: &str) -> Result<FileContent, EditorError> {
    let meta = std::fs::metadata(abs).map_err(|e| io_error(e, rel))?;
    if meta.is_dir() {
        return Err(EditorError::File("engine.isFolder".into()));
    }
    let size = meta.len();
    if size > MAX_READ_BYTES {
        return Err(EditorError::File("engine.fileTooBig".into()));
    }
    let bytes = std::fs::read(abs).map_err(|e| io_error(e, rel))?;
    // a file with NUL bytes in its start is binary: shown read-only as the plain text it decodes to would only be noise
    if bytes.iter().take(8000).any(|b| *b == 0) && !(bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF])) {
        return Err(EditorError::File("engine.binaryFile".into()));
    }
    let (text, encoding, line_ending) = decode(&bytes);
    Ok(FileContent {
        path: rel.to_string(),
        text,
        encoding: encoding.into(),
        line_ending: line_ending.into(),
        read_only: size >= BIG_FILE_BYTES,
        size,
    })
}

/// Write beside, then rename: a crash never leaves half a file.
pub fn write(abs: &Path, rel: &str, text: &str, encoding: &str, line_ending: &str) -> Result<(), EditorError> {
    let bytes = encode(text, encoding, line_ending);
    let tmp = abs.with_extension(format!("{}.hana-tmp", abs.extension().and_then(|e| e.to_str()).unwrap_or("")));
    std::fs::write(&tmp, &bytes).map_err(|e| io_error(e, rel))?;
    std::fs::rename(&tmp, abs).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        io_error(e, rel)
    })
}

pub fn io_error(e: std::io::Error, rel: &str) -> EditorError {
    match e.kind() {
        std::io::ErrorKind::NotFound => EditorError::NotFound(rel.to_string()),
        std::io::ErrorKind::PermissionDenied => EditorError::File("engine.noRight".into()),
        _ => EditorError::File("engine.fileFailed".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf8_lf_round_trip() {
        let (t, e, l) = decode("สวัสดี\nabc\n".as_bytes());
        assert_eq!((t.as_str(), e, l), ("สวัสดี\nabc\n", UTF8, "LF"));
        assert_eq!(encode(&t, e, l), "สวัสดี\nabc\n".as_bytes());
    }

    #[test]
    fn crlf_is_read_as_lf_and_written_back() {
        let raw = b"a\r\nb\r\nc";
        let (t, e, l) = decode(raw);
        assert_eq!((t.as_str(), l), ("a\nb\nc", "CRLF"));
        assert_eq!(encode(&t, e, l), raw);
    }

    #[test]
    fn bom_and_utf16_survive() {
        let raw = [&[0xEF, 0xBB, 0xBF][..], b"hi\n"].concat();
        let (t, e, l) = decode(&raw);
        assert_eq!((t.as_str(), e), ("hi\n", UTF8_BOM));
        assert_eq!(encode(&t, e, l), raw);
        let raw16 = encode("héllo\r\nx", UTF16_LE, "CRLF");
        let (t, e, l) = decode(&raw16);
        assert_eq!((t.as_str(), e, l), ("héllo\nx", UTF16_LE, "CRLF"));
        assert_eq!(encode(&t, e, l), raw16);
        let raw_be = encode("ก\n", UTF16_BE, "LF");
        assert_eq!(decode(&raw_be).0, "ก\n");
    }

    #[test]
    fn old_thai_and_western_files_are_told_apart() {
        let thai = encoding_rs::WINDOWS_874.encode("สวัสดีครับ").0.into_owned();
        let (t, e, _) = decode(&thai);
        assert_eq!((t.as_str(), e), ("สวัสดีครับ", WIN874));
        assert_eq!(encode(&t, e, "LF"), thai);
        let west = encoding_rs::WINDOWS_1252.encode("café ñandú").0.into_owned();
        let (t, e, _) = decode(&west);
        assert_eq!((t.as_str(), e), ("café ñandú", WIN1252));
    }

    #[test]
    fn read_flags_big_and_binary_files() {
        let d = std::env::temp_dir().join(format!("hana-editor-textio-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let big = d.join("big.log");
        std::fs::write(&big, vec![b'a'; BIG_FILE_BYTES as usize]).unwrap();
        assert!(read(&big, "big.log").unwrap().read_only);
        let small = d.join("a.txt");
        write(&small, "a.txt", "x\ny", UTF8, "CRLF").unwrap();
        let c = read(&small, "a.txt").unwrap();
        assert_eq!((c.text.as_str(), c.line_ending.as_str(), c.read_only), ("x\ny", "CRLF", false));
        std::fs::write(d.join("b.bin"), [1u8, 0, 2, 0]).unwrap();
        assert_eq!(read(&d.join("b.bin"), "b.bin"), Err(EditorError::File("engine.binaryFile".into())));
        assert_eq!(read(&d.join("none"), "none"), Err(EditorError::NotFound("none".into())));
        let _ = std::fs::remove_dir_all(&d);
    }
}
