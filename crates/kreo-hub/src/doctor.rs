//! `doctor`: one check per line, as in `docs/spec/cli.md`.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use kreo_hub_wine::{
    LocateError, Paths, TESTED_HUB_VERSION, Wine, default_helper_path, hub_version,
};
use rustix::fs::Access;

const UDEV_RULE: &str = "70-kreo-hub-linux.rules";
const UDEV_DIRS: [&str; 2] = ["usr/lib/udev/rules.d", "etc/udev/rules.d"];
const PIPEWIRE_RULE: &str = "60-kreo-hub-linux.conf";
const PIPEWIRE_DIRS: [&str; 2] = [
    "usr/share/pipewire/pipewire-pulse.conf.d",
    "etc/pipewire/pipewire-pulse.conf.d",
];
const PIPEWIRE_USER_DIR: &str = ".config/pipewire/pipewire-pulse.conf.d";

/// The USB IDs of the Swarm 75 receiver and cable, from the udev rule.
const SWARM_75: [(u32, u32); 2] = [(0x3554, 0xfa09), (0x258a, 0x010c)];

/// The oldest Wine that does not warn.
const MIN_WINE: (u32, u32) = (9, 0);
const TESTED_WINE: &str = "11.23";

const SETUP_HINT: &str = "Run: kreo-hub setup";

/// The result of one check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Status {
    Ok,
    Warn,
    Fail,
}

impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warn => "warn",
            Self::Fail => "fail",
        }
    }
}

/// One line of `doctor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Check {
    pub(crate) status: Status,
    pub(crate) name: &'static str,
    pub(crate) detail: String,
}

impl Check {
    fn new(status: Status, name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            status,
            name,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for Check {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:<4} {}: {}",
            self.status.as_str(),
            self.name,
            self.detail
        )
    }
}

/// Reports whether any check failed. `doctor` then exits 1.
pub(crate) fn any_failed(checks: &[Check]) -> bool {
    checks.iter().any(|check| check.status == Status::Fail)
}

/// The inputs of the checks.
pub(crate) struct Doctor {
    /// The file system root. Tests use a temp directory.
    root: PathBuf,
    home: Option<PathBuf>,
    paths: Option<Paths>,
    wine: Option<Wine>,
    helper: Result<PathBuf, LocateError>,
}

impl Doctor {
    /// Reads the inputs from the process environment.
    pub(crate) fn from_env() -> Self {
        Self {
            root: PathBuf::from("/"),
            home: std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|home| home.is_absolute()),
            paths: Paths::from_env(),
            wine: Wine::from_env(),
            helper: default_helper_path(),
        }
    }

    /// Runs every check in the order of the spec.
    pub(crate) fn run(&self) -> Vec<Check> {
        let mut checks = vec![self.wine()];
        checks.extend(self.hub());
        checks.push(self.helper());
        checks.push(self.udev_rule());
        checks.push(self.hidraw());
        checks.push(self.pipewire_rule());
        checks.push(default_sink());
        checks.push(service());
        checks
    }

    fn wine(&self) -> Check {
        let Some(wine) = &self.wine else {
            return Check::new(
                Status::Fail,
                "wine",
                "Wine is not installed. Install the wine package of your distribution.",
            );
        };
        let version = Command::new(wine.binary())
            .arg("--version")
            .output()
            .ok()
            .filter(|output| output.status.success())
            .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned());
        let Some(text) = version else {
            return Check::new(
                Status::Warn,
                "wine",
                format!(
                    "Kreo could not read the version of {}.",
                    wine.binary().display()
                ),
            );
        };
        match parse_wine_version(&text) {
            Some(version) if version >= MIN_WINE => Check::new(Status::Ok, "wine", text),
            _ => Check::new(
                Status::Warn,
                "wine",
                format!(
                    "{text} is older than 9.0 or unknown. Kreo is tested with Wine {TESTED_WINE}."
                ),
            ),
        }
    }

    /// The prefix, `OemDrv.exe` and `Cfg.ini` checks.
    fn hub(&self) -> [Check; 3] {
        let Some(paths) = &self.paths else {
            let detail = "Kreo could not find the data directory. Set HOME.";
            return [
                Check::new(Status::Fail, "prefix", detail),
                Check::new(Status::Fail, "hub", detail),
                Check::new(Status::Warn, "hub-version", detail),
            ];
        };
        let prefix = paths.prefix();
        let prefix = if prefix.is_dir() {
            Check::new(Status::Ok, "prefix", prefix.display().to_string())
        } else {
            Check::new(
                Status::Fail,
                "prefix",
                format!("{} is missing. {SETUP_HINT}", prefix.display()),
            )
        };
        let hub = if paths.hub_installed() {
            Check::new(Status::Ok, "hub", paths.oem_drv().display().to_string())
        } else {
            Check::new(
                Status::Fail,
                "hub",
                format!("OemDrv.exe is missing. {SETUP_HINT}"),
            )
        };
        let version = match hub_version(&paths.cfg_ini()) {
            Ok(Some(version)) if version == TESTED_HUB_VERSION => {
                Check::new(Status::Ok, "hub-version", version)
            }
            Ok(Some(version)) => Check::new(
                Status::Warn,
                "hub-version",
                format!("Ver is {version}. Kreo is tested with {TESTED_HUB_VERSION}."),
            ),
            Ok(None) => Check::new(Status::Warn, "hub-version", "Cfg.ini has no Ver."),
            Err(_) => Check::new(
                Status::Warn,
                "hub-version",
                format!("Kreo could not read {}.", paths.cfg_ini().display()),
            ),
        };
        [prefix, hub, version]
    }

    fn helper(&self) -> Check {
        match &self.helper {
            Ok(path) if path.is_file() => {
                Check::new(Status::Ok, "helper", path.display().to_string())
            }
            Ok(path) => Check::new(
                Status::Fail,
                "helper",
                format!("{} is missing.", path.display()),
            ),
            Err(error) => Check::new(Status::Fail, "helper", error.to_string()),
        }
    }

    fn udev_rule(&self) -> Check {
        let dirs: Vec<PathBuf> = UDEV_DIRS.iter().map(|dir| self.root.join(dir)).collect();
        rule_check("udev-rule", UDEV_RULE, &dirs)
    }

    fn pipewire_rule(&self) -> Check {
        let mut dirs: Vec<PathBuf> = PIPEWIRE_DIRS
            .iter()
            .map(|dir| self.root.join(dir))
            .collect();
        if let Some(home) = &self.home {
            dirs.push(home.join(PIPEWIRE_USER_DIR));
        }
        rule_check("pipewire-rule", PIPEWIRE_RULE, &dirs)
    }

    fn hidraw(&self) -> Check {
        let nodes = swarm_nodes(&self.root.join("sys/class/hidraw"));
        if nodes.is_empty() {
            return Check::new(Status::Ok, "hidraw", "No Swarm 75 is connected.");
        }
        let dev = self.root.join("dev");
        let denied: Vec<&str> = nodes
            .iter()
            .filter(|node| {
                rustix::fs::access(dev.join(node), Access::READ_OK | Access::WRITE_OK).is_err()
            })
            .map(String::as_str)
            .collect();
        if denied.is_empty() {
            Check::new(Status::Ok, "hidraw", nodes.join(", "))
        } else {
            Check::new(
                Status::Fail,
                "hidraw",
                format!(
                    "{} is not readable and writable. Install the udev rule and replug the keyboard.",
                    denied.join(", ")
                ),
            )
        }
    }
}

fn rule_check(name: &'static str, file: &str, dirs: &[PathBuf]) -> Check {
    match dirs
        .iter()
        .map(|dir| dir.join(file))
        .find(|path| path.is_file())
    {
        Some(path) => Check::new(Status::Ok, name, path.display().to_string()),
        None => {
            let dirs: Vec<String> = dirs.iter().map(|dir| dir.display().to_string()).collect();
            Check::new(
                Status::Fail,
                name,
                format!("{file} is not in {}.", dirs.join(" or ")),
            )
        }
    }
}

/// Lists the hidraw nodes of connected Swarm 75 receivers and cables, sorted by name.
fn swarm_nodes(class_dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(class_dir) else {
        return Vec::new();
    };
    let mut nodes: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            fs::read_to_string(entry.path().join("device/uevent"))
                .ok()
                .and_then(|uevent| parse_hid_id(&uevent))
                .is_some_and(|id| SWARM_75.contains(&id))
        })
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    nodes.sort();
    nodes
}

/// Reads the vendor and product from the `HID_ID=bus:vendor:product` line of a uevent.
fn parse_hid_id(uevent: &str) -> Option<(u32, u32)> {
    let id = uevent
        .lines()
        .find_map(|line| line.strip_prefix("HID_ID="))?;
    let mut parts = id.trim().split(':');
    let _bus = parts.next()?;
    let vendor = u32::from_str_radix(parts.next()?, 16).ok()?;
    let product = u32::from_str_radix(parts.next()?, 16).ok()?;
    parts.next().is_none().then_some((vendor, product))
}

/// Reads `(major, minor)` from `wine --version` output such as `wine-11.23 (Staging)`.
fn parse_wine_version(text: &str) -> Option<(u32, u32)> {
    let version = text.strip_prefix("wine-")?.split_whitespace().next()?;
    let mut parts = version.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().map_or(Some(0), |minor| {
        let digits: String = minor.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    })?;
    Some((major, minor))
}

fn default_sink() -> Check {
    match Command::new("pactl").arg("get-default-sink").output() {
        Ok(output) if output.status.success() => Check::new(
            Status::Ok,
            "default-sink",
            String::from_utf8_lossy(&output.stdout).trim(),
        ),
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let reason = stderr.trim();
            let detail = if reason.is_empty() {
                format!("pactl get-default-sink failed. pactl {}.", output.status)
            } else {
                format!("pactl get-default-sink failed: {reason}")
            };
            Check::new(Status::Fail, "default-sink", detail)
        }
        Err(error) => Check::new(
            Status::Fail,
            "default-sink",
            format!("Kreo could not run pactl: {error}"),
        ),
    }
}

fn service() -> Check {
    let output = Command::new("systemctl")
        .args(["--user", "is-enabled", "kreo-hub.service"])
        .output();
    let state = output
        .as_ref()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .unwrap_or_default();
    if state == "enabled" {
        return Check::new(Status::Ok, "service", "kreo-hub.service is enabled.");
    }
    let state = if state.is_empty() { "unknown" } else { &state };
    Check::new(
        Status::Warn,
        "service",
        format!("kreo-hub.service is {state}. Run: systemctl --user enable --now kreo-hub.service"),
    )
}

#[cfg(test)]
mod tests;
