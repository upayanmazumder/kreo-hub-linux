#![cfg(test)]

mod common;

use std::fs;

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
