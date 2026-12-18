//! Updates to Sendbox through the updater plugin, as [`Updates`] decides:
//! checks against the latest GitHub Release's `latest.json` at launch and
//! every 24 hours while the Settings allow it, and when the user asks; the
//! tray menu offers an update found, and once the user agrees, Sendbox
//! downloads it, checks its signature against the update key in
//! `tauri.conf.json`, installs it and restarts.
//!
//! An automatic check that fails shows nothing: the next one comes an
//! hour later. A development build (`tauri dev`, `cargo run`) never
//! checks: installing would replace its build folder.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::{
    DialogExt, MessageDialogBuilder, MessageDialogButtons, MessageDialogKind,
};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Notify;

use crate::updates::{Release, Report, UpdateItem, Updates};
use crate::{codes, language, strings, tray, window};

/// How long a check may wait for GitHub before it fails.
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
/// How long downloading an update may take before it fails.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// The longest the schedule sleeps before it reads the clock again: its
/// timer stops while the Mac sleeps, the wall clock does not.
const LOOK_AGAIN_AFTER: Duration = Duration::from_secs(15 * 60);

impl Release for Update {
    fn version(&self) -> &str {
        &self.version
    }
}

/// The checks and their outcome, managed by the app.
struct Updater {
    updates: Mutex<Updates<Update>>,
    /// Wakes the schedule when the next automatic check may have moved.
    changed: Notify,
}

/// Checks for updates by itself from now on if `automatic`, as the
/// Settings say. Call it once the tray exists.
pub fn start(app: &AppHandle, automatic: bool) {
    app.manage(Updater {
        updates: Mutex::new(Updates::new(by_itself(automatic), SystemTime::now())),
        changed: Notify::new(),
    });
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let due = updates(&app).due();
            tokio::select! {
                () = until(due) => {
                    if updates(&app).start_due_check(SystemTime::now()) {
                        run_check(&app);
                    }
                }
                () = app.state::<Updater>().inner().changed.notified() => {}
            }
        }
    });
}

/// Lets Sendbox check by itself, or not, as the Settings now say.
pub fn set_automatic(app: &AppHandle, automatic: bool) {
    updates(app).set_automatic(by_itself(automatic));
    changed(app);
}

/// Whether Sendbox checks by itself, the Settings asking for `automatic`
/// checks: never in a development build.
fn by_itself(automatic: bool) -> bool {
    automatic && !tauri::is_dev()
}

/// "Check for updates…": checks at once, even with automatic checks off,
/// and tells the user what it found.
pub fn check_now(app: &AppHandle) {
    if tauri::is_dev() {
        let lang = language::current();
        dialog(app, strings::updater::development_build(lang))
            .title(strings::updater::check_for_updates_title(lang))
            .show(|_| {});
        return;
    }
    let start = updates(app).check_now();
    changed(app);
    if start {
        run_check(app);
    }
}

/// "Update to X.Y.Z…": asks the user to confirm, then installs `version`.
pub fn offer(app: &AppHandle, version: &str) {
    let current = app.package_info().version.to_string();
    let message = strings::updater::confirm(language::current(), version, &current);
    confirm_update(app, version, message);
}

fn confirm_update(app: &AppHandle, version: &str, message: String) {
    let lang = language::current();
    let version = version.to_owned();
    let confirmed = app.clone();
    dialog(app, message)
        .title(strings::updater::confirm_title(lang, &version))
        .buttons(MessageDialogButtons::OkCancelCustom(
            strings::updater::update_button(lang).to_owned(),
            strings::updater::later_button(lang).to_owned(),
        ))
        .show(move |update| {
            if update {
                install(&confirmed, &version);
            }
        });
}

/// Runs the check [`Updates`] started, then shows what it found.
fn run_check(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let found = check(&app).await;
        let report = updates(&app).checked(SystemTime::now(), found);
        changed(&app);
        if let Some(report) = report {
            tell(&app, report);
        }
    });
}

async fn check(app: &AppHandle) -> Result<Option<Update>, String> {
    let quitting = app.clone();
    app.updater_builder()
        .timeout(CHECK_TIMEOUT)
        // Windows only: installing launches the installer and ends Sendbox
        // at once, without the usual exit, which takes the Code off the
        // clipboard.
        .on_before_exit(move || {
            codes::close_clipboard(&quitting);
            quitting.cleanup_before_exit();
        })
        .build()
        .map_err(reason)?
        .check()
        .await
        .map_err(reason)
}

/// Installs `version`, if it is still the update found, then restarts
/// Sendbox. A failure leaves the running Sendbox as it was, and says so.
/// If a check found a newer update since the user agreed, it asks again,
/// for that one.
fn install(app: &AppHandle, version: &str) {
    let installing = updates(app).install(version);
    let Some(update) = installing else {
        let offered = updates(app).menu().update;
        if let Some(UpdateItem::Available(newer)) = offered {
            offer(app, &newer);
        }
        return;
    };
    changed(app);
    let app = app.clone();
    let version = version.to_owned();
    tauri::async_runtime::spawn(async move {
        match download_and_install(update).await {
            // Windows never gets here: the installer restarts Sendbox.
            Ok(()) => app.request_restart(),
            Err(reason) => {
                updates(&app).install_failed();
                changed(&app);
                let lang = language::current();
                dialog(
                    &app,
                    strings::updater::install_failed(lang, &version, reason),
                )
                .title(strings::updater::install_failed_title(lang))
                .kind(MessageDialogKind::Error)
                .show(|_| {});
            }
        }
    });
}

async fn download_and_install(mut update: Update) -> Result<(), String> {
    update.timeout = Some(DOWNLOAD_TIMEOUT);
    // Refused unless its signature verifies.
    let bytes = update.download(|_, _| {}, || {}).await.map_err(reason)?;
    // Installing moves files, and on macOS may wait for the user to allow
    // it with their password.
    tauri::async_runtime::spawn_blocking(move || update.install(bytes))
        .await
        .map_err(|error| error.to_string())?
        .map_err(reason)
}

/// Tells the user what the check they asked for found.
fn tell(app: &AppHandle, report: Report) {
    let lang = language::current();
    let current = app.package_info().version.to_string();
    match report {
        Report::UpToDate => {
            dialog(app, strings::updater::up_to_date(lang, &current))
                .title(strings::updater::up_to_date_title(lang))
                .show(|_| {});
        }
        Report::Available(version) => {
            let message = strings::updater::available(lang, &version, &current);
            confirm_update(app, &version, message);
        }
        Report::Failed(reason) => {
            dialog(app, strings::updater::check_failed(lang, reason))
                .title(strings::updater::check_for_updates_title(lang))
                .kind(MessageDialogKind::Error)
                .show(|_| {});
        }
    }
}

/// A dialog on the Inbox window: choosing a tray menu item does not bring
/// a menu-bar app to the front, so a dialog on its own could open behind
/// other apps. Its one button says OK in the language Sendbox speaks, not
/// the system's.
fn dialog(app: &AppHandle, message: impl Into<String>) -> MessageDialogBuilder<tauri::Wry> {
    window::show(app);
    let ok = strings::ok(language::current()).to_owned();
    let dialog = app
        .dialog()
        .message(message)
        .buttons(MessageDialogButtons::OkCustom(ok));
    match window::main_window(app) {
        Some(window) => dialog.parent(&window),
        None => dialog,
    }
}

/// Why the updater failed, in words for the user, in the language Sendbox
/// speaks now.
fn reason(error: tauri_plugin_updater::Error) -> String {
    use tauri_plugin_updater::Error;
    let lang = language::current();
    match error {
        Error::Reqwest(error) if error.is_timeout() => strings::updater::timed_out(lang).to_owned(),
        Error::Reqwest(error) if error.is_connect() => {
            strings::updater::unreachable(lang).to_owned()
        }
        Error::ReleaseNotFound => strings::updater::release_not_found(lang).to_owned(),
        // Shown in backticks otherwise.
        Error::Network(message) => message,
        Error::Minisign(_)
        | Error::Base64(_)
        | Error::SignatureUtf8(_)
        | Error::SignedVersionMismatch { .. }
        | Error::MissingSignedVersion => strings::updater::bad_signature(lang).to_owned(),
        // The sentence it goes into has its own full stop.
        error => error.to_string().trim_end_matches('.').to_owned(),
    }
}

/// After a change to [`Updates`]: the tray menu shows it, and the schedule
/// wakes, since the next automatic check may have moved.
fn changed(app: &AppHandle) {
    // Read on the main thread, as the tray applies it: a menu read here
    // could land after a newer one.
    tray::show_updates(app, |app| updates(app).menu());
    app.state::<Updater>().changed.notify_one();
}

fn updates(app: &AppHandle) -> MutexGuard<'_, Updates<Update>> {
    app.state::<Updater>()
        .inner()
        .updates
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Waits until `due`, reading the clock at least every
/// [`LOOK_AGAIN_AFTER`]; forever without a due time.
async fn until(due: Option<SystemTime>) {
    let Some(due) = due else {
        return std::future::pending().await;
    };
    let wait = due
        .duration_since(SystemTime::now())
        .unwrap_or(Duration::ZERO);
    tokio::time::sleep(wait.min(LOOK_AGAIN_AFTER)).await;
}
