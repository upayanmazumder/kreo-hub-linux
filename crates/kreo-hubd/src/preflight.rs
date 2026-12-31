//! The checks that must pass before the daemon starts the Hub.

use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use kreo_hub_core::Capture;

/// The message when the checks still fail after every try.
pub(crate) const WAITING: &str = "Waiting for keyboard access, XWayland, or playback output.";

const TRIES: u32 = 15;
const STEP: Duration = Duration::from_secs(1);

/// The HID device name prefixes of the Swarm 75 in its two USB modes.
const KEYBOARD_IDS: [&str; 2] = ["0003:3554:FA09.", "0003:258A:010C."];

/// The directories that the checks read.
#[derive(Debug, Clone)]
pub(crate) struct Roots {
    /// `/sys/bus/hid/devices`.
    pub(crate) hid_devices: PathBuf,
    /// `/dev`.
    pub(crate) dev: PathBuf,
    /// `/tmp/.X11-unix`.
    pub(crate) x11: PathBuf,
}

impl Default for Roots {
    fn default() -> Self {
        Self {
            hid_devices: PathBuf::from("/sys/bus/hid/devices"),
            dev: PathBuf::from("/dev"),
            x11: PathBuf::from("/tmp/.X11-unix"),
        }
    }
}

/// Runs the checks up to 15 times at 1 s. Returns whether they passed.
pub(crate) fn wait(roots: &Roots, display: Option<&OsStr>, capture: &mut impl Capture) -> bool {
    for attempt in 1..=TRIES {
        if passes(roots, display, capture) {
            return true;
        }
        if attempt < TRIES {
            thread::sleep(STEP);
        }
    }
    false
}

fn passes(roots: &Roots, display: Option<&OsStr>, capture: &mut impl Capture) -> bool {
    keyboard_access(&roots.hid_devices, &roots.dev)
        && display_ready(display, &roots.x11)
        && capture.default_sink().is_some()
}

/// Reports whether every present Swarm 75 hidraw node can be opened for read and write.
pub(crate) fn keyboard_access(hid_devices: &Path, dev: &Path) -> bool {
    hidraw_nodes(hid_devices).iter().all(|name| {
        OpenOptions::new()
            .read(true)
            .write(true)
            .open(dev.join(name))
            .is_ok()
    })
}

/// The `hidrawN` names under `<hid_devices>/<id>.*/hidraw/`.
fn hidraw_nodes(hid_devices: &Path) -> Vec<String> {
    let Ok(devices) = fs::read_dir(hid_devices) else {
        return Vec::new();
    };
    devices
        .flatten()
        .filter(|device| {
            let name = device.file_name();
            let name = name.to_string_lossy();
            KEYBOARD_IDS.iter().any(|id| name.starts_with(id))
        })
        .filter_map(|device| fs::read_dir(device.path().join("hidraw")).ok())
        .flat_map(|nodes| nodes.flatten())
        .map(|node| node.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("hidraw"))
        .collect()
}

/// Reports whether `$DISPLAY` is set and its socket `<x11>/X<n>` exists.
pub(crate) fn display_ready(display: Option<&OsStr>, x11: &Path) -> bool {
    display
        .and_then(OsStr::to_str)
        .and_then(display_number)
        .is_some_and(|number| x11.join(format!("X{number}")).exists())
}

/// The display number of `[host]:<n>[.<screen>]`.
fn display_number(display: &str) -> Option<u32> {
    let (_, rest) = display.rsplit_once(':')?;
    let number = rest.split('.').next()?;
    number.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kreo_hub_core::CaptureError;
    use rstest::rstest;
    use std::os::unix::fs::PermissionsExt;

    struct Sink(Option<String>);

    impl Capture for Sink {
        fn present(&mut self) -> bool {
            false
        }

        fn client(&mut self) -> bool {
            false
        }

        fn default_sink(&mut self) -> Option<String> {
            self.0.clone()
        }

        fn move_to(&mut self, _sink: &str) -> Result<bool, CaptureError> {
            Ok(false)
        }
    }

    #[rstest]
    #[case(":0", Some(0))]
    #[case(":1.0", Some(1))]
    #[case("localhost:10.0", Some(10))]
    #[case("", None)]
    #[case(":", None)]
    #[case("wayland-0", None)]
    fn display_numbers(#[case] display: &str, #[case] expected: Option<u32>) {
        assert_eq!(display_number(display), expected);
    }

    #[test]
    fn display_needs_the_socket() {
        let x11 = tempfile::tempdir().unwrap();
        assert!(!display_ready(Some(OsStr::new(":3")), x11.path()));
        fs::write(x11.path().join("X3"), "").unwrap();
        assert!(display_ready(Some(OsStr::new(":3")), x11.path()));
        assert!(!display_ready(None, x11.path()));
    }

    #[test]
    fn no_keyboard_passes() {
        let sys = tempfile::tempdir().unwrap();
        fs::create_dir_all(sys.path().join("0003:046D:C52B.0001/hidraw/hidraw0")).unwrap();
        assert!(hidraw_nodes(sys.path()).is_empty());
        assert!(keyboard_access(sys.path(), Path::new("/nonexistent")));
    }

    #[test]
    fn keyboard_nodes_must_open() {
        let sys = tempfile::tempdir().unwrap();
        let dev = tempfile::tempdir().unwrap();
        fs::create_dir_all(sys.path().join("0003:3554:FA09.0004/hidraw/hidraw5")).unwrap();
        fs::create_dir_all(sys.path().join("0003:258A:010C.0007/hidraw/hidraw6")).unwrap();
        let mut nodes = hidraw_nodes(sys.path());
        nodes.sort();
        assert_eq!(nodes, ["hidraw5", "hidraw6"]);
        assert!(!keyboard_access(sys.path(), dev.path()));

        fs::write(dev.path().join("hidraw5"), "").unwrap();
        fs::write(dev.path().join("hidraw6"), "").unwrap();
        assert!(keyboard_access(sys.path(), dev.path()));

        let readonly = fs::Permissions::from_mode(0o444);
        fs::set_permissions(dev.path().join("hidraw6"), readonly).unwrap();
        // Root opens any file, so the read-only case only holds for other users.
        if OpenOptions::new()
            .write(true)
            .open(dev.path().join("hidraw6"))
            .is_err()
        {
            assert!(!keyboard_access(sys.path(), dev.path()));
        }
    }

    #[test]
    fn passes_needs_a_sink() {
        let sys = tempfile::tempdir().unwrap();
        let x11 = tempfile::tempdir().unwrap();
        fs::write(x11.path().join("X0"), "").unwrap();
        let roots = Roots {
            hid_devices: sys.path().to_owned(),
            dev: sys.path().to_owned(),
            x11: x11.path().to_owned(),
        };
        let display = Some(OsStr::new(":0"));
        assert!(passes(&roots, display, &mut Sink(Some("sink".into()))));
        assert!(!passes(&roots, display, &mut Sink(None)));
    }
}
