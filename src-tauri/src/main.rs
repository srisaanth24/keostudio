#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The desktop window. All work happens in `keo-studio-engine`; this file passes requests to it off the main thread.
use serde_json::Value;
use std::{path::Path, process::Command, sync::Mutex};
use tauri::{ipc::Response, menu::{Menu, MenuItem, PredefinedMenuItem, Submenu}, AppHandle, Emitter, RunEvent, WindowEvent};
#[cfg(target_os = "macos")]
use tauri::Manager;

/// A project the system asked to open before the interface was ready.
struct Pending(Mutex<Option<String>>);

#[tauri::command]
async fn call(cmd: String, args: Value) -> Result<Value, String> { tauri::async_runtime::spawn_blocking(move || keo_studio_engine::dispatch(&cmd, args)).await.map_err(|e| e.to_string())? }
#[tauri::command]
async fn blob(cmd: String, args: Value) -> Result<Response, String> { tauri::async_runtime::spawn_blocking(move || keo_studio_engine::blob(&cmd, args)).await.map_err(|e| e.to_string())?.map(Response::new) }
/// Show a file in Finder or Explorer. Nothing is opened or run.
#[tauri::command]
fn reveal(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    if !p.is_absolute() || !p.exists() { return Err("That file is no longer there".into()); }
    let mut c = if cfg!(target_os = "macos") { let mut c = Command::new("/usr/bin/open"); if !p.is_dir() { c.arg("-R"); } c.arg(p); c } else if cfg!(windows) { let mut c = Command::new("explorer"); if p.is_dir() { c.arg(p); } else { c.arg("/select,").arg(p); } c } else { let mut c = Command::new("xdg-open"); c.arg(p.parent().unwrap_or(p)); c };
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}
/// Open a media file in the app the system uses for it. Only media files are accepted, never programs or documents.
#[tauri::command]
fn open_media(path: String) -> Result<(), String> {
    if !keo_studio_engine::is_media(&path) { return Err("Only media files can be opened from here".into()); }
    let mut c = if cfg!(target_os = "macos") { Command::new("/usr/bin/open") } else if cfg!(windows) { Command::new("explorer") } else { Command::new("xdg-open") };
    c.arg(path).spawn().map(|_| ()).map_err(|e| e.to_string())
}
/// Pages the interface may open in the browser.
const SITES: [&str; 3] = ["https://platform.claude.com/", "https://platform.openai.com/", "https://ffmpeg.org/"];
#[tauri::command]
fn link(url: String) -> Result<(), String> {
    if !SITES.iter().any(|s| url.starts_with(s)) || url.contains(['"', ' ', '&', '|', '^']) { return Err("That link is not allowed".into()); }
    let mut c = if cfg!(target_os = "macos") { Command::new("/usr/bin/open") } else if cfg!(windows) { let mut c = Command::new("rundll32"); c.arg("url.dll,FileProtocolHandler"); c } else { Command::new("xdg-open") };
    c.arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}
#[tauri::command]
fn quit(app: AppHandle) { app.exit(0); }
#[tauri::command]
fn pending(state: tauri::State<Pending>) -> Option<String> { state.0.lock().unwrap().take() }

/// Get the window out of the way of a screen recording.
#[tauri::command]
fn minimize(window: tauri::Window) -> Result<(), String> { window.minimize().map_err(|e| e.to_string()) }
/// Open the page of the system's settings where the user allows recording. KEO Studio cannot change anything there itself.
#[tauri::command]
fn privacy(what: String) -> Result<(), String> {
    let mic = what == "mic";
    let mut c = if cfg!(target_os = "macos") { let mut c = Command::new("/usr/bin/open"); c.arg(if mic { "x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone" } else { "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture" }); c }
        else if cfg!(windows) { let mut c = Command::new("explorer"); c.arg("ms-settings:privacy-microphone"); c } else { return Err("Open your system's privacy settings".into()) };
    c.spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// True when closing now would lose work.
fn busy() -> bool { keo_studio_engine::dispatch("busy", Value::Null).is_ok_and(|b| b["dirty"] == true || b["exporting"] == true || b["recording"] == true) }

fn menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let item = |id: &str, t: &str, k: Option<&str>| MenuItem::with_id(app, id, t, true, k);
    let sep = || PredefinedMenuItem::separator(app);
    let main = Submenu::with_items(app, "KEO Studio", true, &[&item("about", "About KEO Studio", None)?, &sep()?, &item("settings", "Settings…", Some("CmdOrCtrl+,"))?, &sep()?, &PredefinedMenuItem::hide(app, None)?, &PredefinedMenuItem::hide_others(app, None)?, &PredefinedMenuItem::show_all(app, None)?, &sep()?, &item("quit", "Quit KEO Studio", Some("CmdOrCtrl+Q"))?])?;
    let file = Submenu::with_items(app, "File", true, &[&item("new", "New Project…", None)?, &item("open", "Open…", None)?, &sep()?, &item("save", "Save", None)?])?;
    // Text fields rely on these; the timeline handles the same keys itself.
    let edit = Submenu::with_items(app, "Edit", true, &[&PredefinedMenuItem::cut(app, None)?, &PredefinedMenuItem::copy(app, None)?, &PredefinedMenuItem::paste(app, None)?, &PredefinedMenuItem::select_all(app, None)?])?;
    let window = Submenu::with_items(app, "Window", true, &[&PredefinedMenuItem::minimize(app, None)?, &PredefinedMenuItem::maximize(app, None)?, &PredefinedMenuItem::fullscreen(app, None)?])?;
    Menu::with_items(app, &[&main, &file, &edit, &window])
}

fn main() {
    // Started by an AI app such as Claude: speak to it instead of opening a window.
    if std::env::args().any(|a| a == "--mcp") { return keo_studio_engine::mcp::stdio(); }
    let first = std::env::args().skip(1).find(|a| a.ends_with(".keo") || a.ends_with(".keoz"));
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Pending(Mutex::new(first)))
        .invoke_handler(tauri::generate_handler![call, blob, reveal, open_media, link, quit, pending, minimize, privacy])
        .setup(|app| { if cfg!(target_os = "macos") { let m = menu(app.handle())?; app.set_menu(m)?; } Ok(()) })
        .on_menu_event(|app, e| if e.id() == "quit" { if busy() { let _ = app.emit("keo-close", ()); } else { app.exit(0); } } else { let _ = app.emit("keo-menu", e.id().0.clone()); })
        .on_window_event(|w, e| if let WindowEvent::CloseRequested { api, .. } = e { if busy() { api.prevent_close(); let _ = w.emit("keo-close", ()); } })
        .build(tauri::generate_context!())
        .expect("KEO Studio could not start");
    app.run(|app, e| match e {
        RunEvent::ExitRequested { code: None, api, .. } if busy() => { api.prevent_exit(); let _ = app.emit("keo-close", ()); }
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => if let Some(p) = urls.iter().filter_map(|u| u.to_file_path().ok()).next() { let p = p.to_string_lossy().into_owned(); *app.state::<Pending>().0.lock().unwrap() = Some(p.clone()); let _ = app.emit("keo-open", p); },
        RunEvent::Exit => keo_studio_engine::mcp::close(),
        _ => {}
    });
}
