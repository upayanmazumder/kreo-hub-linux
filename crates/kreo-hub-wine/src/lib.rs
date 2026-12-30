//! XDG paths, Hub setup, the Hub launch under Wine, the helper and PipeWire capture.
//!
//! `KREO_HUB_WINE` and `KREO_HUB_HELPER` replace the `wine` binary and the helper. Use them
//! only in tests and development.

mod capture;
mod helper;
mod launch;
mod paths;
mod process;
mod setup;
mod wine;

pub use capture::{PactlCapture, PactlError, capture_present, client_present};
pub use helper::{HELPER_ENV, HelperHub, LocateError, Timeouts, default_helper_path, helper_path};
pub use launch::{LaunchError, launch_hub};
pub use paths::{Paths, TESTED_HUB_VERSION, hub_version, parse_hub_version};
pub use setup::{
    INSTALLER_SHA256, INSTALLER_URL, SetupError, SetupOptions, SetupOutcome, setup, sha256_hex,
};
pub use wine::{WINE_ENV, Wine};
