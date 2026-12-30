//! Lighting and music presets of Kreo KB Hub 2.0.0.

use std::fmt;
use std::str::FromStr;

/// A preset slug or index that the Hub does not have.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PresetError {
    #[error("{0:?} is not a lighting preset. Use a slug or an index from 0 to 16.")]
    Lighting(String),
    #[error("{0:?} is not a music preset. Use a slug or an index from 0 to 9.")]
    Music(String),
}

/// Parses a decimal index. Only ASCII digits are accepted.
fn decimal(text: &str) -> Option<u8> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

macro_rules! preset {
    (
        $(#[$meta:meta])*
        $name:ident, $error:ident, [$(($slug:literal, $hub:literal)),+ $(,)?]
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(u8);

        impl $name {
            const TABLE: &[(&str, &str)] = &[$(($slug, $hub)),+];

            /// The number of presets.
            pub const COUNT: u8 = Self::TABLE.len() as u8;

            /// Returns the preset at `index`, or None if the Hub has no such preset.
            pub fn new(index: u8) -> Option<Self> {
                (index < Self::COUNT).then_some(Self(index))
            }

            /// Returns the preset with this slug.
            pub fn from_slug(slug: &str) -> Option<Self> {
                Self::all().find(|preset| preset.slug() == slug)
            }

            /// Lists every preset in index order.
            pub fn all() -> impl Iterator<Item = Self> {
                (0..Self::COUNT).map(Self)
            }

            /// The position of the preset in the Hub list.
            pub fn index(self) -> u8 {
                self.0
            }

            /// The slug that the CLI and D-Bus use.
            pub fn slug(self) -> &'static str {
                self.entry().0
            }

            /// The name that the Hub shows.
            pub fn hub_name(self) -> &'static str {
                self.entry().1
            }

            /// The index on the wire. -1 means None.
            pub fn to_wire(preset: Option<Self>) -> i8 {
                preset.map_or(-1, |preset| preset.0 as i8)
            }

            fn entry(self) -> (&'static str, &'static str) {
                Self::TABLE
                    .get(usize::from(self.0))
                    .copied()
                    .unwrap_or(("", ""))
            }
        }

        impl FromStr for $name {
            type Err = PresetError;

            /// Parses a slug or a decimal index.
            fn from_str(text: &str) -> Result<Self, Self::Err> {
                Self::from_slug(text)
                    .or_else(|| decimal(text).and_then(Self::new))
                    .ok_or_else(|| PresetError::$error(text.to_owned()))
            }
        }

        impl TryFrom<u8> for $name {
            type Error = PresetError;

            fn try_from(index: u8) -> Result<Self, Self::Error> {
                Self::new(index).ok_or_else(|| PresetError::$error(index.to_string()))
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.slug())
            }
        }
    };
}

preset!(
    /// A keyboard lighting effect, 0..=16.
    LightingPreset,
    Lighting,
    [
        ("static", "Static"),
        ("breathing", "Breathing"),
        ("color-cycle", "Color Cycle"),
        ("reactive-line", "Reactive Line"),
        ("raindrops", "Raindrops"),
        ("color-wheel", "Color Wheel"),
        ("reactive-ripples", "Reactive Ripples"),
        ("twinkling-stars", "Twinkling Stars"),
        ("retro-snake", "Retro Snake"),
        ("neon-stream", "Neon Stream"),
        ("reaction-single-key", "Reaction Single Key"),
        ("sinewave", "Sinewave"),
        ("color-windmill", "Color Windmill"),
        ("color-waterfall", "Color Waterfall"),
        ("blossom", "Blossom"),
        ("static-per-key", "Static Per Key"),
        ("off", "Off"),
    ]
);

preset!(
    /// A music lighting effect, 0..=9.
    MusicPreset,
    Music,
    [
        ("audio-dance", "Audio dance - soft"),
        ("dazzling", "Dazzling - rock"),
        ("clouds-rise", "Clouds rise and snow fly - routine"),
        ("light-field-change", "Light Field Change - voice"),
        ("gurgling-stream", "The gurgling stream - regular"),
        ("blooming", "Blooming - passion"),
        ("pearl-falling", "Pearl falling jade plate - rock"),
        ("clouds-follow-moon", "Clouds follow the moon - passion"),
        ("mountains-flowing", "Mountains and Flowing Waters - regular"),
        ("raining-silk", "Raining like silk - regular"),
    ]
);

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rstest::rstest;

    #[rstest]
    #[case(0, "static", "Static")]
    #[case(1, "breathing", "Breathing")]
    #[case(2, "color-cycle", "Color Cycle")]
    #[case(3, "reactive-line", "Reactive Line")]
    #[case(4, "raindrops", "Raindrops")]
    #[case(5, "color-wheel", "Color Wheel")]
    #[case(6, "reactive-ripples", "Reactive Ripples")]
    #[case(7, "twinkling-stars", "Twinkling Stars")]
    #[case(8, "retro-snake", "Retro Snake")]
    #[case(9, "neon-stream", "Neon Stream")]
    #[case(10, "reaction-single-key", "Reaction Single Key")]
    #[case(11, "sinewave", "Sinewave")]
    #[case(12, "color-windmill", "Color Windmill")]
    #[case(13, "color-waterfall", "Color Waterfall")]
    #[case(14, "blossom", "Blossom")]
    #[case(15, "static-per-key", "Static Per Key")]
    #[case(16, "off", "Off")]
    fn lighting_table(#[case] index: u8, #[case] slug: &str, #[case] hub: &str) {
        let preset = LightingPreset::new(index).unwrap();
        assert_eq!(preset.slug(), slug);
        assert_eq!(preset.hub_name(), hub);
        assert_eq!(slug.parse::<LightingPreset>(), Ok(preset));
        assert_eq!(index.to_string().parse::<LightingPreset>(), Ok(preset));
    }

    #[rstest]
    #[case(0, "audio-dance", "Audio dance - soft")]
    #[case(1, "dazzling", "Dazzling - rock")]
    #[case(2, "clouds-rise", "Clouds rise and snow fly - routine")]
    #[case(3, "light-field-change", "Light Field Change - voice")]
    #[case(4, "gurgling-stream", "The gurgling stream - regular")]
    #[case(5, "blooming", "Blooming - passion")]
    #[case(6, "pearl-falling", "Pearl falling jade plate - rock")]
    #[case(7, "clouds-follow-moon", "Clouds follow the moon - passion")]
    #[case(8, "mountains-flowing", "Mountains and Flowing Waters - regular")]
    #[case(9, "raining-silk", "Raining like silk - regular")]
    fn music_table(#[case] index: u8, #[case] slug: &str, #[case] hub: &str) {
        let preset = MusicPreset::new(index).unwrap();
        assert_eq!(preset.slug(), slug);
        assert_eq!(preset.hub_name(), hub);
        assert_eq!(slug.parse::<MusicPreset>(), Ok(preset));
        assert_eq!(index.to_string().parse::<MusicPreset>(), Ok(preset));
    }

    #[test]
    fn counts_match_the_hub() {
        assert_eq!(LightingPreset::COUNT, 17);
        assert_eq!(MusicPreset::COUNT, 10);
        assert_eq!(LightingPreset::all().count(), 17);
        assert_eq!(MusicPreset::all().count(), 10);
    }

    #[rstest]
    #[case("17")]
    #[case("-1")]
    #[case("+1")]
    #[case(" 1")]
    #[case("1.0")]
    #[case("")]
    #[case("Static")]
    #[case("static ")]
    #[case("256")]
    fn lighting_rejects(#[case] text: &str) {
        assert_eq!(
            text.parse::<LightingPreset>(),
            Err(PresetError::Lighting(text.to_owned()))
        );
    }

    #[rstest]
    #[case("10")]
    #[case("-1")]
    #[case("audio")]
    #[case("Audio dance - soft")]
    #[case("static")]
    fn music_rejects(#[case] text: &str) {
        assert_eq!(
            text.parse::<MusicPreset>(),
            Err(PresetError::Music(text.to_owned()))
        );
    }

    #[test]
    fn leading_zeros_parse_as_an_index() {
        assert_eq!("007".parse::<MusicPreset>(), Ok(MusicPreset(7)));
    }

    #[test]
    fn wire_index() {
        assert_eq!(LightingPreset::to_wire(None), -1);
        assert_eq!(LightingPreset::to_wire(LightingPreset::new(16)), 16);
        assert_eq!(MusicPreset::to_wire(None), -1);
        assert_eq!(MusicPreset::to_wire(MusicPreset::new(9)), 9);
    }

    proptest! {
        #[test]
        fn lighting_slug_and_index_round_trip(index in 0..LightingPreset::COUNT) {
            let preset = LightingPreset::new(index).unwrap();
            prop_assert_eq!(preset.slug().parse::<LightingPreset>(), Ok(preset));
            prop_assert_eq!(preset.to_string().parse::<LightingPreset>(), Ok(preset));
            prop_assert_eq!(index.to_string().parse::<LightingPreset>(), Ok(preset));
        }

        #[test]
        fn music_slug_and_index_round_trip(index in 0..MusicPreset::COUNT) {
            let preset = MusicPreset::new(index).unwrap();
            prop_assert_eq!(preset.slug().parse::<MusicPreset>(), Ok(preset));
            prop_assert_eq!(preset.to_string().parse::<MusicPreset>(), Ok(preset));
            prop_assert_eq!(index.to_string().parse::<MusicPreset>(), Ok(preset));
        }

        #[test]
        fn out_of_range_indexes_fail(index in 17u8..) {
            prop_assert!(LightingPreset::new(index).is_none());
            prop_assert!(index.to_string().parse::<LightingPreset>().is_err());
            prop_assert!(MusicPreset::new(index).is_none());
        }

        #[test]
        fn any_parsed_text_is_a_slug_or_an_index(text in "\\PC{0,24}") {
            if let Ok(preset) = text.parse::<LightingPreset>() {
                prop_assert!(preset.slug() == text || decimal(&text) == Some(preset.index()));
            }
            if let Ok(preset) = text.parse::<MusicPreset>() {
                prop_assert!(preset.slug() == text || decimal(&text) == Some(preset.index()));
            }
        }
    }
}
