//! Following the core's live events, as the Inbox list, the tray, the
//! listeners' status and the Codes do.

use sendbox_core::{CoreEvent, EmailSummary};
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::RecvError;

/// Waits for the next of `events` that `matters`, or for news that some
/// were missed: one may have mattered, so whatever follows them must be
/// shown again anyway. `false` once the core has stopped.
pub async fn changed(events: &mut Receiver<CoreEvent>, matters: fn(&CoreEvent) -> bool) -> bool {
    loop {
        match events.recv().await {
            Ok(event) if matters(&event) => return true,
            Ok(_) => {}
            Err(RecvError::Lagged(_)) => return true,
            Err(RecvError::Closed) => return false,
        }
    }
}

/// Waits for the next Email Captured. Emails missed while falling behind
/// are skipped. `None` once the core has stopped.
pub async fn next_capture(events: &mut Receiver<CoreEvent>) -> Option<EmailSummary> {
    loop {
        match events.recv().await {
            Ok(CoreEvent::EmailCaptured(email)) => return Some(email),
            Ok(_) | Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return None,
        }
    }
}
