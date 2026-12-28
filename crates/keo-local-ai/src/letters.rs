//! Indian scripts: which letters a language uses, and how people write it in English letters (Tanglish, Hinglish).
//! The scripts share one layout in Unicode, so one table reads them all.

/// First letter of the script's block.
fn block(lang: &str) -> Option<u32> {
    Some(match lang { "hi" | "mr" | "ne" | "sa" => 0x900, "bn" | "as" => 0x980, "pa" => 0xA00, "gu" => 0xA80, "ta" => 0xB80, "te" => 0xC00, "kn" => 0xC80, "ml" => 0xD00, "si" => 0xD80, "ur" | "sd" => 0x600, _ => return None })
}
/// Whether text is in the letters of its language. The small speech model sometimes writes Hindi in Urdu letters, or Telugu in Tamil ones.
pub fn right_script(lang: &str, text: &str) -> bool {
    let Some(b) = block(lang) else { return true };
    let (mut good, mut other) = (0, 0);
    for c in text.chars().map(|c| c as u32) { if (b..b + if b == 0x600 { 0x100 } else { 0x80 }).contains(&c) { good += 1; } else if c >= 0x600 && c != 0x964 && !(0x2000..0x2100).contains(&c) { other += 1; } }
    good >= other
}
pub fn can_write_latin(lang: &str) -> bool { block(lang).is_some_and(|b| b != 0x600 && b != 0xD80) }

const KNOWN: &[(&str, &str)] = &[
    ("வீடியோ", "video"), ("எடிட்டிங்", "editing"), ("ஆப்", "app"), ("கோடிங்", "coding"), ("லேங்குவேஜ்", "language"), ("கம்ப்யூட்டர்", "computer"), ("மொபைல்", "mobile"), ("போன்", "phone"), ("டாலர்", "dollar"), ("பிசினஸ்", "business"), ("சேனல்", "channel"), ("சப்ஸ்கிரைப்", "subscribe"), ("லைக்", "like"), ("ஷேர்", "share"), ("கமெண்ட்", "comment"), ("டைம்", "time"), ("சூப்பர்", "super"), ("ஓகே", "ok"), ("ரஸ்ட்", "Rust"), ("பைத்தான்", "Python"), ("இது", "idhu"), ("அது", "adhu"), ("என்று", "endru"), ("இன்று", "indru"), ("ஒரு", "oru"),
    ("वीडियो", "video"), ("एडिटिंग", "editing"), ("ऐप", "app"), ("फोन", "phone"), ("फ़ोन", "phone"), ("मोबाइल", "mobile"), ("चैनल", "channel"), ("सब्सक्राइब", "subscribe"), ("लाइक", "like"), ("शेयर", "share"), ("कमेंट", "comment"), ("बिजनेस", "business"), ("कंप्यूटर", "computer"), ("टाइम", "time"),
    ("में", "mein"), ("मैं", "main"), ("है", "hai"), ("हैं", "hain"), ("हूं", "hoon"), ("हूँ", "hoon"), ("नहीं", "nahi"), ("यह", "yeh"), ("वह", "woh"), ("ये", "ye"), ("वो", "wo"), ("और", "aur"), ("कि", "ki"), ("बहुत", "bahut"), ("क्या", "kya"), ("हम", "hum"), ("तुम", "tum"), ("एक", "ek"),
];

#[derive(Clone, Copy, PartialEq)]
enum V { None, A, Aa, I, Ii, U, Uu, Ri, E, Ai, O, Au }
#[derive(Clone)]
struct Syllable { c: Option<u32>, nukta: bool, v: V, nasal: bool }

fn vowel(o: u32, sign: bool) -> Option<V> {
    Some(if sign { match o { 0x3E => V::Aa, 0x3F => V::I, 0x40 => V::Ii, 0x41 => V::U, 0x42 => V::Uu, 0x43 | 0x44 => V::Ri, 0x45..=0x47 => V::E, 0x48 => V::Ai, 0x49..=0x4B => V::O, 0x4C => V::Au, 0x4D => V::None, _ => return None } }
        else { match o { 0x05 => V::A, 0x06 => V::Aa, 0x07 => V::I, 0x08 => V::Ii, 0x09 => V::U, 0x0A => V::Uu, 0x0B => V::Ri, 0x0D..=0x0F => V::E, 0x10 => V::Ai, 0x11..=0x13 => V::O, 0x14 => V::Au, _ => return None } })
}
fn consonant(o: u32, nukta: bool) -> &'static str {
    if nukta { match o { 0x1C => return "z", 0x21 | 0x22 => return "r", 0x2B => return "f", 0x17 => return "g", 0x15 => return "q", 0x16 => return "kh", _ => {} } }
    match o { 0x15 => "k", 0x16 => "kh", 0x17 => "g", 0x18 => "gh", 0x19 => "ng", 0x1A => "ch", 0x1B => "chh", 0x1C => "j", 0x1D => "jh", 0x1E => "ny", 0x1F => "t", 0x20 => "th", 0x21 => "d", 0x22 => "dh", 0x23 => "n", 0x24 => "t", 0x25 => "th", 0x26 => "d", 0x27 => "dh", 0x28 | 0x29 => "n",
        0x2A => "p", 0x2B => "ph", 0x2C => "b", 0x2D => "bh", 0x2E => "m", 0x2F => "y", 0x30 | 0x31 => "r", 0x32 | 0x33 => "l", 0x34 => "zh", 0x35 => "v", 0x36 | 0x37 => "sh", 0x38 => "s", 0x39 => "h", 0x58 => "q", 0x59 => "kh", 0x5A => "g", 0x5B => "z", 0x5C | 0x5D => "r", 0x5E => "f", 0x5F => "y", _ => "" }
}
/// Tamil has one letter for several sounds; its neighbours decide.
fn tamil(s: &[Syllable], i: usize) -> &'static str {
    let c = s[i].c.unwrap_or(0);
    let before = i.checked_sub(1).map(|k| &s[k]);
    let joined = before.filter(|p| p.v == V::None).and_then(|p| p.c);
    let double = joined == Some(c) || (s[i].v == V::None && s.get(i + 1).and_then(|n| n.c) == Some(c));
    let start = before.is_none();
    match c {
        0x15 if double || start => "k", 0x15 => "g",
        0x19 => "n",
        0x1A if double => if joined == Some(c) { "ch" } else { "c" }, 0x1A if joined == Some(0x1E) => "j", 0x1A => "s",
        0x1E if s[i].v == V::None => "n",
        0x1F if double || start => "t", 0x1F if joined.is_some_and(|j| j != 0x23) => "t", 0x1F => "d",
        0x24 if double => if joined == Some(c) { "th" } else { "t" }, 0x24 if start => "th", 0x24 => "dh",
        0x2A if double || start => "p", 0x2A if joined.is_some_and(|j| !matches!(j, 0x23 | 0x28 | 0x29 | 0x2E | 0x30 | 0x32)) => "p", 0x2A => "b",
        0x31 if joined == Some(0x31) => "r", 0x31 if s[i].v == V::None && double => "t", 0x31 if joined == Some(0x29) => "dr",
        _ => consonant(c, false),
    }
}
fn word(w: &str, lang: &str) -> String {
    if let Some(k) = KNOWN.iter().find(|k| k.0 == w) { return k.1.into(); }
    let ta = lang == "ta";
    let mut s: Vec<Syllable> = vec![];
    for c in w.chars() {
        let u = c as u32;
        if !(0x900..0xD80).contains(&u) { continue; }
        let o = u & 0x7F;
        match o {
            0x01 | 0x02 => if let Some(l) = s.last_mut() { l.nasal = true; }, 0x03 => {}
            0x3C => if let Some(l) = s.last_mut() { l.nukta = true; },
            0x15..=0x39 | 0x58..=0x5F => s.push(Syllable { c: Some(o), nukta: false, v: V::A, nasal: false }),
            _ => if let Some(v) = vowel(o, false) { s.push(Syllable { c: None, nukta: false, v, nasal: false }); } else if let Some(v) = vowel(o, true) { if let Some(l) = s.last_mut() { l.v = v; } }
        }
    }
    // Hindi and its neighbours do not say every written "a".
    if matches!(lang, "hi" | "mr" | "gu" | "pa" | "bn" | "ne" | "as") {
        let n = s.len();
        if n > 1 && s[n - 1].v == V::A && !s[n - 1].nasal && s[n - 1].c.is_some() && s[n - 2].v != V::None { s[n - 1].v = V::None; }
        let mut i = n.saturating_sub(1);
        while i >= 2 { i -= 1; if s[i].v == V::A && !s[i].nasal && s[i].c.is_some() && s[i - 1].v != V::None && s[i + 1].c.is_some() && !matches!(s[i + 1].v, V::None) { s[i].v = V::None; i = i.saturating_sub(1).max(1); } }
    }
    let loud = s.iter().filter(|x| x.v != V::None).count();
    let mut out = String::new();
    for i in 0..s.len() {
        let x = &s[i];
        if x.c.is_some() { out += if ta { tamil(&s, i) } else { consonant(x.c.unwrap(), x.nukta) }; }
        let (last, short) = (i + 1 == s.len(), loud <= 2);
        out += match x.v { V::None => "", V::A => "a", V::Aa => if last || !short { "a" } else { "aa" }, V::I => "i", V::Ii => if last || !short { "i" } else { "ee" }, V::U => "u", V::Uu => if last || !short { "u" } else { "oo" }, V::Ri => "ri", V::E => "e", V::Ai => "ai", V::O => "o", V::Au => "au" };
        if x.nasal { out += if s.get(i + 1).and_then(|n| n.c).is_some_and(|c| (0x2A..=0x2E).contains(&c)) || (last && !matches!(lang, "hi" | "mr" | "ne" | "gu" | "pa")) { "m" } else { "n" }; }
    }
    out
}
/// The way people type the language in English letters. Words already in English letters stay as they are.
pub fn latin(text: &str, lang: &str) -> String {
    let mut out = String::new();
    let mut w = String::new();
    for c in text.chars().chain(['\0']) {
        if (0x900..0xD80).contains(&(c as u32)) && c != '।' && c != '॥' { w.push(c); continue; }
        if matches!(c, '\u{200c}' | '\u{200d}') { continue; }
        if !w.is_empty() { out += &word(&w, lang); w.clear(); }
        match c { '\0' => {} '।' | '॥' => out.push('.'), c => out.push(c) }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn written_the_way_people_type() {
        for (l, a, b) in [
            ("ta", "வணக்கம் நண்பர்களே", "vanakkam nanbargale"), ("ta", "இன்று நாம் வீடியோ எடிட்டிங் பற்றி பேச போகிறோம்", "indru naam video editing patri pesa pogirom"), ("ta", "தமிழ் எங்கே அஞ்சு வந்தான்", "thamizh enge anju vandhaan"), ("ta", "Rust code பண்ணலாம்.", "Rust code pannalam."),
            ("hi", "नमस्ते दोस्तों, आज हम बात करेंगे।", "namaste doston, aaj hum baat karenge."), ("hi", "यह बहुत आसान है", "yeh bahut aasaan hai"), ("te", "నమస్కారం", "namaskaram"), ("kn", "ನಮಸ್ಕಾರ", "namaskara"), ("ml", "നമസ്കാരം", "namaskaram"),
        ] { assert_eq!(latin(a, l), b); }
        assert!(right_script("hi", "नमस्ते दोस्तों") && !right_script("hi", "نمستی دوستوں") && !right_script("te", "அந்தரைக்கி") && right_script("ta", "Rust வேணும்") && right_script("en", "Hello"));
    }
}
