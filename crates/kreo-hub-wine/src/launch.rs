//! Starts Kreo KB Hub under Wine.

use std::io;
use std::path::PathBuf;
use std::process::{Child, Stdio};

use crate::paths::Paths;
use crate::wine::Wine;

/// The Hub could not start.
#[derive(Debug, thiserror::Error)]
pub enum LaunchError {
    #[error("Kreo KB Hub is not installed. Run: kreo-hub setup")]
    NotInstalled(PathBuf),
    #[error("Kreo could not start Kreo KB Hub with {}: {source}", wine.display())]
    Spawn { wine: PathBuf, source: io::Error },
}

/// Spawns `wine OemDrv.exe` with the Hub directory as cwd and the Hub environment.
///
/// The child has no stdin and inherits stdout and stderr.
pub fn launch_hub(wine: &Wine, paths: &Paths) -> Result<Child, LaunchError> {
    let oem_drv = paths.oem_drv();
    if !oem_drv.is_file() {
        return Err(LaunchError::NotInstalled(oem_drv));
    }
    wine.hub_command(&paths.prefix())
        .arg("OemDrv.exe")
        .current_dir(paths.hub_dir())
        .stdin(Stdio::null())
        .spawn()
        .map_err(|source| LaunchError::Spawn {
            wine: wine.binary().to_owned(),
            source,
        })
}
