//! The menu bar / notification-area icon: left-click toggles the window,
//! right-click opens the menu. It shows how many Emails are Unread and,
//! while a port is in use, an error state: a badge on the icon, and the
//! menu and tooltip say which port. The menu offers an update found, and
//! checks for one. It speaks the current language, and says everything
//! again when it changes.

use std::sync::{Mutex, PoisonError};

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::updates::{self, CheckItem, UpdateItem};
use crate::{badge, inbox, language, strings, updater, window};

const TRAY: &str = "main";

const OPEN: &str = "open";
const CLEAR_ALL: &str = "clear-all";
const SETTINGS: &str = "settings";
const CHECK_FOR_UPDATES: &str = "check-for-updates";
/// Followed by the version the item offers.
const UPDATE_TO: &str = "update-to-";
const QUIT: &str = "quit";

/// What the tray shows, kept whole: on Windows the Unread count and the
/// error state share the icon and the tooltip, so each change redraws both.
/// Only the main thread uses it: see [`update`].
#[derive(Default)]
struct TrayState {
    unread: usize,
    ports_in_use: Vec<u16>,
    updates: updates::Menu,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    app.manage(Mutex::new(TrayState::default()));
    let tray = TrayIconBuilder::with_id(TRAY)
        .tooltip("Sendbox")
        .menu(&menu(app, &TrayState::default())?)
        .show_menu_on_left_click(false)
        // Hears the menu's items whichever menu was put up since.
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN => window::show(app),
            CLEAR_ALL => inbox::ask_to_clear_all(app),
            SETTINGS => window::show_settings(app),
            CHECK_FOR_UPDATES => updater::check_now(app),
            QUIT => app.exit(0),
            id => {
                if let Some(version) = id.strip_prefix(UPDATE_TO) {
                    updater::offer(app, version);
                }
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::toggle(tray.app_handle());
            }
        });

    // macOS draws a black-and-alpha template icon in the menu bar's own
    // colours; Windows shows the full-colour app icon.
    #[cfg(target_os = "macos")]
    let tray = tray.icon(template_icon()).icon_as_template(true);
    #[cfg(not(target_os = "macos"))]
    let tray = tray.icon(app_icon());

    tray.build(app)?;
    Ok(())
}

/// The tray menu, with a "Port N in use" line atop it for each port in use,
/// then the update found, if any.
fn menu(app: &AppHandle, state: &TrayState) -> tauri::Result<Menu<tauri::Wry>> {
    let lang = language::current();
    let menu = Menu::new(app)?;
    for port in &state.ports_in_use {
        // Disabled: it only informs.
        let id = format!("port-{port}-in-use");
        menu.append(&MenuItem::with_id(
            app,
            id,
            strings::tray::port_in_use(lang, *port),
            false,
            None::<&str>,
        )?)?;
    }
    if let Some(update) = &state.updates.update {
        // The ellipsis says a confirmation comes first.
        let item = match update {
            UpdateItem::Available(version) => MenuItem::with_id(
                app,
                format!("{UPDATE_TO}{version}"),
                strings::tray::update_to(lang, version),
                true,
                None::<&str>,
            )?,
            // Disabled: it only informs.
            UpdateItem::Installing(version) => MenuItem::with_id(
                app,
                "updating",
                strings::tray::updating_to(lang, version),
                false,
                None::<&str>,
            )?,
        };
        menu.append(&item)?;
    }
    if !state.ports_in_use.is_empty() || state.updates.update.is_some() {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    let (check, can_check) = match state.updates.check {
        CheckItem::Ready => (strings::tray::check_for_updates(lang), true),
        CheckItem::Checking => (strings::tray::checking_for_updates(lang), false),
        CheckItem::Unavailable => (strings::tray::check_for_updates(lang), false),
    };
    let item = |id, text, enabled| MenuItem::with_id(app, id, text, enabled, None::<&str>);
    menu.append_items(&[
        &item(OPEN, strings::tray::open(lang), true)?,
        // The ellipsis says a confirmation comes first.
        &item(CLEAR_ALL, strings::tray::clear_all(lang), true)?,
        &item(SETTINGS, strings::tray::settings(lang), true)?,
        &item(CHECK_FOR_UPDATES, check, can_check)?,
        &PredefinedMenuItem::separator(app)?,
        &item(QUIT, strings::tray::quit(lang), true)?,
    ])?;
    Ok(menu)
}

/// Shows how many Emails are `unread`, and nothing more at 0. macOS shows
/// the count as text next to the menu bar icon; Windows cannot put text next
/// to a tray icon, so it draws the count on the icon and says it in the
/// tooltip.
pub fn show_unread_count(app: &AppHandle, unread: usize) {
    update(app, move |_, tray, state| {
        state.unread = unread;
        #[cfg(target_os = "macos")]
        tray.set_title((unread > 0).then(|| unread.to_string()))?;
        #[cfg(not(target_os = "macos"))]
        show_on_icon(tray, state)?;
        Ok(())
    });
}

/// Shows the error state while `ports` are in use, or clears it when there
/// are none.
pub fn show_ports_in_use(app: &AppHandle, ports: Vec<u16>) {
    update(app, move |app, tray, state| {
        state.ports_in_use = ports;
        tray.set_menu(Some(menu(app, state)?))?;
        #[cfg(target_os = "macos")]
        {
            let mut icon = template_icon();
            if !state.ports_in_use.is_empty() {
                // Only alpha counts in a template: an opaque badge, its "!" a hole.
                icon = badge::with_error_badge(&icon, [0, 0, 0, 0xFF], badge::CLEAR);
            }
            // `set_icon` would drop the template flag.
            tray.set_icon_with_as_template(Some(icon), true)?;
            tray.set_tooltip(Some(tooltip(state)))?;
        }
        #[cfg(not(target_os = "macos"))]
        show_on_icon(tray, state)?;
        Ok(())
    });
}

/// Shows the update found, if any, and whether a check or an install is
/// under way, in the menu, as `updates` says when the main thread gets to
/// it.
pub fn show_updates(
    app: &AppHandle,
    updates: impl FnOnce(&AppHandle) -> updates::Menu + Send + 'static,
) {
    update(app, move |app, tray, state| {
        state.updates = updates(app);
        tray.set_menu(Some(menu(app, state)?))
    });
}

/// Says the menu and the tooltip again, in the language Sendbox speaks now.
pub fn show_language(app: &AppHandle) {
    update(app, |app, tray, state| {
        tray.set_menu(Some(menu(app, state)?))?;
        tray.set_tooltip(Some(tooltip(state)))
    });
}

/// Makes `change` to the tray and to what it shows on the main thread: at
/// once from the main thread, otherwise as soon as the main thread is free,
/// without waiting for it. Changes show in the order they were made.
///
/// Off the main thread, each tray call waits for the main thread to make it,
/// so a thread holding the lock on what the tray shows while it calls the
/// tray could wait forever on a main thread waiting for that lock. Only the
/// main thread ever takes the lock.
fn update(
    app: &AppHandle,
    change: impl FnOnce(&AppHandle, &TrayIcon, &mut TrayState) -> tauri::Result<()> + Send + 'static,
) {
    let app = app.clone();
    let on_main_thread = app.clone();
    // A failed change leaves the tray as it was: there is nobody to tell.
    let _ = on_main_thread.run_on_main_thread(move || {
        let Some(tray) = app.tray_by_id(TRAY) else {
            return;
        };
        let state = app.state::<Mutex<TrayState>>();
        let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = change(&app, &tray, &mut state);
    });
}

/// The Windows icon and tooltip: the error state takes the icon over the
/// Unread count, which the tooltip still gives.
#[cfg(not(target_os = "macos"))]
fn show_on_icon(tray: &TrayIcon, state: &TrayState) -> tauri::Result<()> {
    let icon = if !state.ports_in_use.is_empty() {
        badge::with_error_badge(&app_icon(), [0xDC, 0x26, 0x26, 0xFF], [0xFF; 4])
    } else if state.unread > 0 {
        badge::with_count(&app_icon(), state.unread)
    } else {
        app_icon()
    };
    tray.set_icon(Some(icon))?;
    tray.set_tooltip(Some(tooltip(state)))
}

/// The ports in use, then (on Windows, which has no tray title) the Unread
/// count, in the language Sendbox speaks now; just "Sendbox" when there is
/// neither.
fn tooltip(state: &TrayState) -> String {
    let lang = language::current();
    #[cfg_attr(target_os = "macos", allow(unused_mut))]
    let mut lines: Vec<String> = state
        .ports_in_use
        .iter()
        .map(|port| strings::tray::port_in_use(lang, *port))
        .collect();
    #[cfg(not(target_os = "macos"))]
    if state.unread > 0 {
        lines.push(strings::tray::unread(lang, state.unread));
    }
    if lines.is_empty() {
        "Sendbox".to_owned()
    } else {
        lines.join(", ")
    }
}

#[cfg(target_os = "macos")]
fn template_icon() -> Image<'static> {
    tauri::include_image!("icons/tray-template.png")
}

/// The app icon the Windows tray shows, and draws the Unread count on. A
/// fixed image, rather than the window icon, whose size follows the display
/// scale.
#[cfg(not(target_os = "macos"))]
fn app_icon() -> Image<'static> {
    tauri::include_image!("icons/32x32.png")
}
