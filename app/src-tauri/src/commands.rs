//! App state shared by the tray, the file watcher and the `#[tauri::command]`s the UI calls.

use crate::config::{self, Action, Hotkey, Loaded, Pack, Settings, Snippet};
use crate::engine::Msg;
use crate::expand::{expand, Ctx};
use serde::Serialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::menu::CheckMenuItem;
use tauri::{AppHandle, Emitter, Manager, State, Wry};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tauri_plugin_opener::OpenerExt;

pub struct AppState {
    pub dir: PathBuf,
    pub paused: Arc<AtomicBool>,
    pub tx: Sender<Msg>,
    pub loaded: Mutex<Loaded>,
    pub pause_item: CheckMenuItem<Wry>,
    /// Registered global shortcut id -> what it does.
    pub hotkeys: Mutex<HashMap<u32, HotkeyAction>>,
    /// Shortcuts currently registered, to skip re-registering on every focus change.
    pub active_hotkeys: Mutex<Vec<String>>,
    /// True while the UI records a new shortcut, so existing ones don't swallow the keys.
    pub hotkeys_suspended: AtomicBool,
}

#[derive(Clone)]
pub enum HotkeyAction {
    Pause,
    Act(Action),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackView {
    file: String,
    name: String,
    description: String,
    enabled: bool,
    snippets: Vec<Snippet>,
    hotkeys: Vec<Hotkey>,
    /// `run:` commands that need the user's approval before they can run.
    pending_commands: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateView {
    id: String,
    name: String,
    description: String,
    snippets: usize,
    hotkeys: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StateView {
    packs: Vec<PackView>,
    settings: Settings,
    errors: Vec<String>,
    paused: bool,
    autostart: bool,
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
    let mut loaded = config::load(&st.dir);
    let mut errors = validate_hotkeys(&loaded);
    errors.extend(register_hotkeys(app, &loaded, true));
    loaded.errors.extend(errors);
    let _ = st
        .tx
        .send(Msg::Reload(loaded.snippets(), loaded.settings.clone()));
    *st.loaded.lock().unwrap() = loaded;
    let _ = app.emit("state-changed", ());
}

/// Checks every hotkey's shortcut syntax up front, so per-app hotkeys report mistakes
/// even while their app isn't focused.
fn validate_hotkeys(loaded: &Loaded) -> Vec<String> {
    let pause = loaded.settings.pause_hotkey.iter().cloned();
    let all = loaded
        .packs
        .iter()
        .flat_map(|(_, p)| p.hotkeys.iter().map(|h| h.keys.clone()));
    pause
        .chain(all)
        .filter_map(|keys| {
            keys.parse::<Shortcut>()
                .err()
                .map(|e| format!("hotkey `{keys}` is not a valid shortcut: {e}"))
        })
        .collect()
}

/// Registers the hotkeys that apply to the foreground app. With `force` false it does
/// nothing when that set hasn't changed, so focus changes stay cheap.
fn register_hotkeys(app: &AppHandle, loaded: &Loaded, force: bool) -> Vec<String> {
    let st = app.state::<AppState>();
    let suspended = st.hotkeys_suspended.load(Ordering::Relaxed);
    let fg = crate::platform::foreground_exe().unwrap_or_default();
    let pause = loaded
        .settings
        .pause_hotkey
        .iter()
        .map(|k| (k.clone(), HotkeyAction::Pause));
    let actions = loaded
        .hotkeys()
        .into_iter()
        .filter(|(h, _)| {
            h.only_in.is_empty() || h.only_in.iter().any(|x| x.eq_ignore_ascii_case(&fg))
        })
        .map(|(h, a)| (h.keys, HotkeyAction::Act(a)));
    let wanted: Vec<_> = if suspended {
        vec![]
    } else {
        pause.chain(actions).collect()
    };
    let signature: Vec<String> = wanted.iter().map(|(k, _)| k.to_lowercase()).collect();

    let mut active = st.active_hotkeys.lock().unwrap();
    if !force && *active == signature {
        return vec![];
    }
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let mut map = st.hotkeys.lock().unwrap();
    map.clear();
    let mut errors = Vec::new();
    for (keys, action) in wanted {
        let Ok(sc) = keys.parse::<Shortcut>() else {
            continue; // reported by validate_hotkeys
        };
        if map.contains_key(&sc.id()) {
            errors.push(format!("hotkey `{keys}` is assigned twice"));
            continue;
        }
        if let Err(e) = gs.register(sc) {
            errors.push(format!(
                "hotkey `{keys}` is taken by another app or Windows: {e}"
            ));
            continue;
        }
        map.insert(sc.id(), action);
    }
    *active = signature;
    errors
}

/// Foreground app changed: swap in that app's `only_in` hotkeys.
pub fn refresh_hotkeys(app: &AppHandle) {
    // The keyboard hook can report focus changes before setup has registered the state.
    let Some(st) = app.try_state::<AppState>() else {
        return;
    };
    let loaded = st.loaded.lock().unwrap();
    for e in register_hotkeys(app, &loaded, false) {
        report_error(app, e);
    }
}

/// Action failures happen outside the app; surface them as a toast in the UI.
pub fn report_error(app: &AppHandle, message: String) {
    eprintln!("keysense: {message}");
    let _ = app.emit("action-error", message);
}

/// Global shortcut callback (registered in lib.rs).
pub fn on_shortcut(app: &AppHandle, sc: &Shortcut, state: ShortcutState) {
    if state != ShortcutState::Pressed {
        return;
    }
    let st = app.state::<AppState>();
    let action = st.hotkeys.lock().unwrap().get(&sc.id()).cloned();
    match action {
        Some(HotkeyAction::Pause) => set_paused_inner(app, !st.paused.load(Ordering::Relaxed)),
        Some(HotkeyAction::Act(a)) => {
            let _ = st.tx.send(Msg::Hotkey(a));
        }
        None => {}
    }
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
pub fn get_state(app: AppHandle, st: State<AppState>) -> StateView {
    let loaded = st.loaded.lock().unwrap();
    StateView {
        packs: loaded
            .packs
            .iter()
            .map(|(path, p)| {
                let file = config::file_name(path);
                PackView {
                    enabled: !loaded.settings.disabled_packs.contains(&file),
                    pending_commands: config::pending_commands(&loaded.settings, &file, p),
                    file,
                    name: p.name.clone(),
                    description: p.description.clone(),
                    snippets: p.snippets.clone(),
                    hotkeys: p.hotkeys.clone(),
                }
            })
            .collect(),
        settings: loaded.settings.clone(),
        errors: loaded.errors.clone(),
        paused: st.paused.load(Ordering::Relaxed),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        config_dir: st.dir.to_string_lossy().into(),
    }
}

#[tauri::command]
pub fn save_pack(app: AppHandle, file: String, pack: Pack) -> Result<(), String> {
    for h in &pack.hotkeys {
        h.check()?;
    }
    let prev = disk_pack(&app, &file);
    config::save_pack(&app.state::<AppState>().dir, &file, &pack)?;
    // Commands typed in the app are approved; ones that arrived via import stay pending.
    update_settings(&app, |s| {
        config::approve_authored(s, &file, prev.as_ref(), &pack)
    })
}

fn disk_pack(app: &AppHandle, file: &str) -> Option<Pack> {
    config::load(&app.state::<AppState>().dir)
        .packs
        .into_iter()
        .find(|(p, _)| config::file_name(p) == file)
        .map(|(_, p)| p)
}

/// The user read a pack's `run:` commands on the Packs page and allowed them.
#[tauri::command]
pub fn approve_commands(app: AppHandle, file: String) -> Result<(), String> {
    let pack = disk_pack(&app, &file).ok_or_else(|| format!("{file} not found"))?;
    update_settings(&app, |s| {
        let pending = config::pending_commands(s, &file, &pack);
        s.approved_commands.entry(file).or_default().extend(pending);
    })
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

fn update_settings(app: &AppHandle, f: impl FnOnce(&mut Settings)) -> Result<(), String> {
    let st = app.state::<AppState>();
    let mut settings = st.loaded.lock().unwrap().settings.clone();
    f(&mut settings);
    config::save_settings(&st.dir, &settings)?;
    reload(app);
    Ok(())
}

#[tauri::command]
pub fn set_pack_enabled(app: AppHandle, file: String, enabled: bool) -> Result<(), String> {
    update_settings(&app, |s| {
        s.disabled_packs.retain(|f| f != &file);
        if !enabled {
            s.disabled_packs.push(file);
        }
    })
}

#[tauri::command]
pub fn delete_pack(app: AppHandle, file: String) -> Result<(), String> {
    config::delete_pack(&app.state::<AppState>().dir, &file)?;
    update_settings(&app, |s| s.disabled_packs.retain(|f| f != &file))
}

#[tauri::command]
pub fn templates() -> Vec<TemplateView> {
    config::TEMPLATES
        .iter()
        .filter_map(|(id, text)| {
            let p: Pack = serde_yaml::from_str(text).ok()?;
            Some(TemplateView {
                id: (*id).into(),
                name: p.name,
                description: p.description,
                snippets: p.snippets.len(),
                hotkeys: p.hotkeys.len(),
            })
        })
        .collect()
}

#[tauri::command]
pub fn install_template(app: AppHandle, id: String) -> Result<String, String> {
    let file = config::install_template(&app.state::<AppState>().dir, &id)?;
    reload(&app);
    Ok(file)
}

fn dialog(app: &AppHandle) -> tauri_plugin_dialog::FileDialogBuilder<Wry> {
    let d = app
        .dialog()
        .file()
        .add_filter("KeySense pack", &["yml", "yaml"]);
    match app.get_webview_window("main") {
        Some(w) => d.set_parent(&w),
        None => d,
    }
}

/// Returns the new file name, or None if the user cancelled.
#[tauri::command]
pub async fn import_pack(app: AppHandle) -> Result<Option<String>, String> {
    let Some(picked) = dialog(&app).blocking_pick_file() else {
        return Ok(None);
    };
    let src = picked.into_path().map_err(|e| e.to_string())?;
    let file = config::import_pack(&app.state::<AppState>().dir, &src)?;
    reload(&app);
    Ok(Some(file))
}

/// Returns true if the file was written, false if the user cancelled.
#[tauri::command]
pub async fn export_pack(app: AppHandle, file: String) -> Result<bool, String> {
    let src = config::pack_path(&app.state::<AppState>().dir, &file)?;
    let Some(dest) = dialog(&app).set_file_name(&file).blocking_save_file() else {
        return Ok(false);
    };
    let dest = dest.into_path().map_err(|e| e.to_string())?;
    std::fs::copy(&src, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    Ok(true)
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    let al = app.autolaunch();
    let r = if enabled { al.enable() } else { al.disable() };
    r.map_err(|e| e.to_string())?;
    let _ = app.emit("state-changed", ());
    Ok(())
}

#[tauri::command]
pub fn set_hotkeys_suspended(app: AppHandle, suspended: bool) {
    let st = app.state::<AppState>();
    st.hotkeys_suspended.store(suspended, Ordering::Relaxed);
    let loaded = st.loaded.lock().unwrap();
    let _ = register_hotkeys(&app, &loaded, true);
}

#[tauri::command]
pub fn running_apps() -> Vec<String> {
    crate::platform::running_apps()
}

/// If `keys` is Ctrl+Alt(+Shift)+key and that types a character on this keyboard layout
/// (AltGr), returns it: registering the hotkey would block typing that character.
#[tauri::command]
pub fn altgr_conflict(keys: String) -> Option<char> {
    use crate::keys::{VK_CONTROL, VK_LWIN, VK_MENU, VK_SHIFT};
    let combo = crate::keys::parse(&keys).ok()?;
    let has = |m| combo.mods.contains(&m);
    if !(has(VK_CONTROL) && has(VK_MENU)) || has(VK_LWIN) {
        return None;
    }
    crate::platform::altgr_char(combo.vk, has(VK_SHIFT))
}

#[tauri::command]
pub fn set_paused(app: AppHandle, paused: bool) {
    set_paused_inner(&app, paused);
}

#[tauri::command]
pub fn preview(app: AppHandle, template: String) -> Preview {
    let clipboard = || app.clipboard().read_text().ok();
    let ctx = Ctx {
        now: chrono::Local::now(),
        clipboard: &clipboard,
        // Capturing a real selection here would send Ctrl+C into the KeySense window.
        selection: &|| Some("selected text".into()),
    };
    let e = expand(&template, &ctx);
    Preview {
        text: e.text(),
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

#[derive(Serialize)]
pub struct UpdateInfo {
    version: String,
}

/// Asks GitHub Releases for a newer signed build. None when up to date.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    use tauri_plugin_updater::UpdaterExt;
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;
    Ok(update.map(|u| UpdateInfo { version: u.version }))
}

/// Downloads, verifies the signature, runs the installer and restarts.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_updater::UpdaterExt;
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?
        .ok_or("already up to date")?;
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    app.restart();
}

#[cfg(test)]
mod tests {
    use super::Shortcut;

    /// The UI's key recorder produces these strings; they must parse.
    #[test]
    fn recorder_format_parses() {
        for ok in [
            "ctrl+alt+k",
            "ctrl+shift+F5",
            "alt+1",
            "super+space",
            "ctrl+alt+semicolon",
            "ctrl+alt+numpad1",
        ] {
            assert!(ok.parse::<Shortcut>().is_ok(), "{ok}");
        }
        assert!("ctrl+alt+".parse::<Shortcut>().is_err());
    }
}
