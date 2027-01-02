#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! The desktop window. All work happens in `keo-studio-engine`; this file passes requests to it off the main thread.
mod update;
use serde_json::Value;
use std::{path::Path, process::Command, sync::Mutex};
use tauri::{ipc::Response, menu::{Menu, MenuItem, PredefinedMenuItem, Submenu}, AppHandle, Emitter, RunEvent, WindowEvent};
use tauri::Manager;
use std::sync::{atomic::{AtomicBool, Ordering::SeqCst}, OnceLock};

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
const SITES: [&str; 4] = ["https://platform.claude.com/", "https://platform.openai.com/", "https://ffmpeg.org/", "https://github.com/srisaanth24/keostudiobetaprogram/"];
#[tauri::command]
fn link(url: String) -> Result<(), String> {
    // A new report carries a title and a text, which need the sign between them.
    let report = url.starts_with("https://github.com/srisaanth24/keostudiobetaprogram/issues/new?");
    if url.len() > 7000 || !SITES.iter().any(|s| url.starts_with(s)) || url.contains(['"', ' ', '|', '^', '\n']) || (url.contains('&') && !report) { return Err("That link is not allowed".into()); }
    let mut c = if cfg!(target_os = "macos") { Command::new("/usr/bin/open") } else if cfg!(windows) { let mut c = Command::new("rundll32"); c.arg("url.dll,FileProtocolHandler"); c } else { Command::new("xdg-open") };
    c.arg(url).spawn().map(|_| ()).map_err(|e| e.to_string())
}
#[tauri::command]
fn quit(app: AppHandle) { LEAVING.store(true, SeqCst); app.exit(0); }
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

/// The user has answered the question whether to save, so nothing may ask again.
static LEAVING: AtomicBool = AtomicBool::new(false);
fn leaving(on: bool) { LEAVING.store(on, SeqCst); }
static APP: OnceLock<AppHandle> = OnceLock::new();
/// True when closing now would lose work.
fn busy() -> bool { !LEAVING.load(SeqCst) && keo_studio_engine::dispatch("busy", Value::Null).is_ok_and(|b| b["dirty"] == true || b["exporting"] == true || b["recording"] == true) }

/// Bring the window forward and let the interface ask whether to save.
fn ask(app: &AppHandle) {
    let _ = keo_studio_engine::dispatch("keep", Value::Null);
    if let Some(w) = app.webview_windows().values().next() { let _ = w.unminimize(); let _ = w.show(); let _ = w.set_focus(); }
    let _ = app.emit("keo-close", ());
}
/// Quit in the Dock, shutting down, logging out and other apps ask the system to end KEO Studio.
/// The window library does not pass that on, so it is answered here. "Not now" is what any app with unsaved work says.
#[cfg(target_os = "macos")]
fn guard(app: &tauri::App) {
    use objc2::{class, ffi, msg_send, runtime::{AnyObject, Imp, Sel}, sel};
    extern "C-unwind" fn should(_: *mut AnyObject, _: Sel, _: *mut AnyObject) -> usize {
        match APP.get() { Some(a) if busy() => { ask(a); 0 } _ => 1 }
    }
    let _ = APP.set(app.handle().clone());
    // SAFETY: runs on the main thread; the added method has exactly the signature AppKit documents for this selector.
    unsafe {
        let ns: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let d: *mut AnyObject = msg_send![ns, delegate];
        if d.is_null() { return; }
        let imp: Imp = std::mem::transmute(should as extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize);
        ffi::class_addMethod(ffi::object_getClass(d).cast_mut(), sel!(applicationShouldTerminate:), imp, c"Q@:@".as_ptr());
    }
}
/// One KEO Studio at a time on Windows: two copies would write the same settings and recovery files.
/// A second start, for example a double-click on a project, passes the file to the first copy and ends.
#[cfg(windows)]
mod one {
    use std::{path::PathBuf, sync::OnceLock, time::Duration};
    use windows_sys::Win32::{Foundation::{GetLastError, ERROR_ALREADY_EXISTS}, System::Threading::CreateMutexW, UI::WindowsAndMessaging::{AllowSetForegroundWindow, PostMessageW, RegisterWindowMessageW, ASFW_ANY, HWND_BROADCAST}};
    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    fn note() -> PathBuf { keo_core::data_dir().join("open-request.txt") }
    pub fn message() -> u32 { static M: OnceLock<u32> = OnceLock::new(); *M.get_or_init(|| { let n = wide("KEO Studio: open a project"); /* SAFETY: a valid string that ends in zero. */ unsafe { RegisterWindowMessageW(n.as_ptr()) } }) }
    /// What a second start asked for. Empty when it only wants the window to come forward.
    pub fn take() -> Option<String> { let t = std::fs::read_to_string(note()).ok()?; let _ = std::fs::remove_file(note()); Some(t) }
    /// True when another copy took over and this one should end.
    pub fn hand_over(file: Option<&str>) -> bool {
        let n = wide("Local\\KEO Studio is open");
        // SAFETY: a valid name; the handle is kept until the program ends, which is what marks it as open.
        let there = unsafe { let h = CreateMutexW(std::ptr::null(), 0, n.as_ptr()); !h.is_null() && GetLastError() == ERROR_ALREADY_EXISTS };
        let _ = std::fs::create_dir_all(keo_core::data_dir());
        if !there { let _ = std::fs::remove_file(note()); return false; }
        if std::fs::write(note(), file.unwrap_or_default()).is_err() { return false; }
        // The other copy may still be starting, so ask more than once. If it never answers it has stopped, and this copy opens as usual.
        for _ in 0..40 {
            // SAFETY: plain messages without pointers.
            unsafe { AllowSetForegroundWindow(ASFW_ANY); PostMessageW(HWND_BROADCAST, message(), 0, 0); }
            std::thread::sleep(Duration::from_millis(200));
            if !note().exists() { return true; }
        }
        let _ = std::fs::remove_file(note());
        false
    }
}
/// Shutting down or signing out of Windows. Windows shows the reason and lets the user go back or continue anyway.
#[cfg(windows)]
fn guard(app: &tauri::App) {
    use windows_sys::Win32::{Foundation::{HWND, LPARAM, LRESULT, WPARAM}, System::Shutdown::{ShutdownBlockReasonCreate, ShutdownBlockReasonDestroy}, UI::{Shell::{DefSubclassProc, SetWindowSubclass}, WindowsAndMessaging::{WM_ENDSESSION, WM_QUERYENDSESSION}}};
    unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
        // SAFETY: called by Windows with the window it was set on.
        unsafe {
            if m == WM_QUERYENDSESSION {
                if let Some(a) = APP.get().filter(|_| busy()) {
                    let why: Vec<u16> = "This project has changes that are not saved yet.\0".encode_utf16().collect();
                    ShutdownBlockReasonCreate(h, why.as_ptr());
                    ask(a);
                    return 0;
                }
                ShutdownBlockReasonDestroy(h);
            }
            if m == one::message() {
                if let (Some(a), Some(file)) = (APP.get(), one::take()) {
                    if let Some(w) = a.webview_windows().values().next() { let _ = w.unminimize(); let _ = w.show(); let _ = w.set_focus(); }
                    if !file.is_empty() { *a.state::<Pending>().0.lock().unwrap() = Some(file.clone()); let _ = a.emit("keo-open", file); }
                }
                return 0;
            }
            if m == WM_ENDSESSION && w == 0 { ShutdownBlockReasonDestroy(h); }
            DefSubclassProc(h, m, w, l)
        }
    }
    let _ = APP.set(app.handle().clone());
    if let Some(h) = app.webview_windows().values().next().and_then(|w| w.hwnd().ok()) {
        // SAFETY: the window belongs to this thread and the procedure lives as long as the program.
        unsafe { SetWindowSubclass(h.0, Some(proc), 0x4b45_4f01, 0); }
    }
}
#[cfg(not(any(target_os = "macos", windows)))]
fn guard(app: &tauri::App) { let _ = APP.set(app.handle().clone()); }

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
    #[cfg(windows)]
    if one::hand_over(first.as_deref()) { return; }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::Updates::default())
        .manage(Pending(Mutex::new(first)))
        .invoke_handler(tauri::generate_handler![call, blob, reveal, open_media, link, quit, pending, minimize, privacy, update::update_check, update::update_versions, update::update_pick, update::update_download, update::update_cancel, update::update_install])
        .setup(|app| { if cfg!(target_os = "macos") { let m = menu(app.handle())?; app.set_menu(m)?; } guard(app); Ok(()) })
        .on_menu_event(|app, e| if e.id() == "quit" { if busy() { ask(app); } else { LEAVING.store(true, SeqCst); app.exit(0); } } else { let _ = app.emit("keo-menu", e.id().0.clone()); })
        .on_window_event(|w, e| if let WindowEvent::CloseRequested { api, .. } = e { if busy() { api.prevent_close(); ask(w.app_handle()); } })
        .build(tauri::generate_context!())
        .expect("KEO Studio could not start");
    app.run(|app, e| match e {
        RunEvent::ExitRequested { code: None, api, .. } if busy() => { api.prevent_exit(); ask(app); }
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => if let Some(p) = urls.iter().filter_map(|u| u.to_file_path().ok()).next() { let p = p.to_string_lossy().into_owned(); *app.state::<Pending>().0.lock().unwrap() = Some(p.clone()); let _ = app.emit("keo-open", p); },
        RunEvent::Exit => keo_studio_engine::mcp::close(),
        _ => {}
    });
}
