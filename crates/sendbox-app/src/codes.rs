//! What the shell does when the core Captures an Email with a Code: a
//! system notification titled with the Code, so the developer can read it
//! without opening the window. Clicking it opens the window on that Email.
//! Emails without a Code never notify, so a test suite sending hundreds of
//! Emails does not flood the notifications.
//!
//! To report clicks, the notification plugin waits for each notification
//! on a thread of its own, until the user clicks or dismisses it (on
//! Windows, until the toast leaves the screen).

use std::sync::atomic::{AtomicBool, Ordering};

use sendbox_core::EmailSummary;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::{ActionPerformed, NotificationExt};

use crate::inbox::Core;
use crate::{core_events, window};

/// Tells the Inbox window to open an Email; carries its id.
const OPEN_EMAIL: &str = "open-email";
/// Where a notification keeps the id of its Email.
const EMAIL_ID: &str = "emailId";

/// What to do with the Code of each Email Captured, as the Settings say.
/// Managed by the app; the Settings change it live.
pub struct CodeSettings {
    /// Whether to show a notification.
    notify: AtomicBool,
}

impl CodeSettings {
    pub fn new(notify: bool) -> Self {
        Self {
            notify: AtomicBool::new(notify),
        }
    }

    pub fn set_notify(&self, notify: bool) {
        self.notify.store(notify, Ordering::Relaxed);
    }

    fn notify(&self) -> bool {
        self.notify.load(Ordering::Relaxed)
    }
}

/// Shows a notification for each Email with a Code the core Captures from
/// now on, as the managed [`CodeSettings`] say. Call it as soon as the core
/// started.
pub fn watch(app: &AppHandle) {
    // Before any notification: one shown earlier would report no click.
    let clicked = app.clone();
    let _ = app
        .notification()
        .on_action(move |action| open_email(&clicked, action));
    let Ok(core) = app.state::<Core>().inner().handle() else {
        return;
    };
    let mut events = core.subscribe();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        // Emails missed while falling behind go without a notification:
        // they are hundreds anyway.
        while let Some(email) = core_events::next_capture(&mut events).await {
            notify(&app, &email);
        }
    });
}

/// Shows `email`'s Code in a notification, if it has one and the Settings
/// ask for it.
fn notify(app: &AppHandle, email: &EmailSummary) {
    let Some(code) = &email.code else { return };
    if !app.state::<CodeSettings>().notify() {
        return;
    }
    let sender = email.sender().unwrap_or("(no sender)");
    let subject = email.subject.as_deref().unwrap_or("(no subject)");
    // An error is no reason to stop: the user may have denied notifications
    // to Sendbox in the OS, and nothing else depends on this one.
    let _ = app
        .notification()
        .builder()
        .title(code)
        .body(format!("From {sender}: {subject}"))
        .extra(EMAIL_ID, email.id.0)
        .show();
}

/// Opens the window on the Email of the notification the user clicked.
fn open_email(app: &AppHandle, action: &ActionPerformed) {
    if action.action_id() != "tap" {
        return;
    }
    let id = action
        .notification()
        .and_then(|notification| notification.extra().get(EMAIL_ID))
        .and_then(|id| id.as_i64());
    if let Some(id) = id {
        window::show(app);
        let _ = app.emit_to(window::MAIN, OPEN_EMAIL, id);
    }
}
