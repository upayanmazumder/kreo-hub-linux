//! The `wine` binary and the Wine environment.

use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Replaces the `wine` binary. Use it only in tests and development.
pub const WINE_ENV: &str = "KREO_HUB_WINE";

/// The DLL overrides for the Hub and the helper.
pub(crate) const DLL_OVERRIDES: &str = "mscoree,mshtml=";

/// The DLL overrides for setup. The `winemenubuilder` override prevents stray Wine menu entries.
pub(crate) const SETUP_DLL_OVERRIDES: &str = "mscoree,mshtml=;winemenubuilder.exe=d";

/// The `wine` binary. `wineboot` resolves next to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wine {
    binary: PathBuf,
}

impl Wine {
    /// Uses the `wine` binary at `binary`.
    pub fn at(binary: impl Into<PathBuf>) -> Self {
        Self {
            binary: binary.into(),
        }
    }

    /// Finds `wine` from the values of `$KREO_HUB_WINE` and `$PATH`.
    ///
    /// A non-empty `$KREO_HUB_WINE` wins. Else the first executable `wine` on `$PATH` wins.
    pub fn find(override_value: Option<&OsStr>, path: Option<&OsStr>) -> Option<Self> {
        if let Some(binary) = override_value.filter(|value| !value.is_empty()) {
            return Some(Self::at(binary));
        }
        std::env::split_paths(path?)
            .filter(|dir| dir.is_absolute())
            .map(|dir| dir.join("wine"))
            .find(|candidate| is_executable(candidate))
            .map(Self::at)
    }

    /// Finds `wine` from the process environment.
    pub fn from_env() -> Option<Self> {
        Self::find(
            std::env::var_os(WINE_ENV).as_deref(),
            std::env::var_os("PATH").as_deref(),
        )
    }

    /// The `wine` binary.
    pub fn binary(&self) -> &Path {
        &self.binary
    }

    /// The `wineboot` binary next to `wine`.
    pub fn wineboot(&self) -> PathBuf {
        match self.binary.parent() {
            Some(dir) if !dir.as_os_str().is_empty() => dir.join("wineboot"),
            _ => PathBuf::from("wineboot"),
        }
    }

    /// A `wine` command with the Hub environment from `docs/spec/helper.md`.
    pub(crate) fn hub_command(&self, prefix: &Path) -> Command {
        let mut command = Command::new(&self.binary);
        command
            .env("WINEPREFIX", prefix)
            .env("WINEDEBUG", "-all")
            .env("WINEDLLOVERRIDES", DLL_OVERRIDES);
        command
    }
}

/// Adds the setup environment from `docs/spec/setup.md` to `command`.
pub(crate) fn setup_env<'a>(command: &'a mut Command, prefix: &Path) -> &'a mut Command {
    command
        .env("WINEPREFIX", prefix)
        .env("WINEDLLOVERRIDES", SETUP_DLL_OVERRIDES)
}

fn is_executable(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn executable(dir: &Path, name: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn override_wins() {
        let wine = Wine::find(
            Some(OsStr::new("/opt/fake/wine")),
            Some(OsStr::new("/usr/bin")),
        );
        assert_eq!(wine, Some(Wine::at("/opt/fake/wine")));
        assert_eq!(
            Wine::at("/opt/fake/wine").wineboot(),
            Path::new("/opt/fake/wineboot")
        );
    }

    #[test]
    fn path_search_skips_missing_and_plain_files() {
        let empty = tempfile::tempdir().unwrap();
        let plain = tempfile::tempdir().unwrap();
        fs::write(plain.path().join("wine"), "").unwrap();
        let good = tempfile::tempdir().unwrap();
        let wine = executable(good.path(), "wine");
        let path = std::env::join_paths([empty.path(), plain.path(), good.path()]).unwrap();
        assert_eq!(
            Wine::find(Some(OsStr::new("")), Some(&path)),
            Some(Wine::at(wine))
        );
    }

    #[test]
    fn no_wine_gives_none() {
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(Wine::find(None, Some(empty.path().as_os_str())), None);
        assert_eq!(Wine::find(None, None), None);
    }
}
