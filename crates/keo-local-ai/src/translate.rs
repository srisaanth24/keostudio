//! Translation on this computer: Tencent Hy-MT3 (1.8 billion values, 102 languages) run by llama.cpp as a separate program.
//! The app adds the model once by itself. Text never leaves the computer.
use crate::{bundled, threads};
use keo_core::{KeoError, Result};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

pub struct Model;
impl Model {
    pub const URL: &'static str = "https://huggingface.co/tencent/Hy-MT3-1.8B-GGUF/resolve/02969629feae5b30a9c084179517a5de188f8862/Hy-MT3-1.8B-Q4_K_M.gguf";
    pub const BYTES: u64 = 1_348_432_160;
    pub const SHA256: &'static str = "bae6e591103654ff43ef0de7d1492f6e6df1f955505f6bb2cc52e86fc399a942";
    pub fn path() -> PathBuf { keo_core::data_dir().join("models").join("translate.gguf") }
    /// The size is checked here; the contents were checked when it was downloaded.
    pub fn ready() -> bool { std::fs::metadata(Self::path()).is_ok_and(|m| m.len() == Self::BYTES) }
}
fn program() -> Option<PathBuf> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    if crate::modern() { if let Some(p) = bundled("speech", "keo-translate-avx2.exe") { return Some(p); } }
    bundled("speech", if cfg!(windows) { "keo-translate.exe" } else { "keo-translate" })
}
/// The program that runs the model came with the app.
pub fn supported() -> bool { program().is_some() }
pub fn available() -> bool { supported() && Model::ready() }

/// A caption, and whether a sentence ends with it because of what is said or because of a pause.
#[derive(Debug, Clone)]
pub struct Line { pub text: String, pub last: bool }
/// Where one sentence stops, a caption usually says so itself.
pub fn ends(s: &str) -> bool { s.trim_end().trim_end_matches(['"', '\'', '”', '’', ')', '»']).ends_with(['.', '?', '!', '…', '।', '॥', '。', '？', '！', '۔', '؟']) }

/// Words video makers use all the time. The model knows the language but not always how people write these in it.
const WORDS: &[(&str, &[(&str, &str)])] = &[
    ("ta", &[("subscribe", "சப்ஸ்கிரைப்"), ("channel", "சேனல்"), ("video", "வீடியோ"), ("edit", "எடிட்"), ("share", "ஷேர்"), ("comment", "கமெண்ட்"), ("guys", "நண்பர்களே"), ("link", "லிங்க்")]),
    ("hi", &[("subscribe", "सब्सक्राइब"), ("channel", "चैनल"), ("video", "वीडियो"), ("edit", "एडिट"), ("share", "शेयर"), ("comment", "कमेंट"), ("guys", "दोस्तों"), ("link", "लिंक")]),
    ("te", &[("subscribe", "సబ్‌స్క్రైబ్"), ("channel", "ఛానెల్"), ("video", "వీడియో"), ("edit", "ఎడిట్"), ("share", "షేర్"), ("comment", "కామెంట్"), ("link", "లింక్")]),
    ("ml", &[("subscribe", "സബ്സ്ക്രൈബ്"), ("channel", "ചാനൽ"), ("video", "വീഡിയോ"), ("edit", "എഡിറ്റ്"), ("share", "ഷെയർ"), ("comment", "കമന്റ്"), ("guys", "സുഹൃത്തുക്കളേ"), ("link", "ലിങ്ക്")]),
    ("kn", &[("subscribe", "ಸಬ್‌ಸ್ಕ್ರೈಬ್"), ("channel", "ಚಾನೆಲ್"), ("video", "ವೀಡಿಯೊ"), ("edit", "ಎಡಿಟ್"), ("share", "ಶೇರ್"), ("comment", "ಕಾಮೆಂಟ್"), ("link", "ಲಿಂಕ್")]),
    ("bn", &[("subscribe", "সাবস্ক্রাইব"), ("channel", "চ্যানেল"), ("video", "ভিডিও"), ("edit", "এডিট"), ("share", "শেয়ার"), ("comment", "কমেন্ট"), ("link", "লিংক")]),
    ("mr", &[("subscribe", "सबस्क्राइब"), ("channel", "चॅनल"), ("video", "व्हिडिओ"), ("edit", "एडिट"), ("share", "शेअर"), ("comment", "कमेंट"), ("guys", "मित्रांनो"), ("link", "लिंक")]),
    ("gu", &[("subscribe", "સબ્સ્ક્રાઇબ"), ("channel", "ચેનલ"), ("video", "વીડિયો"), ("edit", "એડિટ"), ("share", "શેર"), ("comment", "કોમેન્ટ"), ("link", "લિંક")]),
    ("pa", &[("subscribe", "ਸਬਸਕ੍ਰਾਈਬ"), ("channel", "ਚੈਨਲ"), ("video", "ਵੀਡੀਓ"), ("share", "ਸ਼ੇਅਰ"), ("guys", "ਦੋਸਤੋ")]),
    ("ur", &[("subscribe", "سبسکرائب"), ("channel", "چینل"), ("video", "ویڈیو"), ("share", "شیئر")]),
    ("as", &[("subscribe", "ছাবস্ক্ৰাইব"), ("channel", "চেনেল"), ("video", "ভিডিঅ'")]),
];
fn prompt(text: &str, code: &str, name: &str) -> String {
    let low = text.to_lowercase();
    let said: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).collect();
    let known: Vec<String> = WORDS.iter().find(|w| w.0 == code).map(|w| w.1).unwrap_or(&[]).iter().filter(|w| said.iter().any(|s| s.strip_suffix('s').unwrap_or(s) == w.0.strip_suffix('s').unwrap_or(w.0))).map(|w| format!("{} translates to {}", w.0, w.1)).collect();
    let list = if known.is_empty() { String::new() } else { format!("Reference the following translations:\n{}\n\n", known.join("\n")) };
    format!("{list}Translate the following text into {name}. Note that you should only output the translated result without any additional explanation:\n\n{text}")
}

/// Languages that are written without spaces between words.
const CLOSE: &[&str] = &["zh", "zh-TR", "yue", "ja", "th", "lo", "km", "my", "bo"];
/// Share a translated sentence over the captions it came from, in the same proportions. `None` when it has too few words.
fn share(s: &str, over: &[usize], code: &str) -> Option<Vec<String>> {
    let close = CLOSE.contains(&code);
    let bits: Vec<String> = if close {
        // Marks and vowel signs stay with the letter before them.
        let mut v: Vec<String> = vec![];
        for c in s.chars() { let sticks = matches!(c as u32, 0xE31 | 0xE34..=0xE3A | 0xE47..=0xE4E | 0xEB1 | 0xEB4..=0xEBC | 0xEC8..=0xECE | 0x17B6..=0x17D3 | 0x102B..=0x103E | 0x0F71..=0x0FBC) || "、。，．！？：；」』）".contains(c) || c.is_ascii_alphanumeric() && v.last().is_some_and(|l| l.ends_with(|x: char| x.is_ascii_alphanumeric())); match v.last_mut() { Some(l) if sticks => l.push(c), _ => v.push(c.to_string()) } }
        v
    } else { s.split_whitespace().map(str::to_string).collect() };
    let n = over.len();
    if bits.len() < n { return None; }
    let (all, said): (f64, f64) = (bits.iter().map(|b| b.chars().count() as f64).sum(), over.iter().sum::<usize>().max(1) as f64);
    let (mut out, mut i, mut used, mut goal) = (vec![], 0usize, 0.0, 0.0);
    for (k, w) in over.iter().enumerate() {
        goal += *w as f64 / said * all;
        let (from, left) = (i, n - k - 1);
        while i < bits.len() - left {
            let l = bits[i].chars().count() as f64;
            if i > from && left > 0 && used + l / 2.0 > goal { break; }
            used += l; i += 1;
        }
        out.push(bits[from..i].join(if close { "" } else { " " }).trim().to_string());
    }
    Some(out)
}

struct Running { child: std::process::Child, input: std::process::ChildStdin, answers: std::sync::mpsc::Receiver<Option<String>> }
impl Drop for Running { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); } }
impl Running {
    fn start(go: &dyn Fn() -> bool) -> Result<Self> {
        let Some(exe) = program() else { return Err(KeoError::Invalid("The translator is missing. Reinstall KEO Studio.".into())) };
        let mut child = keo_media::quiet(&exe).arg(Model::path()).arg(threads().min(6).to_string()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| KeoError::Media(format!("Could not start the translator: {e}")))?;
        let (input, out) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
        let (tx, answers) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut r = BufReader::new(out);
            let mut l = String::new();
            if r.read_line(&mut l).unwrap_or(0) == 0 || tx.send(Some(String::new())).is_err() { return; }
            loop {
                l.clear();
                if r.read_line(&mut l).unwrap_or(0) == 0 { return; }
                let mut b = vec![0u8; l.trim().parse::<usize>().unwrap_or(0).min(1 << 20)];
                if r.read_exact(&mut b).is_err() || tx.send(Some(String::from_utf8_lossy(&b).into_owned())).is_err() { return; }
            }
        });
        let s = Self { child, input, answers };
        s.wait(go)?;
        Ok(s)
    }
    fn wait(&self, go: &dyn Fn() -> bool) -> Result<String> {
        loop {
            match self.answers.recv_timeout(Duration::from_millis(100)) {
                Ok(Some(s)) => return Ok(s),
                Err(RecvTimeoutError::Timeout) => if !go() { return Err(KeoError::Cancelled); },
                _ => return Err(KeoError::Media("The translator stopped. There may not be enough free memory: close other apps and try again.".into())),
            }
        }
    }
    fn ask(&mut self, s: &str, go: &dyn Fn() -> bool) -> Result<String> {
        let gone = |_| KeoError::Media("The translator stopped. Try again.".into());
        self.input.write_all(format!("{}\n", s.len()).as_bytes()).map_err(gone)?; self.input.write_all(s.as_bytes()).map_err(gone)?; self.input.flush().map_err(gone)?;
        Ok(self.wait(go)?.split_whitespace().collect::<Vec<_>>().join(" "))
    }
}
/// Every line in another language, in the same order. `code` and `name` are of the language to write. A line that could not be translated comes back empty.
/// Lines that share a sentence are translated together and the words are then shared out again, because half a sentence has no meaning of its own.
pub fn translate(lines: &[Line], code: &str, name: &str, go: &dyn Fn(f64) -> bool) -> Result<Vec<String>> {
    if !Model::ready() { return Err(KeoError::Invalid("The translator is not on this computer yet".into())); }
    if lines.is_empty() { return Ok(vec![]); }
    let clean: Vec<String> = lines.iter().map(|l| l.text.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    let mut groups: Vec<(usize, usize)> = vec![];
    let (mut from, mut long) = (0, 0);
    for (i, l) in lines.iter().enumerate() {
        long += clean[i].chars().count();
        if l.last || ends(&clean[i]) || long > 260 || i + 1 == lines.len() { groups.push((from, i + 1)); from = i + 1; long = 0; }
    }
    let mut out = vec![];
    let mut r = Running::start(&|| go(0.0))?;
    for (a, b) in groups {
        let at = a as f64 / lines.len() as f64;
        let go1 = || go(at);
        let some = &clean[a..b];
        let whole = r.ask(&prompt(&some.join(" "), code, name), &go1)?;
        let parts = if b - a == 1 { Some(vec![whole]) } else { share(&whole, &some.iter().map(|s| s.chars().count().max(1)).collect::<Vec<_>>(), code) };
        match parts { Some(p) => out.extend(p), None => for s in some { out.push(if s.is_empty() { String::new() } else { r.ask(&prompt(s, code, name), &go1)? }); } }
        if !go(b as f64 / lines.len() as f64) { return Err(KeoError::Cancelled); }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_sentence_is_shared_over_its_captions() {
        assert_eq!(share("uno dos tres cuatro cinco seis", &[10, 10, 10], "es").unwrap(), ["uno dos tres", "cuatro", "cinco seis"]);
        assert_eq!(share("a b", &[1, 1, 1], "es"), None);
        let v = share("今日は動画を編集します。", &[5, 5], "ja").unwrap();
        assert!(v.len() == 2 && v.concat() == "今日は動画を編集します。" && v.iter().all(|s| !s.is_empty()));
        // Never an empty caption, however uneven the lines are.
        for w in [[1, 90, 1, 1], [90, 1, 1, 1], [1, 1, 1, 90]] { let v = share("one two three four five six", &w, "en").unwrap(); assert!(v.iter().all(|s| !s.is_empty()) && v.join(" ") == "one two three four five six", "{v:?}"); }
    }
    #[test]
    fn everyday_words_are_given_in_the_language() {
        let p = prompt("Subscribe to my channels!", "ta", "Tamil");
        assert!(p.contains("subscribe translates to சப்ஸ்கிரைப்") && p.contains("channel translates") && !p.contains("video translates") && p.ends_with("Subscribe to my channels!"));
        assert!(prompt("Hello", "fr", "French").starts_with("Translate the following"));
        assert!(ends("Really?”") && ends("ठीक है।") && !ends("and then"));
    }
}
