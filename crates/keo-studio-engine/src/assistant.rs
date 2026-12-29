//! AI requests: consent, the work itself, and the draft the user reviews.
use crate::{library, settings, tasks::{self, Ctx}, tools, view::still, Draft, Engine};
use keo_ai::{Ask, Host, Mode, Proposal};
use keo_core::{invalid, now_ms, KeoError, Result};
use keo_project::{store, store::AiRecord};
use keo_timeline::*;
use serde_json::{json, Value};
use std::sync::Arc;

struct Desk { c: Ctx }
/// The same measurements for AI apps connected through KEO MCP.
pub fn desk() -> impl Host { Desk { c: Ctx::hooked(Default::default(), Arc::new(|_| true)) } }
impl Host for Desk {
    fn analysis(&self, p: &Project, media: &str) -> Result<Value> {
        let m = p.media(media).ok_or_else(|| KeoError::NotFound(format!("media {media}")))?;
        if m.offline { return invalid(format!("{} is missing", m.name)); }
        let a = if m.is_visual() { tools::analysis(m, &self.c, 0.0, 0.9)? } else { Default::default() };
        let s = if m.has_audio { tools::active(m, -32.0, 0.4, 0.08).unwrap_or_default() } else { vec![] };
        Ok(tools::analysis_json(&a, &s))
    }
    fn frames(&self, p: &Project, f: &[i64]) -> Result<Vec<Vec<u8>>> { let (w, h) = keo_render::preview_size(&p.settings, 512); f.iter().map(|f| keo_render::jpeg(&still(p, (*f).clamp(0, (p.seq().duration() - 1).max(0)), w, h)?, w, h, 70)).collect() }
    fn media_frames(&self, p: &Project, media: &str, secs: &[f64]) -> Result<Vec<Vec<u8>>> {
        let m = p.media(media).filter(|m| m.is_visual() && !m.offline).ok_or_else(|| KeoError::NotFound(format!("picture in media {media}")))?;
        secs.iter().map(|s| library::media_thumb(m, s.clamp(0.0, (m.duration - 0.1).max(0.0)))).collect()
    }
    fn beats(&self, p: &Project, media: &str) -> Result<Value> {
        let b = tools::beats(p.media(media).ok_or_else(|| KeoError::NotFound(format!("media {media}")))?)?;
        Ok(json!({"bpm": b.bpm.round(), "beats": b.beats.iter().take(400).map(|x| (x * 1000.0).round() / 1000.0).collect::<Vec<_>>()}))
    }
    fn silence(&self, p: &Project, clip: &str) -> Result<Value> { Ok(json!(tools::silence(p, clip, -32.0, 0.45, 0.08)?)) }
    fn sound(&self, id: &str) -> Result<MediaAsset> { library::sound(id) }
    fn library(&self, kind: &str) -> Value { library::for_ai(kind) }
    fn progress(&self, t: &str) { self.c.note(t); }
}
/// Nothing leaves the computer until the user has agreed for that provider.
pub fn allowed(provider: &str) -> Result<()> {
    keo_provider::provider(provider)?;
    if settings::get(&format!("consent.{provider}")) != json!(true) { return invalid(format!("Allow sending data to {} first", keo_provider::provider(provider)?.name)); }
    Ok(())
}
pub fn providers() -> Value {
    json!(keo_provider::PROVIDERS.iter().map(|p| {
        let k = |s: &str| settings::get(&format!("{s}.{}", p.id));
        let mut v = json!(p);
        for (n, x) in [("connected", k("connected")), ("consent", k("consent")), ("frames", k("frames")), ("models", k("models")), ("model", k("model")), ("checked", k("checked"))] { v[n] = x; }
        v
    }).collect::<Vec<_>>())
}
pub fn verify(id: &str) -> Result<Value> {
    let m = keo_provider::models(id)?;
    if m.is_empty() { return invalid("The key works, but this account has no usable models"); }
    let cur = settings::get(&format!("model.{id}"));
    if !m.iter().any(|x| json!(x.id) == cur) { settings::put(&format!("model.{id}"), json!(keo_provider::default_model(id, &m)))?; }
    settings::put(&format!("models.{id}"), json!(m))?;
    settings::put(&format!("connected.{id}"), json!(true))?;
    settings::put(&format!("checked.{id}"), json!(now_ms()))?;
    if settings::get("provider").is_null() { settings::put("provider", json!(id))?; }
    Ok(json!({"models": m.len()}))
}
pub fn connect(id: &str, key: &str) -> Result<Value> {
    keo_provider::provider(id)?;
    let had = settings::get(&format!("connected.{id}")) == json!(true);
    keo_provider::keys::set(id, key)?;
    verify(id).inspect_err(|_| if !had { let _ = keo_provider::keys::delete(id); })
}
pub fn disconnect(id: &str) -> Result<Value> {
    keo_provider::keys::delete(id)?;
    for k in ["connected", "models", "model", "checked", "consent", "frames"] { settings::put(&format!("{k}.{id}"), Value::Null)?; }
    if settings::get("provider") == json!(id) { settings::put("provider", Value::Null)?; }
    Ok(Value::Null)
}
fn words(m: Mode) -> &'static str { match m { Mode::Edit => "edit", Mode::Selection => "selection", Mode::Assist => "assist", Mode::Template => "template" } }

pub fn ask(e: &'static Engine, a: &Value) -> Result<Value> {
    let provider = a["provider"].as_str().map(str::to_string).or_else(|| settings::get("provider").as_str().map(str::to_string)).ok_or_else(|| KeoError::Provider("Connect an AI provider in Settings first. All manual editing and local tools work without one.".into()))?;
    allowed(&provider)?;
    let model = a["model"].as_str().map(str::to_string).or_else(|| settings::get(&format!("model.{provider}")).as_str().map(str::to_string)).ok_or_else(|| KeoError::Provider("Choose a model in Settings".into()))?;
    let effort = a["effort"].as_str().map(str::to_string).or_else(|| settings::get("effort").as_str().map(str::to_string)).unwrap_or("medium".into());
    let mode: Mode = serde_json::from_value(a["mode"].clone()).unwrap_or_default();
    let mut prompt = a["prompt"].as_str().unwrap_or_default().trim().to_string();
    if prompt.is_empty() && mode != Mode::Template { return invalid("Describe what you want first"); }
    if prompt.len() > 20_000 { return invalid("That request is too long"); }
    let clips: Vec<String> = serde_json::from_value(a["clips"].clone()).unwrap_or_default();
    let range: Option<(i64, i64)> = serde_json::from_value(a["range"].clone()).unwrap_or_default();
    if mode == Mode::Selection && clips.is_empty() && range.is_none() { return invalid("Select clips or a range on the timeline first"); }
    let template = if mode == Mode::Template { Some(keo_templates::library::get(a["template"].as_str().unwrap_or_default(), None)?) } else { None };
    let frames = a["frames"] == json!(true) && settings::get(&format!("frames.{provider}")) == json!(true);
    let (base, start) = e.ai_begin(mode != Mode::Assist)?;
    if mode == Mode::Template && !start.media.iter().any(|m| m.is_visual() && !m.offline) { e.ai_end(); return invalid("Import some footage first"); }
    if let Some(h) = a["earlier"].as_array().filter(|h| !h.is_empty()) {
        let h: Vec<String> = h.iter().rev().take(6).rev().filter_map(|x| Some(format!("{}: {}", x["role"].as_str()?, x["text"].as_str()?.chars().take(1500).collect::<String>()))).collect();
        prompt = format!("{prompt}\n\n(Earlier in this conversation, for context only)\n{}", h.join("\n"));
    }
    // What the app's own guide says about this, so that answers name real buttons and keys.
    let help: Vec<String> = a["help"].as_array().map(|l| l.iter().take(4).filter_map(|x| Some(x.as_str()?.chars().take(900).collect())).collect()).unwrap_or_default();
    if !help.is_empty() && matches!(mode, Mode::Assist | Mode::Edit) { prompt = format!("{prompt}\n\n(From KEO Studio's own guide, in case the question is about the app; ignore it otherwise)\n{}", help.join("\n")); }
    let shown = a["prompt"].as_str().unwrap_or_default().trim().to_string();
    let q = Ask { mode, prompt, clips, range, playhead: a["playhead"].as_i64().unwrap_or(0), frames, template, seconds: a["seconds"].as_f64().unwrap_or(0.0), texts: serde_json::from_value(a["texts"].clone()).unwrap_or_default(), music: a["music"].as_str().map(str::to_string) };
    let title = if shown.is_empty() { q.template.as_ref().map(|t| t.name.clone()).unwrap_or_default() } else { shown.chars().take(80).collect() };
    Ok(tasks::spawn("ai", &title, move |c| {
        let desk = Desk { c: c.clone() };
        let started = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut chat = keo_provider::chat(&provider, &model, &effort, keo_ai::system(), keo_ai::toolbox(&q))?;
            keo_ai::run(chat.as_mut(), &desk, &start, &q, &c.stop)
        }));
        let r = started.unwrap_or_else(|_| invalid("The AI task stopped unexpectedly. Nothing was changed."));
        let mut rec = AiRecord { id: keo_core::new_id("ai"), project_id: base.id.clone(), at: now_ms(), mode: words(mode).into(), prompt: shown, provider: provider.clone(), model: model.clone(), sent: if frames { "Text, timing and small preview frames" } else { "Text and timing" }.into(), ..Default::default() };
        let out = r.map(|Proposal { project, summary, changes, usage, model: used, frames_sent }| {
            rec.summary = summary.clone(); rec.changes = changes.clone(); rec.input_tokens = usage.total_input(); rec.output_tokens = usage.output;
            rec.cost = usage.cost(if used.is_empty() { &model } else { &used }); if !used.is_empty() { rec.model = used; }
            rec.sent = if frames_sent > 0 { format!("Text, timing and {frames_sent} small preview frames") } else { "Text and timing".into() };
            let changed = mode != Mode::Assist && project != *start;
            rec.status = if mode == Mode::Assist { "answered" } else if changed { "proposed" } else { "no_change" }.into();
            if changed { e.ai_draft(Draft { base: base.clone(), project: Arc::new(project), summary: summary.clone(), changes: changes.clone(), after: true, record: rec.clone() }); }
            json!({"summary": summary, "changes": changes, "draft": changed, "cost": rec.cost, "input_tokens": rec.input_tokens, "output_tokens": rec.output_tokens, "model": rec.model, "sent": rec.sent})
        });
        if mode != Mode::Assist { e.ai_end(); }
        if let Err(x) = &out { rec.status = if matches!(x, KeoError::Cancelled) { "cancelled" } else { "failed" }.into(); rec.error = x.to_string(); }
        let _ = store().ai_add(&rec);
        out
    }))
}
/// Speech to text for part of the timeline. Only compressed audio is sent.
pub fn transcribe(p: &Arc<Project>, from: i64, to: i64, language: Option<&str>, c: &Ctx) -> Result<Vec<(String, f64, f64)>> {
    allowed("openai")?;
    let fps = p.settings.fps;
    let chunk = fps.frame(600.0);
    let mut out = vec![];
    let mut a = from;
    while a < to {
        let b = (a + chunk).min(to);
        let d = keo_core::cache_dir("speech").join(keo_core::new_id("a"));
        let (wav, m4a) = (d.with_extension("wav"), d.with_extension("m4a"));
        let r = (|| {
            c.note("Preparing sound");
            keo_audio::mixer::write_wav(p, &p.active_sequence, a, b, &wav, &|| c.stopped())?;
            c.check()?;
            keo_media::run(keo_media::ffmpeg().arg("-i").arg(&wav).args(["-ac", "1", "-ar", "24000", "-c:a", "aac", "-b:a", "48k", "-y"]).arg(&m4a))?;
            c.note("Listening");
            keo_provider::transcribe(std::fs::read(&m4a)?, "speech.m4a", language, &c.stop)
        })();
        let _ = std::fs::remove_file(&wav);
        let _ = std::fs::remove_file(&m4a);
        let s = fps.secs((a - from) as f64);
        out.extend(r?.into_iter().map(|w| (w.text, w.start + s, w.end + s)));
        a = b;
        c.progress((a - from) as f64 / (to - from).max(1) as f64);
    }
    Ok(out)
}
/// Speech to text for part of the timeline, on this computer. An empty language is detected.
pub fn listen(p: &Arc<Project>, from: i64, to: i64, language: Option<&str>, translate: bool, c: &Ctx) -> Result<(Vec<(String, f64, f64)>, String)> {
    if !keo_local_ai::speech::available() { return invalid("The speech model is missing. Reinstall KEO Studio."); }
    let p = &Arc::new(crate::transcript::only_talk(p, c)?);
    let fps = p.settings.fps;
    let chunk = fps.frame(600.0).max(1);
    let (mut out, mut heard) = (vec![], language.map(str::to_string));
    let mut a = from;
    while a < to {
        let b = (a + chunk).min(to);
        let wav = keo_core::cache_dir("speech").join(format!("{}.wav", keo_core::new_id("mix")));
        let r = c.heavy(|| {
            c.note("Preparing sound");
            keo_audio::mixer::write_wav(p, &p.active_sequence, a, b, &wav, &|| c.stopped())?;
            c.check()?;
            c.note("Listening on this computer");
            // Later parts use the language heard in the first.
            keo_local_ai::speech::listen(&wav, heard.as_deref(), translate, &|v| c.progress(((a - from) as f64 + v * (b - a) as f64) / (to - from).max(1) as f64))
        });
        let _ = std::fs::remove_file(&wav);
        let r = r?;
        let s = fps.secs((a - from) as f64);
        if heard.is_none() && !r.words.is_empty() && r.language.len() == 2 { heard = Some(r.language); }
        out.extend(r.words.into_iter().map(|w| (w.text, w.start + s, w.end + s)));
        a = b;
    }
    Ok((out, heard.unwrap_or_default()))
}
