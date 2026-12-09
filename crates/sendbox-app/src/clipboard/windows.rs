//! The Windows clipboard. A Code is written with the formats that keep it
//! out of clipboard monitors, clipboard history (Win+V) and the cloud
//! clipboard; its change counter is `GetClipboardSequenceNumber`.

use arboard::SetExtWindows;

use super::{Clipboard, Unavailable};

/// Marks what clipboard monitors, history and the cloud clipboard should
/// leave alone.
const EXCLUDED: &str = "ExcludeClipboardContentFromMonitorProcessing";

/// The clipboard, opened anew for each call.
#[derive(Default)]
pub struct OsClipboard;

impl Clipboard for OsClipboard {
    /// 0 when Sendbox may not read the clipboard at all: then it always
    /// seems to hold the Code, which nobody else can change either.
    fn change_count(&self) -> i64 {
        clipboard_win::seq_num().map_or(0, |count| i64::from(count.get()))
    }

    /// Text kept out of clipboard monitors (a password a password manager
    /// copied, say) does not count: putting it back would show it to them.
    fn text(&self) -> Option<String> {
        let excluded = clipboard_win::register_format(EXCLUDED)
            .is_some_and(|format| clipboard_win::is_format_avail(format.get()));
        if excluded {
            return None;
        }
        open(|clipboard| clipboard.get_text()).ok()
    }

    fn write_code(&mut self, code: &str) -> Result<(), Unavailable> {
        open(|clipboard| {
            clipboard
                .set()
                .exclude_from_monitoring()
                .exclude_from_history()
                .exclude_from_cloud()
                .text(code)
        })
    }

    fn write_text(&mut self, text: &str) -> Result<(), Unavailable> {
        open(|clipboard| clipboard.set_text(text))
    }

    fn clear(&mut self) -> Result<(), Unavailable> {
        open(arboard::Clipboard::clear)
    }
}

/// Runs `with` on the clipboard.
fn open<T>(
    with: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
) -> Result<T, Unavailable> {
    arboard::Clipboard::new()
        .and_then(|mut clipboard| with(&mut clipboard))
        .map_err(|_| Unavailable)
}
