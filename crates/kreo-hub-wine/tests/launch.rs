#![cfg(test)]

mod common;

use std::fs;

use common::fixture;
use kreo_hub_wine::{LaunchError, Paths, Wine, launch_hub};

#[test]
fn starts_the_hub_in_its_directory() {
    let root = tempfile::tempdir().unwrap();
    let paths = Paths::new(None, None, Some(root.path().as_os_str())).unwrap();
    fs::create_dir_all(paths.hub_dir()).unwrap();
    fs::write(paths.oem_drv(), "").unwrap();
    let wine = Wine::at(fixture("launch-bin/wine"));

    let status = launch_hub(&wine, &paths).unwrap().wait().unwrap();
    assert!(status.success());
    let log = paths.prefix().with_file_name("launch.log");
    let lines: Vec<String> = fs::read_to_string(log)
        .unwrap()
        .lines()
        .map(str::to_owned)
        .collect();
    assert_eq!(
        lines,
        [
            paths.hub_dir().display().to_string(),
            "OemDrv.exe".to_owned(),
            paths.prefix().display().to_string(),
            "-all".to_owned(),
            "mscoree,mshtml=".to_owned(),
        ]
    );
}

#[test]
fn missing_hub_is_not_installed() {
    let root = tempfile::tempdir().unwrap();
    let paths = Paths::new(None, None, Some(root.path().as_os_str())).unwrap();
    let error = launch_hub(&Wine::at("/nonexistent/wine"), &paths).unwrap_err();
    assert!(matches!(error, LaunchError::NotInstalled(_)));
    assert_eq!(
        error.to_string(),
        "Kreo KB Hub is not installed. Run: kreo-hub setup"
    );
}
