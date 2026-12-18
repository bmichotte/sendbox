//! What the shell does when the core Captures an Email with a Code: a
//! system notification titled with the Code, so the developer can read it
//! without opening the window, and, if the Settings say so, the Code on the
//! clipboard for a short while, ready to paste. Clicking the notification
//! opens the window on that Email. Emails without a Code never notify, so a
//! test suite sending hundreds of Emails does not flood the notifications.
//!
//! To report clicks, the notification plugin waits for each notification
//! on a thread of its own, until the user clicks or dismisses it (on
//! Windows, until the toast leaves the screen).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use sendbox_core::EmailSummary;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::{ActionPerformed, NotificationExt};

use crate::clipboard::{CodeClipboard, OsClipboard};
use crate::inbox::Core;
use crate::strings::codes as strings;
use crate::{core_events, language, window};

/// The clipboard and the Code Sendbox put on it, managed by the app.
type SharedClipboard = Mutex<CodeClipboard<OsClipboard>>;

/// Tells the Inbox window to open an Email; carries its id.
const OPEN_EMAIL: &str = "open-email";
/// Where a notification keeps the id of its Email.
const EMAIL_ID: &str = "emailId";

/// What to do with the Code of each Email Captured, as the Settings say.
/// Managed by the app; the Settings change it live.
pub struct CodeSettings {
    /// Whether to show a notification.
    notify: AtomicBool,
    /// Whether to put the Code on the clipboard.
    copy: AtomicBool,
}

impl CodeSettings {
    pub fn new(notify: bool, copy: bool) -> Self {
        Self {
            notify: AtomicBool::new(notify),
            copy: AtomicBool::new(copy),
        }
    }

    /// Takes on the `new` settings.
    pub fn update(&self, new: CodeSettings) {
        self.notify.store(new.notify(), Ordering::Relaxed);
        self.copy.store(new.copy(), Ordering::Relaxed);
    }

    fn notify(&self) -> bool {
        self.notify.load(Ordering::Relaxed)
    }

    fn copy(&self) -> bool {
        self.copy.load(Ordering::Relaxed)
    }
}

/// Notifies and copies each Code the core Captures from now on, as the
/// managed [`CodeSettings`] say, and takes each Code off the clipboard
/// when due. Call it as soon as the core started.
pub fn watch(app: &AppHandle) {
    #[allow(
        clippy::default_constructed_unit_structs,
        reason = "OsClipboard is a unit struct on Windows but has a field on macOS"
    )]
    let os_clipboard = OsClipboard::default();
    app.manage(SharedClipboard::new(CodeClipboard::new(os_clipboard)));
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
        loop {
            let due = clipboard(&app).due();
            tokio::select! {
                // Emails missed while falling behind go without a
                // notification nor a copy: they are hundreds anyway.
                email = core_events::next_capture(&mut events) => match email {
                    Some(email) => on_capture(&app, &email),
                    None => return,
                },
                () = until(due) => clipboard(&app).take_off_if_due(Instant::now()),
            }
        }
    });
}

/// Takes the Code off the clipboard right away and copies no more, as
/// Sendbox quits.
pub fn close_clipboard(app: &AppHandle) {
    if let Some(clipboard) = app.try_state::<SharedClipboard>() {
        lock(&clipboard).close();
    }
}

fn clipboard(app: &AppHandle) -> MutexGuard<'_, CodeClipboard<OsClipboard>> {
    lock(app.state::<SharedClipboard>().inner())
}

fn lock(clipboard: &SharedClipboard) -> MutexGuard<'_, CodeClipboard<OsClipboard>> {
    clipboard.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Waits until `due`, or forever without one.
async fn until(due: Option<Instant>) {
    match due {
        Some(due) => tokio::time::sleep_until(due.into()).await,
        None => std::future::pending().await,
    }
}

/// Copies `email`'s Code and shows it in a notification, if it has one and
/// the Settings ask for it.
fn on_capture(app: &AppHandle, email: &EmailSummary) {
    let Some(code) = &email.code else { return };
    let settings = app.state::<CodeSettings>();
    let copied = settings.copy() && clipboard(app).copy(code, Instant::now());
    if settings.notify() {
        notify(app, email, code, copied);
    }
}

/// Shows `code`, found in `email`, in a notification that says whether it
/// was `copied`, in the language Sendbox speaks now.
fn notify(app: &AppHandle, email: &EmailSummary, code: &str, copied: bool) {
    let lang = language::current();
    let sender = email.sender().unwrap_or(strings::no_sender(lang));
    let subject = email
        .subject
        .as_deref()
        .unwrap_or(strings::no_subject(lang));
    let body = strings::body(lang, sender, subject, copied);
    // An error is no reason to stop: the user may have denied notifications
    // to Sendbox in the OS, and nothing else depends on this one.
    let _ = app
        .notification()
        .builder()
        .title(code)
        .body(body)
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
