//! The values on the command channel of the controller thread.

use kreo_hub_core::{Command, ControllerError, HubError};
use kreo_hub_ipc::KreoHubError;
use tokio::sync::oneshot;

/// The capacity of the command channel.
pub(crate) const CHANNEL_SIZE: usize = 16;

/// The reply to one command.
pub(crate) type Reply = oneshot::Sender<Result<(), KreoHubError>>;

/// One value on the command channel.
#[derive(Debug)]
pub(crate) enum Message {
    /// A D-Bus or tray request and the place for its result.
    Command(Command, Reply),
    /// Helper `wait-device` saw a connected keyboard. The value is the Hub generation.
    DeviceConnected(u64),
    /// Helper `wait-device` failed, so the Hub closed. The value is the Hub generation.
    DeviceWaitFailed(u64, HubError),
}

/// A controller error on the wire.
pub(crate) fn wire_error(error: ControllerError) -> KreoHubError {
    match error {
        ControllerError::Hub(error) => error.into(),
        other => KreoHubError::hub_unavailable(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::DBusError;

    #[test]
    fn apply_errors_are_hub_unavailable() {
        let error = wire_error(ControllerError::CaptureDidNotStart);
        assert_eq!(
            error.name().as_str(),
            "dev.upayan.KreoHub1.Error.HubUnavailable"
        );
        assert_eq!(
            error.description(),
            Some("Kreo KB Hub did not start playback capture.")
        );
    }

    #[test]
    fn no_device_keeps_its_name() {
        let error = wire_error(ControllerError::Hub(HubError::NoDevice));
        assert_eq!(error.name().as_str(), "dev.upayan.KreoHub1.Error.NoDevice");
    }
}
