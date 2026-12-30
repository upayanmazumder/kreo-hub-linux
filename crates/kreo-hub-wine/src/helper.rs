//! `HelperHub` runs `kreo-hub-helper.exe` under Wine for each Hub command.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use kreo_hub_core::{
    Gain, Hub, HubError, HubRead, HubStatus, LightingPreset, MusicPreset, Section, Smoothness,
};

use crate::process::{self, RunError};
use crate::wine::Wine;

/// Replaces the helper path. Use it only in tests and development.
pub const HELPER_ENV: &str = "KREO_HUB_HELPER";

const HELPER_FILE: &str = "kreo-hub-helper.exe";

/// The helper timeouts from `docs/spec/helper.md`. `wait-device` has no timeout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeouts {
    /// Every command except `tray`, `show` and `wait-device`.
    pub call: Duration,
    /// `tray` and `show`.
    pub window: Duration,
}

impl Default for Timeouts {
    fn default() -> Self {
        Self {
            call: Duration::from_secs(10),
            window: Duration::from_secs(20),
        }
    }
}

/// The helper or Wine could not be found.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LocateError {
    #[error("Wine is not installed. Install the wine package of your distribution.")]
    NoWine,
    #[error("Kreo could not find its own binary to locate the helper.")]
    NoExe,
}

/// Returns the helper path from the value of `$KREO_HUB_HELPER` and the running binary.
///
/// A non-empty `$KREO_HUB_HELPER` wins. Else the helper is
/// `<exe_dir>/../lib/kreo-hub-linux/kreo-hub-helper.exe`.
pub fn helper_path(override_value: Option<&OsStr>, exe: &Path) -> Option<PathBuf> {
    if let Some(path) = override_value.filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(path));
    }
    let exe_dir = exe.parent()?;
    Some(
        exe_dir
            .join("..")
            .join("lib")
            .join("kreo-hub-linux")
            .join(HELPER_FILE),
    )
}

/// Returns the helper path from the process environment and the running binary.
pub fn default_helper_path() -> Result<PathBuf, LocateError> {
    let exe = std::env::current_exe().map_err(|_| LocateError::NoExe)?;
    helper_path(std::env::var_os(HELPER_ENV).as_deref(), &exe).ok_or(LocateError::NoExe)
}

/// Implements [`Hub`] with `wine <helper> <args>`.
#[derive(Debug, Clone)]
pub struct HelperHub {
    wine: Wine,
    helper: PathBuf,
    prefix: PathBuf,
    timeouts: Timeouts,
}

impl HelperHub {
    /// Runs `helper` with `wine` in `prefix` with the default timeouts.
    pub fn new(wine: Wine, helper: impl Into<PathBuf>, prefix: impl Into<PathBuf>) -> Self {
        Self {
            wine,
            helper: helper.into(),
            prefix: prefix.into(),
            timeouts: Timeouts::default(),
        }
    }

    /// Finds Wine and the helper from the process environment.
    pub fn from_env(prefix: impl Into<PathBuf>) -> Result<Self, LocateError> {
        let wine = Wine::from_env().ok_or(LocateError::NoWine)?;
        Ok(Self::new(wine, default_helper_path()?, prefix))
    }

    /// Replaces the timeouts.
    pub fn with_timeouts(mut self, timeouts: Timeouts) -> Self {
        self.timeouts = timeouts;
        self
    }

    /// The helper path.
    pub fn helper(&self) -> &Path {
        &self.helper
    }

    fn call(&self, args: &[&str], timeout: Option<Duration>) -> Result<String, HubError> {
        let mut command = self.wine.hub_command(&self.prefix);
        command.arg(&self.helper).args(args);
        let finished = process::run(&mut command, timeout).map_err(|error| match error {
            RunError::Spawn(error) => HubError::Failed(format!(
                "Kreo could not run Wine at {}: {error}",
                self.wine.binary().display()
            )),
            RunError::Timeout => HubError::Failed(format!(
                "The Kreo KB Hub helper did not answer within {:?}.",
                timeout.unwrap_or_default()
            )),
        })?;
        match finished.status.code() {
            Some(0) => Ok(finished.stdout),
            Some(3) => Err(HubError::NoDevice),
            code => Err(HubError::Failed(failure_text(&finished.stderr, code))),
        }
    }

    fn command(&self, args: &[&str]) -> Result<(), HubError> {
        self.call(args, Some(self.timeouts.call)).map(drop)
    }
}

fn failure_text(stderr: &str, code: Option<i32>) -> String {
    let text = stderr.trim();
    if !text.is_empty() {
        return text.to_owned();
    }
    match code {
        Some(code) => format!("The Kreo KB Hub helper failed with exit {code}."),
        None => "The Kreo KB Hub helper stopped on a signal.".to_owned(),
    }
}

fn unexpected(command: &str, stdout: &str) -> HubError {
    HubError::Failed(format!(
        "The Kreo KB Hub helper printed unexpected {command} output: {:?}",
        stdout.trim()
    ))
}

/// Parses `ready` or `disconnected`.
pub(crate) fn parse_status(stdout: &str) -> Option<HubStatus> {
    match stdout.trim() {
        "ready" => Some(HubStatus::Ready),
        "disconnected" => Some(HubStatus::Disconnected),
        _ => None,
    }
}

/// Parses `<audio_index> <lighting_index>`, where -1 means not filled.
pub(crate) fn parse_read(stdout: &str) -> Option<HubRead> {
    let mut fields = stdout.split_whitespace();
    let music = parse_index(fields.next()?)?;
    let lighting = parse_index(fields.next()?)?;
    fields
        .next()
        .is_none()
        .then_some(HubRead { music, lighting })
}

fn parse_index(field: &str) -> Option<i8> {
    field.parse::<i8>().ok().filter(|index| *index >= -1)
}

impl Hub for HelperHub {
    fn tray(&mut self) -> Result<(), HubError> {
        self.call(&["tray"], Some(self.timeouts.window)).map(drop)
    }

    fn status(&mut self) -> Result<HubStatus, HubError> {
        let stdout = self.call(&["status"], Some(self.timeouts.call))?;
        parse_status(&stdout).ok_or_else(|| unexpected("status", &stdout))
    }

    fn read(&mut self) -> Result<HubRead, HubError> {
        let stdout = self.call(&["read"], Some(self.timeouts.call))?;
        parse_read(&stdout).ok_or_else(|| unexpected("read", &stdout))
    }

    fn show(&mut self) -> Result<(), HubError> {
        self.call(&["show"], Some(self.timeouts.window)).map(drop)
    }

    fn wait_device(&mut self) -> Result<(), HubError> {
        self.call(&["wait-device"], None).map(drop)
    }

    fn open(&mut self, section: Section) -> Result<(), HubError> {
        self.command(&["open", section.as_str()])
    }

    fn preset_lighting(&mut self, preset: LightingPreset) -> Result<(), HubError> {
        self.command(&["preset", "lighting", &preset.index().to_string()])
    }

    fn preset_music(&mut self, preset: MusicPreset) -> Result<(), HubError> {
        self.command(&["preset", "audio", &preset.index().to_string()])
    }

    fn tune(&mut self, gain: Gain, smoothness: Smoothness) -> Result<(), HubError> {
        self.command(&[
            "tune",
            &gain.tenths().to_string(),
            &smoothness.get().to_string(),
        ])
    }

    fn toggle_audio(&mut self) -> Result<(), HubError> {
        self.command(&["toggle-audio"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rstest::rstest;

    #[test]
    fn override_wins() {
        let path = helper_path(
            Some(OsStr::new("/tmp/fake.exe")),
            Path::new("/usr/bin/kreo-hubd"),
        );
        assert_eq!(path, Some(PathBuf::from("/tmp/fake.exe")));
    }

    #[rstest]
    #[case(None)]
    #[case(Some(OsStr::new("")))]
    fn installed_path(#[case] value: Option<&OsStr>) {
        let path = helper_path(value, Path::new("/usr/bin/kreo-hubd"));
        assert_eq!(
            path,
            Some(PathBuf::from(
                "/usr/bin/../lib/kreo-hub-linux/kreo-hub-helper.exe"
            ))
        );
    }

    #[rstest]
    #[case("ready\n", Some(HubStatus::Ready))]
    #[case("disconnected\r\n", Some(HubStatus::Disconnected))]
    #[case("", None)]
    #[case("busy", None)]
    fn status_output(#[case] stdout: &str, #[case] expected: Option<HubStatus>) {
        assert_eq!(parse_status(stdout), expected);
    }

    #[rstest]
    #[case("3 7\n", Some(HubRead { music: 3, lighting: 7 }))]
    #[case("-1 -1", Some(HubRead { music: -1, lighting: -1 }))]
    #[case("3", None)]
    #[case("3 7 1", None)]
    #[case("-2 0", None)]
    #[case("a b", None)]
    fn read_output(#[case] stdout: &str, #[case] expected: Option<HubRead>) {
        assert_eq!(parse_read(stdout), expected);
    }

    #[rstest]
    #[case(
        "  Kreo KB Hub is not running.\n",
        Some(1),
        "Kreo KB Hub is not running."
    )]
    #[case("", Some(1), "The Kreo KB Hub helper failed with exit 1.")]
    #[case("", None, "The Kreo KB Hub helper stopped on a signal.")]
    fn failure_texts(#[case] stderr: &str, #[case] code: Option<i32>, #[case] expected: &str) {
        assert_eq!(failure_text(stderr, code), expected);
    }

    proptest! {
        #[test]
        fn read_round_trips(music in -1i8..=9, lighting in -1i8..=16) {
            let stdout = format!("{music} {lighting}\n");
            prop_assert_eq!(parse_read(&stdout), Some(HubRead { music, lighting }));
        }

        #[test]
        fn read_never_panics(stdout in ".*") {
            let _ = parse_read(&stdout);
        }
    }
}
