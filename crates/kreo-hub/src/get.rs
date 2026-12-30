//! `get` and `presets`: read the state file and print the preset tables.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use kreo_hub_core::{DAMAGED, Gain, LightingPreset, MusicPreset, Settings};

/// Reads the state file like the daemon does.
///
/// A missing file gives the defaults. A damaged or unreadable file prints [`DAMAGED`] to
/// `err` and gives the defaults.
pub(crate) fn load(path: &Path, err: &mut dyn Write) -> Settings {
    let settings = match fs::read_to_string(path) {
        Ok(text) => Settings::from_toml(&text).ok(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Some(Settings::default()),
        Err(_) => None,
    };
    settings.unwrap_or_else(|| {
        // The defaults are still usable when stderr is closed.
        let _ = writeln!(err, "{DAMAGED}");
        Settings::default()
    })
}

/// Formats a gain in tenths as a decimal, such as `1.9`.
pub(crate) fn gain_decimal(gain: Gain) -> String {
    let tenths = gain.tenths();
    format!("{}.{}", tenths / 10, tenths % 10)
}

/// Prints one `key: value` line per field, with preset names and the gain as a decimal.
pub(crate) fn render(settings: &Settings) -> String {
    let lighting = settings.lighting.map_or("none", LightingPreset::hub_name);
    let music = settings.music.map_or("none", MusicPreset::hub_name);
    format!(
        "mode: {}\nlighting: {lighting}\nmusic: {music}\ngain: {}\nsmoothness: {}\n",
        settings.mode,
        gain_decimal(settings.gain),
        settings.smoothness.get(),
    )
}

/// The table of `presets`: the type, index, slug and Hub name of each preset.
pub(crate) fn presets_table() -> String {
    let rows: Vec<(&str, u8, &str, &str)> = LightingPreset::all()
        .map(|p| ("lighting", p.index(), p.slug(), p.hub_name()))
        .chain(MusicPreset::all().map(|p| ("music", p.index(), p.slug(), p.hub_name())))
        .collect();
    let slug_width = rows
        .iter()
        .map(|(_, _, slug, _)| slug.len())
        .chain(["SLUG".len()])
        .max()
        .unwrap_or(0);
    let mut table = format!("TYPE      INDEX  {:slug_width$}  NAME\n", "SLUG");
    for (kind, index, slug, name) in rows {
        // Writing to a String cannot fail.
        let _ = writeln!(table, "{kind:<8}  {index:>5}  {slug:slug_width$}  {name}");
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;
    use kreo_hub_core::{Mode, Smoothness};
    use rstest::rstest;

    #[rstest]
    #[case(5, "0.5")]
    #[case(10, "1.0")]
    #[case(19, "1.9")]
    #[case(20, "2.0")]
    fn gains(#[case] tenths: u8, #[case] text: &str) {
        assert_eq!(gain_decimal(Gain::new(tenths).unwrap()), text);
    }

    #[test]
    fn renders_the_defaults() {
        assert_eq!(
            render(&Settings::default()),
            "mode: audio\nlighting: none\nmusic: none\ngain: 1.9\nsmoothness: 8\n"
        );
    }

    #[test]
    fn renders_preset_names() {
        let settings = Settings {
            mode: Mode::Lighting,
            lighting: LightingPreset::new(1),
            music: MusicPreset::new(9),
            gain: Gain::new(5).unwrap(),
            smoothness: Smoothness::new(12).unwrap(),
        };
        assert_eq!(
            render(&settings),
            "mode: lighting\nlighting: Breathing\nmusic: Raining like silk - regular\n\
             gain: 0.5\nsmoothness: 12\n"
        );
    }

    #[test]
    fn table_lists_every_preset() {
        let table = presets_table();
        let lines: Vec<&str> = table.lines().collect();
        assert_eq!(lines.len(), 1 + 17 + 10);
        assert!(lines[0].starts_with("TYPE"));
        assert!(
            lines[1].starts_with("lighting")
                && lines[1].contains(" static ")
                && lines[1].ends_with("  Static")
        );
        assert!(lines[27].starts_with("music") && lines[27].contains("raining-silk"));
    }
}
