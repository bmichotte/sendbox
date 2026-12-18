//! Every string the shell shows the user, in each language Sendbox speaks:
//! the tray, the Code notification, the dialogs and the errors the windows
//! show. A language more is a `match` arm more in each. The OS error text
//! some of them carry (`error`, `reason`) stays as the OS gives it.
//!
//! The French ones use the French terms of `GLOSSARY.md`, and the French
//! typography: a no-break space (`\u{a0}`) before `:`, `?` and `!`.

use std::fmt::Display;

use crate::language::Lang::{self, En, Fr};

/// The title of the Settings window.
pub fn settings_title(lang: Lang) -> &'static str {
    match lang {
        En => "Sendbox Settings",
        Fr => "Réglages de Sendbox",
    }
}

/// The button of a dialog that only informs.
pub fn ok(lang: Lang) -> &'static str {
    match lang {
        En | Fr => "OK",
    }
}

/// The tray menu and tooltip.
pub mod tray {
    use super::*;

    pub fn open(lang: Lang) -> &'static str {
        match lang {
            En => "Open",
            Fr => "Ouvrir",
        }
    }

    pub fn clear_all(lang: Lang) -> &'static str {
        match lang {
            En => "Clear all…",
            Fr => "Tout effacer…",
        }
    }

    pub fn settings(lang: Lang) -> &'static str {
        match lang {
            En => "Settings…",
            Fr => "Réglages…",
        }
    }

    pub fn check_for_updates(lang: Lang) -> &'static str {
        match lang {
            En => "Check for updates…",
            Fr => "Rechercher les mises à jour…",
        }
    }

    pub fn checking_for_updates(lang: Lang) -> &'static str {
        match lang {
            En => "Checking for updates…",
            Fr => "Recherche de mises à jour…",
        }
    }

    pub fn update_to(lang: Lang, version: &str) -> String {
        match lang {
            En => format!("Update to {version}…"),
            Fr => format!("Mettre à jour vers {version}…"),
        }
    }

    pub fn updating_to(lang: Lang, version: &str) -> String {
        match lang {
            En => format!("Updating to {version}…"),
            Fr => format!("Mise à jour vers {version}…"),
        }
    }

    pub fn quit(lang: Lang) -> &'static str {
        match lang {
            En => "Quit",
            Fr => "Quitter",
        }
    }

    pub fn port_in_use(lang: Lang, port: u16) -> String {
        match lang {
            En => format!("Port {port} in use"),
            Fr => format!("Port {port} déjà utilisé"),
        }
    }

    /// The Unread count in the tooltip, on Windows: never 0.
    #[cfg_attr(
        target_os = "macos",
        allow(dead_code, reason = "macOS shows the count as text")
    )]
    pub fn unread(lang: Lang, count: usize) -> String {
        match lang {
            En => format!("{count} unread"),
            Fr if count == 1 => "1 non lu".to_owned(),
            Fr => format!("{count} non lus"),
        }
    }
}

/// The notification of an Email with a Code.
pub mod codes {
    use super::*;

    pub fn no_sender(lang: Lang) -> &'static str {
        match lang {
            En => "(no sender)",
            Fr => "(sans expéditeur)",
        }
    }

    pub fn no_subject(lang: Lang) -> &'static str {
        match lang {
            En => "(no subject)",
            Fr => "(sans objet)",
        }
    }

    /// The notification's body: where the Code comes from, and whether it
    /// was `copied`.
    pub fn body(lang: Lang, sender: &str, subject: &str, copied: bool) -> String {
        match (lang, copied) {
            (En, false) => format!("From {sender}: {subject}"),
            (En, true) => format!("Copied to the clipboard. From {sender}: {subject}"),
            (Fr, false) => format!("De {sender}\u{a0}: {subject}"),
            (Fr, true) => format!("Copié dans le presse-papiers. De {sender}\u{a0}: {subject}"),
        }
    }
}

/// The Inbox: the core, and Clear all.
pub mod inbox {
    use super::*;

    /// Why the windows show no Email: the core could not start.
    pub fn not_capturing(lang: Lang, error: impl Display) -> String {
        match lang {
            En => format!("Sendbox could not start Capturing: {error}"),
            Fr => format!("Sendbox n'a pas pu commencer la capture\u{a0}: {error}"),
        }
    }

    pub fn clear_all_title(lang: Lang) -> &'static str {
        match lang {
            En => "Clear all Emails?",
            Fr => "Effacer tous les e-mails\u{a0}?",
        }
    }

    pub fn clear_all_message(lang: Lang) -> &'static str {
        match lang {
            En => "Delete every Email in the Inbox? This cannot be undone.",
            Fr => {
                "Supprimer tous les e-mails de la boîte de réception\u{a0}? \
                 Cette action est irréversible."
            }
        }
    }

    pub fn clear_all_button(lang: Lang) -> &'static str {
        match lang {
            En => "Clear all",
            Fr => "Tout effacer",
        }
    }

    pub fn cancel(lang: Lang) -> &'static str {
        match lang {
            En => "Cancel",
            Fr => "Annuler",
        }
    }

    pub fn not_cleared(lang: Lang, reason: impl Display) -> String {
        match lang {
            En => format!("The Inbox could not be cleared: {reason}"),
            Fr => format!("La boîte de réception n'a pas pu être vidée\u{a0}: {reason}"),
        }
    }
}

/// The Email detail and its attachments.
pub mod detail {
    use super::*;

    pub fn email_gone(lang: Lang) -> &'static str {
        match lang {
            En => "This Email is no longer in the Inbox.",
            Fr => "Cet e-mail n'est plus dans la boîte de réception.",
        }
    }

    pub fn attachment_gone(lang: Lang) -> &'static str {
        match lang {
            En => "This attachment is no longer in the Inbox.",
            Fr => "Cette pièce jointe n'est plus dans la boîte de réception.",
        }
    }

    pub fn not_saved(lang: Lang, error: impl Display) -> String {
        match lang {
            En => format!("Could not save the attachment: {error}"),
            Fr => format!("La pièce jointe n'a pas pu être enregistrée\u{a0}: {error}"),
        }
    }

    /// The title of the save dialog of an attachment. Its buttons are the
    /// OS's own, in the system's language.
    pub fn save_title(lang: Lang) -> &'static str {
        match lang {
            En => "Save the attachment",
            Fr => "Enregistrer la pièce jointe",
        }
    }

    /// The file name the save dialog suggests for an attachment without one.
    pub fn attachment_file_name(lang: Lang) -> &'static str {
        match lang {
            En => "attachment",
            Fr => "pièce jointe",
        }
    }
}

/// The Settings and launch at login.
pub mod settings {
    use super::*;

    pub fn not_saved(lang: Lang, error: impl Display) -> String {
        match lang {
            En => format!("Sendbox could not save its settings: {error}"),
            Fr => format!("Sendbox n'a pas pu enregistrer ses réglages\u{a0}: {error}"),
        }
    }

    /// Turning launch at login on (`enabled`) or off failed.
    pub fn launch_at_login_failed(lang: Lang, enabled: bool, error: impl Display) -> String {
        match (lang, enabled) {
            (En, true) => format!("Sendbox could not turn on launch at login: {error}"),
            (En, false) => format!("Sendbox could not turn off launch at login: {error}"),
            (Fr, true) => {
                format!("Sendbox n'a pas pu activer l'ouverture à la connexion\u{a0}: {error}")
            }
            (Fr, false) => {
                format!("Sendbox n'a pas pu désactiver l'ouverture à la connexion\u{a0}: {error}")
            }
        }
    }

    /// Reading whether Sendbox launches at login failed; only the
    /// autostart plugin can fail to tell.
    #[cfg_attr(target_os = "macos", allow(dead_code, reason = "macOS always tells"))]
    pub fn launch_at_login_unknown(lang: Lang, error: impl Display) -> String {
        match lang {
            En => format!("Sendbox could not tell whether it launches at login: {error}"),
            Fr => format!("Sendbox n'a pas pu savoir s'il s'ouvre à la connexion\u{a0}: {error}"),
        }
    }

    #[cfg_attr(
        not(target_os = "macos"),
        allow(dead_code, reason = "only macOS had a launch agent")
    )]
    pub fn legacy_agent_not_removed(lang: Lang, path: impl Display, error: impl Display) -> String {
        match lang {
            En => format!("Sendbox could not remove its old launch agent {path}: {error}"),
            Fr => format!(
                "Sendbox n'a pas pu supprimer son ancien agent de lancement {path}\u{a0}: {error}"
            ),
        }
    }
}

/// Checking for updates and installing them.
pub mod updater {
    use super::*;

    /// What updating does, as both update confirmations say.
    fn what_updating_does(lang: Lang) -> &'static str {
        match lang {
            En => {
                "Sendbox downloads the update, checks its signature, installs it and \
                 restarts. Capture stops for a moment."
            }
            Fr => {
                "Sendbox télécharge la mise à jour, vérifie sa signature, l'installe puis \
                 redémarre. La capture s'interrompt un instant."
            }
        }
    }

    pub fn development_build(lang: Lang) -> &'static str {
        match lang {
            En => "This development build of Sendbox does not update itself.",
            Fr => "Cette version de développement de Sendbox ne se met pas à jour.",
        }
    }

    /// The title of the dialogs of the user's check.
    pub fn check_for_updates_title(lang: Lang) -> &'static str {
        match lang {
            En => "Check for updates",
            Fr => "Rechercher les mises à jour",
        }
    }

    /// "Update to X.Y.Z…": the confirmation.
    pub fn confirm(lang: Lang, version: &str, current: &str) -> String {
        let does = what_updating_does(lang);
        match lang {
            En => format!("Update Sendbox to {version}? You have {current}.\n\n{does}"),
            Fr => format!(
                "Mettre à jour Sendbox vers la version {version}\u{a0}? Vous avez la \
                 version {current}.\n\n{does}"
            ),
        }
    }

    /// What the user's check found: a newer Sendbox, to confirm.
    pub fn available(lang: Lang, version: &str, current: &str) -> String {
        let does = what_updating_does(lang);
        match lang {
            En => {
                format!("Sendbox {version} is available. You have {current}.\n\nUpdate now? {does}")
            }
            Fr => format!(
                "Sendbox {version} est disponible. Vous avez la version {current}.\n\n\
                 Mettre à jour maintenant\u{a0}? {does}"
            ),
        }
    }

    pub fn confirm_title(lang: Lang, version: &str) -> String {
        match lang {
            En => format!("Update to {version}"),
            Fr => format!("Mettre à jour vers {version}"),
        }
    }

    pub fn update_button(lang: Lang) -> &'static str {
        match lang {
            En => "Update",
            Fr => "Mettre à jour",
        }
    }

    pub fn later_button(lang: Lang) -> &'static str {
        match lang {
            En => "Later",
            Fr => "Plus tard",
        }
    }

    pub fn up_to_date_title(lang: Lang) -> &'static str {
        match lang {
            En => "Sendbox is up to date",
            Fr => "Sendbox est à jour",
        }
    }

    pub fn up_to_date(lang: Lang, current: &str) -> String {
        match lang {
            En => format!("Sendbox {current} is the latest version."),
            Fr => format!("Sendbox {current} est la dernière version."),
        }
    }

    pub fn check_failed(lang: Lang, reason: impl Display) -> String {
        match lang {
            En => format!("Sendbox could not check for updates: {reason}."),
            Fr => format!("Sendbox n'a pas pu rechercher les mises à jour\u{a0}: {reason}."),
        }
    }

    pub fn install_failed_title(lang: Lang) -> &'static str {
        match lang {
            En => "Update failed",
            Fr => "Échec de la mise à jour",
        }
    }

    pub fn install_failed(lang: Lang, version: &str, reason: impl Display) -> String {
        match lang {
            En => format!("Sendbox could not update to {version}: {reason}. It goes on as it was."),
            Fr => format!(
                "Sendbox n'a pas pu se mettre à jour vers la version {version}\u{a0}: \
                 {reason}. Sendbox reste à sa version actuelle."
            ),
        }
    }

    /// Why a check or a download failed, in the sentences above.
    pub fn timed_out(lang: Lang) -> &'static str {
        match lang {
            En => "GitHub did not answer in time",
            Fr => "GitHub n'a pas répondu à temps",
        }
    }

    pub fn unreachable(lang: Lang) -> &'static str {
        match lang {
            En => "GitHub could not be reached; check your connection",
            Fr => "GitHub est injoignable, vérifiez votre connexion",
        }
    }

    pub fn release_not_found(lang: Lang) -> &'static str {
        match lang {
            En => "GitHub did not give the latest release",
            Fr => "GitHub n'a pas fourni la dernière version",
        }
    }

    pub fn bad_signature(lang: Lang) -> &'static str {
        match lang {
            En => "the update's signature does not match Sendbox's update key, so it was refused",
            Fr => {
                "la signature de la mise à jour ne correspond pas à la clé de mise à jour de \
                 Sendbox, elle a donc été refusée"
            }
        }
    }
}
