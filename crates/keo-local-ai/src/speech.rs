//! Speech to text with whisper.cpp, in about 100 languages.
use crate::{bundled, threads};
use keo_core::{KeoError, Result};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub struct Word { pub text: String, /// Seconds.
    pub start: f64, pub end: f64, pub confidence: f32 }
#[derive(Debug, Clone, Default)]
pub struct Heard { pub words: Vec<Word>, /// Two-letter code of the language that was heard.
    pub language: String }

fn program() -> Option<PathBuf> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") && std::is_x86_feature_detected!("f16c") && std::is_x86_feature_detected!("bmi2") { if let Some(p) = bundled("speech", "keo-speech-avx2.exe") { return Some(p); } }
    bundled("speech", if cfg!(windows) { "keo-speech.exe" } else { "keo-speech" })
}
pub fn available() -> bool { program().is_some() && bundled("models", "speech.bin").is_some() }

/// Words in a sound file. `language` is a two-letter code, or `None` to detect it. `go` is told the progress and returns false to stop.
pub fn listen(file: &Path, language: Option<&str>, translate: bool, go: &dyn Fn(f64) -> bool) -> Result<Heard> {
    let (Some(exe), Some(model)) = (program(), bundled("models", "speech.bin")) else { return Err(KeoError::Invalid("The speech model is missing. Reinstall KEO Studio.".into())) };
    let lang = language.unwrap_or("auto");
    if !lang.chars().all(|c| c.is_ascii_lowercase()) || lang.len() > 8 { return Err(KeoError::Invalid("That language is not known".into())); }
    let base = keo_core::cache_dir("speech").join(keo_core::new_id("w"));
    let (wav, out) = (base.with_extension("wav"), base.with_extension("json"));
    let clean = || { let _ = std::fs::remove_file(&wav); let _ = std::fs::remove_file(&out); };
    let r = (|| {
        // The model wants 16 kHz mono.
        keo_media::run(keo_media::ffmpeg().arg("-i").arg(file).args(["-vn", "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le", "-y"]).arg(&wav))?;
        let mut c = keo_media::quiet(&exe);
        c.arg("-m").arg(&model).arg("-f").arg(&wav).args(["-l", lang, "-t", &threads().min(6).to_string(), "-np", "-pp", "-ojf", "-sns", "-of"]).arg(&base);
        if translate { c.arg("-tr"); }
        let mut child = c.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| KeoError::Media(format!("Could not start speech recognition: {e}")))?;
        let err = child.stderr.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || { use std::io::BufRead; for l in std::io::BufReader::new(err).lines().map_while(std::result::Result::ok) { if tx.send(l).is_err() { return; } } });
        let (mut last, mut p) = (String::new(), 0.0);
        let status = loop {
            while let Ok(l) = rx.try_recv() { if let Some(v) = l.split("progress =").nth(1).and_then(|v| v.trim().trim_end_matches('%').trim().parse::<f64>().ok()) { p = v / 100.0; } else if !l.trim().is_empty() { last = l; } }
            if !go(p) { let _ = child.kill(); let _ = child.wait(); return Err(KeoError::Cancelled); }
            if let Some(s) = child.try_wait()? { break s; }
            std::thread::sleep(Duration::from_millis(60));
        };
        if !status.success() { return Err(KeoError::Media(format!("Speech recognition stopped: {}", if last.is_empty() { "this computer's processor may not be supported" } else { last.trim() }))); }
        // Some languages can be cut in the middle of a character, so read it leniently.
        parse(&serde_json::from_str(&String::from_utf8_lossy(&std::fs::read(&out)?))?)
    })();
    clean();
    r
}

/// Tokens are pieces of words; join them, and drop notes such as [Music].
fn parse(v: &Value) -> Result<Heard> {
    let mut out: Vec<Word> = vec![];
    for s in v["transcription"].as_array().into_iter().flatten() {
        let line = s["text"].as_str().unwrap_or("").trim();
        if line.is_empty() || (line.starts_with(['[', '(', '♪', '*']) && line.ends_with([']', ')', '♪', '*'])) { continue; }
        let (from, to) = (s["offsets"]["from"].as_f64().unwrap_or(0.0) / 1000.0, s["offsets"]["to"].as_f64().unwrap_or(0.0) / 1000.0);
        let first = out.len();
        for t in s["tokens"].as_array().into_iter().flatten() {
            let x = t["text"].as_str().unwrap_or("");
            if x.is_empty() || (x.starts_with("[_") && x.ends_with(']')) || x.starts_with("<|") { continue; }
            let (a, b, p) = (t["offsets"]["from"].as_f64().unwrap_or(0.0) / 1000.0, t["offsets"]["to"].as_f64().unwrap_or(0.0) / 1000.0, t["p"].as_f64().unwrap_or(1.0) as f32);
            let punctuation = x.trim().chars().all(|c| !c.is_alphanumeric());
            if x.starts_with(' ') && !punctuation || out.len() == first { out.push(Word { text: x.trim_start().into(), start: a, end: b.max(a), confidence: p }); }
            else if let Some(w) = out.last_mut() { w.text.push_str(x); if !punctuation { w.end = w.end.max(b); } w.confidence = w.confidence.min(p); }
        }
        // A letter split over two tokens reads as damaged text there; the line as a whole is right.
        if out[first..].iter().any(|w| w.text.contains('\u{fffd}')) {
            out.truncate(first);
            let l: Vec<&str> = line.split_whitespace().collect();
            let total = l.iter().map(|w| w.chars().count() + 1).sum::<usize>().max(1) as f64;
            let mut at = 0.0;
            for w in l { let n = (w.chars().count() + 1) as f64; out.push(Word { text: w.into(), start: from + (to - from) * at / total, end: from + (to - from) * (at + n) / total, confidence: 0.8 }); at += n; }
        }
    }
    out.retain(|w| !w.text.trim().is_empty());
    for w in &mut out { if w.end - w.start < 0.05 { w.end = w.start + 0.05; } }
    // Times never run backwards.
    for i in 1..out.len() { if out[i].start < out[i - 1].start { out[i].start = out[i - 1].start; } if out[i].end < out[i].start { out[i].end = out[i].start + 0.05; } }
    Ok(Heard { words: out, language: v["result"]["language"].as_str().unwrap_or("").into() })
}

#[cfg(test)]
mod tests {
    #[test]
    fn pieces_become_words() {
        let t = |x: &str, a: i64, b: i64| serde_json::json!({"text": x, "offsets": {"from": a, "to": b}, "p": 0.9});
        let v = serde_json::json!({"result": {"language": "en"}, "transcription": [
            {"text": " KEO works, really.", "offsets": {"from": 0, "to": 1000}, "tokens": [t("[_BEG_]", 0, 0), t(" K", 0, 100), t("EO", 100, 200), t(" works", 200, 500), t(",", 500, 520), t(" really", 520, 900), t(".", 900, 1000)]},
            {"text": " [Music]", "offsets": {"from": 1000, "to": 2000}, "tokens": [t(" [", 1000, 1100), t("Music", 1100, 1300), t("]", 1300, 1400)]},
            {"text": " வணக்கம் நண்பா", "offsets": {"from": 2000, "to": 3000}, "tokens": [t(" \u{fffd}", 2000, 2100), t("\u{fffd}", 2100, 3000)]}]});
        let h = super::parse(&v).unwrap();
        assert_eq!(h.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), ["KEO", "works,", "really.", "வணக்கம்", "நண்பா"]);
        assert!(h.words.windows(2).all(|w| w[0].start <= w[1].start) && (h.words[4].end - 3.0).abs() < 1e-9);
    }
}
