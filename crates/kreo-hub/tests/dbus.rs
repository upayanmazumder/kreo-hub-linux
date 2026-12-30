//! Runs the D-Bus commands against a test daemon on the private session bus.
//!
//! The test daemon serves a small `KreoHubService` from `kreo-hub-ipc` that records each call
//! like a fake helper. Run these tests under
//! `dbus-run-session --config-file tests/dbus-session.conf`. They skip with a printed reason
//! when no session bus exists.

// The helpers below fail the test the same way the test bodies do. Clippy allows these only
// inside `#[test]` functions, so the file allows them for its helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use assert_cmd::Command;
use assert_cmd::cargo::cargo_bin_cmd;
use kreo_hub_core::{
    Gain, HubError, LightingPreset, Mode, MusicPreset, Section, Settings, Smoothness,
};
use kreo_hub_ipc::{BUS_NAME, DaemonState, KreoHubError, KreoHubService, serve};
use tokio::sync::oneshot;
use zbus::Connection;

const NOT_RUNNING: &str =
    "kreo-hub.service is not running. Run: systemctl --user start kreo-hub.service\n";
const TIMEOUT: Duration = Duration::from_secs(10);

/// Every test uses the well-known bus name, so the tests take turns.
static BUS: Mutex<()> = Mutex::new(());

fn take_bus() -> Option<MutexGuard<'static, ()>> {
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        eprintln!("skipped: no session bus. Run the tests under dbus-run-session.");
        return None;
    }
    Some(BUS.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))
}

fn kreo_hub() -> Command {
    let mut command = cargo_bin_cmd!("kreo-hub");
    command.timeout(TIMEOUT);
    command
}

/// The recorded calls, the saved settings and a scripted failure.
#[derive(Default)]
struct Record {
    calls: Vec<String>,
    settings: Settings,
    fail: Option<KreoHubError>,
}

/// A test daemon. It saves like the real daemon and fails once with a scripted error.
#[derive(Clone, Default)]
struct Fake(Arc<Mutex<Record>>);

impl Fake {
    fn with<T>(&self, f: impl FnOnce(&mut Record) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    fn calls(&self) -> Vec<String> {
        self.with(|r| std::mem::take(&mut r.calls))
    }

    fn fail_next(&self, error: KreoHubError) {
        self.with(|r| r.fail = Some(error));
    }

    fn run(&self, call: String, save: impl FnOnce(&mut Settings)) -> Result<(), KreoHubError> {
        self.with(|r| {
            if let Some(error) = r.fail.take() {
                return Err(error);
            }
            r.calls.push(call);
            save(&mut r.settings);
            Ok(())
        })
    }
}

impl KreoHubService for Fake {
    async fn get_settings(&self) -> Result<Settings, KreoHubError> {
        Ok(self.with(|r| r.settings.clone()))
    }

    async fn set_lighting(&self, preset: LightingPreset) -> Result<(), KreoHubError> {
        self.run(format!("set_lighting {preset}"), |s| {
            s.mode = Mode::Lighting;
            s.lighting = Some(preset);
        })
    }

    async fn set_music(
        &self,
        preset: Option<MusicPreset>,
        gain: Gain,
        smoothness: Smoothness,
    ) -> Result<(), KreoHubError> {
        let effect = preset.map_or("current".to_owned(), |p| p.to_string());
        let call = format!("set_music {effect} {} {}", gain.tenths(), smoothness.get());
        self.run(call, |s| {
            s.mode = Mode::Music;
            if preset.is_some() {
                s.music = preset;
            }
            s.gain = gain;
            s.smoothness = smoothness;
        })
    }

    async fn open_editor(&self, section: Section) -> Result<(), KreoHubError> {
        self.run(format!("open_editor {section}"), |s| s.mode = Mode::Hub)
    }

    async fn show_hub(&self) -> Result<(), KreoHubError> {
        self.run("show_hub".to_owned(), |_| {})
    }

    async fn state(&self) -> DaemonState {
        DaemonState::WaitingForDevice
    }
}

/// Serves a [`Fake`] as `dev.upayan.KreoHub1` on its own thread until dropped.
struct TestDaemon {
    fake: Fake,
    stop: Option<oneshot::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl TestDaemon {
    fn start() -> Self {
        let fake = Fake::default();
        let served = fake.clone();
        let (ready_tx, ready_rx) = mpsc::channel();
        let (stop_tx, stop_rx) = oneshot::channel();
        let thread = thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async move {
                let connection = Connection::session().await.unwrap();
                serve(&connection, served).await.unwrap();
                ready_tx.send(()).unwrap();
                // A dropped sender also stops the daemon.
                let _ = stop_rx.await;
                connection.release_name(BUS_NAME).await.unwrap();
            });
        });
        ready_rx
            .recv_timeout(TIMEOUT)
            .expect("the test daemon did not start");
        Self {
            fake,
            stop: Some(stop_tx),
            thread: Some(thread),
        }
    }
}

impl Drop for TestDaemon {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[test]
fn not_running_exits_1() {
    let Some(_bus) = take_bus() else { return };
    for args in [
        &["status"][..],
        &["lighting", "static"],
        &["music"],
        &["open", "macros"],
        &["show"],
    ] {
        kreo_hub()
            .args(args)
            .assert()
            .code(1)
            .stdout("")
            .stderr(NOT_RUNNING);
    }
}

#[test]
fn status_prints_the_state() {
    let Some(_bus) = take_bus() else { return };
    let _daemon = TestDaemon::start();
    kreo_hub()
        .arg("status")
        .assert()
        .success()
        .stdout("waiting-for-device\n");
}

#[test]
fn commands_call_the_daemon() {
    let Some(_bus) = take_bus() else { return };
    let daemon = TestDaemon::start();

    kreo_hub()
        .args(["lighting", "breathing"])
        .assert()
        .success()
        .stdout("");
    kreo_hub().args(["lighting", "16"]).assert().success();
    kreo_hub().args(["open", "macros"]).assert().success();
    kreo_hub().arg("show").assert().success();
    assert_eq!(
        daemon.fake.calls(),
        [
            "set_lighting breathing",
            "set_lighting off",
            "open_editor macros",
            "show_hub"
        ]
    );
}

#[test]
fn music_keeps_omitted_values() {
    let Some(_bus) = take_bus() else { return };
    let daemon = TestDaemon::start();

    // The defaults have no saved effect, so the CLI sends -1.
    kreo_hub().arg("music").assert().success();
    kreo_hub()
        .args(["music", "--effect", "dazzling"])
        .assert()
        .success();
    kreo_hub()
        .args(["music", "--gain", "1.2", "--smoothness", "3"])
        .assert()
        .success();
    kreo_hub()
        .args(["music", "--effect", "current", "--gain", "2"])
        .assert()
        .success();
    kreo_hub()
        .args([
            "music",
            "--effect",
            "9",
            "--gain",
            "0.5",
            "--smoothness",
            "12",
        ])
        .assert()
        .success();
    assert_eq!(
        daemon.fake.calls(),
        [
            "set_music current 19 8",
            "set_music dazzling 19 8",
            "set_music dazzling 12 3",
            "set_music current 20 3",
            "set_music raining-silk 5 12",
        ]
    );
}

#[test]
fn daemon_errors_print_their_message() {
    let Some(_bus) = take_bus() else { return };
    let daemon = TestDaemon::start();

    daemon.fake.fail_next(HubError::NoDevice.into());
    kreo_hub()
        .args(["lighting", "static"])
        .assert()
        .code(1)
        .stderr("Kreo KB Hub shows no keyboard.\n");

    daemon
        .fake
        .fail_next(KreoHubError::hub_unavailable("The helper timed out."));
    kreo_hub()
        .arg("show")
        .assert()
        .code(1)
        .stderr("The helper timed out.\n");

    daemon
        .fake
        .fail_next(KreoHubError::invalid_argument("Gain 21 is out of range."));
    kreo_hub()
        .args([
            "music",
            "--effect",
            "current",
            "--gain",
            "2.0",
            "--smoothness",
            "8",
        ])
        .assert()
        .code(2)
        .stderr("Gain 21 is out of range.\n");

    assert!(daemon.fake.calls().is_empty());
}
