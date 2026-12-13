//! L8 first run: the theme list and the VS Code import. The import only READS the VS Code user folder (settings.json,
//! keybindings.json, globalStorage/storage.json for recent folders, the extensions folder for a count); it never writes there.
//! What it finds goes back to the UI, which shows it as choices and saves what the person ticks.
use crate::contract::{ImportResult, KeyBinding, ThemeInfo};
use serde_json::Value;
use std::path::{Path, PathBuf};

/// The 15 editor themes (12 dark, 3 light), in the order of the proposal's picture 8. The colours live in the UI
/// (`ui/src/lib/themes/list.ts`, a vitest checks both lists have the same ids).
pub const THEMES: &[(&str, &str, bool)] = &[
    ("hana-dark", "Hana Dark", true),
    ("one-dark", "One Dark", true),
    ("dracula", "Dracula", true),
    ("tokyo-night", "Tokyo Night", true),
    ("catppuccin-mocha", "Catppuccin Mocha", true),
    ("darcula", "IntelliJ Darcula", true),
    ("github-dark", "GitHub Dark", true),
    ("nord", "Nord", true),
    ("gruvbox-dark", "Gruvbox Dark", true),
    ("rose-pine", "Rosé Pine", true),
    ("monokai", "Monokai", true),
    ("solarized-dark", "Solarized Dark", true),
    ("github-light", "GitHub Light", false),
    ("solarized-light", "Solarized Light", false),
    ("hana-light", "Hana Light", false),
];

pub fn list_themes() -> Vec<ThemeInfo> {
    THEMES.iter().map(|(id, name, dark)| ThemeInfo { id: (*id).into(), name: (*name).into(), dark: *dark }).collect()
}

/// VS Code command id → Hana Editor command id (the ids of `ui/src/lib/keymap/commands.ts`; a vitest checks every target exists).
pub const VSCODE_COMMANDS: &[(&str, &str)] = &[
    ("workbench.action.quickOpen", "file.quickOpen"),
    ("workbench.action.showCommands", "palette.commands"),
    ("workbench.action.findInFiles", "search.inFiles"),
    ("editor.action.startFindReplace", "replace.inFile"),
    ("workbench.action.replaceInFiles", "replace.inFiles"),
    ("workbench.action.files.save", "file.save"),
    ("workbench.action.files.saveAll", "file.saveAll"),
    ("workbench.action.closeActiveEditor", "tab.close"),
    ("workbench.action.toggleSidebarVisibility", "view.sidebar"),
    ("workbench.action.togglePanel", "view.bottomPanel"),
    ("workbench.action.terminal.toggleTerminal", "view.terminal"),
    ("workbench.action.openSettings", "app.settings"),
    ("editor.action.formatDocument", "editor.format"),
    ("editor.action.rename", "editor.rename"),
    ("editor.action.goToReferences", "editor.findUsages"),
    ("editor.action.revealDefinition", "editor.goToDefinition"),
    ("editor.action.goToImplementation", "editor.goToImplementation"),
    ("editor.action.commentLine", "editor.commentLine"),
    ("editor.action.copyLinesDownAction", "editor.duplicateLine"),
    ("editor.action.deleteLines", "editor.deleteLine"),
    ("editor.action.moveLinesUpAction", "editor.moveLineUp"),
    ("editor.action.moveLinesDownAction", "editor.moveLineDown"),
    ("actions.find", "editor.find"),
    ("workbench.action.gotoLine", "editor.goToLine"),
    ("editor.action.addSelectionToNextFindMatch", "editor.selectNext"),
    ("workbench.action.debug.start", "debug.start"),
    ("workbench.action.debug.run", "run.start"),
    ("workbench.action.debug.stop", "run.stop"),
    ("workbench.action.debug.continue", "debug.continue"),
    ("workbench.action.debug.stepOver", "debug.stepOver"),
    ("workbench.action.debug.stepInto", "debug.stepInto"),
    ("workbench.action.debug.stepOut", "debug.stepOut"),
    ("workbench.action.debug.restart", "debug.restart"),
    ("workbench.action.debug.pause", "debug.pause"),
    ("editor.debug.action.toggleBreakpoint", "debug.toggleBreakpoint"),
];

/// Where VS Code keeps the user's settings (`HANA_VSCODE_USER_DIR` wins: tests and a portable VS Code).
pub fn vscode_user_dir() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("HANA_VSCODE_USER_DIR") {
        return Some(PathBuf::from(d));
    }
    let home = || std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok().map(PathBuf::from);
    if cfg!(windows) {
        std::env::var("APPDATA").ok().map(|a| PathBuf::from(a).join("Code").join("User"))
    } else if cfg!(target_os = "macos") {
        home().map(|h| h.join("Library/Application Support/Code/User"))
    } else {
        home().map(|h| h.join(".config/Code/User"))
    }
}

/// VS Code files are JSON with comments and trailing commas: take both out (strings are left alone).
pub fn strip_jsonc(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let (mut i, mut in_str) = (0, false);
    while i < chars.len() {
        let c = chars[i];
        if in_str {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                out.push(chars[i + 1]);
                i += 1;
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
            out.push(c);
        } else if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        } else if c == '/' && chars.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        } else {
            out.push(c);
        }
        i += 1;
    }
    // trailing commas before ] or }
    let b: Vec<char> = out.chars().collect();
    let mut res = String::with_capacity(b.len());
    let (mut in_s, mut k) = (false, 0);
    while k < b.len() {
        let c = b[k];
        if in_s {
            res.push(c);
            if c == '\\' && k + 1 < b.len() {
                res.push(b[k + 1]);
                k += 1;
            } else if c == '"' {
                in_s = false;
            }
        } else if c == '"' {
            in_s = true;
            res.push(c);
        } else if c == ',' {
            let next = b[k + 1..].iter().find(|x| !x.is_whitespace());
            if !matches!(next, Some(']') | Some('}')) {
                res.push(c);
            }
        } else {
            res.push(c);
        }
        k += 1;
    }
    res
}

fn read_json(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&strip_jsonc(text.trim_start_matches('\u{feff}'))).ok()
}

/// The Hana Editor theme closest to a VS Code theme name.
pub fn map_theme(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    let has = |s: &str| n.contains(s);
    Some(if has("one dark") {
        "one-dark"
    } else if has("dracula") {
        "dracula"
    } else if has("tokyo night") {
        "tokyo-night"
    } else if has("catppuccin") {
        "catppuccin-mocha"
    } else if has("darcula") || has("intellij") {
        "darcula"
    } else if has("github") && has("light") {
        "github-light"
    } else if has("github") {
        "github-dark"
    } else if has("nord") {
        "nord"
    } else if has("gruvbox") {
        "gruvbox-dark"
    } else if has("rosé pine") || has("rose pine") {
        "rose-pine"
    } else if has("monokai") {
        "monokai"
    } else if has("solarized") && has("light") {
        "solarized-light"
    } else if has("solarized") {
        "solarized-dark"
    } else if has("light") {
        "hana-light"
    } else if has("dark") {
        "hana-dark"
    } else {
        return None;
    })
}

/// "ctrl+shift+p" → "Mod+Shift+P". A chord ("ctrl+k ctrl+c") is not supported: None. `Ctrl` is `Mod` (Ctrl on Windows, ⌘ on a Mac).
pub fn map_key(vscode: &str) -> Option<String> {
    let s = vscode.trim();
    if s.is_empty() || s.contains(' ') {
        return None;
    }
    let mut parts: Vec<&str> = s.split('+').collect();
    let mut key = parts.pop()?.to_string();
    if key.is_empty() {
        key = "+".into(); // "ctrl++"
        parts.pop();
    }
    let (mut m, mut alt, mut shift) = (false, false, false);
    for p in parts {
        match p.to_lowercase().as_str() {
            "ctrl" | "cmd" | "meta" | "win" => m = true,
            "alt" | "option" => alt = true,
            "shift" => shift = true,
            _ => return None,
        }
    }
    let key = match key.to_lowercase().as_str() {
        k if k.len() == 1 => k.to_uppercase(),
        "up" => "ArrowUp".into(),
        "down" => "ArrowDown".into(),
        "left" => "ArrowLeft".into(),
        "right" => "ArrowRight".into(),
        "escape" | "esc" => "Escape".into(),
        "enter" => "Enter".into(),
        "tab" => "Tab".into(),
        "backspace" => "Backspace".into(),
        "delete" => "Delete".into(),
        "space" => "Space".into(),
        k if k.starts_with('f') && k[1..].parse::<u8>().is_ok() => k.to_uppercase(),
        _ => return None,
    };
    let key = if key == "Space" { " ".to_string() } else { key };
    let mut out = String::new();
    if m {
        out.push_str("Mod+");
    }
    if alt {
        out.push_str("Alt+");
    }
    if shift {
        out.push_str("Shift+");
    }
    out.push_str(&key);
    Some(out)
}

/// "file:///c%3A/work/orders" → "c:/work/orders".
pub fn uri_to_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&rest[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let s = String::from_utf8(out).ok()?;
    // "/c:/work" on Windows → "c:/work"
    let b = s.as_bytes();
    Some(if b.len() > 2 && b[0] == b'/' && b[2] == b':' { s[1..].to_string() } else { s })
}

fn recent_folders(dir: &Path) -> Vec<String> {
    let Some(v) = read_json(&dir.join("globalStorage").join("storage.json")) else { return vec![] };
    let mut uris: Vec<String> = vec![];
    if let Some(a) = v.pointer("/backupWorkspaces/folders").and_then(Value::as_array) {
        uris.extend(a.iter().filter_map(|f| f.get("folderUri").and_then(Value::as_str).map(String::from)));
    }
    if let Some(a) = v.pointer("/openedPathsList/entries").and_then(Value::as_array) {
        uris.extend(a.iter().filter_map(|f| f.get("folderUri").and_then(Value::as_str).map(String::from)));
    }
    if let Some(o) = v.pointer("/profileAssociations/workspaces").and_then(Value::as_object) {
        uris.extend(o.keys().cloned());
    }
    let mut out: Vec<String> = vec![];
    for u in uris {
        if let Some(p) = uri_to_path(&u) {
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

fn extension_count(dir: &Path) -> u32 {
    let ext = std::env::var("HANA_VSCODE_EXT_DIR").map(PathBuf::from).ok().or_else(|| {
        let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).ok()?;
        let _ = dir;
        Some(PathBuf::from(home).join(".vscode").join("extensions"))
    });
    ext.and_then(|d| std::fs::read_dir(d).ok()).map(|r| r.filter_map(Result::ok).filter(|e| e.path().is_dir()).count() as u32).unwrap_or(0)
}

/// Read a VS Code user folder. `what` is "vscode" (the only source today; the argument keeps the contract open for more).
pub fn import_from(dir: &Path) -> ImportResult {
    let settings = read_json(&dir.join("settings.json"));
    let keybindings = read_json(&dir.join("keybindings.json"));
    let found = settings.is_some() || keybindings.is_some() || dir.join("globalStorage").join("storage.json").exists();
    if !found {
        return ImportResult {
            found: false,
            keymap: None,
            font_size: None,
            font_family: None,
            tab_size: None,
            theme_name: None,
            editor_theme: None,
            recent: vec![],
            keys: vec![],
            keys_skipped: 0,
            extensions: 0,
        };
    }
    let s = settings.unwrap_or(Value::Null);
    let num = |k: &str| s.get(k).and_then(Value::as_u64).map(|n| n as u32);
    let theme_name = s.get("workbench.colorTheme").and_then(Value::as_str).map(String::from);
    let mut keys = vec![];
    let mut skipped = 0;
    for b in keybindings.as_ref().and_then(Value::as_array).into_iter().flatten() {
        let (Some(key), Some(cmd)) = (b.get("key").and_then(Value::as_str), b.get("command").and_then(Value::as_str)) else { continue };
        if cmd.starts_with('-') {
            continue; // "remove this default key": the preset already differs
        }
        match (VSCODE_COMMANDS.iter().find(|(v, _)| *v == cmd), map_key(key)) {
            (Some((_, ours)), Some(k)) => keys.push(KeyBinding { command: (*ours).into(), key: k }),
            _ => skipped += 1,
        }
    }
    ImportResult {
        found: true,
        keymap: Some("vscode".into()),
        font_size: num("editor.fontSize"),
        font_family: s
            .get("editor.fontFamily")
            .and_then(Value::as_str)
            .and_then(|f| f.split(',').next())
            .map(|f| f.trim().trim_matches(['\'', '"']).to_string())
            .filter(|f| !f.is_empty()),
        tab_size: num("editor.tabSize"),
        editor_theme: theme_name.as_deref().and_then(map_theme).map(String::from),
        theme_name,
        recent: recent_folders(dir),
        keys,
        keys_skipped: skipped,
        extensions: extension_count(dir),
    }
}

pub fn import_vscode(what: &str) -> ImportResult {
    let _ = what;
    match vscode_user_dir() {
        Some(d) => import_from(&d),
        None => import_from(Path::new("")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsonc_comments_and_trailing_commas_go() {
        let v: Value =
            serde_json::from_str(&strip_jsonc("{\n // a\n \"a\": \"x // not a comment\", /* b */\n \"b\": [1, 2,],\n}")).unwrap();
        assert_eq!(v["a"], "x // not a comment");
        assert_eq!(v["b"][1], 2);
    }

    #[test]
    fn themes_are_twelve_dark_three_light_and_unique() {
        let t = list_themes();
        assert_eq!(t.len(), 15);
        assert_eq!(t.iter().filter(|x| x.dark).count(), 12);
        let mut ids: Vec<_> = t.iter().map(|x| x.id.clone()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 15);
        assert_eq!(t[0].id, "hana-dark");
    }

    #[test]
    fn theme_names_map() {
        assert_eq!(map_theme("One Dark Pro"), Some("one-dark"));
        assert_eq!(map_theme("GitHub Light Default"), Some("github-light"));
        assert_eq!(map_theme("Default Dark Modern"), Some("hana-dark"));
        assert_eq!(map_theme("Rosé Pine Moon"), Some("rose-pine"));
        assert_eq!(map_theme("Weird"), None);
        for (_, id) in THEMES.iter().map(|(i, _, _)| ((), *i)) {
            assert!(list_themes().iter().any(|t| t.id == id));
        }
    }

    #[test]
    fn keys_map() {
        assert_eq!(map_key("ctrl+shift+p").as_deref(), Some("Mod+Shift+P"));
        assert_eq!(map_key("alt+up").as_deref(), Some("Alt+ArrowUp"));
        assert_eq!(map_key("ctrl+k ctrl+c"), None);
        assert_eq!(map_key("f12").as_deref(), Some("F12"));
        assert_eq!(map_key("ctrl+`").as_deref(), Some("Mod+`"));
        assert_eq!(map_key("ctrl+oops"), None);
    }

    #[test]
    fn uris_become_paths() {
        assert_eq!(uri_to_path("file:///c%3A/work/order%20service").as_deref(), Some("c:/work/order service"));
        assert_eq!(uri_to_path("file:///home/a/b").as_deref(), Some("/home/a/b"));
        assert_eq!(uri_to_path("vscode-remote://x"), None);
    }

    fn user_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("hana-editor-fr-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("globalStorage")).unwrap();
        d
    }

    #[test]
    fn nothing_found_is_not_an_error() {
        let d = std::env::temp_dir().join("hana-editor-fr-none-does-not-exist");
        let r = import_from(&d);
        assert!(!r.found && r.keys.is_empty() && r.recent.is_empty());
    }

    #[test]
    fn imports_settings_keys_and_recent() {
        let d = user_dir("a");
        std::fs::write(d.join("settings.json"), "{\n // mine\n \"editor.fontSize\": 15, \"editor.tabSize\": 2,\n \"editor.fontFamily\": \"'JetBrains Mono', Consolas\", \"workbench.colorTheme\": \"One Dark Pro\",\n}").unwrap();
        std::fs::write(
            d.join("keybindings.json"),
            r#"[
          {"key":"ctrl+alt+p","command":"workbench.action.quickOpen"},
          {"key":"ctrl+k ctrl+s","command":"workbench.action.files.saveAll"},
          {"key":"ctrl+q","command":"some.other.command"},
          {"key":"ctrl+p","command":"-workbench.action.quickOpen"}
        ]"#,
        )
        .unwrap();
        std::fs::write(d.join("globalStorage/storage.json"), r#"{"backupWorkspaces":{"folders":[{"folderUri":"file:///c%3A/work/order-service"},{"folderUri":"file:///c%3A/work/pay"}]},"profileAssociations":{"workspaces":{"file:///c%3A/work/pay":"__default__profile__"}}}"#).unwrap();
        let r = import_from(&d);
        assert!(r.found);
        assert_eq!((r.font_size, r.tab_size), (Some(15), Some(2)));
        assert_eq!(r.font_family.as_deref(), Some("JetBrains Mono"));
        assert_eq!(r.theme_name.as_deref(), Some("One Dark Pro"));
        assert_eq!(r.editor_theme.as_deref(), Some("one-dark"));
        assert_eq!(r.keys, vec![KeyBinding { command: "file.quickOpen".into(), key: "Mod+Alt+P".into() }]);
        assert_eq!(r.keys_skipped, 2);
        assert_eq!(r.recent, vec!["c:/work/order-service".to_string(), "c:/work/pay".to_string()]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_broken_settings_file_does_not_stop_the_import() {
        let d = user_dir("b");
        std::fs::write(d.join("settings.json"), "{ not json").unwrap();
        std::fs::write(d.join("keybindings.json"), r#"[{"key":"f2","command":"editor.action.rename"}]"#).unwrap();
        let r = import_from(&d);
        assert!(r.found && r.font_size.is_none());
        assert_eq!(r.keys.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
