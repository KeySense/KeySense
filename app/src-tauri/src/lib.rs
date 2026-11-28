mod config;
mod engine;
mod expand;
mod matcher;
mod platform;

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_opener::OpenerExt;

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn reload(dir: &Path, tx: &Sender<engine::Msg>) {
    let loaded = config::load(dir);
    for e in &loaded.errors {
        eprintln!("keysense config: {e}");
    }
    let _ = tx.send(engine::Msg::Reload(loaded.snippets(), loaded.settings));
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Two engines would expand every trigger twice.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_main(app)
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            let paused = Arc::new(AtomicBool::new(false));
            let handle = app.handle().clone();
            let tx = engine::spawn(
                vec![],
                Default::default(),
                paused.clone(),
                Box::new(move || handle.clipboard().read_text().ok()),
            );
            reload(&dir, &tx);
            platform::start_hook(tx.clone());

            let pause = CheckMenuItem::with_id(app, "pause", "Pause", true, false, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[
                    &MenuItem::with_id(app, "open", "Open KeySense", true, None::<&str>)?,
                    &pause,
                    &MenuItem::with_id(app, "reload", "Reload snippets", true, None::<&str>)?,
                    &MenuItem::with_id(app, "folder", "Open config folder", true, None::<&str>)?,
                    &PredefinedMenuItem::separator(app)?,
                    &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
                ],
            )?;
            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().cloned().expect("bundled icon"))
                .tooltip("KeySense")
                .menu(&menu)
                .on_menu_event(move |app, ev| match ev.id().as_ref() {
                    "open" => show_main(app),
                    "pause" => {
                        let now = !paused.fetch_xor(true, Ordering::Relaxed);
                        let _ = pause.set_checked(now);
                    }
                    "reload" => reload(&dir, &tx),
                    "folder" => {
                        let _ = app.opener().open_path(dir.to_string_lossy(), None::<&str>);
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|w, e| {
            // Closing the window keeps the expander running in the tray.
            if let WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
