//! Runs the fake helper through `KREO_HUB_HELPER` and `KREO_HUB_WINE`.
//!
//! This file holds one test, so the test sets the variables before any other thread runs.

#![cfg(test)]

use std::fs;
use std::path::Path;
use std::time::Duration;

use kreo_hub_core::{
    Gain, Hub, HubError, HubRead, HubStatus, LightingPreset, MusicPreset, Section, Smoothness,
};
use kreo_hub_wine::{HELPER_ENV, HelperHub, Timeouts, WINE_ENV};

const UNAVAILABLE: &str =
    "Kreo KB Hub controls are unavailable. Check that the Hub runs and the Swarm 75 is connected.";

fn hub(prefix: &Path) -> HelperHub {
    HelperHub::from_env(prefix)
        .unwrap()
        .with_timeouts(Timeouts {
            call: Duration::from_millis(300),
            window: Duration::from_secs(10),
        })
}

#[test]
fn fake_helper_through_the_env() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    // SAFETY: this binary has a single test. No other thread reads the environment yet.
    unsafe {
        std::env::set_var(WINE_ENV, fixtures.join("fake-wine.sh"));
        std::env::set_var(HELPER_ENV, fixtures.join("fake-helper.sh"));
    }

    let connected = tempfile::tempdir().unwrap();
    let mut hub = hub(connected.path());
    assert_eq!(hub.helper(), fixtures.join("fake-helper.sh"));

    // Exit 0 and the output of status and read.
    assert_eq!(hub.tray(), Ok(()));
    assert_eq!(hub.status(), Ok(HubStatus::Ready));
    assert_eq!(
        hub.read(),
        Ok(HubRead {
            music: 4,
            lighting: -1
        })
    );
    assert_eq!(hub.wait_device(), Ok(()));
    assert_eq!(hub.open(Section::Macros), Ok(()));
    assert_eq!(hub.preset_lighting(LightingPreset::new(2).unwrap()), Ok(()));

    // Exit 1 carries the stderr text.
    assert_eq!(
        hub.show(),
        Err(HubError::Failed("Kreo KB Hub is not running.".to_owned()))
    );
    assert_eq!(
        hub.toggle_audio(),
        Err(HubError::Failed(UNAVAILABLE.to_owned()))
    );

    // Exit 2 is an invalid argument.
    assert_eq!(
        hub.preset_music(MusicPreset::new(1).unwrap()),
        Err(HubError::Failed(
            "kreo-hub-helper: invalid command or argument.".to_owned()
        ))
    );

    // A timeout kills the helper and counts as exit 1.
    assert_eq!(
        hub.tune(Gain::new(19).unwrap(), Smoothness::new(8).unwrap()),
        Err(HubError::Failed(
            "The Kreo KB Hub helper did not answer within 300ms.".to_owned()
        ))
    );

    // Exit 3 means no keyboard.
    let disconnected = tempfile::tempdir().unwrap();
    fs::write(disconnected.path().join("no-keyboard"), "").unwrap();
    let mut hub = self::hub(disconnected.path());
    assert_eq!(hub.tray(), Err(HubError::NoDevice));
    assert_eq!(hub.read(), Err(HubError::NoDevice));
}
