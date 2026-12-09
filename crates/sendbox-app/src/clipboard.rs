//! A Code on the clipboard for a short while, the way a password manager
//! does it: Sendbox puts the Code there, then takes it off after
//! [`KEEP_FOR`] and puts back what the user had copied before. It leaves
//! the clipboard alone if the user copied something else meanwhile, which
//! it knows from the OS's change counter rather than by comparing contents.

use std::time::{Duration, Instant};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
pub use macos::OsClipboard;
#[cfg(windows)]
pub use windows::OsClipboard;

/// How long a Code stays on the clipboard.
pub const KEEP_FOR: Duration = Duration::from_secs(90);

/// The clipboard could not be written.
#[derive(Debug)]
pub struct Unavailable;

/// The system clipboard, as [`CodeClipboard`] needs it.
pub trait Clipboard {
    /// A counter the OS moves on each time anything is written to the
    /// clipboard, by any app.
    fn change_count(&self) -> i64;
    /// The text on the clipboard, to put back later: `None` when it holds
    /// something else, nothing, or text marked as secret (a password a
    /// password manager copied, say).
    fn text(&self) -> Option<String>;
    /// Puts `code` on the clipboard, kept out of other devices and of
    /// clipboard history.
    fn write_code(&mut self, code: &str) -> Result<(), Unavailable>;
    /// Puts `text` back on the clipboard.
    fn write_text(&mut self, text: &str) -> Result<(), Unavailable>;
    /// Empties the clipboard.
    fn clear(&mut self) -> Result<(), Unavailable>;
}

/// The clipboard, and the Code Sendbox put on it, if any.
pub struct CodeClipboard<C> {
    clipboard: C,
    copied: Option<CopiedCode>,
    /// Whether Sendbox is quitting: no more Codes are copied.
    closed: bool,
}

/// A Code Sendbox put on the clipboard.
struct CopiedCode {
    /// What to put back once the Code comes off: the text the user had
    /// copied before, if any.
    before: Option<String>,
    /// The clipboard's change count right after the Code was written: once
    /// it moves on, the clipboard holds something else.
    change_count: i64,
    /// When the Code comes off.
    due: Instant,
}

impl<C: Clipboard> CodeClipboard<C> {
    pub fn new(clipboard: C) -> Self {
        Self {
            clipboard,
            copied: None,
            closed: false,
        }
    }

    /// Puts `code` on the clipboard, `now`, until [`KEEP_FOR`] later.
    /// Whether it is there.
    pub fn copy(&mut self, code: &str, now: Instant) -> bool {
        if self.closed {
            return false;
        }
        // While the previous Code is still there, what the user had before
        // it is still what to put back; once they copied something else,
        // that is.
        let before = match &self.copied {
            Some(previous) if self.holds(previous) => previous.before.clone(),
            _ => self.clipboard.text(),
        };
        let untouched = self.clipboard.change_count();
        if self.clipboard.write_code(code).is_err() {
            // Failing before writing anything leaves the previous Code, if
            // any, to come off on time; failing halfway leaves no Code to
            // take off later, so what the user had comes back at once.
            if self.clipboard.change_count() != untouched {
                self.copied = None;
                self.restore(before.as_deref());
            }
            return false;
        }
        self.copied = Some(CopiedCode {
            before,
            change_count: self.clipboard.change_count(),
            due: now + KEEP_FOR,
        });
        true
    }

    /// When the Code on the clipboard is due to come off, if there is one.
    pub fn due(&self) -> Option<Instant> {
        self.copied.as_ref().map(|copied| copied.due)
    }

    /// Takes the Code off the clipboard if it is due to come off `now`.
    pub fn take_off_if_due(&mut self, now: Instant) {
        if let Some(copied) = self.copied.take_if(|copied| copied.due <= now) {
            self.put_back(&copied);
        }
    }

    /// Takes the Code off the clipboard right away and copies no more, as
    /// when Sendbox quits.
    pub fn close(&mut self) {
        self.closed = true;
        if let Some(copied) = self.copied.take() {
            self.put_back(&copied);
        }
    }

    /// Puts back what the user had before the `copied` Code, unless they
    /// copied something else since.
    fn put_back(&mut self, copied: &CopiedCode) {
        if self.holds(copied) {
            self.restore(copied.before.as_deref());
        }
    }

    /// Puts `before` back on the clipboard, or empties it without text.
    fn restore(&mut self, before: Option<&str>) {
        // Failing leaves the clipboard as it is: nothing else to try.
        let _ = match before {
            Some(text) => self.clipboard.write_text(text),
            None => self.clipboard.clear(),
        };
    }

    /// Whether the clipboard still holds the `copied` Code: nothing was
    /// written to it since.
    fn holds(&self, copied: &CopiedCode) -> bool {
        self.clipboard.change_count() == copied.change_count
    }
}

/// Sendbox ships for macOS and Windows only; elsewhere, Codes are never
/// copied.
#[cfg(not(any(target_os = "macos", windows)))]
#[derive(Default)]
pub struct OsClipboard;

#[cfg(not(any(target_os = "macos", windows)))]
impl Clipboard for OsClipboard {
    fn change_count(&self) -> i64 {
        0
    }

    fn text(&self) -> Option<String> {
        None
    }

    fn write_code(&mut self, _code: &str) -> Result<(), Unavailable> {
        Err(Unavailable)
    }

    fn write_text(&mut self, _text: &str) -> Result<(), Unavailable> {
        Err(Unavailable)
    }

    fn clear(&mut self) -> Result<(), Unavailable> {
        Err(Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a [`FakeClipboard`] holds.
    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Content {
        Empty,
        /// Text the user copied, or Sendbox put back.
        Text(String),
        /// Something else than text: an image, say.
        Other,
        /// A Code, as Sendbox writes it: kept out of other devices and of
        /// clipboard history.
        Code(String),
    }

    /// The clipboard as the OS keeps it, written by Sendbox and the user.
    struct FakeClipboard {
        content: Content,
        change_count: i64,
        /// How writing a Code fails, if it does.
        refusal: Option<Refusal>,
    }

    /// How a [`FakeClipboard`] fails to write a Code.
    #[derive(Clone, Copy)]
    enum Refusal {
        /// Before writing anything, as when another app holds the
        /// clipboard open on Windows.
        Untouched,
        /// Once the clipboard was emptied, as when a mark cannot be
        /// written on macOS.
        HalfWay,
    }

    impl FakeClipboard {
        fn holding(content: Content) -> Self {
            Self {
                content,
                change_count: 1,
                refusal: None,
            }
        }

        fn put(&mut self, content: Content) {
            self.content = content;
            self.change_count += 1;
        }
    }

    impl Clipboard for FakeClipboard {
        fn change_count(&self) -> i64 {
            self.change_count
        }

        fn text(&self) -> Option<String> {
            match &self.content {
                Content::Text(text) => Some(text.clone()),
                // Marked concealed, like a password.
                Content::Code(_) => None,
                Content::Empty | Content::Other => None,
            }
        }

        fn write_code(&mut self, code: &str) -> Result<(), Unavailable> {
            match self.refusal {
                None => {}
                Some(Refusal::Untouched) => return Err(Unavailable),
                Some(Refusal::HalfWay) => {
                    self.put(Content::Empty);
                    return Err(Unavailable);
                }
            }
            self.put(Content::Code(code.to_owned()));
            Ok(())
        }

        fn write_text(&mut self, text: &str) -> Result<(), Unavailable> {
            self.put(Content::Text(text.to_owned()));
            Ok(())
        }

        fn clear(&mut self) -> Result<(), Unavailable> {
            self.put(Content::Empty);
            Ok(())
        }
    }

    fn text(text: &str) -> Content {
        Content::Text(text.to_owned())
    }

    fn code(code: &str) -> Content {
        Content::Code(code.to_owned())
    }

    #[test]
    fn copying_a_code_puts_it_on_the_clipboard() {
        let mut clipboard = CodeClipboard::new(FakeClipboard::holding(text("draft")));

        assert!(clipboard.copy("482913", Instant::now()));

        assert_eq!(clipboard.clipboard.content, code("482913"));
    }

    #[test]
    fn after_90_seconds_the_text_from_before_comes_back() {
        let mut clipboard = CodeClipboard::new(FakeClipboard::holding(text("draft")));
        let copied = Instant::now();
        clipboard.copy("482913", copied);

        clipboard.take_off_if_due(copied + Duration::from_secs(89));
        assert_eq!(clipboard.clipboard.content, code("482913"));

        clipboard.take_off_if_due(copied + Duration::from_secs(90));
        assert_eq!(clipboard.clipboard.content, text("draft"));
    }

    #[test]
    fn after_90_seconds_a_clipboard_that_held_something_else_than_text_is_emptied() {
        let mut clipboard = CodeClipboard::new(FakeClipboard::holding(Content::Other));
        let copied = Instant::now();
        clipboard.copy("482913", copied);

        clipboard.take_off_if_due(copied + KEEP_FOR);

        assert_eq!(clipboard.clipboard.content, Content::Empty);
    }

    #[test]
    fn what_the_user_copied_meanwhile_stays_on_the_clipboard() {
        let mut clipboard = CodeClipboard::new(FakeClipboard::holding(text("draft")));
        let copied = Instant::now();
        clipboard.copy("482913", copied);

        // The Code itself, from the window: only the change count tells.
        clipboard.clipboard.put(text("482913"));
        clipboard.take_off_if_due(copied + KEEP_FOR);

        assert_eq!(clipboard.clipboard.content, text("482913"));
    }

    #[test]
    fn a_second_code_restarts_the_delay_and_the_text_from_before_the_first_comes_back() {
        let mut clipboard = CodeClipboard::new(FakeClipboard::holding(text("draft")));
        let first = Instant::now();
        clipboard.copy("482913", first);
        let second = first + Duration::from_secs(60);
        clipboard.copy("175064", second);

        clipboard.take_off_if_due(first + KEEP_FOR);
        assert_eq!(clipboard.clipboard.content, code("175064"));

        clipboard.take_off_if_due(second + KEEP_FOR);
        assert_eq!(clipboard.clipboard.content, text("draft"));
    }

    #[test]
    fn what_the_user_copied_between_two_codes_comes_back_after_the_second() {
        let mut clipboard = CodeClipboard::new(FakeClipboard::holding(text("draft")));
        let first = Instant::now();
        clipboard.copy("482913", first);
        clipboard.clipboard.put(text("https://localhost:3000"));
        let second = first + Duration::from_secs(60);
        clipboard.copy("175064", second);

        clipboard.take_off_if_due(second + KEEP_FOR);

        assert_eq!(clipboard.clipboard.content, text("https://localhost:3000"));
    }

    #[test]
    fn closing_before_the_90_seconds_puts_back_the_text_from_before() {
        let mut clipboard = CodeClipboard::new(FakeClipboard::holding(text("draft")));
        clipboard.copy("482913", Instant::now());

        clipboard.close();

        assert_eq!(clipboard.clipboard.content, text("draft"));
    }

    #[test]
    fn once_closed_no_code_is_copied() {
        let mut clipboard = CodeClipboard::new(FakeClipboard::holding(text("draft")));
        clipboard.close();

        assert!(!clipboard.copy("482913", Instant::now()));

        assert_eq!(clipboard.clipboard.content, text("draft"));
    }

    #[test]
    fn a_code_the_clipboard_refuses_leaves_the_previous_one_to_come_off_on_time() {
        let mut clipboard = CodeClipboard::new(FakeClipboard::holding(text("draft")));
        let first = Instant::now();
        clipboard.copy("482913", first);

        clipboard.clipboard.refusal = Some(Refusal::Untouched);
        assert!(!clipboard.copy("175064", first + Duration::from_secs(60)));

        clipboard.take_off_if_due(first + KEEP_FOR);
        assert_eq!(clipboard.clipboard.content, text("draft"));
    }

    #[test]
    fn a_code_written_halfway_puts_back_the_text_from_before_at_once() {
        let mut clipboard = CodeClipboard::new(FakeClipboard::holding(text("draft")));
        clipboard.clipboard.refusal = Some(Refusal::HalfWay);

        assert!(!clipboard.copy("482913", Instant::now()));

        assert_eq!(clipboard.clipboard.content, text("draft"));
        assert_eq!(clipboard.due(), None);
    }

    #[test]
    fn a_code_is_due_to_come_off_90_seconds_after_it_was_copied_and_no_more_once_off() {
        let mut clipboard = CodeClipboard::new(FakeClipboard::holding(text("draft")));
        assert_eq!(clipboard.due(), None);
        let copied = Instant::now();
        clipboard.copy("482913", copied);

        assert_eq!(clipboard.due(), Some(copied + Duration::from_secs(90)));

        clipboard.take_off_if_due(copied + KEEP_FOR);
        assert_eq!(clipboard.due(), None);
    }
}
