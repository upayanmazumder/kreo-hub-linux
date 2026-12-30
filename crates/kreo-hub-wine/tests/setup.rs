#![cfg(test)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::fixture;
use kreo_hub_wine::{Paths, SetupError, SetupOptions, SetupOutcome, Wine, setup};

const SILENT: &str = "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /NOICONS";

/// A temp home with the fake wine and wineboot in `tests/fixtures/setup-bin`.
///
/// The fakes log to `wine.log` next to the prefix. Marker files there change their behavior.
struct Env {
    root: tempfile::TempDir,
    paths: Paths,
    wine: Wine,
}

impl Env {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let paths = Paths::new(
            Some(root.path().join("data").as_os_str()),
            Some(root.path().join("cache").as_os_str()),
            None,
        )
        .unwrap();
        Self {
            root,
            paths,
            wine: Wine::at(fixture("setup-bin/wine")),
        }
    }

    fn state(&self, name: &str) -> PathBuf {
        self.paths.prefix().with_file_name(name)
    }

    fn mark(&self, name: &str) {
        let marker = self.state(name);
        fs::create_dir_all(marker.parent().unwrap()).unwrap();
        fs::write(marker, "").unwrap();
    }

    fn log(&self) -> String {
        fs::read_to_string(self.state("wine.log")).unwrap()
    }

    fn installer(&self) -> PathBuf {
        let path = self.root.path().join("Kreo_KB_Software.exe");
        fs::write(&path, "not the Kreo installer").unwrap();
        path
    }

    fn run(
        &self,
        wine: Option<&Wine>,
        options: &SetupOptions,
    ) -> (Result<SetupOutcome, SetupError>, String) {
        let mut out = Vec::new();
        let result = setup(&self.paths, wine, options, &mut out);
        (result, String::from_utf8(out).unwrap())
    }
}

fn options(installer: &Path, skip_verify: bool) -> SetupOptions {
    SetupOptions {
        installer: Some(installer.to_owned()),
        skip_verify,
    }
}

#[test]
fn already_installed() {
    let env = Env::new();
    fs::create_dir_all(env.paths.hub_dir()).unwrap();
    fs::write(env.paths.oem_drv(), "").unwrap();
    let (result, out) = env.run(None, &SetupOptions::default());
    assert!(matches!(result, Ok(SetupOutcome::AlreadyInstalled)));
    assert_eq!(out, "Kreo KB Hub is already installed.\n");
}

#[test]
fn needs_wine() {
    let env = Env::new();
    let (result, _) = env.run(None, &SetupOptions::default());
    let error = result.unwrap_err();
    assert!(matches!(error, SetupError::NoWine));
    assert_eq!(
        error.to_string(),
        "Wine is not installed. Install the wine package of your distribution."
    );
}

#[test]
fn checksum_mismatch() {
    let env = Env::new();
    let installer = env.installer();
    let (result, _) = env.run(Some(&env.wine), &options(&installer, false));
    let error = result.unwrap_err();
    assert!(matches!(error, SetupError::ChecksumMismatch));
    assert_eq!(
        error.to_string(),
        "Installer checksum mismatch. Download Kreo_KB_Software.exe from https://kreo-tech.com/pages/downloads-1 and run: kreo-hub setup --installer <file>. Other Hub versions are untested."
    );
    assert!(!env.state("wine.log").exists());
    assert!(!env.paths.hub_installed());
}

#[test]
fn skip_verify_continues() {
    let env = Env::new();
    let installer = env.installer();
    let (result, out) = env.run(Some(&env.wine), &options(&installer, true));
    assert!(matches!(result, Ok(SetupOutcome::Installed)));
    assert!(out.contains("the installer checksum does not match"));
    assert!(out.ends_with("Run: systemctl --user enable --now kreo-hub.service\n"));
    assert!(env.paths.hub_installed());
    assert_eq!(
        env.log(),
        format!(
            "wineboot -i mscoree,mshtml=;winemenubuilder.exe=d\nwine {} {SILENT}\n",
            installer.display()
        )
    );
}

#[test]
fn non_silent_fallback() {
    let env = Env::new();
    env.mark("interactive-only");
    let installer = env.installer();
    let (result, out) = env.run(Some(&env.wine), &options(&installer, true));
    assert!(matches!(result, Ok(SetupOutcome::Installed)));
    assert!(out.contains("Accept the default folder in the installer.\n"));

    let log = env.log();
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[1], format!("wine {} {SILENT}", installer.display()));
    assert_eq!(lines[2], format!("wine {}", installer.display()));
}

#[test]
fn failed_install_is_an_error() {
    let env = Env::new();
    env.mark("never-installs");
    let installer = env.installer();
    let (result, _) = env.run(Some(&env.wine), &options(&installer, true));
    assert!(matches!(result, Err(SetupError::NotInstalled(path)) if path == env.paths.oem_drv()));
}

#[test]
fn failed_wineboot_stops() {
    let env = Env::new();
    env.mark("wineboot-fails");
    let installer = env.installer();
    let (result, _) = env.run(Some(&env.wine), &options(&installer, true));
    assert!(matches!(result, Err(SetupError::Wineboot(status)) if status.code() == Some(5)));
    assert_eq!(env.log().lines().count(), 1);
}
