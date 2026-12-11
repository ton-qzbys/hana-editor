//! The core's command table. `handle` is what the shell (and later the MCP server) calls with a command name and its
//! arguments as a JSON object (camelCase keys). A command whose lane has not landed answers `NotBuilt` with a `words` key, so
//! the UI says it in the chosen language. Each lane replaces its arms with real code and removes them from the stub list.
use crate::contract::{self, AiChatRequest, AiCompleteRequest, HandOffRequest, Settings};
use crate::error::EditorError;
use crate::harness::{Emitter, Harness};
use crate::known::KnownFolders;
use crate::links;
use crate::secrets::{KeyringSecrets, Secrets};
use crate::settings;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

/// The core's state: where its files live. Lanes add their own state here.
pub struct Core {
    pub data_dir: PathBuf,
    /// The folders the Editor knows; lane L1 calls `known.add` when a folder is opened or read from the recent list.
    pub known: Arc<KnownFolders>,
    /// `hanaeditor://` links waiting for the UI (the shell pushes them).
    pub inbox: links::Inbox,
    /// L6: the Hana Harness apps API client.
    pub harness: Harness,
}

fn arg<T: serde::de::DeserializeOwned>(args: &Value, name: &str) -> Result<T, EditorError> {
    serde_json::from_value(args[name].clone()).map_err(|e| EditorError::Internal(format!("{name}: {e}")))
}

impl Core {
    pub fn new(data_dir: PathBuf) -> Core {
        Core::with_secrets(data_dir, Arc::new(KeyringSecrets))
    }

    pub fn with_secrets(data_dir: PathBuf, secrets: Arc<dyn Secrets>) -> Core {
        let known = Arc::new(KnownFolders::default());
        let harness = Harness::new(secrets, data_dir.clone(), known.clone());
        Core { data_dir, known, inbox: links::Inbox::default(), harness }
    }

    /// Where events go (the shell sets this to Tauri's `emit`).
    pub fn set_emitter(&self, e: Emitter) {
        self.harness.set_emitter(e);
    }

    /// A `hanaeditor://` link from the shell (command line, second start, open-url): it waits in the inbox and the UI is told
    /// with `link_open` (the UI then calls `take_open_links`; a link that comes before the page has loaded is not lost).
    pub fn receive_link(&self, raw: &str) -> bool {
        match links::accept(raw) {
            Some(l) => {
                let parsed = links::parse(&l, &self.known);
                self.inbox.push(l);
                self.harness.emit("link_open", json!(parsed));
                true
            }
            None => false,
        }
    }

    pub fn handle(&self, command: &str, args: &Value) -> Result<Value, EditorError> {
        let path = settings::settings_path(&self.data_dir);
        match command {
            "app_info" => Ok(json!(contract::app_info(&self.data_dir.to_string_lossy()))),
            "get_settings" => Ok(json!(settings::load(&path))),
            "save_settings" => {
                let s: Settings = serde_json::from_value(args["settings"].clone()).map_err(|e| EditorError::Settings(e.to_string()))?;
                settings::save(&path, &s)?;
                Ok(json!(s))
            }
            "harness_status" => Ok(json!(self.harness.status())),
            "harness_set_key" => {
                self.harness.set_key(&arg::<String>(args, "key")?)?;
                Ok(json!(self.harness.status()))
            }
            "harness_forget_key" => self.harness.forget_key().map(|_| Value::Null),
            "harness_threads" => Ok(json!(self.harness.threads(&arg::<String>(args, "path")?)?)),
            "ai_chat_send" => self.harness.chat_send(&arg::<AiChatRequest>(args, "request")?).map(|_| Value::Null),
            "ai_chat_cancel" => self.harness.cancel(&arg::<String>(args, "sessionId")?).map(|_| Value::Null),
            "ai_complete" => Ok(json!(self.harness.complete(&arg::<AiCompleteRequest>(args, "request")?)?)),
            "hand_off_to_harness" => Ok(json!(self.harness.hand_off(&arg::<HandOffRequest>(args, "request")?)?)),
            "harness_changes" => Ok(json!(self.harness.changes(&arg::<String>(args, "threadId")?)?)),
            "decide_hunk" => self
                .harness
                .decide(&arg::<String>(args, "threadId")?, &arg::<String>(args, "hunkId")?, arg::<bool>(args, "accept")?)
                .map(|_| Value::Null),
            "take_open_links" => Ok(json!(self.inbox.take().iter().map(|l| links::parse(l, &self.known)).collect::<Vec<_>>())),
            c if contract::COMMANDS.contains(&c) => Err(EditorError::NotBuilt("engine.notBuilt".into())),
            c => Err(EditorError::Internal(format!("unknown command: {c}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core(name: &str) -> Core {
        let d = std::env::temp_dir().join(format!("hana-editor-h-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Core::with_secrets(d, Arc::new(crate::secrets::MemorySecrets::default()))
    }

    #[test]
    fn app_info_and_settings_work() {
        let c = core("a");
        assert_eq!(c.handle("app_info", &json!({})).unwrap()["name"], "Hana Editor");
        let mut s = c.handle("get_settings", &json!({})).unwrap();
        s["tab_size"] = json!(2);
        c.handle("save_settings", &json!({ "settings": s })).unwrap();
        assert_eq!(c.handle("get_settings", &json!({})).unwrap()["tab_size"], 2);
        let _ = std::fs::remove_dir_all(&c.data_dir);
    }

    #[test]
    fn every_other_command_says_not_built() {
        let c = core("b");
        for cmd in contract::COMMANDS.iter().filter(|c| contract::lane_of(c) != Some("app") && contract::lane_of(c) != Some("L6")) {
            assert_eq!(c.handle(cmd, &json!({})), Err(EditorError::NotBuilt("engine.notBuilt".into())), "{cmd}");
        }
        assert!(matches!(c.handle("nope", &json!({})), Err(EditorError::Internal(_))));
    }

    #[test]
    fn harness_commands_are_wired_and_say_why_when_there_is_no_key() {
        let c = core("c");
        let st = c.handle("harness_status", &json!({})).unwrap();
        assert_eq!((st["running"].clone(), st["reason"].clone()), (json!(false), json!("engine.harnessNoKey")));
        assert_eq!(c.handle("harness_set_key", &json!({ "key": "nope" })), Err(EditorError::Harness("engine.harnessKeyShape".into())));
        assert_eq!(c.handle("harness_threads", &json!({ "path": "/x" })), Err(EditorError::Harness("engine.harnessNoKey".into())));
        assert!(c.handle("harness_threads", &json!({})).is_err());
    }

    #[test]
    fn links_wait_in_the_inbox_and_are_checked_against_known_folders() {
        let c = core("d");
        c.known.add(std::path::Path::new("/work/p"));
        assert!(c.receive_link("hanaeditor://open?v=1&path=%2Fwork%2Fp%2FA.java&line=3"));
        assert!(c.receive_link("hanaeditor://open?v=1&path=%2Fetc%2Fpasswd"));
        assert!(!c.receive_link("https://example.com"));
        let v = c.handle("take_open_links", &json!({})).unwrap();
        assert_eq!((v[0]["path"].clone(), v[0]["line"].clone()), (json!("/work/p/A.java"), json!(3)));
        assert_eq!(v[1]["error"], "engine.linkUnknownFolder");
        assert_eq!(c.handle("take_open_links", &json!({})).unwrap(), json!([]));
    }
}
