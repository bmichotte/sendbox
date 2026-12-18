//! Sendbox: the thin Tauri shell around the core. It lives in the menu bar
//! (macOS) / notification area (Windows), owns the window, and bridges the
//! core handle to the React UI. All Email behaviour lives in `sendbox-core`;
//! the shell keeps what talks to the desktop: notifications, the clipboard,
//! launch at login, updates.

// No console window next to the app on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autostart;
mod badge;
mod clipboard;
mod codes;
mod core_events;
mod detail;
mod inbox;
mod language;
mod listeners;
mod settings;
mod strings;
mod tray;
mod updater;
mod updates;
mod window;

use tauri::{AppHandle, Manager, RunEvent, WindowEvent};
use tauri_plugin_window_state::StateFlags;

fn main() {
    let app = tauri::Builder::default()
        // Registered first so a second instance exits before doing anything else.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            window::show(app);
        }))
        .plugin(
            tauri_plugin_window_state::Builder::default()
                // Not VISIBLE: the window stays hidden at launch, like any tray app.
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION)
                // The Settings window opens centred, at its fixed size.
                .with_denylist(&[window::SETTINGS])
                .build(),
        )
        // Save dialogs for attachments and Clear all confirmations; only Rust
        // shows them, so the window gets no dialog permission.
        .plugin(tauri_plugin_dialog::init())
        // The notification of an Email with a Code; only Rust shows them too.
        .plugin(tauri_plugin_notification::init())
        // Updates, checked and installed from Rust only: the windows get no
        // updater permission.
        .plugin(tauri_plugin_updater::Builder::new().build());
    // Launch at login, off until the user turns it on in Settings. macOS
    // needs no plugin: Sendbox asks the system itself (autostart.rs).
    #[cfg(not(target_os = "macos"))]
    let app = app.plugin(tauri_plugin_autostart::Builder::new().build());
    let app = app
        .invoke_handler(tauri::generate_handler![
            inbox::list_emails,
            inbox::tabs,
            inbox::delete_email,
            inbox::clear_all,
            detail::get_email,
            detail::save_attachment,
            settings::get_settings,
            settings::set_settings,
            settings::launch_at_login,
            settings::set_launch_at_login,
            listeners::listeners,
            language::language
        ])
        .setup(|app| {
            // No Dock icon. `LSUIElement` in Info.plist avoids the flash at launch
            // of a bundled app; this covers `tauri dev`, which runs a bare binary.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);
            #[cfg(target_os = "macos")]
            app.set_menu(window::macos_app_menu(app.handle())?)?;
            let settings = settings::load(app.handle());
            // First: everything shown from here on speaks it.
            language::set(app.handle(), settings.language());
            app.manage(settings.code_settings());
            // The tray first, so that it shows the Unread count from the start.
            tray::create(app.handle())?;
            inbox::start(app.handle(), settings.core_config(app.handle())?);
            codes::watch(app.handle());
            // Once the tray and the core exist: the tray shows a port in use
            // from the start.
            listeners::watch(app.handle());
            updater::start(app.handle(), settings.check_for_updates());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing (close button, Cmd+W, Alt+F4) only hides: Capture goes on.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("Sendbox failed to build its Tauri app");

    app.run(on_run_event);
}

fn on_run_event(app: &AppHandle, event: RunEvent) {
    match event {
        // Only the tray menu's Quit exits, with an explicit code.
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        // Launching the app again from Finder while it runs.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => window::show(app),
        // Quitting does not wait for the Code to come off the clipboard.
        RunEvent::Exit => codes::close_clipboard(app),
        _ => {}
    }
}
