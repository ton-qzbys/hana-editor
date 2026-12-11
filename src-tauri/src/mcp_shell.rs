//! Lane L7's shell part: the MCP key in the system's credential store, and the Hana status file (`editor.json`) for Hana
//! Monitor. The server itself is `editor_core::mcp` (no Tauri there).
use editor_core::handlers::Core;
use editor_core::mcp::KeyStore;
use editor_core::status_file::StatusFile;
use std::sync::Arc;

/// Windows Credential Manager / the Mac Keychain: service "Hana Editor", user "mcp-key". Never a file.
pub struct CredentialKeyStore;

const SERVICE: &str = "Hana Editor";
const KEY_USER: &str = "mcp-key";

impl KeyStore for CredentialKeyStore {
    fn get(&self) -> Result<Option<String>, String> {
        let entry = keyring::Entry::new(SERVICE, KEY_USER).map_err(|e| e.to_string())?;
        match entry.get_password() {
            Ok(k) => Ok(Some(k)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }
    fn set(&self, key: &str) -> Result<(), String> {
        keyring::Entry::new(SERVICE, KEY_USER).and_then(|e| e.set_password(key)).map_err(|e| e.to_string())
    }
}

/// Starts `editor.json` (counts the window published, `mcp.port` while the server listens). None where the OS has no status folder.
pub fn status_file(core: Arc<Core>) -> Option<StatusFile> {
    let c = core.clone();
    StatusFile::start_with_port(None, move || c.l7.status_counts(), move || core.l7.port())
}
