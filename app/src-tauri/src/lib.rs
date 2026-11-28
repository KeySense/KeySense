mod commands;
mod config;
mod engine;
mod expand;
mod keys;
mod matcher;
mod platform;

use commands::AppState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, WindowEvent};
use tauri_plugin_clipboard_manager::ClipboardExt;

fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Argument the autostart entry passes so a login launch starts hidden in the tray.
const MINIMIZED: &str = "--minimized";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Two engines would expand every trigger twice.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_main(app)
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![MINIMIZED]),
        ))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, sc, ev| commands::on_shortcut(app, sc, ev.state))
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_pack,
            commands::create_pack,
            commands::save_settings,
            commands::set_paused,
            commands::preview,
            commands::open_config_dir,
            commands::set_pack_enabled,
            commands::delete_pack,
            commands::templates,
            commands::install_template,
            commands::import_pack,
            commands::export_pack,
            commands::set_autostart,
            commands::set_hotkeys_suspended,
            commands::running_apps,
            commands::check_update,
            commands::install_update,
            commands::approve_commands,
            commands::altgr_conflict,
        ])
        .setup(|app| {
            let dir = app.path().app_config_dir()?;
            let paused = Arc::new(AtomicBool::new(false));
            let handle = app.handle().clone();
            let (h_err, h_focus) = (app.handle().clone(), app.handle().clone());
            let tx = engine::spawn(
                paused.clone(),
                engine::Io {
                    clipboard: Box::new(move || handle.clipboard().read_text().ok()),
                    on_error: Arc::new(move |e| commands::report_error(&h_err, e)),
                    on_focus: Box::new(move || commands::refresh_hotkeys(&h_focus)),
                    dir: dir.clone(),
                },
            );
            platform::start_hook(tx.clone());

            let pause_item =
                CheckMenuItem::with_id(app, "pause", "Pause", true, false, None::<&str>)?;
            let menu = Menu::with_items(
                app,
                &[
                    &MenuItem::with_id(app, "open", "Open KeySense", true, None::<&str>)?,
                    &pause_item,
                    &MenuItem::with_id(app, "reload", "Reload snippets", true, None::<&str>)?,
                    &MenuItem::with_id(app, "folder", "Open config folder", true, None::<&str>)?,
                    &PredefinedMenuItem::separator(app)?,
                    &MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?,
                ],
            )?;
            app.manage(AppState {
                dir,
                paused,
                tx,
                loaded: Mutex::default(),
                pause_item,
                hotkeys: Mutex::default(),
                active_hotkeys: Mutex::default(),
                hotkeys_suspended: AtomicBool::new(false),
            });
            commands::reload(app.handle());
            commands::watch(app.handle().clone());
            // Started by Windows at login: stay in the tray.
            if !std::env::args().any(|a| a == MINIMIZED) {
                show_main(app.handle());
            }

            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().cloned().expect("bundled icon"))
                .tooltip("KeySense")
                .menu(&menu)
                .on_menu_event(|app, ev| match ev.id().as_ref() {
                    "open" => show_main(app),
                    "pause" => {
                        let paused = app.state::<AppState>().paused.load(Ordering::Relaxed);
                        commands::set_paused_inner(app, !paused);
                    }
                    "reload" => commands::reload(app),
                    "folder" => {
                        let _ = commands::open_config_dir(app.clone());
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
