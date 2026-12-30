//! Conversions between widget values and D-Bus arguments.
//!
//! This module uses no GTK types, so the tests run without a display.

use std::str::FromStr;

use kreo_hub_core::{Gain, LightingPreset, MusicPreset, Section, Smoothness};
use kreo_hub_ipc::DaemonState;

/// The combo position for no selection. It equals `gtk::INVALID_LIST_POSITION`.
pub(crate) const NO_POSITION: u32 = u32::MAX;

/// The range of a spin in the units that the UI shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SpinRange {
    pub(crate) min: f64,
    pub(crate) max: f64,
    pub(crate) step: f64,
    pub(crate) digits: u32,
}

/// The gain spin: 0.5 to 2.0 with step 0.1.
pub(crate) const GAIN_RANGE: SpinRange = SpinRange {
    min: Gain::MIN as f64 / 10.0,
    max: Gain::MAX as f64 / 10.0,
    step: 0.1,
    digits: 1,
};

/// The smoothness spin: 1 to 12.
pub(crate) const SMOOTHNESS_RANGE: SpinRange = SpinRange {
    min: Smoothness::MIN as f64,
    max: Smoothness::MAX as f64,
    step: 1.0,
    digits: 0,
};

/// Rounds a spin value to a whole number in `min..=max`. A value that is not a number gives
/// `fallback`.
fn whole(value: f64, min: u8, max: u8, fallback: u8) -> u32 {
    if value.is_nan() {
        return u32::from(fallback);
    }
    let clamped = value.round().clamp(f64::from(min), f64::from(max));
    // The clamp keeps the value in the u8 range, so the cast is exact.
    clamped as u32
}

/// Converts the gain spin value to tenths for `SetMusic`. 1.9 becomes 19.
pub(crate) fn gain_to_wire(value: f64) -> u32 {
    whole(value * 10.0, Gain::MIN, Gain::MAX, Gain::default().tenths())
}

/// Converts a saved gain to the spin value. 19 becomes 1.9.
pub(crate) fn gain_to_spin(gain: Gain) -> f64 {
    f64::from(gain.tenths()) / 10.0
}

/// Converts the smoothness spin value for `SetMusic`.
pub(crate) fn smoothness_to_wire(value: f64) -> u32 {
    whole(
        value,
        Smoothness::MIN,
        Smoothness::MAX,
        Smoothness::default().get(),
    )
}

/// Converts a saved smoothness to the spin value.
pub(crate) fn smoothness_to_spin(smoothness: Smoothness) -> f64 {
    f64::from(smoothness.get())
}

/// The Hub names of the lighting presets in combo order.
pub(crate) fn lighting_names() -> Vec<&'static str> {
    LightingPreset::all()
        .map(LightingPreset::hub_name)
        .collect()
}

/// Returns the combo position of a saved lighting preset. None selects nothing.
pub(crate) fn lighting_position(preset: Option<LightingPreset>) -> u32 {
    preset.map_or(NO_POSITION, |preset| u32::from(preset.index()))
}

/// Converts a combo position to the `SetLighting` index. No selection gives None.
pub(crate) fn lighting_to_wire(position: u32) -> Option<u32> {
    u8::try_from(position)
        .ok()
        .and_then(LightingPreset::new)
        .map(|preset| u32::from(preset.index()))
}

/// The name of the stored music effect. None shows `None`.
pub(crate) fn music_effect_name(preset: Option<MusicPreset>) -> &'static str {
    preset.map_or("None", MusicPreset::hub_name)
}

/// The button label of a Hub editor section.
pub(crate) fn section_label(section: Section) -> &'static str {
    match section {
        Section::Device => "Device",
        Section::Keys => "Keys",
        Section::Lighting => "Lighting",
        Section::Audio => "Audio",
        Section::Macros => "Macros",
    }
}

/// The label of a `State` value. An unknown value shows as it is.
pub(crate) fn state_label(state: &str) -> String {
    match DaemonState::from_str(state) {
        Ok(DaemonState::Starting) => "Starting".to_owned(),
        Ok(DaemonState::WaitingForDevice) => "Waiting for the keyboard".to_owned(),
        Ok(DaemonState::Ready) => "Ready".to_owned(),
        Err(_) => state.to_owned(),
    }
}

/// The status line: the state and the last error.
pub(crate) fn status_line(state: Option<&str>, error: Option<&str>) -> String {
    let state = state.map_or_else(|| "Unknown".to_owned(), state_label);
    match error {
        Some(error) => format!("State: {state} · Last error: {error}"),
        None => format!("State: {state}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rstest::rstest;

    #[rstest]
    #[case(1.9, 19)]
    #[case(0.5, 5)]
    #[case(2.0, 20)]
    #[case(1.0, 10)]
    #[case(1.2000000000000002, 12)]
    #[case(1.7999999999999998, 18)]
    #[case(0.1, 5)]
    #[case(3.0, 20)]
    #[case(f64::NAN, 19)]
    fn gain_spin_to_wire(#[case] value: f64, #[case] tenths: u32) {
        assert_eq!(gain_to_wire(value), tenths);
    }

    #[rstest]
    #[case(1.0, 1)]
    #[case(8.0, 8)]
    #[case(12.0, 12)]
    #[case(7.6, 8)]
    #[case(0.0, 1)]
    #[case(40.0, 12)]
    #[case(f64::NAN, 8)]
    fn smoothness_spin_to_wire(#[case] value: f64, #[case] wire: u32) {
        assert_eq!(smoothness_to_wire(value), wire);
    }

    #[test]
    fn spin_ranges_follow_the_spec() {
        assert_eq!(
            GAIN_RANGE,
            SpinRange {
                min: 0.5,
                max: 2.0,
                step: 0.1,
                digits: 1
            }
        );
        assert_eq!(
            SMOOTHNESS_RANGE,
            SpinRange {
                min: 1.0,
                max: 12.0,
                step: 1.0,
                digits: 0
            }
        );
    }

    proptest! {
        #[test]
        fn gain_round_trips(tenths in Gain::MIN..=Gain::MAX) {
            let gain = Gain::new(tenths).unwrap();
            prop_assert_eq!(gain_to_wire(gain_to_spin(gain)), u32::from(tenths));
        }

        #[test]
        fn smoothness_round_trips(value in Smoothness::MIN..=Smoothness::MAX) {
            let smoothness = Smoothness::new(value).unwrap();
            prop_assert_eq!(smoothness_to_wire(smoothness_to_spin(smoothness)), u32::from(value));
        }

        #[test]
        fn gain_stays_in_range(value in -10.0f64..10.0) {
            let tenths = gain_to_wire(value);
            prop_assert!((u32::from(Gain::MIN)..=u32::from(Gain::MAX)).contains(&tenths));
        }

        #[test]
        fn lighting_round_trips(index in 0..LightingPreset::COUNT) {
            let preset = LightingPreset::new(index);
            prop_assert_eq!(lighting_to_wire(lighting_position(preset)), Some(u32::from(index)));
        }
    }

    #[test]
    fn lighting_names_are_in_hub_order() {
        let names = lighting_names();
        assert_eq!(names.len(), 17);
        assert_eq!(names.first(), Some(&"Static"));
        assert_eq!(names.get(1), Some(&"Breathing"));
        assert_eq!(names.last(), Some(&"Off"));
    }

    #[rstest]
    #[case(17)]
    #[case(255)]
    #[case(NO_POSITION)]
    fn invalid_positions_give_no_index(#[case] position: u32) {
        assert_eq!(lighting_to_wire(position), None);
    }

    #[test]
    fn no_lighting_selects_nothing() {
        assert_eq!(lighting_position(None), NO_POSITION);
    }

    #[rstest]
    #[case(None, "None")]
    #[case(MusicPreset::new(0), "Audio dance - soft")]
    #[case(MusicPreset::new(9), "Raining like silk - regular")]
    fn music_effect_names(#[case] preset: Option<MusicPreset>, #[case] name: &str) {
        assert_eq!(music_effect_name(preset), name);
    }

    #[test]
    fn section_labels() {
        let labels: Vec<_> = Section::ALL.into_iter().map(section_label).collect();
        assert_eq!(labels, ["Device", "Keys", "Lighting", "Audio", "Macros"]);
    }

    #[rstest]
    #[case(None, None, "State: Unknown")]
    #[case(Some("ready"), None, "State: Ready")]
    #[case(Some("waiting-for-device"), None, "State: Waiting for the keyboard")]
    #[case(
        Some("starting"),
        Some("The keyboard is not connected."),
        "State: Starting · Last error: The keyboard is not connected."
    )]
    #[case(Some("paused"), None, "State: paused")]
    fn status_lines(#[case] state: Option<&str>, #[case] error: Option<&str>, #[case] line: &str) {
        assert_eq!(status_line(state, error), line);
    }
}
