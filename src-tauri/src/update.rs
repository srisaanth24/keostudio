//! Updates from the project's Releases page on GitHub. Nothing is downloaded or installed before the user asks,
//! and a file that was not signed with KEO Studio's own key, for exactly the version announced, is refused.
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Mutex, time::{Duration, Instant}};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

#[derive(Default)]
pub struct Updates { found: Mutex<Option<Update>>, job: Mutex<Option<tauri::async_runtime::JoinHandle<()>>> }

fn file(v: &str) -> PathBuf { keo_core::cache_dir("updates").join(format!("{v}.update")) }
fn clean(keep: Option<&str>) {
    let k = keep.map(file);
    for f in std::fs::read_dir(keo_core::cache_dir("updates")).into_iter().flatten().flatten() { if Some(f.path()) != k { let _ = std::fs::remove_file(f.path()); } }
}
fn say(e: Error) -> String {
    match e {
        Error::ReleaseNotFound => "GitHub has no update information for KEO Studio yet, or the project there is private.".into(),
        Error::TargetNotFound(_) | Error::TargetsNotFound(_) => "The newest version has no download for this kind of computer.".into(),
        Error::Minisign(_) | Error::Base64(_) | Error::SignatureUtf8(_) | Error::SignedVersionMismatch { .. } => "The download is not a genuine KEO Studio update, so it was not used.".into(),
        Error::Reqwest(e) if e.is_connect() || e.is_timeout() => "GitHub could not be reached. Check the internet connection and try again.".into(),
        e => format!("The update did not work: {e}"),
    }
}
/// A copy opened from the installer window, or one macOS runs from a hidden place, cannot replace itself.
fn fixed() -> Result<(), String> {
    let p = std::env::current_exe().map_err(|e| e.to_string())?;
    let s = p.to_string_lossy();
    if cfg!(target_os = "macos") && (s.starts_with("/Volumes/") || s.contains("/AppTranslocation/")) { return Err("Move KEO Studio to the Applications folder and open it from there. Then it can update itself.".into()); }
    Ok(())
}

/// Ask GitHub for the newest version. Only the request itself is sent.
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Value, String> {
    let u = app.updater_builder().timeout(Duration::from_secs(20)).build().map_err(say)?.check().await.map_err(say)?;
    let r = match &u {
        Some(u) => json!({ "version": u.version, "current": u.current_version, "notes": u.body, "ready": file(&u.version).is_file() }),
        None => Value::Null,
    };
    clean(u.as_ref().map(|u| u.version.as_str()));
    *app.state::<Updates>().found.lock().unwrap() = u;
    Ok(r)
}

/// Download in the background, telling the window how far it is. The file is kept only when its signature is right.
#[tauri::command]
pub fn update_download(app: AppHandle) -> Result<(), String> {
    fixed()?;
    let st = app.state::<Updates>();
    let mut u = st.found.lock().unwrap().clone().ok_or("Check for updates first")?;
    u.timeout = None;
    let mut job = st.job.lock().unwrap();
    if let Some(j) = job.take() { j.abort(); }
    let app = app.clone();
    *job = Some(tauri::async_runtime::spawn(async move {
        let (mut got, mut last) = (0u64, Instant::now());
        let r = u.download(|n, total| { got += n as u64; if last.elapsed() > Duration::from_millis(150) { last = Instant::now(); let _ = app.emit("keo-update", json!({ "got": got, "total": total })); } }, || {}).await.map_err(say)
            .and_then(|b| { let p = file(&u.version); p.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&p, b)).map_err(|e| format!("The update could not be saved: {e}")) });
        let _ = app.emit("keo-update", match r { Ok(()) => json!({ "ready": true }), Err(e) => json!({ "error": e }) });
    }));
    Ok(())
}
#[tauri::command]
pub fn update_cancel(app: AppHandle) { if let Some(j) = app.state::<Updates>().job.lock().unwrap().take() { j.abort(); } }

/// Put the downloaded version in place and open it. The window has already asked whether to save.
#[tauri::command]
pub async fn update_install(app: AppHandle, discard: bool) -> Result<(), String> {
    fixed()?;
    let b = keo_studio_engine::dispatch("busy", Value::Null)?;
    if b["exporting"] == true { return Err("Wait until the export is finished, or stop it, and then update.".into()); }
    if b["recording"] == true { return Err("Stop the recording first.".into()); }
    if b["dirty"] == true && !discard { return Err("The project changed just now. Save it, and then update.".into()); }
    let u = app.state::<Updates>().found.lock().unwrap().clone().ok_or("Check for updates first")?;
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let p = file(&u.version);
        let data = std::fs::read(&p).map_err(|_| "The download is no longer there. Download it again.".to_string())?;
        // Checked again, because the file has been on disk since.
        if let Err(e) = u.verify(&data) { let _ = std::fs::remove_file(&p); return Err(say(e)); }
        crate::leaving(true);
        // On Windows the installer takes over here and this program ends.
        if cfg!(windows) { keo_studio_engine::mcp::close(); }
        if let Err(e) = u.install(&data) { crate::leaving(false); return Err(say(e)); }
        let _ = std::fs::remove_file(&p);
        Ok(())
    }).await.map_err(|e| e.to_string())??;
    app2.restart()
}
