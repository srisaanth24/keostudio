//! API keys in the operating system's credential store.
use keo_core::{invalid, KeoError, Result};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::OnceLock;

static MEMORY: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
/// Keep keys in memory only, for tests.
pub fn use_memory() { let _ = MEMORY.set(Default::default()); }
fn entry(id: &str) -> Result<keyring::Entry> { crate::provider(id)?; keyring::Entry::new("KEO Studio", id).map_err(fail) }
fn fail(e: keyring::Error) -> KeoError { KeoError::Provider(format!("The system credential store could not be used: {}", match e { keyring::Error::NoEntry => "no key saved".into(), keyring::Error::NoStorageAccess(_) => "access was denied".to_string(), _ => "unexpected error".into() })) }
pub fn set(id: &str, key: &str) -> Result<()> {
    let key = key.trim();
    if key.len() < 8 || key.len() > 512 || key.chars().any(|c| c.is_whitespace() || c.is_control()) { return invalid("That does not look like an API key"); }
    if let Some(m) = MEMORY.get() { crate::provider(id)?; m.lock().insert(id.into(), key.into()); return Ok(()); }
    entry(id)?.set_password(key).map_err(fail)
}
pub fn exists(id: &str) -> bool { get(id).is_ok() }
pub fn delete(id: &str) -> Result<()> {
    if let Some(m) = MEMORY.get() { m.lock().remove(id); return Ok(()); }
    match entry(id)?.delete_credential() { Ok(()) | Err(keyring::Error::NoEntry) => Ok(()), Err(e) => Err(fail(e)) }
}
/// Only this crate can read a key.
pub(crate) fn get(id: &str) -> Result<String> {
    let none = || KeoError::Provider(format!("Add an API key for {} in Settings to use this", crate::provider(id).map(|p| p.name).unwrap_or(id)));
    if let Some(m) = MEMORY.get() { return m.lock().get(id).cloned().ok_or_else(none); }
    match entry(id)?.get_password() { Ok(k) => Ok(k), Err(keyring::Error::NoEntry) => Err(none()), Err(e) => Err(fail(e)) }
}
