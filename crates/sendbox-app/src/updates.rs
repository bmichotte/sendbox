//! Updates to Sendbox: when to check for one, and what the tray and the
//! user see, kept free of the updater plugin. Sendbox checks at launch and
//! then 24 hours after each check (an hour after a failed one, as when it
//! launched at login before the network was up), while the Settings allow
//! it; the user
//! can also check at any time, and only the user's checks report their
//! result. An update found is offered in the tray menu, and nothing is
//! installed until the user agrees to that version.
//!
//! The shell runs the checks and the install, and tells [`Updates`] how
//! they went. Time is wall-clock time: on macOS the monotonic clock stops
//! while the Mac sleeps, and a laptop asleep every night would otherwise
//! check far less often than once a day.

use std::time::{Duration, SystemTime};

/// How long after a check Sendbox checks again by itself.
pub const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// How long after a failed check Sendbox tries again by itself.
pub const RETRY_AFTER: Duration = Duration::from_secs(60 * 60);

/// A newer Sendbox that a check found, ready to install.
pub trait Release {
    /// Its version, as the tray menu and the dialogs show it.
    fn version(&self) -> &str;
}

/// What the tray menu shows about updates.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Menu {
    pub update: Option<UpdateItem>,
    pub check: CheckItem,
}

/// The tray menu item of an update found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateItem {
    /// "Update to X.Y.Z…", carrying the version.
    Available(String),
    /// "Updating to X.Y.Z…", disabled while it downloads and installs.
    Installing(String),
}

/// The tray menu item that checks for updates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CheckItem {
    /// "Check for updates…"
    #[default]
    Ready,
    /// "Checking for updates…", disabled while the user's check runs.
    Checking,
    /// "Check for updates…", disabled while an update installs.
    Unavailable,
}

/// What the user's check found, to tell them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    UpToDate,
    /// A newer Sendbox, carrying its version.
    Available(String),
    /// The check failed, carrying why.
    Failed(String),
}

/// The checks for updates and their outcome, `U` being an update found.
pub struct Updates<U> {
    /// Whether the Settings let Sendbox check by itself.
    automatic: bool,
    /// When Sendbox next checks by itself, if it may.
    next_check: SystemTime,
    /// The check under way, if any.
    checking: Option<Check>,
    /// What the last check that worked found.
    found: Option<U>,
    /// Whether the update found is being installed.
    installing: bool,
}

/// A check under way.
struct Check {
    /// Whether the user asked for it, and so hears its result.
    asked_by_user: bool,
}

impl<U: Release + Clone> Updates<U> {
    /// No check made yet, `now` at launch: with `automatic` checks, the
    /// first is due at once.
    pub fn new(automatic: bool, now: SystemTime) -> Self {
        Self {
            automatic,
            next_check: now,
            checking: None,
            found: None,
            installing: false,
        }
    }

    /// When Sendbox checks by itself next: never while it may not, nor
    /// while a check runs or an update installs.
    pub fn due(&self) -> Option<SystemTime> {
        (self.automatic && self.checking.is_none() && !self.installing).then_some(self.next_check)
    }

    /// Starts the automatic check if it is due `now`. Whether the shell
    /// must run a check.
    pub fn start_due_check(&mut self, now: SystemTime) -> bool {
        if self.due().is_none_or(|due| due > now) {
            return false;
        }
        self.checking = Some(Check {
            asked_by_user: false,
        });
        true
    }

    /// The user asks for a check. Whether the shell must run one: a check
    /// already under way reports its result instead. None while an update
    /// installs.
    pub fn check_now(&mut self) -> bool {
        if self.installing {
            return false;
        }
        if let Some(check) = &mut self.checking {
            check.asked_by_user = true;
            return false;
        }
        self.checking = Some(Check {
            asked_by_user: true,
        });
        true
    }

    /// The check under way ended `now`, having `found` a newer Sendbox,
    /// none, or failed. A failed check leaves what an earlier one found,
    /// and is tried again sooner. What to tell the user, if they asked for
    /// this check.
    pub fn checked(&mut self, now: SystemTime, found: Result<Option<U>, String>) -> Option<Report> {
        let check = self.checking.take()?;
        self.next_check = now
            + if found.is_ok() {
                CHECK_EVERY
            } else {
                RETRY_AFTER
            };
        // What installs is what the user agreed to.
        if self.installing {
            return None;
        }
        let report = match found {
            Ok(Some(found)) => {
                let report = Report::Available(found.version().to_owned());
                self.found = Some(found);
                report
            }
            Ok(None) => {
                self.found = None;
                Report::UpToDate
            }
            Err(reason) => Report::Failed(reason),
        };
        check.asked_by_user.then_some(report)
    }

    /// The user agrees to install `version`: the update to install, if it
    /// is still the one found and none installs already.
    pub fn install(&mut self, version: &str) -> Option<U> {
        let found = self.found.as_ref()?;
        if self.installing || found.version() != version {
            return None;
        }
        self.installing = true;
        Some(found.clone())
    }

    /// The install failed: the running Sendbox goes on as it was, and the
    /// update is offered again.
    pub fn install_failed(&mut self) {
        self.installing = false;
    }

    /// Lets Sendbox check by itself, or not, from now on.
    pub fn set_automatic(&mut self, automatic: bool) {
        self.automatic = automatic;
    }

    /// What the tray menu shows: the update found, and whether a check the
    /// user asked for or an install is under way.
    pub fn menu(&self) -> Menu {
        let version = |found: &U| found.version().to_owned();
        Menu {
            update: self.found.as_ref().map(|found| {
                if self.installing {
                    UpdateItem::Installing(version(found))
                } else {
                    UpdateItem::Available(version(found))
                }
            }),
            check: match self.checking {
                _ if self.installing => CheckItem::Unavailable,
                Some(Check {
                    asked_by_user: true,
                }) => CheckItem::Checking,
                _ => CheckItem::Ready,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A release as the updater would find it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct FakeRelease(&'static str);

    impl Release for FakeRelease {
        fn version(&self) -> &str {
            self.0
        }
    }

    fn launch() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }

    #[test]
    fn with_automatic_checks_on_a_check_is_due_at_launch() {
        let updates = Updates::<FakeRelease>::new(true, launch());

        assert_eq!(updates.due(), Some(launch()));
    }

    fn hours(hours: u64) -> Duration {
        Duration::from_secs(hours * 60 * 60)
    }

    #[test]
    fn the_next_automatic_check_starts_24_hours_after_the_last_one_ended() {
        let mut updates = Updates::<FakeRelease>::new(true, launch());
        assert!(updates.start_due_check(launch()));
        let ended = launch() + Duration::from_secs(3);
        updates.checked(ended, Ok(None));

        assert!(!updates.start_due_check(ended + hours(23)));
        assert!(updates.start_due_check(ended + hours(24)));
    }

    #[test]
    fn a_failed_check_is_tried_again_an_hour_after_it_ended() {
        let mut updates = Updates::<FakeRelease>::new(true, launch());
        updates.start_due_check(launch());
        let ended = launch() + Duration::from_secs(3);
        updates.checked(ended, Err("offline".to_owned()));

        assert!(!updates.start_due_check(ended + Duration::from_secs(59 * 60)));
        assert!(updates.start_due_check(ended + hours(1)));
    }

    #[test]
    fn no_automatic_check_starts_while_one_runs() {
        let mut updates = Updates::<FakeRelease>::new(true, launch());
        updates.start_due_check(launch());

        assert_eq!(updates.due(), None);
        assert!(!updates.start_due_check(launch() + hours(25)));
    }

    #[test]
    fn with_automatic_checks_off_no_check_ever_starts() {
        let mut updates = Updates::<FakeRelease>::new(false, launch());

        assert_eq!(updates.due(), None);
        assert!(!updates.start_due_check(launch() + hours(24 * 30)));
    }

    #[test]
    fn turning_automatic_checks_off_stops_them() {
        let mut updates = Updates::<FakeRelease>::new(true, launch());

        updates.set_automatic(false);

        assert!(!updates.start_due_check(launch()));
    }

    #[test]
    fn turning_automatic_checks_on_checks_at_once_when_sendbox_has_not_checked_yet() {
        let mut updates = Updates::<FakeRelease>::new(false, launch());

        updates.set_automatic(true);

        assert!(updates.start_due_check(launch() + hours(1)));
    }

    #[test]
    fn turning_automatic_checks_on_waits_24_hours_after_the_last_check() {
        let mut updates = Updates::<FakeRelease>::new(true, launch());
        updates.start_due_check(launch());
        updates.checked(launch(), Ok(None));
        updates.set_automatic(false);

        updates.set_automatic(true);

        assert!(!updates.start_due_check(launch() + hours(23)));
        assert!(updates.start_due_check(launch() + hours(24)));
    }

    /// `updates` after an automatic check at launch that `found` this.
    fn checked_at_launch(found: Result<Option<FakeRelease>, String>) -> Updates<FakeRelease> {
        let mut updates = Updates::new(true, launch());
        updates.start_due_check(launch());
        updates.checked(launch(), found);
        updates
    }

    fn available(version: &str) -> Option<UpdateItem> {
        Some(UpdateItem::Available(version.to_owned()))
    }

    #[test]
    fn before_any_check_the_menu_offers_no_update() {
        let updates = Updates::<FakeRelease>::new(true, launch());

        assert_eq!(updates.menu().update, None);
    }

    #[test]
    fn an_update_an_automatic_check_found_is_offered_in_the_menu() {
        let updates = checked_at_launch(Ok(Some(FakeRelease("0.3.0"))));

        assert_eq!(updates.menu().update, available("0.3.0"));
    }

    #[test]
    fn a_failing_automatic_check_leaves_the_menu_as_it_was() {
        let mut updates = checked_at_launch(Ok(Some(FakeRelease("0.3.0"))));
        let next = launch() + hours(24);
        updates.start_due_check(next);

        updates.checked(next, Err("offline".to_owned()));

        assert_eq!(updates.menu().update, available("0.3.0"));
    }

    #[test]
    fn a_check_that_finds_sendbox_up_to_date_withdraws_the_offer() {
        let mut updates = checked_at_launch(Ok(Some(FakeRelease("0.3.0"))));
        let next = launch() + hours(24);
        updates.start_due_check(next);

        updates.checked(next, Ok(None));

        assert_eq!(updates.menu().update, None);
    }

    #[test]
    fn an_automatic_check_reports_nothing_to_the_user() {
        let mut updates = Updates::new(true, launch());
        updates.start_due_check(launch());

        assert_eq!(
            updates.checked(launch(), Ok(Some(FakeRelease("0.3.0")))),
            None
        );
    }

    #[test]
    fn the_users_check_reports_that_sendbox_is_up_to_date() {
        let mut updates = Updates::<FakeRelease>::new(true, launch());
        assert!(updates.check_now());

        assert_eq!(updates.checked(launch(), Ok(None)), Some(Report::UpToDate));
    }

    #[test]
    fn the_users_check_reports_the_update_it_found_and_the_menu_offers_it() {
        let mut updates = Updates::new(true, launch());
        updates.check_now();

        let report = updates.checked(launch(), Ok(Some(FakeRelease("0.3.0"))));

        assert_eq!(report, Some(Report::Available("0.3.0".to_owned())));
        assert_eq!(updates.menu().update, available("0.3.0"));
    }

    #[test]
    fn the_users_check_reports_why_it_failed() {
        let mut updates = Updates::<FakeRelease>::new(true, launch());
        updates.check_now();

        let report = updates.checked(launch(), Err("GitHub did not answer".to_owned()));

        assert_eq!(
            report,
            Some(Report::Failed("GitHub did not answer".to_owned()))
        );
    }

    #[test]
    fn the_user_can_check_with_automatic_checks_off() {
        let mut updates = Updates::<FakeRelease>::new(false, launch());

        assert!(updates.check_now());
        assert_eq!(updates.checked(launch(), Ok(None)), Some(Report::UpToDate));
    }

    #[test]
    fn the_users_check_during_an_automatic_one_reports_its_result_without_checking_twice() {
        let mut updates = Updates::<FakeRelease>::new(true, launch());
        updates.start_due_check(launch());

        assert!(!updates.check_now());
        assert_eq!(updates.checked(launch(), Ok(None)), Some(Report::UpToDate));
    }

    #[test]
    fn the_next_automatic_check_starts_24_hours_after_the_users_check() {
        let mut updates = Updates::<FakeRelease>::new(true, launch());
        updates.start_due_check(launch());
        updates.checked(launch(), Ok(None));
        let checked_by_user = launch() + hours(10);
        updates.check_now();
        updates.checked(checked_by_user, Ok(None));

        assert!(!updates.start_due_check(launch() + hours(24)));
        assert!(updates.start_due_check(checked_by_user + hours(24)));
    }

    #[test]
    fn the_menu_says_sendbox_is_checking_while_the_users_check_runs() {
        let mut updates = Updates::<FakeRelease>::new(true, launch());
        assert_eq!(updates.menu().check, CheckItem::Ready);

        updates.check_now();
        assert_eq!(updates.menu().check, CheckItem::Checking);

        updates.checked(launch(), Ok(None));
        assert_eq!(updates.menu().check, CheckItem::Ready);
    }

    #[test]
    fn an_automatic_check_leaves_the_check_item_as_it_is() {
        let mut updates = Updates::<FakeRelease>::new(true, launch());

        updates.start_due_check(launch());

        assert_eq!(updates.menu().check, CheckItem::Ready);
    }

    #[test]
    fn the_user_installs_the_update_they_agreed_to() {
        let mut updates = checked_at_launch(Ok(Some(FakeRelease("0.3.0"))));

        assert_eq!(updates.install("0.3.0"), Some(FakeRelease("0.3.0")));
    }

    #[test]
    fn an_update_found_since_the_user_agreed_is_not_installed() {
        let mut updates = checked_at_launch(Ok(Some(FakeRelease("0.3.1"))));

        assert_eq!(updates.install("0.3.0"), None);
        assert_eq!(updates.menu().update, available("0.3.1"));
    }

    #[test]
    fn with_no_update_found_nothing_is_installed() {
        let mut updates = checked_at_launch(Ok(None));

        assert_eq!(updates.install("0.3.0"), None);
    }

    #[test]
    fn while_an_update_installs_the_menu_says_so_and_nothing_else_can_start() {
        let mut updates = checked_at_launch(Ok(Some(FakeRelease("0.3.0"))));

        updates.install("0.3.0");

        let menu = updates.menu();
        assert_eq!(
            menu.update,
            Some(UpdateItem::Installing("0.3.0".to_owned()))
        );
        assert_eq!(menu.check, CheckItem::Unavailable);
        assert_eq!(updates.due(), None);
        assert!(!updates.start_due_check(launch() + hours(48)));
        assert!(!updates.check_now());
        assert_eq!(updates.install("0.3.0"), None);
    }

    #[test]
    fn a_check_that_ends_while_an_update_installs_changes_nothing() {
        let mut updates = Updates::new(true, launch());
        updates.check_now();
        updates.checked(launch(), Ok(Some(FakeRelease("0.3.0"))));
        updates.check_now();
        updates.install("0.3.0");

        assert_eq!(
            updates.checked(launch(), Ok(Some(FakeRelease("0.3.1")))),
            None
        );
        assert_eq!(
            updates.menu().update,
            Some(UpdateItem::Installing("0.3.0".to_owned()))
        );
    }

    #[test]
    fn after_a_failed_install_the_update_is_offered_again_and_checks_go_on() {
        let mut updates = checked_at_launch(Ok(Some(FakeRelease("0.3.0"))));
        updates.install("0.3.0");

        updates.install_failed();

        assert_eq!(updates.menu().update, available("0.3.0"));
        assert_eq!(updates.menu().check, CheckItem::Ready);
        assert_eq!(updates.due(), Some(launch() + hours(24)));
    }
}
