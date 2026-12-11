//! Secrets live only in the OS credential store (Windows Credential Manager, macOS Keychain), service "Hana Editor".
//! `settings.json` never holds one. Today there is one secret: the Harness apps API key `hhk_...` (user `harness-key`).
//! Tests use `MemorySecrets`.
use std::collections::HashMap;
use std::sync::Mutex;

pub const SERVICE: &str = "Hana Editor";
/// The entry name of the Harness apps API key.
pub const HARNESS_KEY: &str = "harness-key";

pub trait Secrets: Send + Sync {
    fn get(&self, name: &str) -> Option<String>;
    fn set(&self, name: &str, value: &str) -> Result<(), String>;
    /// Removing a secret that is not there is not an error.
    fn delete(&self, name: &str) -> Result<(), String>;
}

/// The OS credential store through `keyring`.
pub struct KeyringSecrets;

impl Secrets for KeyringSecrets {
    fn get(&self, name: &str) -> Option<String> {
        keyring::Entry::new(SERVICE, name).ok()?.get_password().ok()
    }
    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        keyring::Entry::new(SERVICE, name).and_then(|e| e.set_password(value)).map_err(|e| e.to_string())
    }
    fn delete(&self, name: &str) -> Result<(), String> {
        match keyring::Entry::new(SERVICE, name).and_then(|e| e.delete_credential()) {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// In memory, for tests and the cloud.
#[derive(Default)]
pub struct MemorySecrets(Mutex<HashMap<String, String>>);

impl Secrets for MemorySecrets {
    fn get(&self, name: &str) -> Option<String> {
        self.0.lock().unwrap().get(name).cloned()
    }
    fn set(&self, name: &str, value: &str) -> Result<(), String> {
        self.0.lock().unwrap().insert(name.into(), value.into());
        Ok(())
    }
    fn delete(&self, name: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(name);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn memory_secrets_set_get_delete() {
        let s = MemorySecrets::default();
        assert_eq!(s.get("k"), None);
        s.set("k", "v").unwrap();
        assert_eq!(s.get("k").as_deref(), Some("v"));
        s.delete("k").unwrap();
        s.delete("k").unwrap();
        assert_eq!(s.get("k"), None);
    }
}
