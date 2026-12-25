//! OpenAI through its official HTTP API.
use crate::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::json;

const NAME: &str = "OpenAI";
fn http() -> &'static reqwest::Client { static C: OnceLock<reqwest::Client> = OnceLock::new(); C.get_or_init(|| reqwest::Client::builder().timeout(Duration::from_secs(600)).connect_timeout(Duration::from_secs(20)).redirect(reqwest::redirect::Policy::none()).build().expect("http client")) }
fn url(p: &str) -> String { format!("{}/v1/{p}", base("https://api.openai.com")) }
async fn send(r: reqwest::RequestBuilder, key: &str) -> Result<reqwest::Response> {
    let mut wait = 1;
    loop {
        let again = r.try_clone();
        let x = match r.try_clone() { Some(c) => c.bearer_auth(key).send().await, None => return finish(r.bearer_auth(key).send().await, key).await };
        let retry = x.as_ref().is_ok_and(|x| matches!(x.status().as_u16(), 429 | 500 | 502 | 503));
        if retry && wait <= 4 && again.is_some() { tokio::time::sleep(Duration::from_secs(wait)).await; wait *= 2; continue; }
        return finish(x, key).await;
    }
}
async fn finish(x: reqwest::Result<reqwest::Response>, key: &str) -> Result<reqwest::Response> {
    let x = x.map_err(|e| if e.is_timeout() { KeoError::Provider(format!("{NAME} took too long to answer. Nothing was changed.")) } else { offline(NAME) })?;
    if x.status().is_success() { return Ok(x); }
    let s = x.status().as_u16();
    let t = x.text().await.unwrap_or_default();
    let d = serde_json::from_str::<Value>(&t).ok().and_then(|v| v["error"]["message"].as_str().map(str::to_string)).unwrap_or_default();
    Err(status_error(NAME, s, &d, key))
}
async fn body(x: reqwest::Response) -> Result<Value> { x.json().await.map_err(|_| KeoError::Provider(format!("{NAME} sent an answer that could not be read"))) }

struct Gpt { key: String, model: String, messages: Vec<Value>, tools: Value }
pub fn chat(key: String, model: &str, system: &str, tools: Vec<Tool>) -> Result<Box<dyn Chat>> {
    Ok(Box::new(Gpt { key, model: model.into(), messages: vec![json!({"role": "system", "content": system})], tools: tools.into_iter().map(|t| json!({"type": "function", "function": {"name": t.name, "description": t.description, "parameters": t.schema}})).collect() }))
}
fn picture(b: &[u8]) -> Value { json!({"type": "image_url", "image_url": {"url": format!("data:image/jpeg;base64,{}", STANDARD.encode(b)), "detail": "low"}}) }
impl Chat for Gpt {
    fn ask(&mut self, text: &str, images: Vec<Vec<u8>>) { let mut c = vec![json!({"type": "text", "text": text})]; c.extend(images.iter().map(|i| picture(i))); self.messages.push(json!({"role": "user", "content": c})); }
    fn answer(&mut self, results: Vec<Answer>) {
        let mut pics = vec![];
        for r in results { self.messages.push(json!({"role": "tool", "tool_call_id": r.id, "content": if r.error { format!("Error: {}", r.text) } else { r.text }})); pics.extend(r.images.iter().map(|i| picture(i))); }
        if !pics.is_empty() { pics.insert(0, json!({"type": "text", "text": "Frames from the tool call above, in order."})); self.messages.push(json!({"role": "user", "content": pics})); }
    }
    fn next(&mut self, cancel: &Arc<AtomicBool>) -> Result<Reply> {
        let mut b = json!({"model": self.model, "messages": self.messages, "max_completion_tokens": 16000});
        if self.tools.as_array().is_some_and(|t| !t.is_empty()) { b["tools"] = self.tools.clone(); }
        let v = block(Some(cancel), async { body(send(http().post(url("chat/completions")).json(&b), &self.key).await?).await })?;
        let c = &v["choices"][0];
        let m = &c["message"];
        let n = |k: &Value| k.as_u64().unwrap_or(0);
        let cached = n(&v["usage"]["prompt_tokens_details"]["cached_tokens"]);
        let usage = Usage { input: n(&v["usage"]["prompt_tokens"]).saturating_sub(cached), output: n(&v["usage"]["completion_tokens"]), cache_read: cached, cache_write: 0 };
        let stop = if let Some(r) = m["refusal"].as_str() { Stop::Refused(r.into()) } else { match c["finish_reason"].as_str() { Some("tool_calls") => Stop::Tools, Some("length") => Stop::Length, Some("content_filter") => Stop::Refused("The answer was blocked by a safety filter.".into()), Some(_) => Stop::Done, None => return Err(KeoError::Provider(format!("{NAME} sent an empty answer"))) } };
        let calls = if stop == Stop::Tools { m["tool_calls"].as_array().into_iter().flatten().map(|t| Call { id: t["id"].as_str().unwrap_or_default().into(), name: t["function"]["name"].as_str().unwrap_or_default().into(), input: serde_json::from_str(t["function"]["arguments"].as_str().unwrap_or("{}")).map_err(|e| e.to_string()) }).collect() } else { vec![] };
        if matches!(stop, Stop::Tools | Stop::Done) { let mut h = json!({"role": "assistant", "content": m["content"]}); if stop == Stop::Tools { h["tool_calls"] = m["tool_calls"].clone(); } self.messages.push(h); }
        Ok(Reply { text: m["content"].as_str().unwrap_or_default().into(), calls, stop, usage, model: v["model"].as_str().unwrap_or(&self.model).into() })
    }
}
pub fn models(key: &str) -> Result<Vec<Model>> {
    let v = block(None, async { body(send(http().get(url("models")), key).await?).await })?;
    let mut l: Vec<(i64, String)> = v["data"].as_array().into_iter().flatten().filter_map(|m| Some((m["created"].as_i64().unwrap_or(0), m["id"].as_str()?.to_string()))).filter(|(_, id)| (id.starts_with("gpt-") || (id.starts_with('o') && id[1..].starts_with(|c: char| c.is_ascii_digit()))) && !["audio", "realtime", "image", "tts", "transcribe", "search", "instruct", "embedding", "codex", "gpt-3.5"].iter().any(|x| id.contains(x))).collect();
    l.sort_by(|a, b| b.cmp(a));
    Ok(l.into_iter().map(|(_, id)| Model { name: id.clone(), id, input: None, output: None }).collect())
}
pub fn transcribe(key: &str, audio: Vec<u8>, name: &str, language: Option<&str>, cancel: &Arc<AtomicBool>) -> Result<Vec<Word>> {
    if audio.len() > 25 << 20 { return invalid("The audio part is too large to send"); }
    let part = reqwest::multipart::Part::bytes(audio).file_name(name.to_string());
    let mut f = reqwest::multipart::Form::new().text("model", "whisper-1").text("response_format", "verbose_json").text("timestamp_granularities[]", "word").part("file", part);
    if let Some(l) = language.filter(|l| !l.is_empty()) { f = f.text("language", l.to_string()); }
    let v = block(Some(cancel), async { body(send(http().post(url("audio/transcriptions")).multipart(f), key).await?).await })?;
    Ok(v["words"].as_array().into_iter().flatten().filter_map(|w| Some(Word { text: w["word"].as_str()?.trim().into(), start: w["start"].as_f64()?, end: w["end"].as_f64()? })).collect())
}
pub fn speak(key: &str, text: &str, voice: &str, style: &str, cancel: &Arc<AtomicBool>) -> Result<Vec<u8>> {
    if text.trim().is_empty() || text.chars().count() > 4000 { return invalid("Voice-over text must be between 1 and 4000 characters"); }
    let mut b = json!({"model": "gpt-4o-mini-tts", "voice": voice, "input": text, "response_format": "wav"});
    if !style.is_empty() { b["instructions"] = style.into(); }
    block(Some(cancel), async { Ok(send(http().post(url("audio/speech")).json(&b), key).await?.bytes().await.map_err(|_| offline(NAME))?.to_vec()) })
}
pub fn picture_png(v: &Value) -> Result<Vec<u8>> { v["data"][0]["b64_json"].as_str().and_then(|s| STANDARD.decode(s).ok()).ok_or_else(|| KeoError::Provider(format!("{NAME} sent no picture"))) }
pub fn make_picture(key: &str, prompt: &str, size: &str, cancel: &Arc<AtomicBool>) -> Result<Vec<u8>> {
    if prompt.trim().is_empty() { return invalid("Describe the picture first"); }
    let b = json!({"model": "gpt-image-1", "prompt": prompt, "size": size, "n": 1});
    picture_png(&block(Some(cancel), async { body(send(http().post(url("images/generations")).json(&b), key).await?).await })?)
}
