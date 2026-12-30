//! The TOML state file at `$XDG_STATE_HOME/kreo-hub-linux/settings.toml`.

use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::preset::{LightingPreset, MusicPreset};
use crate::settings::{Gain, Mode, Settings, Smoothness};

/// The message that a damaged state file logs.
pub const DAMAGED: &str = "Kreo settings are damaged. Using defaults.";

const STATE_DIR: &str = "kreo-hub-linux";
const STATE_FILE: &str = "settings.toml";

/// An error from the state file.
#[derive(Debug, thiserror::Error)]
pub enum StateError {
    #[error("Kreo could not write the settings to {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
    #[error("Kreo could not encode the settings: {0}")]
    Encode(#[from] toml::ser::Error),
    #[error("The settings TOML is not valid: {0}")]
    Syntax(#[from] toml::de::Error),
    #[error("The settings TOML has an out-of-range {0}.")]
    Range(&'static str),
}

#[derive(Serialize, Deserialize)]
struct StateFile {
    mode: Mode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lighting: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    music: Option<u8>,
    gain: u8,
    smoothness: u8,
}

/// Returns the state file path from the values of `$XDG_STATE_HOME` and `$HOME`.
///
/// An unset, empty or relative `$XDG_STATE_HOME` falls back to `~/.local/state`.
pub fn state_path(xdg_state_home: Option<&OsStr>, home: Option<&OsStr>) -> Option<PathBuf> {
    let absolute =
        |value: Option<&OsStr>| value.map(PathBuf::from).filter(|path| path.is_absolute());
    let base = absolute(xdg_state_home)
        .or_else(|| absolute(home).map(|home| home.join(".local/state")))?;
    Some(base.join(STATE_DIR).join(STATE_FILE))
}

/// Returns the state file path from the process environment.
pub fn default_state_path() -> Option<PathBuf> {
    state_path(
        std::env::var_os("XDG_STATE_HOME").as_deref(),
        std::env::var_os("HOME").as_deref(),
    )
}

fn optional<P>(
    value: Option<u8>,
    new: fn(u8) -> Option<P>,
    field: &'static str,
) -> Result<Option<P>, StateError> {
    value
        .map(|index| new(index).ok_or(StateError::Range(field)))
        .transpose()
}

impl Settings {
    /// Encodes the settings as the state file text. None presets are omitted.
    pub fn to_toml(&self) -> Result<String, StateError> {
        let file = StateFile {
            mode: self.mode,
            lighting: self.lighting.map(LightingPreset::index),
            music: self.music.map(MusicPreset::index),
            gain: self.gain.tenths(),
            smoothness: self.smoothness.get(),
        };
        Ok(toml::to_string(&file)?)
    }

    /// Parses the state file text.
    pub fn from_toml(text: &str) -> Result<Self, StateError> {
        let file: StateFile = toml::from_str(text)?;
        Ok(Self {
            mode: file.mode,
            lighting: optional(file.lighting, LightingPreset::new, "lighting")?,
            music: optional(file.music, MusicPreset::new, "music")?,
            gain: Gain::new(file.gain).ok_or(StateError::Range("gain"))?,
            smoothness: Smoothness::new(file.smoothness).ok_or(StateError::Range("smoothness"))?,
        })
    }

    /// Reads the state file.
    ///
    /// A missing file gives the defaults. A damaged, out-of-range or unreadable file logs
    /// [`DAMAGED`] and gives the defaults.
    pub fn load(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(text) => Self::from_toml(&text).unwrap_or_else(|_| damaged()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(_) => damaged(),
        }
    }

    /// Writes the state file atomically.
    ///
    /// The text goes to a temp file in the same directory. The temp file then replaces the
    /// state file with a rename.
    pub fn save(&self, path: &Path) -> Result<(), StateError> {
        let text = self.to_toml()?;
        write_atomic(path, text.as_bytes()).map_err(|source| StateError::Write {
            path: path.to_owned(),
            source,
        })
    }
}

fn damaged() -> Settings {
    tracing::warn!("{DAMAGED}");
    Settings::default()
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);

    let dir = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    };
    let name = path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "the state path has no file name",
        )
    })?;
    fs::create_dir_all(dir)?;

    let mut temp_name = std::ffi::OsString::from(".");
    temp_name.push(name);
    temp_name.push(format!(
        ".{}.{}.tmp",
        process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let temp = dir.join(temp_name);

    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::rename(&temp, path)?;
        // Sync the directory so that the rename survives a crash.
        fs::File::open(dir)?.sync_all()
    })();
    if result.is_err() {
        // The temp file may not exist. A failed removal changes nothing.
        let _ = fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::tests::any_settings;
    use proptest::prelude::*;
    use rstest::rstest;
    use std::sync::{Arc, Mutex};
    use tracing::field::{Field, Visit};
    use tracing::span::{Attributes, Id, Record};
    use tracing::{Event, Metadata, Subscriber};

    /// Records the message of every event on this thread.
    #[derive(Clone, Default)]
    struct Messages(Arc<Mutex<Vec<String>>>);

    impl Messages {
        fn take(&self) -> Vec<String> {
            std::mem::take(&mut *self.0.lock().unwrap())
        }
    }

    struct MessageVisitor<'a>(&'a mut String);

    impl Visit for MessageVisitor<'_> {
        fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
            if field.name() == "message" {
                *self.0 = format!("{value:?}");
            }
        }
    }

    impl Subscriber for Messages {
        fn enabled(&self, _: &Metadata<'_>) -> bool {
            true
        }
        fn new_span(&self, _: &Attributes<'_>) -> Id {
            Id::from_u64(1)
        }
        fn record(&self, _: &Id, _: &Record<'_>) {}
        fn record_follows_from(&self, _: &Id, _: &Id) {}
        fn event(&self, event: &Event<'_>) {
            let mut message = String::new();
            event.record(&mut MessageVisitor(&mut message));
            self.0.lock().unwrap().push(message);
        }
        fn enter(&self, _: &Id) {}
        fn exit(&self, _: &Id) {}
    }

    /// A fresh directory under the system temp directory.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("kreo-hub-core-{}-{name}", process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn load_logged(path: &Path) -> (Settings, Vec<String>) {
        let messages = Messages::default();
        let settings = tracing::subscriber::with_default(messages.clone(), || Settings::load(path));
        (settings, messages.take())
    }

    const SPEC_EXAMPLE: &str =
        "mode = \"audio\"\nlighting = 1\nmusic = 0\ngain = 19\nsmoothness = 8\n";

    #[test]
    fn spec_example_parses_and_encodes() {
        let settings = Settings::from_toml(SPEC_EXAMPLE).unwrap();
        assert_eq!(settings.mode, Mode::Music);
        assert_eq!(settings.lighting, LightingPreset::new(1));
        assert_eq!(settings.music, MusicPreset::new(0));
        assert_eq!(settings.to_toml().unwrap(), SPEC_EXAMPLE);
    }

    #[test]
    fn none_presets_are_omitted() {
        let text = Settings::default().to_toml().unwrap();
        assert_eq!(text, "mode = \"audio\"\ngain = 19\nsmoothness = 8\n");
        assert_eq!(Settings::from_toml(&text).unwrap(), Settings::default());
    }

    #[rstest]
    #[case("mode = \"music\"\ngain = 19\nsmoothness = 8\n")]
    #[case("mode = \"audio\"\nlighting = 17\ngain = 19\nsmoothness = 8\n")]
    #[case("mode = \"audio\"\nlighting = -1\ngain = 19\nsmoothness = 8\n")]
    #[case("mode = \"audio\"\nmusic = 10\ngain = 19\nsmoothness = 8\n")]
    #[case("mode = \"audio\"\ngain = 4\nsmoothness = 8\n")]
    #[case("mode = \"audio\"\ngain = 21\nsmoothness = 8\n")]
    #[case("mode = \"audio\"\ngain = 19\nsmoothness = 0\n")]
    #[case("mode = \"audio\"\ngain = 19\nsmoothness = 13\n")]
    #[case("mode = \"audio\"\ngain = 300\nsmoothness = 8\n")]
    #[case("mode = \"audio\"\nsmoothness = 8\n")]
    #[case("gain = 19\nsmoothness = 8\n")]
    #[case("mode = audio\n")]
    #[case("\u{0}\u{1}")]
    fn damaged_text_is_rejected(#[case] text: &str) {
        assert!(Settings::from_toml(text).is_err());
    }

    #[test]
    fn missing_file_gives_defaults_without_a_log() {
        let dir = TempDir::new("missing");
        let (settings, messages) = load_logged(&dir.0.join("settings.toml"));
        assert_eq!(settings, Settings::default());
        assert!(messages.is_empty());
    }

    #[rstest]
    #[case::syntax("damaged-syntax", b"mode = \"audio".as_slice())]
    #[case::range("damaged-range", b"mode = \"audio\"\ngain = 40\nsmoothness = 8\n".as_slice())]
    #[case::utf8("damaged-utf8", b"\xff\xfe".as_slice())]
    fn damaged_file_gives_defaults_and_logs(#[case] name: &str, #[case] bytes: &[u8]) {
        let dir = TempDir::new(name);
        let path = dir.0.join("settings.toml");
        fs::write(&path, bytes).unwrap();
        let (settings, messages) = load_logged(&path);
        assert_eq!(settings, Settings::default());
        assert_eq!(messages, [DAMAGED]);
        assert_eq!(DAMAGED, "Kreo settings are damaged. Using defaults.");
    }

    #[test]
    fn save_creates_the_directory_and_leaves_no_temp_file() {
        let dir = TempDir::new("save");
        let path = dir.0.join("state/kreo-hub-linux/settings.toml");
        let settings = Settings {
            mode: Mode::Lighting,
            lighting: LightingPreset::new(4),
            ..Settings::default()
        };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);

        let replacement = Settings {
            mode: Mode::Hub,
            ..settings
        };
        replacement.save(&path).unwrap();
        assert_eq!(Settings::load(&path), replacement);

        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["settings.toml"]);
    }

    #[test]
    fn failed_save_keeps_the_old_file() {
        let dir = TempDir::new("failed-save");
        let path = dir.0.join("settings.toml");
        fs::create_dir(&path).unwrap();
        let error = Settings::default().save(&path).unwrap_err();
        assert!(matches!(error, StateError::Write { .. }));
        let names: Vec<_> = fs::read_dir(&dir.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["settings.toml"]);
    }

    #[rstest]
    #[case(
        Some("/xdg"),
        Some("/home/u"),
        Some("/xdg/kreo-hub-linux/settings.toml")
    )]
    #[case(
        None,
        Some("/home/u"),
        Some("/home/u/.local/state/kreo-hub-linux/settings.toml")
    )]
    #[case(
        Some(""),
        Some("/home/u"),
        Some("/home/u/.local/state/kreo-hub-linux/settings.toml")
    )]
    #[case(
        Some("relative"),
        Some("/home/u"),
        Some("/home/u/.local/state/kreo-hub-linux/settings.toml")
    )]
    #[case(None, None, None)]
    #[case(None, Some("relative"), None)]
    fn state_paths(
        #[case] xdg: Option<&str>,
        #[case] home: Option<&str>,
        #[case] expected: Option<&str>,
    ) {
        assert_eq!(
            state_path(xdg.map(OsStr::new), home.map(OsStr::new)),
            expected.map(PathBuf::from)
        );
    }

    proptest! {
        #[test]
        fn toml_round_trips(settings in any_settings()) {
            let text = settings.to_toml().unwrap();
            prop_assert_eq!(Settings::from_toml(&text).unwrap(), settings);
        }
    }
}
