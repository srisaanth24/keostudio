//! Serves the engine on this computer only, so the interface can be worked on in a browser: `cargo run --example keo-devserver`.
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

fn main() {
    if std::env::args().any(|a| a == "--mcp") { return keo_studio_engine::mcp::stdio(); }
    let l = TcpListener::bind("127.0.0.1:7420").expect("port 7420");
    println!("KEO Studio engine on http://127.0.0.1:7420");
    // Try the AI screens without an account: KEO_TEST_AI=http://127.0.0.1:<port> stands in for the providers. Keys stay in memory.
    if let Ok(u) = std::env::var("KEO_TEST_AI") { keo_provider::keys::use_memory(); keo_provider::use_local_server(&u).expect("KEO_TEST_AI"); }
    keo_studio_engine::engine();
    for s in l.incoming().flatten() { std::thread::spawn(move || serve(s)); }
}
fn serve(mut out: TcpStream) -> Option<()> {
    let mut r = BufReader::new(out.try_clone().ok()?);
    loop {
        let mut first = String::new();
        if r.read_line(&mut first).ok()? == 0 { return None; }
        let (mut len, mut origin) = (0usize, String::new());
        loop {
            let mut h = String::new();
            r.read_line(&mut h).ok()?;
            let h = h.trim();
            if h.is_empty() { break; }
            let (k, v) = h.split_once(':')?;
            match k.to_ascii_lowercase().as_str() { "content-length" => len = v.trim().parse().ok()?, "origin" => origin = v.trim().into(), _ => {} }
        }
        if len > 64 << 20 { return None; }
        let mut body = vec![0; len];
        r.read_exact(&mut body).ok()?;
        // Only the local development page may use it.
        let local = origin == "http://localhost:7421" || origin == "http://127.0.0.1:7421";
        let mut p = first.split(' ');
        let (method, path) = (p.next()?, p.next()?.to_string());
        let args = serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
        let (code, kind, data) = if !local { (403, "text/plain", b"This address only serves the KEO Studio development page".to_vec()) }
            else if method == "OPTIONS" { (204, "text/plain", vec![]) }
            else if let Some(c) = path.strip_prefix("/call/") { match keo_studio_engine::dispatch(c, args) { Ok(v) => (200, "application/json", v.to_string().into_bytes()), Err(e) => (400, "text/plain", e.into_bytes()) } }
            else if let Some(c) = path.strip_prefix("/blob/") { match keo_studio_engine::blob(c, args) { Ok(v) => (200, "application/octet-stream", v), Err(e) => (400, "text/plain", e.into_bytes()) } }
            else { (404, "text/plain", vec![]) };
        let allow = if local { format!("access-control-allow-origin: {origin}\r\naccess-control-allow-headers: content-type\r\n") } else { String::new() };
        out.write_all(format!("HTTP/1.1 {code} X\r\ncontent-type: {kind}\r\ncontent-length: {}\r\n{allow}\r\n", data.len()).as_bytes()).ok()?;
        out.write_all(&data).ok()?;
    }
}
