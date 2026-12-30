//! The D-Bus errors of the interface.

use std::fmt::Display;

use kreo_hub_core::{HubError, ModeError, PresetError, SectionError};

/// An error that a method of `dev.upayan.KreoHub1` returns.
///
/// Each variant except [`KreoHubError::ZBus`] maps to one error name in the spec.
#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "dev.upayan.KreoHub1.Error")]
pub enum KreoHubError {
    /// A transport or protocol error from zbus.
    #[zbus(error)]
    ZBus(zbus::Error),
    /// `dev.upayan.KreoHub1.Error.InvalidArgument`: an index, gain, smoothness or section is
    /// out of range.
    InvalidArgument(String),
    /// `dev.upayan.KreoHub1.Error.HubUnavailable`: the helper or the apply failed.
    HubUnavailable(String),
    /// `dev.upayan.KreoHub1.Error.NoDevice`: the keyboard is not connected.
    NoDevice(String),
}

impl KreoHubError {
    /// Makes an `InvalidArgument` error from any message.
    pub fn invalid_argument(message: impl Display) -> Self {
        Self::InvalidArgument(message.to_string())
    }

    /// Makes a `HubUnavailable` error from any message.
    pub fn hub_unavailable(message: impl Display) -> Self {
        Self::HubUnavailable(message.to_string())
    }

    /// Makes a `NoDevice` error from any message.
    pub fn no_device(message: impl Display) -> Self {
        Self::NoDevice(message.to_string())
    }
}

/// A helper failure becomes `NoDevice` or `HubUnavailable` with the helper text.
impl From<HubError> for KreoHubError {
    fn from(error: HubError) -> Self {
        match error {
            HubError::NoDevice => Self::no_device(error),
            HubError::Failed(text) => Self::HubUnavailable(text),
        }
    }
}

impl From<PresetError> for KreoHubError {
    fn from(error: PresetError) -> Self {
        Self::invalid_argument(error)
    }
}

impl From<ModeError> for KreoHubError {
    fn from(error: ModeError) -> Self {
        Self::invalid_argument(error)
    }
}

impl From<SectionError> for KreoHubError {
    fn from(error: SectionError) -> Self {
        Self::invalid_argument(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use zbus::DBusError;

    #[rstest]
    #[case(
        KreoHubError::invalid_argument("x"),
        "dev.upayan.KreoHub1.Error.InvalidArgument"
    )]
    #[case(
        KreoHubError::hub_unavailable("x"),
        "dev.upayan.KreoHub1.Error.HubUnavailable"
    )]
    #[case(KreoHubError::no_device("x"), "dev.upayan.KreoHub1.Error.NoDevice")]
    fn error_names(#[case] error: KreoHubError, #[case] name: &str) {
        assert_eq!(error.name().as_str(), name);
        assert_eq!(error.description(), Some("x"));
    }

    #[test]
    fn hub_errors_map_to_names() {
        let error = KreoHubError::from(HubError::NoDevice);
        assert_eq!(error.name().as_str(), "dev.upayan.KreoHub1.Error.NoDevice");
        assert_eq!(error.description(), Some("Kreo KB Hub shows no keyboard."));

        let error = KreoHubError::from(HubError::Failed("tune failed".into()));
        assert_eq!(
            error.name().as_str(),
            "dev.upayan.KreoHub1.Error.HubUnavailable"
        );
        assert_eq!(error.description(), Some("tune failed"));
    }

    #[test]
    fn parse_errors_are_invalid_arguments() {
        let error = KreoHubError::from(PresetError::Lighting("17".into()));
        assert!(matches!(error, KreoHubError::InvalidArgument(_)));
        let error = KreoHubError::from(SectionError("music".into()));
        assert!(matches!(error, KreoHubError::InvalidArgument(_)));
    }
}
