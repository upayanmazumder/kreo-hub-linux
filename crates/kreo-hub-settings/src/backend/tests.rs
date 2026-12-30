//! Runs the D-Bus task against a test daemon on the session bus.
//!
//! Run these tests under `dbus-run-session --config-file tests/dbus-session.conf`. They skip
//! with a printed reason when no session bus exists.

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kreo_hub_core::{Gain, HubError, LightingPreset, Mode, MusicPreset, Smoothness};
use kreo_hub_ipc::{
    DaemonState, KreoHubInterface, KreoHubService, OBJECT_PATH, emit_settings_changed,
    notify_state_changed,
};
use rstest::rstest;
use zbus::Connection;

use super::*;

const TIMEOUT: Duration = Duration::from_secs(5);

/// A well-known name for these tests, so a running daemon never answers them.
const TEST_NAME: &str = "dev.upayan.KreoHub1.SettingsTest";

fn has_session_bus() -> bool {
    let found = std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some();
    if !found {
        eprintln!("skipped: no session bus. Run the tests under dbus-run-session.");
    }
    found
}

async fn within<F: Future>(future: F) -> F::Output {
    tokio::time::timeout(TIMEOUT, future)
        .await
        .expect("the bus did not answer in time")
}

#[derive(Default)]
struct Inner {
    calls: Vec<String>,
    settings: Settings,
    state: DaemonState,
    fail: Option<HubError>,
}

/// A test daemon. It saves like the real daemon and fails once with a scripted error.
#[derive(Clone, Default)]
struct Fake {
    inner: Arc<Mutex<Inner>>,
}

impl Fake {
    fn with<T>(&self, f: impl FnOnce(&mut Inner) -> T) -> T {
        f(&mut self.inner.lock().unwrap())
    }

    fn run(&self, call: String, save: impl FnOnce(&mut Settings)) -> Result<(), KreoHubError> {
        self.with(|s| {
            if let Some(error) = s.fail.take() {
                return Err(error.into());
            }
            s.calls.push(call);
            save(&mut s.settings);
            Ok(())
        })
    }
}

impl KreoHubService for Fake {
    async fn get_settings(&self) -> Result<Settings, KreoHubError> {
        Ok(self.with(|s| s.settings.clone()))
    }

    async fn set_lighting(&self, preset: LightingPreset) -> Result<(), KreoHubError> {
        self.run(format!("set_lighting {preset}"), |settings| {
            settings.mode = Mode::Lighting;
            settings.lighting = Some(preset);
        })
    }

    async fn set_music(&self, gain: Gain, smoothness: Smoothness) -> Result<(), KreoHubError> {
        let call = format!("set_music {} {}", gain.tenths(), smoothness.get());
        self.run(call, |settings| {
            settings.mode = Mode::Music;
            settings.gain = gain;
            settings.smoothness = smoothness;
        })
    }

    async fn open_editor(&self, section: Section) -> Result<(), KreoHubError> {
        self.run(format!("open_editor {section}"), |settings| {
            settings.mode = Mode::Hub;
        })
    }

    async fn show_hub(&self) -> Result<(), KreoHubError> {
        self.run("show_hub".to_owned(), |_| {})
    }

    async fn state(&self) -> DaemonState {
        self.with(|s| s.state)
    }
}

/// Starts the D-Bus task against `name` and returns its job sender and event receiver.
async fn start(
    client: &Connection,
    name: &'static str,
) -> (
    mpsc::UnboundedSender<Job>,
    mpsc::UnboundedReceiver<Event>,
    tokio::task::JoinHandle<()>,
) {
    let proxy = within(
        KreoHub1Proxy::builder(client)
            .destination(name)
            .cache_properties(CacheProperties::No)
            .build(),
    )
    .await
    .unwrap();
    let (jobs, job_receiver) = mpsc::unbounded_channel();
    let (events, event_receiver) = mpsc::unbounded_channel();
    let task = tokio::spawn(watch(proxy, job_receiver, move |event| {
        let _ = events.send(event);
    }));
    (jobs, event_receiver, task)
}

async fn next(events: &mut mpsc::UnboundedReceiver<Event>) -> Event {
    within(events.recv()).await.expect("the D-Bus task stopped")
}

/// Serves `fake` at the test name on a new connection.
async fn serve_fake(fake: &Fake) -> Connection {
    let server = within(Connection::session()).await.unwrap();
    within(
        server
            .object_server()
            .at(OBJECT_PATH, KreoHubInterface::new(fake.clone())),
    )
    .await
    .unwrap();
    within(server.request_name(TEST_NAME)).await.unwrap();
    server
}

async fn interface(
    server: &Connection,
) -> zbus::object_server::InterfaceRef<KreoHubInterface<Fake>> {
    within(
        server
            .object_server()
            .interface::<_, KreoHubInterface<Fake>>(OBJECT_PATH),
    )
    .await
    .unwrap()
}

#[test]
fn describe_strips_error_names() {
    let err = KreoHubError::invalid_argument("Gain 30 is out of range.");
    assert_eq!(describe(&err), "Gain 30 is out of range.");
    let err = KreoHubError::from(HubError::NoDevice);
    assert_eq!(describe(&err), "Kreo KB Hub shows no keyboard.");
}

#[rstest]
#[case(zbus::fdo::Error::ServiceUnknown("gone".into()), true)]
#[case(zbus::fdo::Error::NameHasNoOwner("gone".into()), true)]
#[case(zbus::fdo::Error::Failed("other".into()), false)]
fn absent_names(#[case] error: zbus::fdo::Error, #[case] absent: bool) {
    let err = KreoHubError::ZBus(zbus::Error::FDO(Box::new(error)));
    assert_eq!(is_absent(&err), absent);
    assert!(!is_absent(&KreoHubError::no_device("x")));
}

#[tokio::test]
async fn missing_daemon_reports_offline() {
    if !has_session_bus() {
        return;
    }
    let client = within(Connection::session()).await.unwrap();
    let (jobs, mut events, task) = start(&client, "dev.upayan.KreoHub1.SettingsAbsent").await;
    assert_eq!(next(&mut events).await, Event::Offline);

    jobs.send(Job::SetLighting(1)).unwrap();
    assert_eq!(next(&mut events).await, Event::Offline);

    drop(jobs);
    within(task).await.unwrap();
}

#[tokio::test]
async fn follows_the_daemon() {
    if !has_session_bus() {
        return;
    }
    let fake = Fake::default();
    let server = serve_fake(&fake).await;
    let client = within(Connection::session()).await.unwrap();
    let (jobs, mut events, task) = start(&client, TEST_NAME).await;

    let online = Event::Online(Snapshot {
        settings: Settings::default(),
        state: "starting".to_owned(),
    });
    assert_eq!(next(&mut events).await, online);

    // Each job calls the matching method with the D-Bus arguments.
    jobs.send(Job::SetLighting(1)).unwrap();
    jobs.send(Job::SetMusic {
        gain: 19,
        smoothness: 4,
    })
    .unwrap();
    jobs.send(Job::OpenEditor(Section::Audio)).unwrap();

    // A failed call reports the error text without the error name.
    jobs.send(Job::SetMusic {
        gain: 30,
        smoothness: 4,
    })
    .unwrap();
    assert_eq!(
        next(&mut events).await,
        Event::Failed("Gain 30 is out of range. Use 5 to 20 tenths.".to_owned())
    );
    assert_eq!(
        fake.with(|s| s.calls.clone()),
        [
            "set_lighting breathing",
            "set_music 19 4",
            "open_editor audio"
        ]
    );

    fake.with(|s| s.fail = Some(HubError::Failed("tune failed".to_owned())));
    jobs.send(Job::SetLighting(16)).unwrap();
    assert_eq!(
        next(&mut events).await,
        Event::Failed("tune failed".to_owned())
    );

    // SettingsChanged refreshes the window.
    let saved = Settings {
        mode: Mode::Lighting,
        lighting: LightingPreset::new(16),
        music: MusicPreset::new(3),
        gain: Gain::new(5).unwrap(),
        smoothness: Smoothness::new(12).unwrap(),
    };
    let iface = interface(&server).await;
    within(emit_settings_changed(iface.signal_emitter(), &saved))
        .await
        .unwrap();
    assert_eq!(next(&mut events).await, Event::Settings(saved.clone()));

    // A change of State reaches the window.
    fake.with(|s| s.state = DaemonState::Ready);
    within(notify_state_changed(&iface)).await.unwrap();
    assert_eq!(next(&mut events).await, Event::State("ready".to_owned()));

    // The loss of the daemon shows the banner. Its return reads the settings again.
    drop(iface);
    within(server.release_name(TEST_NAME)).await.unwrap();
    assert_eq!(next(&mut events).await, Event::Offline);

    fake.with(|s| s.settings = saved.clone());
    within(server.request_name(TEST_NAME)).await.unwrap();
    let online = Event::Online(Snapshot {
        settings: saved,
        state: "ready".to_owned(),
    });
    assert_eq!(next(&mut events).await, online);

    drop(jobs);
    within(task).await.unwrap();
}
