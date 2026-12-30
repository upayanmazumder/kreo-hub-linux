//! Wire forms of the settings, the daemon state and the method arguments.

use std::fmt;
use std::str::FromStr;

use kreo_hub_core::{
    Gain, LightingPreset, Mode, MusicPreset, PresetError, Section, Settings, Smoothness,
};

use crate::KreoHubError;

/// The `(s mode, i lighting, i audio, u gain, u smoothness)` tuple of `GetSettings` and
/// `SettingsChanged`. -1 means None.
pub type SettingsTuple = (String, i32, i32, u32, u32);

/// Converts settings to the D-Bus tuple.
pub fn settings_to_wire(settings: &Settings) -> SettingsTuple {
    (
        settings.mode.as_str().to_owned(),
        i32::from(LightingPreset::to_wire(settings.lighting)),
        i32::from(MusicPreset::to_wire(settings.music)),
        u32::from(settings.gain.tenths()),
        u32::from(settings.smoothness.get()),
    )
}

/// Converts the D-Bus tuple to settings. An unknown mode or an out-of-range value returns
/// `InvalidArgument`.
pub fn settings_from_wire(wire: SettingsTuple) -> Result<Settings, KreoHubError> {
    let (mode, lighting, audio, gain, smoothness) = wire;
    let lighting = match lighting {
        -1 => None,
        index => Some(lighting_preset(index, || {
            PresetError::Lighting(index.to_string())
        })?),
    };
    Ok(Settings {
        mode: mode.parse::<Mode>()?,
        lighting,
        music: music_arg(audio)?,
        gain: gain_arg(gain)?,
        smoothness: smoothness_arg(smoothness)?,
    })
}

fn lighting_preset<I: TryInto<u8>>(
    index: I,
    error: impl FnOnce() -> PresetError,
) -> Result<LightingPreset, PresetError> {
    index
        .try_into()
        .ok()
        .and_then(LightingPreset::new)
        .ok_or_else(error)
}

/// Parses the `SetLighting` index.
pub(crate) fn lighting_arg(index: u32) -> Result<LightingPreset, KreoHubError> {
    Ok(lighting_preset(index, || {
        PresetError::Lighting(index.to_string())
    })?)
}

/// Parses a music effect index. -1 means None.
pub(crate) fn music_arg(index: i32) -> Result<Option<MusicPreset>, KreoHubError> {
    if index == -1 {
        return Ok(None);
    }
    u8::try_from(index)
        .ok()
        .and_then(MusicPreset::new)
        .map(Some)
        .ok_or_else(|| PresetError::Music(index.to_string()).into())
}

/// Parses a gain in tenths.
pub(crate) fn gain_arg(tenths: u32) -> Result<Gain, KreoHubError> {
    u8::try_from(tenths)
        .ok()
        .and_then(Gain::new)
        .ok_or_else(|| {
            KreoHubError::invalid_argument(format!(
                "Gain {tenths} is out of range. Use {} to {} tenths.",
                Gain::MIN,
                Gain::MAX
            ))
        })
}

/// Parses a smoothness.
pub(crate) fn smoothness_arg(value: u32) -> Result<Smoothness, KreoHubError> {
    u8::try_from(value)
        .ok()
        .and_then(Smoothness::new)
        .ok_or_else(|| {
            KreoHubError::invalid_argument(format!(
                "Smoothness {value} is out of range. Use {} to {}.",
                Smoothness::MIN,
                Smoothness::MAX
            ))
        })
}

/// Parses the `OpenEditor` section.
pub(crate) fn section_arg(section: &str) -> Result<Section, KreoHubError> {
    Ok(section.parse::<Section>()?)
}

/// The value of the `State` property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DaemonState {
    /// The daemon starts the Hub.
    #[default]
    Starting,
    /// The Hub runs and shows no keyboard.
    WaitingForDevice,
    /// The Hub shows a connected keyboard.
    Ready,
}

impl DaemonState {
    /// Every state.
    pub const ALL: [Self; 3] = [Self::Starting, Self::WaitingForDevice, Self::Ready];

    /// The wire string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::WaitingForDevice => "waiting-for-device",
            Self::Ready => "ready",
        }
    }
}

impl fmt::Display for DaemonState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A state string that is not `starting`, `waiting-for-device` or `ready`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not a daemon state. Use starting, waiting-for-device or ready.")]
pub struct StateError(pub String);

impl FromStr for DaemonState {
    type Err = StateError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|state| state.as_str() == text)
            .ok_or_else(|| StateError(text.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rstest::rstest;

    fn any_settings() -> impl Strategy<Value = Settings> {
        (
            prop::sample::select(Mode::ALL.to_vec()),
            prop::option::of(0..LightingPreset::COUNT),
            prop::option::of(0..MusicPreset::COUNT),
            Gain::MIN..=Gain::MAX,
            Smoothness::MIN..=Smoothness::MAX,
        )
            .prop_map(|(mode, lighting, music, gain, smoothness)| Settings {
                mode,
                lighting: lighting.and_then(LightingPreset::new),
                music: music.and_then(MusicPreset::new),
                gain: Gain::new(gain).unwrap(),
                smoothness: Smoothness::new(smoothness).unwrap(),
            })
    }

    #[test]
    fn default_settings_on_the_wire() {
        assert_eq!(
            settings_to_wire(&Settings::default()),
            ("audio".to_owned(), -1, -1, 19, 8)
        );
    }

    #[test]
    fn presets_on_the_wire() {
        let settings = Settings {
            mode: Mode::Lighting,
            lighting: LightingPreset::new(16),
            music: MusicPreset::new(9),
            ..Settings::default()
        };
        let wire = ("lighting".to_owned(), 16, 9, 19, 8);
        assert_eq!(settings_to_wire(&settings), wire);
        assert_eq!(settings_from_wire(wire).unwrap(), settings);
    }

    #[rstest]
    #[case(("music", -1, -1, 19, 8))]
    #[case(("audio", 17, -1, 19, 8))]
    #[case(("audio", -2, -1, 19, 8))]
    #[case(("audio", -1, 10, 19, 8))]
    #[case(("audio", -1, -2, 19, 8))]
    #[case(("audio", -1, -1, 4, 8))]
    #[case(("audio", -1, -1, 21, 8))]
    #[case(("audio", -1, -1, 261, 8))]
    #[case(("audio", -1, -1, 19, 0))]
    #[case(("audio", -1, -1, 19, 13))]
    fn wire_rejects(#[case] wire: (&str, i32, i32, u32, u32)) {
        let (mode, lighting, audio, gain, smoothness) = wire;
        let result = settings_from_wire((mode.to_owned(), lighting, audio, gain, smoothness));
        assert!(matches!(result, Err(KreoHubError::InvalidArgument(_))));
    }

    #[rstest]
    #[case(0, true)]
    #[case(16, true)]
    #[case(17, false)]
    #[case(256, false)]
    fn lighting_args(#[case] index: u32, #[case] valid: bool) {
        assert_eq!(lighting_arg(index).is_ok(), valid);
    }

    #[rstest]
    #[case(-1, Some(None))]
    #[case(0, Some(MusicPreset::new(0)))]
    #[case(9, Some(MusicPreset::new(9)))]
    #[case(10, None)]
    #[case(-2, None)]
    fn music_args(#[case] index: i32, #[case] expected: Option<Option<MusicPreset>>) {
        assert_eq!(music_arg(index).ok(), expected);
    }

    #[test]
    fn tuning_messages() {
        let Err(KreoHubError::InvalidArgument(text)) = gain_arg(21) else {
            panic!("gain 21 must fail");
        };
        assert_eq!(text, "Gain 21 is out of range. Use 5 to 20 tenths.");
        let Err(KreoHubError::InvalidArgument(text)) = smoothness_arg(0) else {
            panic!("smoothness 0 must fail");
        };
        assert_eq!(text, "Smoothness 0 is out of range. Use 1 to 12.");
    }

    #[rstest]
    #[case("macros", true)]
    #[case("device", true)]
    #[case("music", false)]
    #[case("", false)]
    fn section_args(#[case] text: &str, #[case] valid: bool) {
        assert_eq!(section_arg(text).is_ok(), valid);
    }

    #[rstest]
    #[case(DaemonState::Starting, "starting")]
    #[case(DaemonState::WaitingForDevice, "waiting-for-device")]
    #[case(DaemonState::Ready, "ready")]
    fn state_strings(#[case] state: DaemonState, #[case] text: &str) {
        assert_eq!(state.as_str(), text);
        assert_eq!(text.parse::<DaemonState>(), Ok(state));
    }

    #[test]
    fn state_rejects() {
        assert_eq!(
            "Ready".parse::<DaemonState>(),
            Err(StateError("Ready".to_owned()))
        );
    }

    proptest! {
        #[test]
        fn wire_round_trips(settings in any_settings()) {
            let wire = settings_to_wire(&settings);
            prop_assert_eq!(settings_from_wire(wire).unwrap(), settings);
        }
    }
}
