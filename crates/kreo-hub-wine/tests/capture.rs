#![cfg(test)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::fixture;
use kreo_hub_core::Capture;
use kreo_hub_wine::{PactlCapture, capture_present, client_present};
use rstest::rstest;

#[rstest]
#[case("source-outputs-capture-present.json", true)]
#[case("source-outputs-capture-absent.json", false)]
#[case("source-outputs-other-apps.json", false)]
#[case("source-outputs-empty.json", false)]
fn parses_fixtures(#[case] name: &str, #[case] expected: bool) {
    let json = fs::read_to_string(fixture(name)).unwrap();
    assert_eq!(capture_present(&json).unwrap(), expected);
}

#[rstest]
#[case("clients-hub-present.json", true)]
#[case("clients-hub-absent.json", false)]
#[case("source-outputs-empty.json", false)]
fn parses_client_fixtures(#[case] name: &str, #[case] expected: bool) {
    let json = fs::read_to_string(fixture(name)).unwrap();
    assert_eq!(client_present(&json).unwrap(), expected);
}

#[test]
fn rejects_bad_client_json() {
    let error = client_present("{\"index\": 1}").unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("The pactl client list is not valid JSON")
    );
}

#[test]
fn rejects_bad_json() {
    let error = capture_present("{\"index\": 1}").unwrap_err();
    assert!(
        error
            .to_string()
            .starts_with("The pactl source output list is not valid JSON")
    );
}

#[test]
fn runs_pactl() {
    let mut capture = PactlCapture::new(fixture("pactl/pactl"));
    assert!(capture.present());
    assert!(capture.client());
    assert_eq!(
        capture.default_sink().as_deref(),
        Some("alsa_output.pci-0000_00_1f.3.analog-stereo")
    );
}

#[test]
fn failing_pactl_reports_nothing() {
    let mut capture = PactlCapture::new(fixture("pactl/pactl-fails"));
    assert!(!capture.present());
    assert!(!capture.client());
    assert_eq!(capture.default_sink(), None);
}

#[test]
fn empty_sink_is_none() {
    let mut capture = PactlCapture::new(fixture("pactl/pactl-empty-sink"));
    assert_eq!(capture.default_sink(), None);
}

#[test]
fn missing_pactl_reports_nothing() {
    let mut capture = PactlCapture::new("/nonexistent/pactl");
    assert!(!capture.present());
    assert!(!capture.client());
    assert_eq!(capture.default_sink(), None);
}

/// Copies `pactl-move`, a source output list and the source list into `dir`. Returns the
/// script path.
fn move_rig(dir: &Path, source_outputs: &str) -> PathBuf {
    let pactl = dir.join("pactl");
    fs::copy(fixture("pactl/pactl-move"), &pactl).unwrap();
    fs::copy(fixture(source_outputs), dir.join("source-outputs.json")).unwrap();
    fs::copy(fixture("sources-short.json"), dir.join("sources.json")).unwrap();
    pactl
}

fn moves(dir: &Path) -> String {
    fs::read_to_string(dir.join("moves.log")).unwrap_or_default()
}

#[test]
fn moves_the_hub_capture_to_the_sink_monitor() {
    let dir = tempfile::tempdir().unwrap();
    let mut capture =
        PactlCapture::new(move_rig(dir.path(), "source-outputs-capture-present.json"));
    assert!(
        capture
            .move_to("alsa_output.pci-0000_04_00.1.pro-output-3")
            .unwrap()
    );
    // Index 104 is the Hub. Index 81 is Firefox and stays.
    assert_eq!(
        moves(dir.path()),
        "move-source-output 104 alsa_output.pci-0000_04_00.1.pro-output-3.monitor\n"
    );
}

#[test]
fn moves_nothing_when_the_hub_captures_the_sink() {
    let dir = tempfile::tempdir().unwrap();
    let mut capture =
        PactlCapture::new(move_rig(dir.path(), "source-outputs-capture-present.json"));
    // The Hub captures source 62, the monitor of this sink.
    assert!(
        !capture
            .move_to("alsa_output.pci-0000_04_00.1.pro-output-8")
            .unwrap()
    );
    assert_eq!(moves(dir.path()), "");
}

#[rstest]
#[case("source-outputs-capture-absent.json")]
#[case("source-outputs-other-apps.json")]
#[case("source-outputs-empty.json")]
fn moves_nothing_without_the_hub_capture(#[case] source_outputs: &str) {
    let dir = tempfile::tempdir().unwrap();
    let mut capture = PactlCapture::new(move_rig(dir.path(), source_outputs));
    assert!(!capture.move_to("speakers").unwrap());
    assert_eq!(moves(dir.path()), "");
}

#[test]
fn failed_move_reports_the_pactl_error() {
    let dir = tempfile::tempdir().unwrap();
    let mut capture =
        PactlCapture::new(move_rig(dir.path(), "source-outputs-capture-present.json"));
    let error = capture.move_to("missing").unwrap_err();
    assert_eq!(
        error.to_string(),
        "pactl did not move Kreo KB Hub capture 104 to missing.monitor: Failure: No such entity"
    );
}

#[test]
fn failed_list_fails_the_move() {
    let mut capture = PactlCapture::new(fixture("pactl/pactl-fails"));
    let error = capture.move_to("speakers").unwrap_err();
    assert_eq!(error.to_string(), "pactl did not list the source outputs.");
}
