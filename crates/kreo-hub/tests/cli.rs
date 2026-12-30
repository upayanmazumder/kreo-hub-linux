//! Runs the commands that need no daemon: `get`, `presets`, `completions` and the argument
//! errors.

// The helpers below fail the test the same way the test bodies do. Clippy allows these only
// inside `#[test]` functions, so the file allows them for its helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::Path;

use assert_cmd::Command;
use assert_cmd::cargo::cargo_bin_cmd;
use predicates::prelude::*;
use rstest::rstest;

/// The CLI with its state, data and cache directories inside `home`.
fn kreo_hub(home: &Path) -> Command {
    let mut command = cargo_bin_cmd!("kreo-hub");
    command
        .env("HOME", home)
        .env_remove("XDG_STATE_HOME")
        .env_remove("XDG_DATA_HOME")
        .env_remove("XDG_CACHE_HOME");
    command
}

fn state_file(home: &Path) -> std::path::PathBuf {
    home.join(".local/state/kreo-hub-linux/settings.toml")
}

fn write_state(home: &Path, text: &str) {
    let path = state_file(home);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

#[test]
fn get_json_without_a_state_file() {
    let home = tempfile::tempdir().unwrap();
    kreo_hub(home.path())
        .args(["get", "--json"])
        .assert()
        .success()
        .stdout("{\"mode\":\"audio\",\"lighting\":-1,\"audio\":-1,\"gain\":19,\"smoothness\":8}\n")
        .stderr("");
}

#[test]
fn get_json_with_a_state_file() {
    let home = tempfile::tempdir().unwrap();
    write_state(
        home.path(),
        "mode = \"lighting\"\nlighting = 1\nmusic = 0\ngain = 12\nsmoothness = 3\n",
    );
    kreo_hub(home.path())
        .args(["get", "--json"])
        .assert()
        .success()
        .stdout(
            "{\"mode\":\"lighting\",\"lighting\":1,\"audio\":0,\"gain\":12,\"smoothness\":3}\n",
        );
}

#[test]
fn get_json_reads_xdg_state_home() {
    let home = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let path = state.path().join("kreo-hub-linux/settings.toml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "mode = \"native\"\ngain = 19\nsmoothness = 8\n").unwrap();
    kreo_hub(home.path())
        .env("XDG_STATE_HOME", state.path())
        .args(["get", "--json"])
        .assert()
        .success()
        .stdout(
            "{\"mode\":\"native\",\"lighting\":-1,\"audio\":-1,\"gain\":19,\"smoothness\":8}\n",
        );
}

#[test]
fn get_prints_names_and_a_decimal_gain() {
    let home = tempfile::tempdir().unwrap();
    write_state(
        home.path(),
        "mode = \"audio\"\nlighting = 16\nmusic = 1\ngain = 5\nsmoothness = 12\n",
    );
    kreo_hub(home.path())
        .arg("get")
        .assert()
        .success()
        .stdout("mode: audio\nlighting: Off\nmusic: Dazzling - rock\ngain: 0.5\nsmoothness: 12\n");
}

#[test]
fn get_uses_defaults_for_a_damaged_file() {
    let home = tempfile::tempdir().unwrap();
    write_state(
        home.path(),
        "mode = \"audio\"\nlighting = 17\ngain = 19\nsmoothness = 8\n",
    );
    kreo_hub(home.path())
        .args(["get", "--json"])
        .assert()
        .success()
        .stdout("{\"mode\":\"audio\",\"lighting\":-1,\"audio\":-1,\"gain\":19,\"smoothness\":8}\n")
        .stderr("Kreo settings are damaged. Using defaults.\n");
}

#[test]
fn presets_lists_every_preset() {
    let home = tempfile::tempdir().unwrap();
    let output = kreo_hub(home.path()).arg("presets").assert().success();
    let stdout = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(lines.len(), 28);
    let columns: Vec<&str> = lines[0].split_whitespace().collect();
    assert_eq!(columns, ["TYPE", "INDEX", "SLUG", "NAME"]);
    let row = |line: &str| {
        line.split_whitespace()
            .take(3)
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert_eq!(row(lines[1]), "lighting 0 static");
    assert_eq!(row(lines[17]), "lighting 16 off");
    assert_eq!(row(lines[18]), "music 0 audio-dance");
    assert!(lines[18].ends_with("Audio dance - soft"));
    assert_eq!(row(lines[27]), "music 9 raining-silk");
}

#[rstest]
#[case(&["lighting", "rainbow"])]
#[case(&["lighting", "17"])]
#[case(&["lighting", "Static"])]
#[case(&["music", "--effect", "static"])]
#[case(&["music", "--effect", "10"])]
#[case(&["music", "--gain", "2.1"])]
#[case(&["music", "--gain", "1.95"])]
#[case(&["music", "--smoothness", "13"])]
#[case(&["open", "music"])]
#[case(&["completions", "powershell"])]
#[case(&["get", "--yaml"])]
#[case(&[])]
fn invalid_arguments_exit_2(#[case] args: &[&str]) {
    let home = tempfile::tempdir().unwrap();
    kreo_hub(home.path()).args(args).assert().code(2);
}

#[test]
fn invalid_slug_names_the_value() {
    let home = tempfile::tempdir().unwrap();
    kreo_hub(home.path())
        .args(["lighting", "rainbow"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains(
            "\"rainbow\" is not a lighting preset.",
        ));
}

#[rstest]
#[case("bash")]
#[case("zsh")]
#[case("fish")]
fn completions_print_a_script(#[case] shell: &str) {
    let home = tempfile::tempdir().unwrap();
    kreo_hub(home.path())
        .args(["completions", shell])
        .assert()
        .success()
        .stdout(predicate::str::contains("kreo-hub"))
        .stdout(predicate::str::contains("presets"));
}

#[test]
fn setup_reports_an_installed_hub() {
    let home = tempfile::tempdir().unwrap();
    let oem = home.path().join(
        ".local/share/kreo-hub-linux/prefix/drive_c/Program Files (x86)/Kreo KB Hub/OemDrv.exe",
    );
    fs::create_dir_all(oem.parent().unwrap()).unwrap();
    fs::write(&oem, "").unwrap();
    kreo_hub(home.path())
        .arg("setup")
        .assert()
        .success()
        .stdout("Kreo KB Hub is already installed.\n");
}

#[test]
fn setup_rejects_a_bad_installer() {
    let home = tempfile::tempdir().unwrap();
    let installer = home.path().join("Kreo_KB_Software.exe");
    fs::write(&installer, "not the installer").unwrap();
    // A fake wine that is never run. Setup checks the installer before Wine runs.
    let wine = home.path().join("wine");
    fs::write(&wine, "#!/bin/sh\nexit 1\n").unwrap();
    kreo_hub(home.path())
        .env("KREO_HUB_WINE", &wine)
        .arg("setup")
        .arg("--installer")
        .arg(&installer)
        .assert()
        .code(1)
        .stderr(predicate::str::starts_with("Installer checksum mismatch."));
}
