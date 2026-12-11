//! Per-command marks in the in-app terminal (shell integration, OSC 133).
//!
//! The shells Hana starts with a full start or a chosen rcfile print invisible marks around each command (the scripts
//! below): `ESC ] 133 ; X BEL` with X = `A` (prompt starts), `E;<command>` (the command line, `\\` and `\xHH` escaped),
//! `C` (its output starts), `D;<exit>` (it ended), `P;Cwd=<folder>`. The engine takes them out of the stream before the
//! screen sees it and keeps the last finished command (text, exit code, folder, the end of its output) per tab.
//! Command Prompt and the "no start-up files" level get no marks: then only the end of the screen output is kept.

use std::time::{SystemTime, UNIX_EPOCH};

/// Raw bytes kept for one command's output and for the plain tail (the cleaned text is cut to `TEXT_MAX`).
const RAW_MAX: usize = 64 * 1024;
/// The output text handed on: its last 16 KB.
pub const TEXT_MAX: usize = 16 * 1024;
/// An unfinished mark longer than this is not a mark: it goes to the screen as it is.
const MARK_MAX: usize = 8 * 1024;
const PREFIX: &[u8] = b"\x1b]133;";

#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    Prompt,
    CommandLine(String),
    Output,
    End(Option<i32>),
    Cwd(String),
}

/// One piece of the stream: bytes for the screen, or a mark taken out of it.
#[derive(Debug, Clone, PartialEq)]
pub enum Piece {
    Bytes(Vec<u8>),
    Mark(Mark),
}

/// `\\` → `\`, `\xHH` → that byte (how the scripts escape `;`, new lines and control characters).
fn unescape(s: &[u8]) -> String {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'\\' && i + 1 < s.len() {
            if s[i + 1] == b'\\' {
                out.push(b'\\');
                i += 2;
                continue;
            }
            if s[i + 1] == b'x' && i + 3 < s.len() {
                if let Ok(b) = u8::from_str_radix(std::str::from_utf8(&s[i + 2..i + 4]).unwrap_or("zz"), 16) {
                    out.push(b);
                    i += 4;
                    continue;
                }
            }
        }
        out.push(s[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_mark(body: &[u8]) -> Option<Mark> {
    let (kind, rest) = match body.iter().position(|&b| b == b';') {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    match kind {
        b"A" => Some(Mark::Prompt),
        b"B" => None,
        b"C" => Some(Mark::Output),
        b"D" => Some(Mark::End(
            rest.and_then(|r| std::str::from_utf8(r).ok()).and_then(|r| r.split(';').next()).and_then(|r| r.trim().parse().ok()),
        )),
        b"E" => Some(Mark::CommandLine(unescape(rest.unwrap_or_default()))),
        b"P" => {
            let r = unescape(rest.unwrap_or_default());
            r.strip_prefix("Cwd=").map(|c| Mark::Cwd(c.to_string()))
        }
        _ => None,
    }
}

/// Takes OSC 133 marks out of a byte stream that may cut a mark between two reads.
#[derive(Default)]
pub struct MarkParser {
    pending: Vec<u8>,
}

impl MarkParser {
    pub fn feed(&mut self, input: &[u8]) -> Vec<Piece> {
        let mut data = std::mem::take(&mut self.pending);
        data.extend_from_slice(input);
        let mut out: Vec<Piece> = vec![];
        let mut plain: Vec<u8> = vec![];
        let mut i = 0;
        while i < data.len() {
            if data[i] != 0x1b {
                plain.push(data[i]);
                i += 1;
                continue;
            }
            let rest = &data[i..];
            let n = rest.len().min(PREFIX.len());
            if rest[..n] != PREFIX[..n] {
                plain.push(data[i]);
                i += 1;
                continue;
            }
            if n < PREFIX.len() {
                // the read ended inside the start of what may be a mark
                self.pending = rest.to_vec();
                break;
            }
            let body_start = i + PREFIX.len();
            let mut end = None;
            let mut j = body_start;
            while j < data.len() {
                if data[j] == 0x07 {
                    end = Some((j, j + 1));
                    break;
                }
                if data[j] == 0x1b && j + 1 < data.len() && data[j + 1] == b'\\' {
                    end = Some((j, j + 2));
                    break;
                }
                j += 1;
            }
            match end {
                Some((body_end, next)) => {
                    if !plain.is_empty() {
                        out.push(Piece::Bytes(std::mem::take(&mut plain)));
                    }
                    if let Some(m) = parse_mark(&data[body_start..body_end]) {
                        out.push(Piece::Mark(m));
                    }
                    i = next;
                }
                None if rest.len() <= MARK_MAX => {
                    self.pending = rest.to_vec();
                    break;
                }
                None => {
                    // not a mark after all: show it as it came
                    plain.extend_from_slice(rest);
                    break;
                }
            }
        }
        if !plain.is_empty() {
            out.push(Piece::Bytes(plain));
        }
        out
    }
}

fn push_capped(buf: &mut Vec<u8>, bytes: &[u8]) {
    buf.extend_from_slice(bytes);
    let over = buf.len().saturating_sub(RAW_MAX);
    if over > 0 {
        buf.drain(..over);
    }
}

/// Screen bytes → plain text: colour and cursor codes out, `\r\n` → `\n`, a line redrawn with `\r` (a progress bar)
/// keeps only its last state, the last `TEXT_MAX` bytes kept (cut on a character boundary).
pub fn clean_text(raw: &[u8]) -> String {
    let s = String::from_utf8_lossy(raw);
    let mut out = String::with_capacity(s.len());
    let mut line = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\x1b' => match chars.peek() {
                Some('[') => {
                    chars.next();
                    // CSI: parameters, then one final byte in @..~
                    for x in chars.by_ref() {
                        if ('@'..='~').contains(&x) {
                            break;
                        }
                    }
                }
                Some(']') | Some('P') | Some('_') | Some('^') => {
                    chars.next();
                    // OSC / DCS / APC / PM: up to BEL or ESC \
                    while let Some(x) = chars.next() {
                        if x == '\x07' {
                            break;
                        }
                        if x == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            },
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    continue;
                }
                line.clear();
            }
            '\n' => {
                out.push_str(line.trim_end());
                out.push('\n');
                line.clear();
            }
            '\x08' => {
                line.pop();
            }
            c if c == '\t' || !c.is_control() => line.push(c),
            _ => {}
        }
    }
    out.push_str(line.trim_end());
    let text = out.trim_matches('\n').to_string();
    if text.len() <= TEXT_MAX {
        return text;
    }
    let mut cut = text.len() - TEXT_MAX;
    while !text.is_char_boundary(cut) {
        cut += 1;
    }
    // start on a whole line when one begins soon
    let start = text[cut..].find('\n').filter(|n| *n < 200).map(|n| cut + n + 1).unwrap_or(cut);
    text[start..].to_string()
}

/// The last command that ended, as the engine keeps it.
#[derive(Debug, Clone, PartialEq)]
pub struct Finished {
    pub command: Option<String>,
    pub exit_code: Option<i32>,
    pub cwd: Option<String>,
    pub output: Vec<u8>,
    pub at_ms: u64,
}

/// What changed for the UI after a read.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Started,
    Ended(Option<i32>),
}

struct Running {
    command: Option<String>,
    out: Vec<u8>,
}

/// One tab's commands: the parser plus the command that runs now and the last that ended.
#[derive(Default)]
pub struct Tracker {
    parser: MarkParser,
    /// The shell printed at least one mark: per-command data is real.
    pub marked: bool,
    running: Option<Running>,
    command_line: Option<String>,
    pub cwd: Option<String>,
    pub last: Option<Finished>,
    /// The end of everything printed (for shells without marks).
    pub tail: Vec<u8>,
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

impl Tracker {
    /// Feeds what the shell printed. Returns the bytes for the screen (marks taken out) and what changed.
    pub fn feed(&mut self, input: &[u8]) -> (Vec<u8>, Vec<Change>) {
        let mut screen = Vec::with_capacity(input.len());
        let mut changes = vec![];
        for p in self.parser.feed(input) {
            match p {
                Piece::Bytes(b) => {
                    push_capped(&mut self.tail, &b);
                    if let Some(r) = self.running.as_mut() {
                        push_capped(&mut r.out, &b);
                    }
                    screen.extend_from_slice(&b);
                }
                Piece::Mark(m) => {
                    self.marked = true;
                    match m {
                        Mark::Prompt => {}
                        Mark::CommandLine(c) => self.command_line = Some(c.trim().to_string()).filter(|c| !c.is_empty()),
                        Mark::Output => {
                            self.running = Some(Running { command: self.command_line.take(), out: vec![] });
                            changes.push(Change::Started);
                        }
                        Mark::End(code) => {
                            if let Some(r) = self.running.take() {
                                self.last = Some(Finished {
                                    command: r.command,
                                    exit_code: code,
                                    cwd: self.cwd.clone(),
                                    output: r.out,
                                    at_ms: now_ms(),
                                });
                                changes.push(Change::Ended(code));
                            }
                        }
                        Mark::Cwd(c) => self.cwd = Some(c),
                    }
                }
            }
        }
        (screen, changes)
    }

    /// A command is running now (marks only).
    pub fn running(&self) -> bool {
        self.running.is_some()
    }
}

// ── the scripts the shells run ──

/// bash (Git Bash on Windows, bash on Mac/Linux). Sourced as `--rcfile`: it first runs what the shell would have run
/// (a login start, or the user's chosen file in `HANA_RCFILE`), then adds the marks. The user's own files are never edited.
pub const BASH: &str = r#"# Hana Harness terminal marks (made by the app; changes here are overwritten)
if [ -n "$HANA_RCFILE" ]; then
  [ -r "$HANA_RCFILE" ] && . "$HANA_RCFILE"
else
  [ -r /etc/profile ] && . /etc/profile
  if [ -r "$HOME/.bash_profile" ]; then . "$HOME/.bash_profile"
  elif [ -r "$HOME/.bash_login" ]; then . "$HOME/.bash_login"
  elif [ -r "$HOME/.profile" ]; then . "$HOME/.profile"
  fi
fi
unset HANA_RCFILE
if [ -z "$__hana_marks" ] && [ -z "$(trap -p DEBUG)" ]; then
  __hana_marks=1
  # 1 = waiting at the prompt, 2 = the prompt commands are running, 0 = a command runs
  __hana_state=1
  __hana_esc() { __hana_s="$1"; __hana_s="${__hana_s//\\/\\\\}"; __hana_s="${__hana_s//;/\\x3b}"; __hana_s="${__hana_s//$'\n'/\\x0a}"; __hana_s="${__hana_s//$'\r'/}"; __hana_s="${__hana_s//$'\a'/}"; __hana_s="${__hana_s//$'\e'/}"; }
  __hana_num() { __hana_n="${1#"${1%%[0-9]*}"}"; __hana_n="${__hana_n%% *}"; }
  __hana_h="$(HISTTIMEFORMAT= builtin history 1)"; __hana_num "$__hana_h"; __hana_hist="$__hana_n"
  __hana_preexec() {
    [ "$__hana_state" = 1 ] || return
    [ -n "$COMP_LINE" ] && return
    case "$BASH_COMMAND" in __hana_precmd*|__hana_ready*) return ;; esac
    __hana_state=0
    local c="$BASH_COMMAND"
    __hana_h="$(HISTTIMEFORMAT= builtin history 1)"
    __hana_num "$__hana_h"
    if [ -n "$__hana_n" ] && [ "$__hana_n" != "$__hana_hist" ]; then __hana_hist="$__hana_n"; c="${__hana_h#*[0-9]  }"; fi
    __hana_esc "$c"
    printf '\e]133;E;%s\a\e]133;C\a' "$__hana_s"
  }
  __hana_precmd() {
    local ec=$?
    if [ "$__hana_state" = 0 ]; then printf '\e]133;D;%s\a' "$ec"; fi
    __hana_state=2
    __hana_esc "$PWD"
    printf '\e]133;P;Cwd=%s\a\e]133;A\a' "$__hana_s"
    return $ec
  }
  __hana_ready() { __hana_state=1; }
  PROMPT_COMMAND="__hana_precmd${PROMPT_COMMAND:+;$PROMPT_COMMAND};__hana_ready"
  trap '__hana_preexec' DEBUG
fi
"#;

/// zsh: `ZDOTDIR` points at Hana's folder; each start-up file runs the user's own one from their real folder, and
/// `.zshrc` adds the marks. `.zlogin` (the last one) hands `ZDOTDIR` back.
pub const ZSH_ENV: &str = r#"# Hana Harness terminal marks
__hana_zdot="${HANA_USER_ZDOTDIR:-$HOME}"
[ -r "$__hana_zdot/.zshenv" ] && ZDOTDIR="$__hana_zdot" . "$__hana_zdot/.zshenv"
"#;
pub const ZSH_PROFILE: &str = r#"[ -r "$__hana_zdot/.zprofile" ] && . "$__hana_zdot/.zprofile"
"#;
pub const ZSH_RC: &str = r#"[ -r "$__hana_zdot/.zshrc" ] && . "$__hana_zdot/.zshrc"
if [ -z "$__hana_marks" ]; then
  __hana_marks=1
  __hana_ran=0
  __hana_esc() { __hana_s="$1"; __hana_s="${__hana_s//\\/\\\\}"; __hana_s="${__hana_s//;/\\x3b}"; __hana_s="${__hana_s//$'\n'/\\x0a}"; __hana_s="${__hana_s//$'\r'/}"; __hana_s="${__hana_s//$'\a'/}"; __hana_s="${__hana_s//$'\e'/}"; }
  __hana_preexec() { __hana_ran=1; __hana_esc "$1"; printf '\e]133;E;%s\a\e]133;C\a' "$__hana_s"; }
  __hana_precmd() {
    local ec=$?
    if [ "$__hana_ran" = 1 ]; then printf '\e]133;D;%s\a' "$ec"; fi
    __hana_ran=0
    __hana_esc "$PWD"
    printf '\e]133;P;Cwd=%s\a\e]133;A\a' "$__hana_s"
  }
  autoload -Uz add-zsh-hook 2>/dev/null && { add-zsh-hook preexec __hana_preexec; add-zsh-hook precmd __hana_precmd; }
fi
"#;
pub const ZSH_LOGIN: &str = r#"[ -r "$__hana_zdot/.zlogin" ] && . "$__hana_zdot/.zlogin"
ZDOTDIR="$__hana_zdot"
"#;

/// Windows PowerShell 5.1 and PowerShell 7: wraps the prompt function after the profile ran. `[char]27`, not `` `e ``
/// (5.1 has no `` `e ``). The exit code: 0 when `$?` is true, else `$LASTEXITCODE` when a program set one, else 1.
pub const POWERSHELL: &str = r#"# Hana Harness terminal marks (made by the app; changes here are overwritten)
if (-not $global:__HanaMarks) {
  $global:__HanaMarks = $true
  $global:__HanaPrompt = $function:prompt
  $global:__HanaLastId = $(Get-History -Count 1).Id
  function global:__HanaEsc([string]$s) { ($s -replace '\\','\\' -replace ';','\x3b' -replace "`n",'\x0a' -replace "`r",'' -replace [char]7,'' -replace [char]27,'') }
  function global:prompt {
    $ok = $?
    $code = $global:LASTEXITCODE
    $e = [char]27; $b = [char]7
    $out = ''
    $h = Get-History -Count 1
    if ($h -and $h.Id -ne $global:__HanaLastId) {
      $global:__HanaLastId = $h.Id
      $ec = if ($ok) { 0 } elseif ($code) { $code } else { 1 }
      $out += "$e]133;E;$(__HanaEsc $h.CommandLine)$b$e]133;C$b$e]133;D;$ec$b"
    }
    $out += "$e]133;P;Cwd=$(__HanaEsc $PWD.ProviderPath)$b$e]133;A$b"
    $p = if ($global:__HanaPrompt) { & $global:__HanaPrompt } else { "PS $($PWD.ProviderPath)> " }
    $global:LASTEXITCODE = $code
    "$out$p"
  }
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn all(p: &mut MarkParser, chunks: &[&[u8]]) -> (Vec<u8>, Vec<Mark>) {
        let mut bytes = vec![];
        let mut marks = vec![];
        for c in chunks {
            for piece in p.feed(c) {
                match piece {
                    Piece::Bytes(b) => bytes.extend(b),
                    Piece::Mark(m) => marks.push(m),
                }
            }
        }
        (bytes, marks)
    }

    #[test]
    fn marks_are_taken_out_and_the_rest_goes_to_the_screen() {
        let mut p = MarkParser::default();
        let (b, m) = all(&mut p, &[b"hi\x1b]133;A\x07$ \x1b]133;E;ls -la\x07\x1b]133;C\x07out\r\n\x1b]133;D;2\x07"]);
        assert_eq!(b, b"hi$ out\r\n");
        assert_eq!(m, vec![Mark::Prompt, Mark::CommandLine("ls -la".into()), Mark::Output, Mark::End(Some(2))]);
    }

    #[test]
    fn a_mark_split_across_reads_is_put_back_together() {
        let whole: &[u8] = b"ab\x1b]133;E;git st\\x3batus\x07\x1b]133;C\x07x\x1b]133;D;1\x1b\\cd";
        // every split point gives the same result
        for at in 0..whole.len() {
            let mut p = MarkParser::default();
            let (b, m) = all(&mut p, &[&whole[..at], &whole[at..]]);
            assert_eq!(b, b"abxcd", "split at {at}");
            assert_eq!(m, vec![Mark::CommandLine("git st;atus".into()), Mark::Output, Mark::End(Some(1))], "split at {at}");
        }
    }

    #[test]
    fn colour_codes_and_other_osc_pass_through_untouched() {
        let mut p = MarkParser::default();
        let (b, m) = all(&mut p, &[b"\x1b[32m\x1b]133;A\x07\x1b[0m\x1b]0;title\x07\x1b]1", b"33;D;0\x07\x1b[1m"]);
        assert_eq!(b, b"\x1b[32m\x1b[0m\x1b]0;title\x07\x1b[1m");
        assert_eq!(m, vec![Mark::Prompt, Mark::End(Some(0))]);
        // an ESC at the very end that is not a mark comes out with the next read
        let (b, _) = all(&mut p, &[b"x\x1b", b"[0m"]);
        assert_eq!(b, b"x\x1b[0m");
    }

    #[test]
    fn a_runaway_mark_is_given_back_to_the_screen() {
        let mut p = MarkParser::default();
        let mut big = b"\x1b]133;E;".to_vec();
        big.extend(vec![b'a'; MARK_MAX + 10]);
        let (b, m) = all(&mut p, &[&big]);
        assert_eq!(b.len(), big.len());
        assert!(m.is_empty());
    }

    #[test]
    fn the_tracker_keeps_the_last_command_with_its_output_and_code() {
        let mut t = Tracker::default();
        let (screen, ch) = t.feed(b"\x1b]133;P;Cwd=/c/work\x07\x1b]133;A\x07$ false\r\n\x1b]133;E;false\x07\x1b]133;C\x07\x1b[31merror: boom\x1b[0m\r\n\x1b]133;D;1\x07");
        assert!(!String::from_utf8_lossy(&screen).contains("133"));
        assert_eq!(ch, vec![Change::Started, Change::Ended(Some(1))]);
        let l = t.last.clone().unwrap();
        assert_eq!(l.command.as_deref(), Some("false"));
        assert_eq!(l.exit_code, Some(1));
        assert_eq!(l.cwd.as_deref(), Some("/c/work"));
        assert_eq!(clean_text(&l.output), "error: boom");
        assert!(t.marked && !t.running());
        // the next command starts: running again, the last one is still kept until it ends
        let (_, ch) = t.feed(b"\x1b]133;E;true\x07\x1b]133;C\x07");
        assert_eq!(ch, vec![Change::Started]);
        assert!(t.running());
        let (_, ch) = t.feed(b"\x1b]133;D;0\x07");
        assert_eq!(ch, vec![Change::Ended(Some(0))]);
        assert_eq!(t.last.unwrap().exit_code, Some(0));
    }

    #[test]
    fn an_end_without_a_start_is_ignored() {
        let mut t = Tracker::default();
        let (_, ch) = t.feed(b"\x1b]133;D;0\x07");
        assert!(ch.is_empty() && t.last.is_none());
    }

    #[test]
    fn clean_text_drops_codes_and_keeps_the_end() {
        assert_eq!(clean_text(b"\x1b[1;31mred\x1b[0m\r\nnext\r\n"), "red\nnext");
        assert_eq!(clean_text(b"10%\r50%\r100%\r\ndone"), "100%\ndone");
        assert_eq!(clean_text(b"\x1b]0;t\x07ok"), "ok");
        assert_eq!(clean_text("ไทย ผิดพลาด\n".as_bytes()), "ไทย ผิดพลาด");
        let mut big = String::new();
        for i in 0..5000 {
            big.push_str(&format!("line {i} ก\n"));
        }
        let c = clean_text(big.as_bytes());
        assert!(c.len() <= TEXT_MAX);
        assert!(c.ends_with("line 4999 ก"));
        assert!(c.starts_with("line "));
    }
}
