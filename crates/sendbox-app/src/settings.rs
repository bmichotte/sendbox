//! The Settings: what the user sets in the Settings window. They are kept as
//! JSON in the platform config directory, give the core its config at
//! startup, and are applied to the running core and the shell when they
//! change: a new port moves its listener at once, and turning automatic
//! update checks off stops them.
//!
//! Launch at login is not in the file: the OS keeps it (see `autostart.rs`).

use std::num::{NonZeroU16, NonZeroUsize};
use std::path::PathBuf;

use sendbox_core::{Config, CoreHandle, Listener};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::autostart::{self, LaunchAtLogin};
use crate::codes::CodeSettings;
use crate::inbox::Core;
use crate::updater;

const SETTINGS_FILE: &str = "settings.json";

/// Mirrors `Settings` in `ui/src/settings.ts`. A setting missing from the
/// file (one added in a later version, say) takes its default.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// The port apps send Emails to.
    smtp_port: NonZeroU16,
    /// The port agents connect to over MCP.
    mcp_port: NonZeroU16,
    /// The most Emails the Inbox keeps.
    retention_limit: NonZeroUsize,
    /// Whether an Email an agent reads over MCP becomes read.
    mcp_marks_read: bool,
    /// Whether Capturing an Email with a Code shows a system notification.
    notify_codes: bool,
    /// Whether Capturing an Email with a Code puts it on the clipboard for
    /// a short while.
    copy_codes: bool,
    /// Whether Sendbox checks for an update at launch and every 24 hours.
    check_for_updates: bool,
}

impl Default for Settings {
    /// The core's defaults, Code notifications on, Codes not copied (a
    /// copy replaces what the user had copied), and update checks on. A
    /// file from before update checks reads as on.
    fn default() -> Self {
        let defaults = Config::new(PathBuf::new());
        let port = |port| NonZeroU16::new(port).expect("a default port is not 0");
        Self {
            smtp_port: port(defaults.smtp_port),
            mcp_port: port(defaults.mcp_port),
            retention_limit: defaults.retention_limit,
            mcp_marks_read: defaults.mcp_marks_read,
            notify_codes: true,
            copy_codes: false,
            check_for_updates: true,
        }
    }
}

impl Settings {
    /// The config to start the core with: these settings, with the Inbox
    /// in the platform local data directory.
    pub fn core_config(&self, app: &AppHandle) -> tauri::Result<Config> {
        Ok(self.config(app.path().app_local_data_dir()?))
    }

    /// What to do with the Code of each Email Captured, as these settings say.
    pub fn code_settings(&self) -> CodeSettings {
        CodeSettings::new(self.notify_codes, self.copy_codes)
    }

    /// Whether Sendbox checks for updates by itself.
    pub fn check_for_updates(&self) -> bool {
        self.check_for_updates
    }

    /// The core config these settings give, with the Inbox in `data_dir`.
    fn config(&self, data_dir: PathBuf) -> Config {
        Config {
            smtp_port: self.smtp_port.get(),
            mcp_port: self.mcp_port.get(),
            retention_limit: self.retention_limit,
            mcp_marks_read: self.mcp_marks_read,
            ..Config::new(data_dir)
        }
    }

    /// Applies these settings to a running core, without restarting it. A
    /// port in use is not an error here: its listener says so, and the tray
    /// and the windows show it. A listener already on its port is left alone.
    async fn apply(&self, core: &CoreHandle) -> Result<(), sendbox_core::Error> {
        core.set_port(Listener::Smtp, self.smtp_port.get()).await;
        core.set_port(Listener::Mcp, self.mcp_port.get()).await;
        core.set_mcp_marks_read(self.mcp_marks_read);
        core.set_retention_limit(self.retention_limit).await
    }
}

fn settings_path(app: &AppHandle) -> tauri::Result<PathBuf> {
    Ok(app.path().app_config_dir()?.join(SETTINGS_FILE))
}

/// The saved settings. A missing or unreadable file gives the defaults, so
/// that Sendbox always starts.
pub fn load(app: &AppHandle) -> Settings {
    settings_path(app)
        .ok()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn save(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let path = settings_path(app).map_err(|error| error.to_string())?;
    let json = serde_json::to_vec_pretty(settings).map_err(|error| error.to_string())?;
    // Written aside then renamed over the old file, so that a crash never
    // leaves a half-written one behind.
    let written = path.with_extension("json.tmp");
    let write = || -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&written, json)?;
        std::fs::rename(&written, &path)
    };
    write().map_err(|error| format!("Sendbox could not save its settings: {error}"))
}

/// The saved settings.
#[tauri::command]
pub async fn get_settings(app: AppHandle) -> Settings {
    load(&app)
}

/// Saves `settings` and applies them at once: a new port moves its
/// listener, a lower Retention limit prunes the Inbox, the next Code
/// notifies and is copied or not, and update checks start or stop.
#[tauri::command]
pub async fn set_settings(
    app: AppHandle,
    core: State<'_, Core>,
    codes: State<'_, CodeSettings>,
    settings: Settings,
) -> Result<(), String> {
    save(&app, &settings)?;
    codes.update(settings.code_settings());
    updater::set_automatic(&app, settings.check_for_updates);
    // Without a running core, the settings apply when it next starts.
    if let Core::Running(core) = &*core {
        settings
            .apply(core)
            .await
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Whether Sendbox starts when the user logs in, as the OS has it.
#[tauri::command]
pub async fn launch_at_login(app: AppHandle) -> Result<LaunchAtLogin, String> {
    autostart::get(&app)
}

#[tauri::command]
pub async fn set_launch_at_login(app: AppHandle, enabled: bool) -> Result<(), String> {
    autostart::set(&app, enabled)
}
