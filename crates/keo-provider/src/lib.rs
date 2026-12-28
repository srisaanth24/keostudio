//! Connections to AI services. Keys live in the operating system's credential store and never leave this crate.
mod claude;
pub mod fetch;
pub mod keys;
mod openai;

use keo_core::{invalid, KeoError, Result};
use serde::Serialize;
use serde_json::Value;
use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
pub struct Provider { pub id: &'static str, pub name: &'static str, pub key_url: &'static str, pub usage_url: &'static str, pub access: &'static str, pub data: &'static str, pub speech: bool, pub images: bool, pub transcription: bool }
pub const PROVIDERS: &[Provider] = &[
    Provider { id: "anthropic", name: "Anthropic Claude", key_url: "https://platform.claude.com/settings/keys", usage_url: "https://platform.claude.com/usage",
        access: "Needs an API key from a Claude Console account. API use is billed there by the token and is separate from a claude.ai subscription.",
        data: "Your instruction, clip and file names, timeline timing and measurements such as motion and brightness. Small preview frames only when you allow them. Claude Opus 5.6 and other newer models keep requests for 30 days.", speech: false, images: false, transcription: false },
    Provider { id: "openai", name: "OpenAI", key_url: "https://platform.openai.com/api-keys", usage_url: "https://platform.openai.com/usage",
        access: "Needs an API key from an OpenAI Platform account with billing set up. API use is billed there and is separate from a ChatGPT subscription.",
        data: "Your instruction, clip and file names, timeline timing and measurements such as motion and brightness. Small preview frames only when you allow them. Captions send compressed audio; voice-over and image tools send the text you type.", speech: true, images: true, transcription: true },
];
pub fn provider(id: &str) -> Result<&'static Provider> { PROVIDERS.iter().find(|p| p.id == id).ok_or_else(|| KeoError::NotFound(format!("AI provider {id}"))) }

#[derive(Debug, Clone, Serialize)]
pub struct Model { pub id: String, pub name: String, /// Dollars per million tokens, when known.
    pub input: Option<f64>, pub output: Option<f64> }
/// Published first-party prices in dollars per million tokens (input, output, cached input), as of December 2026.
fn price(model: &str) -> Option<(f64, f64, f64)> {
    [("claude-opus-5-6", 4.0, 20.0, 0.2), ("claude-opus-5-5", 4.0, 20.0, 0.2), ("claude-sonnet-5-6", 2.0, 10.0, 0.1), ("claude-sonnet-5-5", 2.0, 10.0, 0.1), ("claude-fable-5-2", 8.0, 40.0, 0.2)].iter().find(|p| p.0 == model).map(|p| (p.1, p.2, p.3))
}
#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Usage { pub input: u64, pub output: u64, pub cache_read: u64, pub cache_write: u64 }
impl Usage {
    pub fn add(&mut self, o: Usage) { self.input += o.input; self.output += o.output; self.cache_read += o.cache_read; self.cache_write += o.cache_write; }
    pub fn total_input(&self) -> u64 { self.input + self.cache_read + self.cache_write }
    /// Estimated dollars. `None` when this app does not know the model's price.
    pub fn cost(&self, model: &str) -> Option<f64> { price(model).map(|(i, o, c)| (self.input as f64 * i + self.cache_write as f64 * i * 1.25 + self.cache_read as f64 * c + self.output as f64 * o) / 1e6) }
}

#[derive(Debug, Clone)]
pub struct Tool { pub name: String, pub description: String, pub schema: Value }
#[derive(Debug, Clone)]
pub struct Call { pub id: String, pub name: String, pub input: std::result::Result<Value, String> }
#[derive(Debug, Clone, Default)]
pub struct Answer { pub id: String, pub text: String, pub images: Vec<Vec<u8>>, pub error: bool }
#[derive(Debug, Clone, PartialEq)]
pub enum Stop { Done, Tools, Length, Refused(String) }
#[derive(Debug, Clone)]
pub struct Reply { pub text: String, pub calls: Vec<Call>, pub stop: Stop, pub usage: Usage, pub model: String }
/// One conversation. History only ever grows.
pub trait Chat: Send {
    fn ask(&mut self, text: &str, images: Vec<Vec<u8>>);
    fn answer(&mut self, results: Vec<Answer>);
    fn next(&mut self, cancel: &Arc<AtomicBool>) -> Result<Reply>;
}
/// Addresses used instead of the real services, for tests on this computer only.
static LOCAL: OnceLock<String> = OnceLock::new();
pub fn use_local_server(url: &str) -> Result<()> { if !url.starts_with("http://127.0.0.1:") { return invalid("Only this computer can be used for testing"); } let _ = LOCAL.set(url.into()); Ok(()) }
pub(crate) fn base(real: &'static str) -> String { LOCAL.get().cloned().unwrap_or_else(|| real.into()) }

pub fn chat(id: &str, model: &str, effort: &str, system: &str, tools: Vec<Tool>) -> Result<Box<dyn Chat>> {
    let key = keys::get(id)?;
    match id { "anthropic" => claude::chat(&key, model, effort, system, tools), "openai" => openai::chat(key, model, system, tools), _ => Err(KeoError::NotFound(format!("AI provider {id}"))) }
}
/// List models. This is also how a connection is checked; it costs nothing.
pub fn models(id: &str) -> Result<Vec<Model>> {
    let key = keys::get(id)?;
    match id { "anthropic" => claude::models(&key), "openai" => openai::models(&key), _ => Err(KeoError::NotFound(format!("AI provider {id}"))) }
}
pub fn default_model<'a>(id: &str, list: &'a [Model]) -> Option<&'a str> {
    if id == "anthropic" { if let Some(m) = list.iter().find(|m| m.id == "claude-opus-5-6") { return Some(&m.id); } }
    list.first().map(|m| m.id.as_str())
}
#[derive(Debug, Clone, Serialize)]
pub struct Word { pub text: String, pub start: f64, pub end: f64 }
pub fn transcribe(audio: Vec<u8>, name: &str, language: Option<&str>, cancel: &Arc<AtomicBool>) -> Result<Vec<Word>> { openai::transcribe(&keys::get("openai")?, audio, name, language, cancel) }
/// Returns WAV audio.
pub fn speak(text: &str, voice: &str, style: &str, cancel: &Arc<AtomicBool>) -> Result<Vec<u8>> { openai::speak(&keys::get("openai")?, text, voice, style, cancel) }
/// Returns a PNG picture.
pub fn picture(prompt: &str, size: &str, cancel: &Arc<AtomicBool>) -> Result<Vec<u8>> { openai::make_picture(&keys::get("openai")?, prompt, size, cancel) }

fn runtime() -> &'static tokio::runtime::Runtime { static R: OnceLock<tokio::runtime::Runtime> = OnceLock::new(); R.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("network runtime")) }
/// Run a request, stopping within a moment of being cancelled.
pub(crate) fn block<T>(cancel: Option<&Arc<AtomicBool>>, f: impl Future<Output = Result<T>>) -> Result<T> {
    runtime().block_on(async {
        let stop = async { loop { tokio::time::sleep(Duration::from_millis(80)).await; if cancel.is_some_and(|c| c.load(Relaxed)) { return; } } };
        tokio::select! { r = f => r, _ = stop => Err(KeoError::Cancelled) }
    })
}
pub(crate) fn status_error(name: &str, status: u16, detail: &str, key: &str) -> KeoError {
    let d: String = detail.replace(key, "[key]").chars().take(300).collect();
    let d = if d.is_empty() { String::new() } else { format!(" ({d})") };
    KeoError::Provider(match status {
        401 => format!("{name} did not accept the API key. Check it in Settings."),
        402 => format!("{name} says this account has no credit left{d}."),
        403 => format!("This {name} key is not allowed to use that model or feature{d}."),
        404 => format!("{name} does not know that model{d}."),
        429 => format!("{name} is limiting requests, or the account has reached its spending limit. Try again shortly{d}."),
        500.. => format!("{name} is having trouble right now. Nothing was changed; try again shortly{d}."),
        _ => format!("{name} could not handle the request{d}."),
    })
}
pub(crate) fn offline(name: &str) -> KeoError { KeoError::Provider(format!("Could not reach {name}. Check the internet connection. Everything except AI keeps working offline.")) }
