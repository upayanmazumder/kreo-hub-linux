//! Runs `kreo-hubd` with a fake `wine`, a fake helper and a fake `pactl`.
//!
//! Run these tests under `dbus-run-session --config-file tests/dbus-session.conf`. The daemon
//! tests skip with a printed reason when no session bus exists.

// The helpers below fail the test the same way the test bodies do. Clippy allows these only
// inside `#[test]` functions, so the file allows them for its helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs::{self, File};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;

use futures_util::StreamExt;
use kreo_hub_core::{LightingPreset, Mode, Settings};
use kreo_hub_ipc::KreoHub1Proxy;
use tempfile::TempDir;
use zbus::Connection;

/// The longest wait for the daemon. Preflight and the first apply take under a second.
const TIMEOUT: Duration = Duration::from_secs(20);

const HUB_DIR: &str = "data/kreo-hub-linux/prefix/drive_c/Program Files (x86)/Kreo KB Hub";

/// Logs every call. `toggle-audio` flips the capture that the fake `pactl` reports. When the
/// test made the `tuned` FIFO, each `tune` writes a line there.
const FAKE_HELPER: &str = r#"#!/bin/sh
state="$KREO_FAKE_STATE"
echo "$*" >> "$state/calls"
case "$1" in
  tray|show|open|preset) exit 0 ;;
  tune)
    if [ -p "$state/tuned" ]; then echo tuned > "$state/tuned"; fi ;;
  status) echo ready ;;
  read) echo "-1 -1" ;;
  toggle-audio)
    if [ -e "$state/capture" ]; then rm "$state/capture"; else : > "$state/capture"; fi ;;
  wait-device) exit 1 ;;
  *) echo "kreo-hub-helper: invalid command or argument." >&2; exit 2 ;;
esac
"#;

/// Runs the helper. `OemDrv.exe` becomes a process that waits until it is killed. When the test
/// made the `started` FIFO, each Hub start writes its pid there.
const FAKE_WINE: &str = r#"#!/bin/sh
if [ "$1" = OemDrv.exe ]; then
  echo "$$" > "$KREO_FAKE_STATE/hub.pid"
  if [ -p "$KREO_FAKE_STATE/started" ]; then
    echo "$$" > "$KREO_FAKE_STATE/started"
  fi
  exec tail -f /dev/null
fi
exec "$@"
"#;

const FAKE_PACTL: &str = r#"#!/bin/sh
state="$KREO_FAKE_STATE"
case "$*" in
  get-default-sink) echo fake-sink ;;
  "-f json list source-outputs")
    if [ -e "$state/capture" ]; then
      echo '[{"properties":{"application.name":"OemDrv.exe","stream.capture.sink":"true"}}]'
    else
      echo '[]'
    fi ;;
  *) exit 1 ;;
esac
"#;

/// Every daemon owns the well-known bus name, so the tests that start one take turns.
static BUS: Mutex<()> = Mutex::new(());

fn take_bus() -> Option<MutexGuard<'static, ()>> {
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        eprintln!("skipped: no session bus. Run the tests under dbus-run-session.");
        return None;
    }
    Some(BUS.lock().unwrap_or_else(PoisonError::into_inner))
}

fn script(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// An X11 socket file that preflight accepts. It is removed on drop.
struct XSocket {
    path: PathBuf,
    display: String,
}

impl XSocket {
    fn new() -> Self {
        let dir = Path::new("/tmp/.X11-unix");
        fs::create_dir_all(dir).unwrap();
        let start = 2000 + std::process::id() % 5000;
        for number in start..start + 100 {
            let path = dir.join(format!("X{number}"));
            if File::create_new(&path).is_ok() {
                return Self {
                    path,
                    display: format!(":{number}"),
                };
            }
        }
        panic!("no free X11 display number");
    }
}

impl Drop for XSocket {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// A home with the fakes, a prefix and the notify socket.
struct Fixture {
    dir: TempDir,
    x11: XSocket,
    notify: UnixDatagram,
}

impl Fixture {
    fn new(installed: bool) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for sub in ["bin", "fake", "state", "cache"] {
            fs::create_dir_all(root.join(sub)).unwrap();
        }
        script(&root.join("bin/helper"), FAKE_HELPER);
        script(&root.join("bin/wine"), FAKE_WINE);
        script(&root.join("bin/pactl"), FAKE_PACTL);
        let hub_dir = root.join(HUB_DIR);
        fs::create_dir_all(&hub_dir).unwrap();
        fs::write(hub_dir.join("Cfg.ini"), "[Main]\nVer=0x200\n").unwrap();
        if installed {
            fs::write(hub_dir.join("OemDrv.exe"), "").unwrap();
        }
        let notify = UnixDatagram::bind(root.join("notify")).unwrap();
        notify.set_read_timeout(Some(TIMEOUT)).unwrap();
        Self {
            dir,
            x11: XSocket::new(),
            notify,
        }
    }

    fn path(&self, sub: &str) -> PathBuf {
        self.dir.path().join(sub)
    }

    fn spawn(&self) -> Daemon {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(
            std::iter::once(self.path("bin")).chain(std::env::split_paths(&path)),
        )
        .unwrap();
        let log = File::create(self.path("daemon.log")).unwrap();
        let child = Command::new(env!("CARGO_BIN_EXE_kreo-hubd"))
            .env("PATH", path)
            .env("HOME", self.dir.path())
            .env("XDG_DATA_HOME", self.path("data"))
            .env("XDG_CACHE_HOME", self.path("cache"))
            .env("XDG_STATE_HOME", self.path("state"))
            .env("DISPLAY", &self.x11.display)
            .env("NOTIFY_SOCKET", self.path("notify"))
            .env("KREO_HUB_WINE", self.path("bin/wine"))
            .env("KREO_HUB_HELPER", self.path("bin/helper"))
            .env("KREO_FAKE_STATE", self.path("fake"))
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .unwrap();
        Daemon {
            child,
            log: self.path("daemon.log"),
        }
    }

    /// Blocks until the daemon sends `READY=1`.
    fn ready(&self) -> String {
        let mut buffer = [0u8; 256];
        let size = self
            .notify
            .recv(&mut buffer)
            .expect("the daemon sent no READY=1");
        String::from_utf8_lossy(&buffer[..size]).into_owned()
    }

    fn calls(&self) -> Vec<String> {
        fs::read_to_string(self.path("fake/calls"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

/// The running daemon. It prints its log when a test fails and is killed on drop.
struct Daemon {
    child: Child,
    log: PathBuf,
}

impl Daemon {
    fn pid(&self) -> String {
        self.child.id().to_string()
    }

    /// Waits for the exit without a sleep. Fails the test after [`TIMEOUT`].
    fn wait(&mut self) -> ExitStatus {
        let pid = self.child.id();
        let (sender, receiver) = mpsc::channel();
        let watchdog = std::thread::spawn(move || {
            if receiver.recv_timeout(TIMEOUT).is_err() {
                let _ = Command::new("kill")
                    .args(["-KILL", &pid.to_string()])
                    .status();
            }
        });
        let status = self.child.wait().unwrap();
        let _ = sender.send(());
        watchdog.join().unwrap();
        status
    }

    fn log(&self) -> String {
        fs::read_to_string(&self.log).unwrap_or_default()
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("kreo-hubd log:\n{}", self.log());
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn signal(daemon: &Daemon, name: &str) {
    let status = Command::new("kill")
        .args([&format!("-{name}"), &daemon.pid()])
        .status()
        .unwrap();
    assert!(status.success());
}

fn process_alive(pid: &str) -> bool {
    Command::new("kill")
        .args(["-0", pid])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success()
}

#[test]
fn exits_78_without_the_hub() {
    let fixture = Fixture::new(false);
    let mut daemon = fixture.spawn();
    let status = daemon.wait();
    assert_eq!(status.code(), Some(78));
    assert!(
        daemon
            .log()
            .contains("Kreo KB Hub is not installed. Run: kreo-hub setup")
    );
    assert!(!fixture.path("fake/hub.pid").exists());
}

#[test]
fn serves_the_hub_on_the_bus() {
    let Some(_bus) = take_bus() else { return };
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(serve_and_stop());
}

async fn serve_and_stop() {
    let fixture = Fixture::new(true);
    let mut daemon = fixture.spawn();
    let ready = tokio::task::block_in_place(|| fixture.ready());
    assert_eq!(ready.trim(), "READY=1");

    // The saved mode is the default Music mode, so the start applies it.
    let calls = fixture.calls();
    assert_eq!(calls.first().map(String::as_str), Some("tray"));
    assert!(calls.contains(&"tune 19 8".to_owned()));
    assert!(calls.contains(&"toggle-audio".to_owned()));

    let connection = Connection::session().await.unwrap();
    let proxy = KreoHub1Proxy::new(&connection).await.unwrap();
    assert_eq!(proxy.state().await.unwrap(), "ready");

    let mut changes = proxy.receive_settings_changed().await.unwrap();
    proxy.set_lighting(1).await.unwrap();
    let signal_args = tokio::time::timeout(TIMEOUT, changes.next())
        .await
        .expect("no SettingsChanged signal")
        .expect("the signal stream ended");
    let expected = Settings {
        mode: Mode::Lighting,
        lighting: LightingPreset::new(1),
        ..Settings::default()
    };
    assert_eq!(signal_args.args().unwrap().to_settings().unwrap(), expected);
    assert_eq!(proxy.settings().await.unwrap(), expected);

    let calls = fixture.calls();
    let preset = calls
        .iter()
        .position(|call| call == "preset lighting 1")
        .expect("SetLighting ran no preset");
    assert_eq!(
        calls.get(preset + 1).map(String::as_str),
        Some("toggle-audio")
    );
    assert!(!fixture.path("fake/capture").exists());

    let saved = fs::read_to_string(fixture.path("state/kreo-hub-linux/settings.toml")).unwrap();
    assert_eq!(Settings::from_toml(&saved).unwrap(), expected);

    let hub_pid = fs::read_to_string(fixture.path("fake/hub.pid")).unwrap();
    let hub_pid = hub_pid.trim();
    assert!(process_alive(hub_pid));
    signal(&daemon, "TERM");
    let status = tokio::task::block_in_place(|| daemon.wait());
    assert_eq!(status.code(), Some(0));
    assert!(!process_alive(hub_pid));
}

/// Reads the next line from a FIFO of the fakes. Fails the test after [`TIMEOUT`].
fn next_line(fifo: &Path) -> String {
    let (sender, receiver) = mpsc::channel();
    let path = fifo.to_owned();
    std::thread::spawn(move || {
        let _ = sender.send(fs::read_to_string(path).unwrap());
    });
    receiver
        .recv_timeout(TIMEOUT)
        .expect("the fakes wrote nothing")
        .trim()
        .to_owned()
}

#[test]
fn restarts_a_closed_hub() {
    let Some(_bus) = take_bus() else { return };
    let fixture = Fixture::new(true);
    let started = fixture.path("fake/started");
    let tuned = fixture.path("fake/tuned");
    let made = Command::new("mkfifo")
        .arg(&started)
        .arg(&tuned)
        .status()
        .unwrap();
    assert!(made.success());
    let mut daemon = fixture.spawn();
    let first = next_line(&started);
    next_line(&tuned);
    assert_eq!(fixture.ready().trim(), "READY=1");

    let killed = Command::new("kill")
        .args(["-KILL", &first])
        .status()
        .unwrap();
    assert!(killed.success());
    let second = next_line(&started);
    next_line(&tuned);
    assert_ne!(first, second);
    assert!(process_alive(&second));
    assert!(daemon.log().contains("Kreo KB Hub closed. Restarting it."));

    // The new Hub runs tray before the daemon applies the saved Music mode again.
    let calls = fixture.calls();
    let trays: Vec<usize> = calls
        .iter()
        .enumerate()
        .filter(|(_, call)| *call == "tray")
        .map(|(index, _)| index)
        .collect();
    assert_eq!(trays.len(), 2, "{calls:?}");
    assert!(calls[trays[1]..].contains(&"tune 19 8".to_owned()));

    // The restart sends no second READY=1.
    fixture.notify.set_nonblocking(true).unwrap();
    let mut buffer = [0u8; 256];
    assert!(fixture.notify.recv(&mut buffer).is_err());

    signal(&daemon, "TERM");
    assert_eq!(daemon.wait().code(), Some(0));
    assert!(!process_alive(&second));
}
