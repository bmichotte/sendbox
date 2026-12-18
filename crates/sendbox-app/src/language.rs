//! The language Sendbox speaks, decided here for the shell and both
//! windows alike: the one chosen in Settings, or with System, the OS
//! preferred language if Sendbox speaks it, English otherwise. The windows
//! ask for it and hear when it changes; the shell's own strings, in
//! `strings.rs`, read it each time they are shown.

use std::sync::{PoisonError, RwLock};

use serde::{Deserialize, Deserializer, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::{strings, tray, window};

/// Tells the windows the language changed; carries the new [`Lang`].
const LANGUAGE_CHANGED: &str = "language-changed";

/// The language Sendbox speaks now. One per app, so the shell and both
/// windows always agree; a static rather than managed state because the
/// errors the shell words for the windows are worded where no `AppHandle`
/// is at hand (the core not running, a failed update check).
static CURRENT: RwLock<Lang> = RwLock::new(Lang::En);

/// A language Sendbox speaks, serialized as its code. Mirrors `Lang` in
/// `ui/src/language.tsx`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    En,
    Fr,
}

impl Lang {
    /// The language whose code is `code`, if Sendbox speaks it.
    fn of_code(code: &str) -> Option<Lang> {
        match code {
            "en" => Some(Lang::En),
            "fr" => Some(Lang::Fr),
            _ => None,
        }
    }

    /// The language of `locale` (`fr`, `fr-BE`, `fr_CA`), if Sendbox
    /// speaks it.
    fn of_locale(locale: &str) -> Option<Lang> {
        Lang::of_code(locale.split(['-', '_']).next()?)
    }
}

/// The Language setting: `"system"`, or the code of the language chosen.
/// Mirrors `LanguageSetting` in `ui/src/settings.ts`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LanguageSetting {
    /// The OS preferred language.
    #[default]
    System,
    /// This language, whatever the OS's.
    #[serde(untagged)]
    Chosen(Lang),
}

impl<'de> Deserialize<'de> for LanguageSetting {
    /// A language this version does not speak (saved by a later one, say)
    /// reads as System, rather than making the whole settings file
    /// unreadable.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let code = String::deserialize(deserializer)?;
        Ok(Lang::of_code(&code).map_or(LanguageSetting::System, LanguageSetting::Chosen))
    }
}

/// The language `setting` gives, `os_locale` being the OS preferred
/// language, if it has one.
pub fn resolve(setting: LanguageSetting, os_locale: Option<&str>) -> Lang {
    match setting {
        LanguageSetting::Chosen(lang) => lang,
        LanguageSetting::System => os_locale.and_then(Lang::of_locale).unwrap_or(Lang::En),
    }
}

/// The language Sendbox speaks now.
pub fn current() -> Lang {
    *CURRENT.read().unwrap_or_else(PoisonError::into_inner)
}

/// Speaks the language `setting` gives from now on. Call it at setup,
/// before the tray exists, then each time the setting changes: the
/// windows, the tray menu and the Settings window title follow at once,
/// and notifications and dialogs shown afterwards are in it.
pub fn set(app: &AppHandle, setting: LanguageSetting) {
    let lang = resolve(setting, sys_locale::get_locale().as_deref());
    let mut current = CURRENT.write().unwrap_or_else(PoisonError::into_inner);
    let previous = std::mem::replace(&mut *current, lang);
    // Told while still locked: of two changes made at once, the windows
    // hear the last one last.
    if let Some(settings) = app.get_webview_window(window::SETTINGS) {
        let _ = settings.set_title(strings::settings_title(lang));
    }
    if lang != previous {
        let _ = app.emit(LANGUAGE_CHANGED, lang);
    }
    drop(current);
    // The tray reads the language when the main thread gets to it, so it
    // always shows the latest.
    if lang != previous {
        tray::show_language(app);
    }
}

/// The language the windows speak.
#[tauri::command]
pub fn language() -> Lang {
    current()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_on_a_belgian_french_system_is_french() {
        assert_eq!(resolve(LanguageSetting::System, Some("fr-BE")), Lang::Fr);
    }

    #[test]
    fn system_on_a_canadian_french_system_written_with_an_underscore_is_french() {
        assert_eq!(resolve(LanguageSetting::System, Some("fr_CA")), Lang::Fr);
    }

    #[test]
    fn system_on_any_other_language_is_english() {
        assert_eq!(resolve(LanguageSetting::System, Some("en-US")), Lang::En);
        assert_eq!(resolve(LanguageSetting::System, Some("de-DE")), Lang::En);
    }

    #[test]
    fn system_without_an_os_language_is_english() {
        assert_eq!(resolve(LanguageSetting::System, None), Lang::En);
    }

    #[test]
    fn system_on_a_language_whose_code_only_starts_like_french_is_english() {
        // North Frisian.
        assert_eq!(resolve(LanguageSetting::System, Some("frr-DE")), Lang::En);
    }

    #[test]
    fn a_chosen_language_wins_over_the_systems() {
        let english = LanguageSetting::Chosen(Lang::En);
        let french = LanguageSetting::Chosen(Lang::Fr);

        assert_eq!(resolve(english, Some("fr-BE")), Lang::En);
        assert_eq!(resolve(french, Some("en-US")), Lang::Fr);
        assert_eq!(resolve(french, None), Lang::Fr);
    }
}
