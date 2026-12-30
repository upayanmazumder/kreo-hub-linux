//! The clap definition of the commands.

use std::path::PathBuf;

use clap::builder::{PossibleValuesParser, TypedValueParser};
use clap::{Parser, Subcommand, ValueEnum};
use kreo_hub_core::{Gain, LightingPreset, MusicPreset, PresetError, Section, Smoothness};

/// Control Kreo KB Hub on Linux.
#[derive(Debug, Parser)]
#[command(name = "kreo-hub", version)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Install Kreo KB Hub into the private Wine prefix.
    Setup {
        /// Use this installer instead of a download.
        #[arg(long, value_name = "PATH")]
        installer: Option<PathBuf>,
        /// Continue when the installer checksum does not match.
        #[arg(long)]
        skip_verify: bool,
    },
    /// Check Wine, the Hub, the device access and the service.
    Doctor,
    /// Print the saved settings. This works without the daemon.
    Get {
        /// Print the settings as one line of JSON.
        #[arg(long)]
        json: bool,
    },
    /// Show a lighting preset.
    Lighting {
        /// The preset slug or index. Run kreo-hub presets for the list.
        #[arg(value_name = "SLUG|INDEX")]
        preset: LightingPreset,
    },
    /// React to music. Omitted values keep the saved values.
    Music {
        /// The music preset slug or index, or current to keep the Hub effect.
        #[arg(long, value_name = "SLUG|INDEX|current", value_parser = parse_effect)]
        effect: Option<Effect>,
        /// The gain from 0.5 to 2.0 with one decimal digit.
        #[arg(long, value_name = "0.5-2.0", value_parser = parse_gain)]
        gain: Option<Gain>,
        /// The smoothness from 1 to 12.
        #[arg(long, value_name = "1-12", value_parser = parse_smoothness)]
        smoothness: Option<Smoothness>,
    },
    /// Show the Hub on an editor page. The Hub then controls the lighting.
    Open {
        /// The Hub page.
        #[arg(value_parser = section_parser())]
        section: Section,
    },
    /// Show the Hub window.
    Show,
    /// Print the daemon state.
    Status,
    /// List the lighting and music presets.
    Presets,
    /// Print a shell completion script.
    Completions {
        /// The shell.
        shell: CompletionShell,
    },
}

/// The `--effect` value of `music`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Effect {
    /// Keep the effect that the Hub shows. The CLI sends -1.
    Current,
    /// Use this preset.
    Preset(MusicPreset),
}

fn parse_effect(text: &str) -> Result<Effect, PresetError> {
    if text == "current" {
        return Ok(Effect::Current);
    }
    text.parse().map(Effect::Preset)
}

/// Parses a gain such as `1.9` into tenths.
fn parse_gain(text: &str) -> Result<Gain, String> {
    let invalid = || format!("{text:?} is not a gain. Use a decimal from 0.5 to 2.0, such as 1.9.");
    let (whole, tenth) = text.split_once('.').unwrap_or((text, "0"));
    let digits = |part: &str, max_len: usize| {
        !part.is_empty() && part.len() <= max_len && part.bytes().all(|b| b.is_ascii_digit())
    };
    if !digits(whole, 2) || !digits(tenth, 1) {
        return Err(invalid());
    }
    let whole: u8 = whole.parse().map_err(|_| invalid())?;
    let tenth: u8 = tenth.parse().map_err(|_| invalid())?;
    whole
        .checked_mul(10)
        .and_then(|tenths| tenths.checked_add(tenth))
        .and_then(Gain::new)
        .ok_or_else(invalid)
}

fn parse_smoothness(text: &str) -> Result<Smoothness, String> {
    text.parse::<u8>()
        .ok()
        .filter(|_| text.bytes().all(|b| b.is_ascii_digit()))
        .and_then(Smoothness::new)
        .ok_or_else(|| format!("{text:?} is not a smoothness. Use a whole number from 1 to 12."))
}

fn section_parser() -> impl TypedValueParser<Value = Section> {
    PossibleValuesParser::new(Section::ALL.map(Section::as_str))
        .try_map(|text: String| text.parse::<Section>())
}

/// The shells that `completions` supports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum CompletionShell {
    Bash,
    Zsh,
    Fish,
}

impl CompletionShell {
    pub(crate) fn generator(self) -> clap_complete::Shell {
        match self {
            Self::Bash => clap_complete::Shell::Bash,
            Self::Zsh => clap_complete::Shell::Zsh,
            Self::Fish => clap_complete::Shell::Fish,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    use rstest::rstest;

    #[test]
    fn the_command_is_valid() {
        Cli::command().debug_assert();
    }

    #[rstest]
    #[case("0.5", 5)]
    #[case("1.9", 19)]
    #[case("2.0", 20)]
    #[case("2", 20)]
    #[case("01.0", 10)]
    fn gains(#[case] text: &str, #[case] tenths: u8) {
        assert_eq!(parse_gain(text).unwrap().tenths(), tenths);
    }

    #[rstest]
    #[case("0.4")]
    #[case("2.1")]
    #[case("1.95")]
    #[case(".5")]
    #[case("1.")]
    #[case("-1.0")]
    #[case("+1.0")]
    #[case("1,5")]
    #[case("19")]
    #[case("255.9")]
    #[case("")]
    fn gain_rejects(#[case] text: &str) {
        assert!(parse_gain(text).is_err());
    }

    #[rstest]
    #[case("1", Some(1))]
    #[case("12", Some(12))]
    #[case("0", None)]
    #[case("13", None)]
    #[case("+3", None)]
    #[case("3.0", None)]
    fn smoothness(#[case] text: &str, #[case] value: Option<u8>) {
        assert_eq!(parse_smoothness(text).ok().map(Smoothness::get), value);
    }

    #[rstest]
    #[case("current", Some(Effect::Current))]
    #[case("dazzling", Some(Effect::Preset(MusicPreset::new(1).unwrap())))]
    #[case("9", Some(Effect::Preset(MusicPreset::new(9).unwrap())))]
    #[case("10", None)]
    #[case("Current", None)]
    fn effects(#[case] text: &str, #[case] effect: Option<Effect>) {
        assert_eq!(parse_effect(text).ok(), effect);
    }
}
