//! App state shared by the tray, the file watcher and the `#[tauri::command]`s the UI calls.

use crate::config::{self, Loaded, Pack, Settings, Snippet};
use crate::engine::Msg;
use crate::expand::expand;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::menu::CheckMenuItem;
use tauri::{AppHandle, Emitter, Manager, State, Wry};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;

pub struct AppState {
    pub dir: PathBuf,
    pub paused: Arc<AtomicBool>,
    pub tx: Sender<Msg>,
    pub loaded: Mutex<Loaded>,
    pub pause_item: CheckMenuItem<Wry>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackView {
    file: String,
    name: String,
    snippets: Vec<Snippet>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateView {
    packs: Vec<PackView>,
    settings: Settings,
    errors: Vec<String>,
    paused: bool,
    config_dir: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    text: String,
    cursor_back: Option<usize>,
}

/// Re-reads all files, swaps them into the engine and tells the UI. The single reload path.
pub fn reload(app: &AppHandle) {
    let st = app.state::<AppState>();
    let loaded = config::load(&st.dir);
    let _ = st
        .tx
        .send(Msg::Reload(loaded.snippets(), loaded.settings.clone()));
    *st.loaded.lock().unwrap() = loaded;
    let _ = app.emit("state-changed", ());
}

pub fn set_paused_inner(app: &AppHandle, paused: bool) {
    let st = app.state::<AppState>();
    st.paused.store(paused, Ordering::Relaxed);
    let _ = st.pause_item.set_checked(paused);
    let _ = app.emit("state-changed", ());
}

/// Hot reload: hand edits to any YAML in the config dir apply without touching the tray.
pub fn watch(app: AppHandle) {
    use notify::{RecursiveMode, Watcher};
    let dir = app.state::<AppState>().dir.clone();
    std::thread::spawn(move || {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut watcher = match notify::recommended_watcher(tx) {
            Ok(w) => w,
            Err(e) => return eprintln!("keysense: file watcher unavailable: {e}"),
        };
        if let Err(e) = watcher.watch(&dir, RecursiveMode::Recursive) {
            return eprintln!("keysense: cannot watch {}: {e}", dir.display());
        }
        let is_yaml = |ev: &notify::Event| {
            ev.paths
                .iter()
                .any(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("yml" | "yaml")))
        };
        while let Ok(res) = rx.recv() {
            if !res.as_ref().is_ok_and(is_yaml) {
                continue;
            }
            // Editors save in bursts (truncate, write, rename); settle before reading.
            while rx.recv_timeout(Duration::from_millis(150)).is_ok() {}
            reload(&app);
        }
    });
}

#[tauri::command]
pub fn get_state(st: State<AppState>) -> StateView {
    let loaded = st.loaded.lock().unwrap();
    StateView {
        packs: loaded
            .packs
            .iter()
            .map(|(path, p)| PackView {
                file: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into(),
                name: p.name.clone(),
                snippets: p.snippets.clone(),
            })
            .collect(),
        settings: loaded.settings.clone(),
        errors: loaded.errors.clone(),
        paused: st.paused.load(Ordering::Relaxed),
        config_dir: st.dir.to_string_lossy().into(),
    }
}

#[tauri::command]
pub fn save_pack(app: AppHandle, file: String, pack: Pack) -> Result<(), String> {
    config::save_pack(&app.state::<AppState>().dir, &file, &pack)?;
    reload(&app);
    Ok(())
}

#[tauri::command]
pub fn create_pack(app: AppHandle, name: String) -> Result<String, String> {
    let file = config::create_pack(&app.state::<AppState>().dir, &name)?;
    reload(&app);
    Ok(file)
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> Result<(), String> {
    config::save_settings(&app.state::<AppState>().dir, &settings)?;
    reload(&app);
    Ok(())
}

#[tauri::command]
pub fn set_paused(app: AppHandle, paused: bool) {
    set_paused_inner(&app, paused);
}

#[tauri::command]
pub fn preview(app: AppHandle, template: String) -> Preview {
    let e = expand(&template, &chrono::Local::now(), &|| {
        app.clipboard().read_text().ok()
    });
    Preview {
        text: e.text,
        cursor_back: e.cursor_back,
    }
}

#[tauri::command]
pub fn open_config_dir(app: AppHandle) -> Result<(), String> {
    let dir = app.state::<AppState>().dir.to_string_lossy().into_owned();
    app.opener()
        .open_path(dir, None::<&str>)
        .map_err(|e| e.to_string())
}
