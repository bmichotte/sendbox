//! The macOS clipboard: the general pasteboard. A Code is written for this
//! Mac only, so Universal Clipboard does not take it to other devices, and
//! marked transient and concealed, so clipboard managers skip it
//! (nspasteboard.org).

use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::{NSPasteboard, NSPasteboardContentsOptions};
use objc2_foundation::{NSData, NSString};

use super::{Clipboard, Unavailable};

/// Plain text: the value of `NSPasteboardTypeString`.
const TEXT: &str = "public.utf8-plain-text";
/// Marks what clipboard managers should not keep in their history.
const TRANSIENT: &str = "org.nspasteboard.TransientType";
/// Marks what clipboard managers should neither keep nor show: a password.
const CONCEALED: &str = "org.nspasteboard.ConcealedType";

/// The general pasteboard, fetched anew for each call: AppKit objects do
/// not cross threads. Each call drains what it autoreleased, since it may
/// run on a thread without an autorelease pool.
pub struct OsClipboard {
    /// The pasteboard: the general one, but for tests.
    pasteboard: fn() -> Retained<NSPasteboard>,
}

impl Default for OsClipboard {
    fn default() -> Self {
        Self {
            pasteboard: NSPasteboard::generalPasteboard,
        }
    }
}

impl Clipboard for OsClipboard {
    fn change_count(&self) -> i64 {
        autoreleasepool(|_| (self.pasteboard)().changeCount() as i64)
    }

    /// Text marked concealed (a password a password manager copied, say)
    /// does not count: putting it back would show it to clipboard managers.
    fn text(&self) -> Option<String> {
        autoreleasepool(|_| {
            let pasteboard = (self.pasteboard)();
            let concealed = pasteboard
                .types()
                .is_some_and(|types| types.containsObject(&NSString::from_str(CONCEALED)));
            if concealed {
                return None;
            }
            let text = pasteboard.stringForType(&NSString::from_str(TEXT))?;
            Some(text.to_string())
        })
    }

    fn write_code(&mut self, code: &str) -> Result<(), Unavailable> {
        autoreleasepool(|_| {
            let pasteboard = (self.pasteboard)();
            pasteboard
                .prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
            // The marks first: a clipboard manager that looks in between
            // already sees them.
            let mark = NSData::new();
            let written = pasteboard.setData_forType(Some(&mark), &NSString::from_str(TRANSIENT))
                && pasteboard.setData_forType(Some(&mark), &NSString::from_str(CONCEALED))
                && pasteboard
                    .setString_forType(&NSString::from_str(code), &NSString::from_str(TEXT));
            written.then_some(()).ok_or(Unavailable)
        })
    }

    fn write_text(&mut self, text: &str) -> Result<(), Unavailable> {
        autoreleasepool(|_| {
            let pasteboard = (self.pasteboard)();
            pasteboard.clearContents();
            pasteboard
                .setString_forType(&NSString::from_str(text), &NSString::from_str(TEXT))
                .then_some(())
                .ok_or(Unavailable)
        })
    }

    fn clear(&mut self) -> Result<(), Unavailable> {
        autoreleasepool(|_| {
            (self.pasteboard)().clearContents();
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pasteboard of the tests' own: never the user's clipboard.
    fn private(pasteboard: fn() -> Retained<NSPasteboard>) -> OsClipboard {
        OsClipboard { pasteboard }
    }

    fn types(clipboard: &OsClipboard) -> Vec<String> {
        let types = (clipboard.pasteboard)().types().unwrap_or_default();
        types.iter().map(|kind| kind.to_string()).collect()
    }

    #[test]
    fn a_code_is_written_as_text_marked_transient_and_concealed() {
        let mut clipboard = private(|| {
            NSPasteboard::pasteboardWithName(&NSString::from_str("app.sendbox.tests.code"))
        });
        let before = clipboard.change_count();

        clipboard.write_code("482913").unwrap();

        assert_ne!(clipboard.change_count(), before);
        let types = types(&clipboard);
        for kind in [TEXT, TRANSIENT, CONCEALED] {
            assert!(types.iter().any(|t| t == kind), "{kind} not in {types:?}");
        }
        let text = (clipboard.pasteboard)().stringForType(&NSString::from_str(TEXT));
        assert_eq!(text.map(|text| text.to_string()).as_deref(), Some("482913"));
        // Concealed: not to be put back as plain text.
        assert_eq!(clipboard.text(), None);
    }

    #[test]
    fn text_put_back_is_plain_and_clearing_empties_the_clipboard() {
        let mut clipboard = private(|| {
            NSPasteboard::pasteboardWithName(&NSString::from_str("app.sendbox.tests.text"))
        });
        clipboard.write_code("482913").unwrap();

        clipboard.write_text("draft").unwrap();
        assert_eq!(clipboard.text().as_deref(), Some("draft"));
        let types = types(&clipboard);
        assert!(
            !types.iter().any(|t| t == TRANSIENT || t == CONCEALED),
            "marked: {types:?}"
        );

        clipboard.clear().unwrap();
        assert_eq!(clipboard.text(), None);
    }
}
