use crate::{ffprobe, input, run};
use keo_core::{hash64, KeoError, Result};
use serde_json::{json, Value};
use std::path::Path;

pub const VIDEO_EXT: &[&str] = &["mp4", "mov", "m4v", "mkv", "webm", "avi", "mts", "m2ts", "ts", "mpg", "mpeg", "3gp", "flv", "wmv", "mxf"];
pub const AUDIO_EXT: &[&str] = &["mp3", "wav", "m4a", "aac", "flac", "ogg", "opus", "aif", "aiff", "wma"];
pub const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "webp", "bmp", "tif", "tiff", "gif"];

pub fn ext(path: &str) -> String { Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }
pub fn audio_name(path: &str) -> bool { AUDIO_EXT.contains(&ext(path).as_str()) }
pub fn supported(path: &str) -> bool { let e = ext(path); let e = e.as_str(); VIDEO_EXT.contains(&e) || AUDIO_EXT.contains(&e) || IMAGE_EXT.contains(&e) || e == "svg" }

fn ratio(v: &Value) -> f64 {
    let s = v.as_str().unwrap_or("0/1");
    let (a, b) = s.split_once('/').or_else(|| s.split_once(':')).unwrap_or((s, "1"));
    let (a, b): (f64, f64) = (a.parse().unwrap_or(0.0), b.parse().unwrap_or(1.0));
    if b > 0.0 { a / b } else { 0.0 }
}

/// Describe a media file as the JSON fields of a `MediaAsset` (without id).
pub fn probe(path: &str) -> Result<Value> {
    let meta = std::fs::metadata(path).map_err(|_| KeoError::Media(format!("File not found: {path}")))?;
    if !meta.is_file() { return Err(KeoError::Media(format!("Not a file: {path}"))); }
    let name = Path::new(path).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let e = ext(path);
    if e == "svg" { return Ok(json!({"name": name, "path": path, "kind": "svg", "duration": 0.0, "size": meta.len(), "codec": "svg", "width": 1000, "height": 1000})); }
    let raw = run(ffprobe().args(["-print_format", "json", "-show_streams", "-show_format"]).arg(input(path)))
        .map_err(|_| KeoError::Invalid(format!("\"{name}\" could not be read. It may be damaged, unfinished, or a type KEO Studio cannot open.")))?;
    let j: Value = serde_json::from_slice(&raw)?;
    let empty = vec![];
    let streams = j["streams"].as_array().unwrap_or(&empty);
    let of = |k: &str| streams.iter().find(|s| s["codec_type"] == k && s["disposition"]["attached_pic"] != 1);
    let (video, audio) = (of("video"), of("audio"));
    let num = |v: &Value| v.as_str().and_then(|s| s.parse::<f64>().ok()).unwrap_or(0.0);
    let mut duration = num(&j["format"]["duration"]);
    let still = IMAGE_EXT.contains(&e.as_str()) && (e != "gif" || video.map(|v| num(&v["duration"])).unwrap_or(0.0) < 0.05);
    let Some(v) = video else {
        if audio.is_none() { return Err(KeoError::Media(format!("\"{name}\" has no video or audio"))); }
        return Ok(json!({"name": name, "path": path, "kind": "audio", "duration": duration, "has_audio": true, "codec": audio.unwrap()["codec_name"], "size": meta.len()}));
    };
    if num(&v["duration"]) > 0.0 { duration = num(&v["duration"]); }
    let (mut w, mut h) = (v["width"].as_f64().unwrap_or(0.0), v["height"].as_f64().unwrap_or(0.0));
    let sar = ratio(&v["sample_aspect_ratio"]);
    if sar > 0.0 && (sar - 1.0).abs() > 0.001 { w = (w * sar).round(); }
    let rot = v["side_data_list"].as_array().and_then(|l| l.iter().find_map(|s| s["rotation"].as_f64())).unwrap_or(0.0);
    if (rot.abs() as i64 / 90) % 2 == 1 { std::mem::swap(&mut w, &mut h); }
    let mut fps = ratio(&v["avg_frame_rate"]);
    if fps <= 0.0 || fps > 1000.0 { fps = ratio(&v["r_frame_rate"]); }
    if fps <= 0.0 || fps > 1000.0 { fps = 30.0; }
    Ok(json!({
        "name": name, "path": path, "kind": if still { "image" } else { "video" }, "duration": if still { 0.0 } else { duration }, "fps": if still { 0.0 } else { fps },
        "width": w as u32, "height": h as u32, "has_audio": !still && audio.is_some(), "codec": v["codec_name"], "transfer": v["color_transfer"].as_str().unwrap_or(""), "size": meta.len(),
    }))
}
/// Cache key that changes when the file changes.
pub fn fingerprint(path: &str) -> String {
    let m = std::fs::metadata(path).ok();
    let t = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis()).unwrap_or(0);
    format!("{:016x}", hash64(&format!("{path}|{}|{t}", m.map(|m| m.len()).unwrap_or(0))))
}

/// Everything the Media Inspector shows about a file: container, picture and sound streams.
pub fn details(path: &str) -> Result<Value> {
    let m = std::fs::metadata(path).map_err(|_| KeoError::Media("The file is missing".into()))?;
    let ms = |t: std::io::Result<std::time::SystemTime>| t.ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64);
    let mut out = json!({"size": m.len(), "modified": ms(m.modified()), "created": ms(m.created())});
    if ext(path) == "svg" { return Ok(out); }
    let j: Value = serde_json::from_slice(&run(ffprobe().args(["-print_format", "json", "-show_streams", "-show_format"]).arg(input(path)))?)?;
    let num = |v: &Value| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).filter(|v| *v > 0.0);
    let empty = vec![];
    let list = j["streams"].as_array().unwrap_or(&empty);
    out["container"] = j["format"]["format_long_name"].clone();
    out["bitrate"] = json!(num(&j["format"]["bit_rate"]));
    out["streams"] = json!(list.len());
    // Only the date is kept from the file's own tags. Places and owner names stay out.
    out["recorded"] = j["format"]["tags"]["creation_time"].clone();
    if let Some(v) = list.iter().find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1) {
        let pix = v["pix_fmt"].as_str().unwrap_or("");
        let depth = num(&v["bits_per_raw_sample"]).unwrap_or(if pix.contains("16") { 16.0 } else if pix.contains("12") { 12.0 } else if pix.contains("10") { 10.0 } else { 8.0 });
        let still = IMAGE_EXT.contains(&ext(path).as_str());
        let alpha = ["rgba", "bgra", "argb", "abgr", "yuva", "ya8", "ya16", "gbrap", "pal8"].iter().any(|a| pix.starts_with(a));
        out["video"] = json!({"codec": v["codec_name"], "codec_name": v["codec_long_name"], "profile": v["profile"], "bitrate": num(&v["bit_rate"]), "color_space": v["color_space"], "primaries": v["color_primaries"], "transfer": v["color_transfer"], "range": v["color_range"], "depth": depth, "pixels": pix, "alpha": alpha,
            "aspect": v["display_aspect_ratio"], "field": v["field_order"], "variable": !still && variable(path, ratio(&v["avg_frame_rate"]), ratio(&v["r_frame_rate"]))});
    }
    out["audio"] = list.iter().filter(|s| s["codec_type"] == "audio").map(|a| json!({"codec": a["codec_name"], "codec_name": a["codec_long_name"], "rate": num(&a["sample_rate"]), "channels": a["channels"], "layout": a["channel_layout"], "bitrate": num(&a["bit_rate"]), "depth": num(&a["bits_per_raw_sample"]).or(num(&a["bits_per_sample"])), "language": a["tags"]["language"], "duration": num(&a["duration"])})).collect();
    Ok(out)
}
/// Whether frames are unevenly spaced, judged from the first twenty seconds.
fn variable(path: &str, avg: f64, real: f64) -> bool {
    let Ok(b) = run(ffprobe().args(["-select_streams", "v:0", "-show_entries", "packet=duration_time", "-read_intervals", "%+20", "-of", "csv=p=0"]).arg(input(path))) else { return avg > 0.0 && (avg - real).abs() / avg > 0.02 };
    let mut v: Vec<f64> = String::from_utf8_lossy(&b).lines().filter_map(|l| l.trim_end_matches(',').parse().ok()).filter(|v| *v > 0.0).collect();
    if v.len() < 8 { return avg > 0.0 && (avg - real).abs() / avg > 0.02; }
    v.pop(); // the last frame is often shorter
    v.sort_by(f64::total_cmp);
    let mid = v[v.len() / 2];
    v.iter().filter(|d| (**d - mid).abs() > mid * 0.08).count() * 50 > v.len()
}

/// Find runs of numbered pictures. Returns the sequences and whatever is left over.
pub fn sequences(files: &[String]) -> (Vec<Numbered>, Vec<String>) {
    let mut groups: std::collections::BTreeMap<(String, String, usize), Vec<(u32, String)>> = Default::default();
    let mut rest = vec![];
    for f in files {
        let p = Path::new(f);
        let (stem, e) = (p.file_stem().and_then(|s| s.to_str()).unwrap_or(""), ext(f));
        let digits = stem.len() - stem.trim_end_matches(|c: char| c.is_ascii_digit()).len();
        let n = stem[stem.len() - digits..].parse::<u32>();
        if digits < 2 || !IMAGE_EXT.contains(&e.as_str()) || e == "gif" || n.is_err() { rest.push(f.clone()); continue; }
        let end = &f[f.len() - p.extension().map(|x| x.len() + 1).unwrap_or(0)..];
        groups.entry((f[..f.len() - end.len() - digits].into(), end.into(), digits)).or_default().push((n.unwrap(), f.clone()));
    }
    let mut out = vec![];
    for ((head, end, digits), mut v) in groups {
        v.sort();
        let mut i = 0;
        while i < v.len() {
            let mut j = i + 1;
            while j < v.len() && v[j].0 == v[j - 1].0 + 1 { j += 1; }
            // Two or three numbered pictures are more likely ordinary photos.
            if j - i >= 4 { out.push(Numbered { pattern: format!("{}%0{digits}d{end}", head.replace('%', "%%")), first: v[i].0, count: (j - i) as u32, path: v[i].1.clone() }); }
            else { rest.extend(v[i..j].iter().map(|x| x.1.clone())); }
            i = j;
        }
    }
    (out, rest)
}
#[derive(Debug, Clone, PartialEq)]
pub struct Numbered { pub pattern: String, pub first: u32, pub count: u32, /// The first picture.
    pub path: String }
impl Numbered { pub fn file(&self, i: u32) -> String { numbered(&self.pattern, self.first + i) } }
/// One file of a numbered pattern.
pub fn numbered(pattern: &str, n: u32) -> String {
    let i = pattern.rfind("%0").unwrap_or(0);
    let end = pattern[i..].find('d').map(|d| i + d).unwrap_or(i);
    let digits = pattern.get(i + 2..end).and_then(|d| d.parse().ok()).unwrap_or(4usize);
    format!("{}{n:0digits$}{}", &pattern[..i], pattern.get(end + 1..).unwrap_or("")).replace("%%", "%")
}
