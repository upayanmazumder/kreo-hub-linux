//! Tuning values, the mode and the saved settings.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::preset::{LightingPreset, MusicPreset};

/// Music lighting gain in tenths, 5..=20. The UI shows 0.5 to 2.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Gain(u8);

impl Gain {
    pub const MIN: u8 = 5;
    pub const MAX: u8 = 20;

    /// Returns the gain for `tenths`, or None when it is out of range.
    pub fn new(tenths: u8) -> Option<Self> {
        (Self::MIN..=Self::MAX)
            .contains(&tenths)
            .then_some(Self(tenths))
    }

    /// The gain in tenths.
    pub fn tenths(self) -> u8 {
        self.0
    }
}

impl Default for Gain {
    fn default() -> Self {
        Self(19)
    }
}

/// Music lighting smoothness, 1..=12.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Smoothness(u8);

impl Smoothness {
    pub const MIN: u8 = 1;
    pub const MAX: u8 = 12;

    /// Returns the smoothness, or None when it is out of range.
    pub fn new(value: u8) -> Option<Self> {
        (Self::MIN..=Self::MAX)
            .contains(&value)
            .then_some(Self(value))
    }

    /// The smoothness value.
    pub fn get(self) -> u8 {
        self.0
    }
}

impl Default for Smoothness {
    fn default() -> Self {
        Self(8)
    }
}

/// What controls the keyboard lighting.
///
/// The wire strings are `audio`, `lighting` and `native`. These keep the Quickshell JSON compatible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Mode {
    /// The keyboard reacts to playback. The Hub captures the playback output.
    #[default]
    #[serde(rename = "audio")]
    Music,
    /// The keyboard shows a lighting preset. Capture is off.
    #[serde(rename = "lighting")]
    Lighting,
    /// The user controls the Hub directly. The controller applies nothing.
    #[serde(rename = "native")]
    Hub,
}

impl Mode {
    /// Every mode.
    pub const ALL: [Self; 3] = [Self::Music, Self::Lighting, Self::Hub];

    /// The wire string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Music => "audio",
            Self::Lighting => "lighting",
            Self::Hub => "native",
        }
    }
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A mode string that is not `audio`, `lighting` or `native`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0:?} is not a mode. Use audio, lighting or native.")]
pub struct ModeError(pub String);

impl FromStr for Mode {
    type Err = ModeError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|mode| mode.as_str() == text)
            .ok_or_else(|| ModeError(text.to_owned()))
    }
}

/// The saved settings.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Settings {
    pub mode: Mode,
    pub lighting: Option<LightingPreset>,
    pub music: Option<MusicPreset>,
    pub gain: Gain,
    pub smoothness: Smoothness,
}

/// JSON text that is not a valid settings value.
#[derive(Debug, thiserror::Error)]
pub enum JsonError {
    #[error("The settings JSON is not valid: {0}")]
    Syntax(#[from] serde_json::Error),
    #[error("The settings JSON has an out-of-range {0}.")]
    Range(&'static str),
}

#[derive(Serialize, Deserialize)]
struct SettingsJson {
    mode: Mode,
    lighting: i64,
    audio: i64,
    gain: i64,
    smoothness: i64,
}

/// Converts a wire index to a preset. -1 means None.
fn from_wire<P>(
    value: i64,
    new: fn(u8) -> Option<P>,
    field: &'static str,
) -> Result<Option<P>, JsonError> {
    if value == -1 {
        return Ok(None);
    }
    u8::try_from(value)
        .ok()
        .and_then(new)
        .map(Some)
        .ok_or(JsonError::Range(field))
}

fn tuning<T>(value: i64, new: fn(u8) -> Option<T>, field: &'static str) -> Result<T, JsonError> {
    u8::try_from(value)
        .ok()
        .and_then(new)
        .ok_or(JsonError::Range(field))
}

impl Settings {
    /// The one-line JSON form that `get --json` prints and D-Bus uses. -1 means None.
    pub fn to_json(&self) -> String {
        format!(
            r#"{{"mode":"{}","lighting":{},"audio":{},"gain":{},"smoothness":{}}}"#,
            self.mode,
            LightingPreset::to_wire(self.lighting),
            MusicPreset::to_wire(self.music),
            self.gain.tenths(),
            self.smoothness.get(),
        )
    }

    /// Parses the JSON form.
    pub fn from_json(text: &str) -> Result<Self, JsonError> {
        let json: SettingsJson = serde_json::from_str(text)?;
        Ok(Self {
            mode: json.mode,
            lighting: from_wire(json.lighting, LightingPreset::new, "lighting")?,
            music: from_wire(json.audio, MusicPreset::new, "audio")?,
            gain: tuning(json.gain, Gain::new, "gain")?,
            smoothness: tuning(json.smoothness, Smoothness::new, "smoothness")?,
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use proptest::prelude::*;
    use rstest::rstest;

    pub(crate) fn any_settings() -> impl Strategy<Value = Settings> {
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
    fn defaults() {
        let settings = Settings::default();
        assert_eq!(settings.mode, Mode::Music);
        assert_eq!(settings.lighting, None);
        assert_eq!(settings.music, None);
        assert_eq!(settings.gain.tenths(), 19);
        assert_eq!(settings.smoothness.get(), 8);
    }

    #[rstest]
    #[case(4, false)]
    #[case(5, true)]
    #[case(19, true)]
    #[case(20, true)]
    #[case(21, false)]
    #[case(0, false)]
    fn gain_range(#[case] tenths: u8, #[case] valid: bool) {
        assert_eq!(Gain::new(tenths).is_some(), valid);
    }

    #[rstest]
    #[case(0, false)]
    #[case(1, true)]
    #[case(8, true)]
    #[case(12, true)]
    #[case(13, false)]
    fn smoothness_range(#[case] value: u8, #[case] valid: bool) {
        assert_eq!(Smoothness::new(value).is_some(), valid);
    }

    #[rstest]
    #[case(Mode::Music, "audio")]
    #[case(Mode::Lighting, "lighting")]
    #[case(Mode::Hub, "native")]
    fn mode_wire_strings(#[case] mode: Mode, #[case] wire: &str) {
        assert_eq!(mode.as_str(), wire);
        assert_eq!(wire.parse::<Mode>(), Ok(mode));
        assert_eq!(serde_json::to_string(&mode).unwrap(), format!("\"{wire}\""));
    }

    #[rstest]
    #[case("music")]
    #[case("hub")]
    #[case("Audio")]
    #[case("")]
    fn mode_rejects(#[case] text: &str) {
        assert_eq!(text.parse::<Mode>(), Err(ModeError(text.to_owned())));
    }

    #[test]
    fn json_default_matches_the_spec() {
        assert_eq!(
            Settings::default().to_json(),
            r#"{"mode":"audio","lighting":-1,"audio":-1,"gain":19,"smoothness":8}"#
        );
    }

    #[test]
    fn json_with_presets() {
        let settings = Settings {
            mode: Mode::Lighting,
            lighting: LightingPreset::new(1),
            music: MusicPreset::new(0),
            ..Settings::default()
        };
        let json = r#"{"mode":"lighting","lighting":1,"audio":0,"gain":19,"smoothness":8}"#;
        assert_eq!(settings.to_json(), json);
        assert_eq!(Settings::from_json(json).unwrap(), settings);
    }

    #[rstest]
    #[case(r#"{"mode":"audio","lighting":17,"audio":-1,"gain":19,"smoothness":8}"#)]
    #[case(r#"{"mode":"audio","lighting":-2,"audio":-1,"gain":19,"smoothness":8}"#)]
    #[case(r#"{"mode":"audio","lighting":-1,"audio":10,"gain":19,"smoothness":8}"#)]
    #[case(r#"{"mode":"audio","lighting":-1,"audio":-1,"gain":4,"smoothness":8}"#)]
    #[case(r#"{"mode":"audio","lighting":-1,"audio":-1,"gain":19,"smoothness":13}"#)]
    #[case(r#"{"mode":"audio","lighting":-1,"audio":-1,"gain":-1,"smoothness":8}"#)]
    #[case(r#"{"mode":"music","lighting":-1,"audio":-1,"gain":19,"smoothness":8}"#)]
    #[case(r#"{"mode":"audio","lighting":-1,"audio":-1,"gain":19}"#)]
    #[case(r#"{"mode":"audio","lighting":"1","audio":-1,"gain":19,"smoothness":8}"#)]
    #[case("")]
    fn json_rejects(#[case] text: &str) {
        assert!(Settings::from_json(text).is_err());
    }

    proptest! {
        #[test]
        fn json_round_trips(settings in any_settings()) {
            let json = settings.to_json();
            prop_assert!(!json.contains('\n'));
            prop_assert_eq!(Settings::from_json(&json).unwrap(), settings);
        }
    }
}
