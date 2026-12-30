//! The systemd readiness notification.

use sd_notify::NotifyState;

/// Sends `READY=1` to `$NOTIFY_SOCKET`. Does nothing when systemd did not set it.
pub(crate) fn ready() {
    if let Err(error) = sd_notify::notify(&[NotifyState::Ready]) {
        tracing::warn!("Kreo could not tell systemd that it is ready: {error}");
    }
}
