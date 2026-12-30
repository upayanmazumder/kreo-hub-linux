//! The Wine prefix, the installer cache and the Hub files.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const APP_DIR: &str = "kreo-hub-linux";
const INSTALLER_FILE: &str = "Kreo_KB_Software.exe";
const HUB_DIR: &str = "drive_c/Program Files (x86)/Kreo KB Hub";

/// The `Ver` value in `Cfg.ini` of Kreo KB Hub 2.0.0.
pub const TESTED_HUB_VERSION: &str = "0x200";

/// The data and cache directories of kreo-hub-linux.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    data: PathBuf,
    cache: PathBuf,
}

impl Paths {
    /// Returns the paths from the values of `$XDG_DATA_HOME`, `$XDG_CACHE_HOME` and `$HOME`.
    ///
    /// An unset, empty or relative XDG value falls back to `~/.local/share` or `~/.cache`.
    pub fn new(
        xdg_data_home: Option<&OsStr>,
        xdg_cache_home: Option<&OsStr>,
        home: Option<&OsStr>,
    ) -> Option<Self> {
        let absolute =
            |value: Option<&OsStr>| value.map(PathBuf::from).filter(|path| path.is_absolute());
        let home = absolute(home);
        let base = |xdg: Option<&OsStr>, fallback: &str| {
            absolute(xdg).or_else(|| home.as_ref().map(|home| home.join(fallback)))
        };
        Some(Self {
            data: base(xdg_data_home, ".local/share")?.join(APP_DIR),
            cache: base(xdg_cache_home, ".cache")?.join(APP_DIR),
        })
    }

    /// Returns the paths from the process environment.
    pub fn from_env() -> Option<Self> {
        Self::new(
            std::env::var_os("XDG_DATA_HOME").as_deref(),
            std::env::var_os("XDG_CACHE_HOME").as_deref(),
            std::env::var_os("HOME").as_deref(),
        )
    }

    /// The Wine prefix: `$XDG_DATA_HOME/kreo-hub-linux/prefix`.
    pub fn prefix(&self) -> PathBuf {
        self.data.join("prefix")
    }

    /// The directory of the Hub inside the prefix.
    pub fn hub_dir(&self) -> PathBuf {
        self.prefix().join(HUB_DIR)
    }

    /// The Hub executable.
    pub fn oem_drv(&self) -> PathBuf {
        self.hub_dir().join("OemDrv.exe")
    }

    /// The Hub configuration file that holds `Ver`.
    pub fn cfg_ini(&self) -> PathBuf {
        self.hub_dir().join("Cfg.ini")
    }

    /// The downloaded installer: `$XDG_CACHE_HOME/kreo-hub-linux/Kreo_KB_Software.exe`.
    pub fn installer_cache(&self) -> PathBuf {
        self.cache.join(INSTALLER_FILE)
    }

    /// Reports whether `OemDrv.exe` exists in the prefix.
    pub fn hub_installed(&self) -> bool {
        self.oem_drv().is_file()
    }
}

/// Reads `Ver` from a Hub `Cfg.ini`. Returns None when the file has no `Ver` key.
pub fn hub_version(cfg_ini: &Path) -> io::Result<Option<String>> {
    Ok(parse_hub_version(&fs::read(cfg_ini)?))
}

/// Finds `Ver` in the bytes of a Hub `Cfg.ini`.
///
/// The file can be UTF-8, ANSI or UTF-16LE with a byte order mark. The key ignores case and
/// the section.
pub fn parse_hub_version(bytes: &[u8]) -> Option<String> {
    let text = decode(bytes);
    text.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        key.trim()
            .eq_ignore_ascii_case("ver")
            .then(|| value.trim().to_owned())
    })
}

fn decode(bytes: &[u8]) -> String {
    match bytes {
        [0xff, 0xfe, rest @ ..] => {
            let units: Vec<u16> = rest
                .chunks_exact(2)
                .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
                .collect();
            String::from_utf16_lossy(&units)
        }
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use rstest::rstest;

    fn os(value: &str) -> Option<&OsStr> {
        Some(OsStr::new(value))
    }

    #[test]
    fn xdg_values_win() {
        let paths = Paths::new(os("/data"), os("/cache"), os("/home/u")).unwrap();
        assert_eq!(paths.prefix(), Path::new("/data/kreo-hub-linux/prefix"));
        assert_eq!(
            paths.installer_cache(),
            Path::new("/cache/kreo-hub-linux/Kreo_KB_Software.exe")
        );
        assert_eq!(
            paths.oem_drv(),
            Path::new(
                "/data/kreo-hub-linux/prefix/drive_c/Program Files (x86)/Kreo KB Hub/OemDrv.exe"
            )
        );
        assert_eq!(
            paths.cfg_ini(),
            Path::new(
                "/data/kreo-hub-linux/prefix/drive_c/Program Files (x86)/Kreo KB Hub/Cfg.ini"
            )
        );
    }

    #[rstest]
    #[case(None, None)]
    #[case(os(""), os(""))]
    #[case(os("relative"), os("relative"))]
    fn home_fallbacks(#[case] data: Option<&OsStr>, #[case] cache: Option<&OsStr>) {
        let paths = Paths::new(data, cache, os("/home/u")).unwrap();
        assert_eq!(
            paths.prefix(),
            Path::new("/home/u/.local/share/kreo-hub-linux/prefix")
        );
        assert_eq!(
            paths.installer_cache(),
            Path::new("/home/u/.cache/kreo-hub-linux/Kreo_KB_Software.exe")
        );
    }

    #[test]
    fn no_home_and_no_xdg_gives_none() {
        assert_eq!(Paths::new(None, os("/cache"), None), None);
        assert_eq!(Paths::new(os("/data"), None, os("rel")), None);
    }

    #[rstest]
    #[case(b"[Main]\r\nVer=0x200\r\n".as_slice(), Some("0x200"))]
    #[case(b"\xef\xbb\xbf[Main]\nver = 0x201 \n".as_slice(), Some("0x201"))]
    #[case(b"[Main]\nVersion=3\n".as_slice(), None)]
    #[case(b"".as_slice(), None)]
    fn version_lines(#[case] bytes: &[u8], #[case] expected: Option<&str>) {
        assert_eq!(parse_hub_version(bytes).as_deref(), expected);
    }

    #[test]
    fn version_utf16() {
        let mut bytes = vec![0xff, 0xfe];
        for unit in "[Main]\r\nVer=0x200\r\n".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        assert_eq!(parse_hub_version(&bytes).as_deref(), Some("0x200"));
    }

    #[test]
    fn version_from_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Cfg.ini");
        fs::write(&path, "Ver=0x200\n").unwrap();
        assert_eq!(
            hub_version(&path).unwrap().as_deref(),
            Some(TESTED_HUB_VERSION)
        );
    }

    proptest! {
        #[test]
        fn version_round_trips(version in "[0-9a-zA-Z]{1,8}", other in "[A-Za-z]{1,6}") {
            prop_assume!(!other.eq_ignore_ascii_case("ver"));
            let text = format!("[Main]\n{other}=1\nVer={version}\n");
            prop_assert_eq!(parse_hub_version(text.as_bytes()), Some(version));
        }
    }
}
