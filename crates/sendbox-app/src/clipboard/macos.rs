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
/// A file, as Finder copies it, along with its name as plain text.
const FILE: &str = "public.file-url";
/// Marks what clipboard managers should not keep in their history.
const TRANSIENT: &str = "org.nspasteboard.TransientType";
/// Marks what clipboard managers should neither keep nor show: a password.
const CONCEALED: &str = "org.nspasteboard.ConcealedType";

/// The general pasteboard, fetched anew for each call: AppKit objects do
/// not cross threads.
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

impl OsClipboard {
    /// Runs `with` on the pasteboard, then drains what it autoreleased:
    /// this may run on a thread without an autorelease pool.
    fn with<T>(&self, with: impl FnOnce(&NSPasteboard) -> T) -> T {
        autoreleasepool(|_| with(&(self.pasteboard)()))
    }
}

impl Clipboard for OsClipboard {
    fn change_count(&self) -> i64 {
        self.with(|pasteboard| pasteboard.changeCount() as i64)
    }

    /// A file copied in Finder does not count, nor does text marked
    /// concealed: putting it back would show it to clipboard managers.
    fn text(&self) -> Option<String> {
        self.with(|pasteboard| {
            let types = pasteboard.types()?;
            let has = |kind| types.containsObject(&NSString::from_str(kind));
            if has(FILE) || has(CONCEALED) {
                return None;
            }
            let text = pasteboard.stringForType(&NSString::from_str(TEXT))?;
            Some(text.to_string())
        })
    }

    fn write_code(&mut self, code: &str) -> Result<(), Unavailable> {
        self.with(|pasteboard| {
            pasteboard
                .prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
            // The marks first: a clipboard manager that looks in between
            // already sees them.
            let mark = NSData::new();
            let marked = [TRANSIENT, CONCEALED]
                .iter()
                .all(|kind| pasteboard.setData_forType(Some(&mark), &NSString::from_str(kind)));
            written(marked && set_text(pasteboard, code))
        })
    }

    fn write_text(&mut self, text: &str) -> Result<(), Unavailable> {
        self.with(|pasteboard| {
            pasteboard.clearContents();
            written(set_text(pasteboard, text))
        })
    }

    fn clear(&mut self) -> Result<(), Unavailable> {
        self.with(|pasteboard| pasteboard.clearContents());
        Ok(())
    }
}

/// Puts `text` on `pasteboard`, emptied beforehand. Whether it is there.
fn set_text(pasteboard: &NSPasteboard, text: &str) -> bool {
    pasteboard.setString_forType(&NSString::from_str(text), &NSString::from_str(TEXT))
}

fn written(written: bool) -> Result<(), Unavailable> {
    written.then_some(()).ok_or(Unavailable)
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

    #[test]
    fn a_file_copied_in_finder_is_not_text() {
        let clipboard = private(|| {
            NSPasteboard::pasteboardWithName(&NSString::from_str("app.sendbox.tests.file"))
        });
        let pasteboard = (clipboard.pasteboard)();
        pasteboard.clearContents();
        let url = NSString::from_str("file:///Users/me/report.pdf");
        pasteboard.setString_forType(&url, &NSString::from_str(FILE));
        set_text(&pasteboard, "report.pdf");

        assert_eq!(clipboard.text(), None);
    }
}
