//! `kreo-hub setup`: installs Kreo KB Hub into the private Wine prefix.
//!
//! The steps follow `docs/spec/setup.md`.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use sha2::{Digest, Sha256};

use crate::paths::Paths;
use crate::wine::{Wine, setup_env};

/// The official Kreo KB Hub 2.0.0 installer.
pub const INSTALLER_URL: &str =
    "https://cdn.shopify.com/s/files/1/0619/4325/1121/files/Kreo_KB_Software.exe?v=1787315351";

/// The SHA-256 of the official installer.
pub const INSTALLER_SHA256: &str =
    "71e5ba913057a06d302d9156a04a1cf1bfb9e887255a10a1d96ab81bf3b7ef23";

const SILENT_FLAGS: [&str; 5] = [
    "/VERYSILENT",
    "/SUPPRESSMSGBOXES",
    "/NORESTART",
    "/SP-",
    "/NOICONS",
];

/// The options of `kreo-hub setup`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupOptions {
    /// Use this installer file instead of a download.
    pub installer: Option<PathBuf>,
    /// Continue when the installer checksum does not match.
    pub skip_verify: bool,
}

/// What setup did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetupOutcome {
    /// `OemDrv.exe` was already in the prefix.
    AlreadyInstalled,
    /// Setup installed the Hub.
    Installed,
}

/// A failed setup step. Every error exits 1.
#[derive(Debug, thiserror::Error)]
pub enum SetupError {
    #[error("Wine is not installed. Install the wine package of your distribution.")]
    NoWine,
    #[error(
        "Installer checksum mismatch. Download Kreo_KB_Software.exe from https://kreo-tech.com/pages/downloads-1 and run: kreo-hub setup --installer <file>. Other Hub versions are untested."
    )]
    ChecksumMismatch,
    #[error("Kreo could not run curl: {0}")]
    Curl(#[source] io::Error),
    #[error("The installer download failed. curl {0}.")]
    Download(ExitStatus),
    #[error("Kreo could not use {}: {source}", path.display())]
    File { path: PathBuf, source: io::Error },
    #[error("Kreo could not run {}: {source}", program.display())]
    Run { program: PathBuf, source: io::Error },
    #[error("wineboot could not create the Wine prefix. wineboot {0}.")]
    Wineboot(ExitStatus),
    #[error("Kreo KB Hub is not installed. {} is missing.", .0.display())]
    NotInstalled(PathBuf),
}

/// Installs the Hub. Progress and warnings go to `out`.
///
/// `wine` is None when Wine is not installed. Pass [`Wine::from_env`].
pub fn setup(
    paths: &Paths,
    wine: Option<&Wine>,
    options: &SetupOptions,
    out: &mut dyn Write,
) -> Result<SetupOutcome, SetupError> {
    if paths.hub_installed() {
        say(out, "Kreo KB Hub is already installed.");
        return Ok(SetupOutcome::AlreadyInstalled);
    }
    let wine = wine.ok_or(SetupError::NoWine)?;
    let installer = match &options.installer {
        Some(path) => path.clone(),
        None => download(&paths.installer_cache(), out)?,
    };
    verify(&installer, options.skip_verify, out)?;

    let prefix = paths.prefix();
    create_parent(&prefix)?;
    say(out, "Creating the Wine prefix.");
    let wineboot = wine.wineboot();
    let status = run_status(
        setup_env(Command::new(&wineboot).arg("-i"), &prefix),
        &wineboot,
    )?;
    if !status.success() {
        return Err(SetupError::Wineboot(status));
    }

    say(out, "Installing Kreo KB Hub.");
    install(wine, &installer, &prefix, &SILENT_FLAGS)?;
    if !paths.hub_installed() {
        say(out, "Accept the default folder in the installer.");
        install(wine, &installer, &prefix, &[])?;
    }
    if !paths.hub_installed() {
        return Err(SetupError::NotInstalled(paths.oem_drv()));
    }
    say(out, "Kreo KB Hub is installed.");
    say(out, "Run: systemctl --user enable --now kreo-hub.service");
    Ok(SetupOutcome::Installed)
}

/// Returns the SHA-256 of the file at `path` as lowercase hex.
pub fn sha256_hex(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let mut hex = String::with_capacity(64);
    for byte in hasher.finalize().iter() {
        // Writing to a String cannot fail.
        let _ = write!(hex, "{byte:02x}");
    }
    Ok(hex)
}

fn verify(installer: &Path, skip_verify: bool, out: &mut dyn Write) -> Result<(), SetupError> {
    let hash = sha256_hex(installer).map_err(|source| SetupError::File {
        path: installer.to_owned(),
        source,
    })?;
    if hash == INSTALLER_SHA256 {
        return Ok(());
    }
    if !skip_verify {
        return Err(SetupError::ChecksumMismatch);
    }
    say(
        out,
        "Warning: the installer checksum does not match. Setup continues because of --skip-verify. Other Hub versions are untested.",
    );
    Ok(())
}

fn download(target: &Path, out: &mut dyn Write) -> Result<PathBuf, SetupError> {
    create_parent(target)?;
    say(out, "Downloading the Kreo KB Hub installer.");
    let status = Command::new("curl")
        .args(["-fL", "--retry", "3", "-o"])
        .arg(target)
        .arg(INSTALLER_URL)
        .status()
        .map_err(SetupError::Curl)?;
    if !status.success() {
        return Err(SetupError::Download(status));
    }
    Ok(target.to_owned())
}

fn install(wine: &Wine, installer: &Path, prefix: &Path, flags: &[&str]) -> Result<(), SetupError> {
    let mut command = Command::new(wine.binary());
    command.arg(installer).args(flags);
    // Inno Setup exit codes do not tell whether the Hub is installed. The caller checks OemDrv.exe.
    run_status(setup_env(&mut command, prefix), wine.binary()).map(drop)
}

fn run_status(command: &mut Command, program: &Path) -> Result<ExitStatus, SetupError> {
    command.status().map_err(|source| SetupError::Run {
        program: program.to_owned(),
        source,
    })
}

fn create_parent(path: &Path) -> Result<(), SetupError> {
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => {
            fs::create_dir_all(dir).map_err(|source| SetupError::File {
                path: dir.to_owned(),
                source,
            })
        }
        _ => Ok(()),
    }
}

fn say(out: &mut dyn Write, line: &str) {
    // A closed output must not stop setup.
    let _ = writeln!(out, "{line}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("abc");
        fs::write(&path, "abc").unwrap();
        assert_eq!(
            sha256_hex(&path).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
