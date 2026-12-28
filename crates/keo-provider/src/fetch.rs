//! Downloads a file the user asked for, such as a larger speech model. It continues where it stopped, and is only used when its contents are exactly right.
use keo_core::{KeoError, Result};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

fn sum(p: &Path, go: &dyn Fn(f64) -> bool) -> Result<String> {
    let (mut f, all) = (std::fs::File::open(p)?, std::fs::metadata(p)?.len().max(1) as f64);
    let (mut h, mut b, mut n) = (Sha256::new(), vec![0u8; 1 << 20], 0u64);
    loop { let k = f.read(&mut b)?; if k == 0 { break; } h.update(&b[..k]); n += k as u64; if !go(n as f64 / all) { return Err(KeoError::Cancelled); } }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}
/// `go` is told the progress and returns false to stop. A stopped download is kept and continued next time.
pub fn download(name: &str, url: &str, to: &Path, bytes: u64, sha256: &str, go: &dyn Fn(f64) -> bool) -> Result<()> {
    let part = to.with_extension("part");
    if let Some(d) = to.parent() { std::fs::create_dir_all(d)?; }
    let net = |e: String| KeoError::Media(format!("{name} could not be downloaded: {e}. Try again and it continues where it stopped."));
    let mut have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    if have > bytes { std::fs::remove_file(&part)?; have = 0; }
    if have < bytes {
        let c = reqwest::blocking::Client::builder().timeout(None).connect_timeout(Duration::from_secs(20)).user_agent("KEO-Studio").build().map_err(|e| net(e.without_url().to_string()))?;
        let mut q = c.get(url);
        if have > 0 { q = q.header("Range", format!("bytes={have}-")); }
        let mut r = q.send().map_err(|_| net("there is no connection to the server".into()))?;
        let code = r.status().as_u16();
        if code != 200 && code != 206 { return Err(net(format!("the server answered {code}"))); }
        if code == 200 { have = 0; }
        let mut f = std::fs::OpenOptions::new().create(true).write(true).append(code == 206).truncate(code == 200).open(&part)?;
        let mut b = vec![0u8; 1 << 18];
        loop {
            if !go(have as f64 / bytes as f64 * 0.97) { return Err(KeoError::Cancelled); }
            let k = r.read(&mut b).map_err(|_| net("the connection was lost".into()))?;
            if k == 0 { break; }
            f.write_all(&b[..k])?;
            have += k as u64;
            if have > bytes { break; }
        }
        f.sync_all()?;
        if have < bytes { return Err(net("the connection was lost".into())); }
    }
    if sum(&part, &|v| go(0.97 + v * 0.03))? != sha256 { let _ = std::fs::remove_file(&part); return Err(KeoError::Media(format!("{name} arrived damaged and was removed. Try again."))); }
    std::fs::rename(&part, to)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A tiny server that breaks the first answer off half way.
    #[test]
    fn continues_after_a_break_and_refuses_damage() {
        let data: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/m", l.local_addr().unwrap());
        let d = data.clone();
        std::thread::spawn(move || for (n, s) in l.incoming().enumerate() {
            let mut s = s.unwrap(); let mut b = [0u8; 2048]; let k = s.read(&mut b).unwrap(); let q = String::from_utf8_lossy(&b[..k]).to_lowercase();
            let from = q.split("range: bytes=").nth(1).and_then(|x| x.split('-').next()?.parse::<usize>().ok()).unwrap_or(0);
            let _ = write!(s, "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", if from > 0 { "206 Partial Content" } else { "200 OK" }, d.len() - from);
            let _ = s.write_all(&d[from..if n == 0 { 150_000 } else { d.len() }]);
        });
        let dir = std::env::temp_dir().join(keo_core::new_id("dl")); let to = dir.join("m.bin");
        let sha: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
        assert!(download("It", &url, &to, 300_000, &sha, &|_| true).is_err() && !to.exists());
        download("It", &url, &to, 300_000, &sha, &|_| true).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), data);
        std::fs::remove_file(&to).unwrap();
        assert!(download("It", &url, &to, 300_000, "00", &|_| true).unwrap_err().to_string().contains("damaged") && !to.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
