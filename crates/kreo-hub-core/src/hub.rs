//! The traits that the controller drives: the Hub, playback capture and the clock.

use std::fmt;
use std::str::FromStr;
use std::time::{Duration, Instant};

use crate::preset::{LightingPreset, MusicPreset};
use crate::settings::{Gain, Smoothness};

/// A Hub page that `open` shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Section {
    Device,
    Keys,
    Lighting,
    Audio,
    Macros,
}

impl Section {
    /// Every section in Hub order.
    pub const ALL: [Self; 5] = [
        Self::Device,
        Self::Keys,
        Self::Lighting,
        Self::Audio,
        Self::Macros,
    ];

    /// The helper argument.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Device => "device",
            Self::Keys => "keys",
            Self::Lighting => "lighting",
            Self::Audio => "audio",
            Self::Macros => "macros",
        }
    }
}

impl fmt::Display for Section {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A section name that the Hub does not have.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not a Hub section. Use device, keys, lighting, audio or macros.")]
pub struct SectionError(pub String);

impl FromStr for Section {
    type Err = SectionError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|section| section.as_str() == text)
            .ok_or_else(|| SectionError(text.to_owned()))
    }
}

/// The output of helper `status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HubStatus {
    Ready,
    Disconnected,
}

/// The output of helper `read`. -1 means the Hub shows no selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HubRead {
    pub music: i8,
    pub lighting: i8,
}

/// A failed helper call.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum HubError {
    /// The helper exited 3. The Hub shows no keyboard.
    #[error("Kreo KB Hub shows no keyboard.")]
    NoDevice,
    /// The helper failed. The text is its stderr.
    #[error("{0}")]
    Failed(String),
}

/// One method per command of the helper in `docs/spec/helper.md`.
pub trait Hub {
    /// Hides the Hub to the tray. Fails with [`HubError::NoDevice`] when no keyboard is connected.
    fn tray(&mut self) -> Result<(), HubError>;
    /// Reports whether the Hub shows a connected keyboard.
    fn status(&mut self) -> Result<HubStatus, HubError>;
    /// Reads the selected music and lighting effects.
    fn read(&mut self) -> Result<HubRead, HubError>;
    /// Shows the Hub window.
    fn show(&mut self) -> Result<(), HubError>;
    /// Blocks until the Hub shows a connected keyboard. Fails when the Hub closes.
    fn wait_device(&mut self) -> Result<(), HubError>;
    /// Shows the Hub on a section page.
    fn open(&mut self, section: Section) -> Result<(), HubError>;
    /// Selects a lighting preset.
    fn preset_lighting(&mut self, preset: LightingPreset) -> Result<(), HubError>;
    /// Selects a music preset.
    fn preset_music(&mut self, preset: MusicPreset) -> Result<(), HubError>;
    /// Sets the music gain and smoothness.
    fn tune(&mut self, gain: Gain, smoothness: Smoothness) -> Result<(), HubError>;
    /// Toggles music lighting in the Hub.
    fn toggle_audio(&mut self) -> Result<(), HubError>;
}

/// The playback capture of the Hub.
pub trait Capture {
    /// Reports whether `OemDrv.exe` captures the playback output.
    fn present(&mut self) -> bool;
    /// Reports whether the Hub has a PulseAudio client. The client stays when the user turns
    /// music off in the Hub. It goes when PipeWire restarts.
    fn client(&mut self) -> bool;
    /// The name of the default sink, or None when `pactl` fails.
    fn default_sink(&mut self) -> Option<String>;
    /// Moves the Hub capture to the monitor of `sink`. Returns false when it is already there.
    fn move_to(&mut self, sink: &str) -> Result<bool, CaptureError>;
}

/// A failed capture move. The text says what failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct CaptureError(pub String);

/// A clock that tests can fake. A fake clock advances on `sleep` and never blocks.
pub trait Clock {
    fn now(&self) -> Instant;
    fn sleep(&mut self, duration: Duration);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(Section::Device, "device")]
    #[case(Section::Keys, "keys")]
    #[case(Section::Lighting, "lighting")]
    #[case(Section::Audio, "audio")]
    #[case(Section::Macros, "macros")]
    fn section_names(#[case] section: Section, #[case] name: &str) {
        assert_eq!(section.as_str(), name);
        assert_eq!(name.parse::<Section>(), Ok(section));
    }

    #[test]
    fn section_rejects() {
        assert_eq!(
            "music".parse::<Section>(),
            Err(SectionError("music".to_owned()))
        );
    }

    #[test]
    fn failed_shows_the_stderr_text() {
        let error = HubError::Failed("Kreo KB Hub is not running.".to_owned());
        assert_eq!(error.to_string(), "Kreo KB Hub is not running.");
    }
}
