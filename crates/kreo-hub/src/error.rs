//! The error types that pick the exit code.

use std::fmt;

/// The message when `dev.upayan.KreoHub1` has no owner on the session bus.
pub(crate) const NOT_RUNNING: &str =
    "kreo-hub.service is not running. Run: systemctl --user start kreo-hub.service";

/// The message when neither the XDG directories nor `$HOME` are set.
pub(crate) const NO_HOME: &str = "Kreo could not find your home directory. Set HOME.";

/// An invalid argument. It exits 2.
#[derive(Debug)]
pub(crate) struct InvalidArgument(pub(crate) String);

impl fmt::Display for InvalidArgument {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for InvalidArgument {}

/// The daemon is not on the bus. It exits 1.
#[derive(Debug)]
pub(crate) struct NotRunning;

impl fmt::Display for NotRunning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(NOT_RUNNING)
    }
}

impl std::error::Error for NotRunning {}
