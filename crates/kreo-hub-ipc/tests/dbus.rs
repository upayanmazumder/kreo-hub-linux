//! Serves a test `KreoHubService` on the session bus and calls it through the proxy.
//!
//! Run these tests under `dbus-run-session --config-file tests/dbus-session.conf`. They skip
//! with a printed reason when no session bus exists.

// The helpers below fail the test the same way the test bodies do. Clippy allows these only
// inside `#[test]` functions, so the file allows them for its helpers.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::future::Future;
use std::sync::Mutex;
use std::time::Duration;

use futures_util::StreamExt;
use kreo_hub_core::{
    Gain, HubError, LightingPreset, Mode, MusicPreset, Section, Settings, Smoothness,
};
use kreo_hub_ipc::{
    BUS_NAME, DaemonState, INTERFACE_NAME, KreoHub1Proxy, KreoHubError, KreoHubInterface,
    KreoHubService, OBJECT_PATH, emit_settings_changed, notify_state_changed, serve,
};
use zbus::Connection;
use zbus::names::OwnedUniqueName;
use zbus::object_server::SignalEmitter;

const TIMEOUT: Duration = Duration::from_secs(5);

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

struct State {
    calls: Vec<String>,
    settings: Settings,
    state: DaemonState,
    fail: Option<HubError>,
}

/// A test daemon. It saves like the real daemon and fails once with a scripted error.
struct Fake {
    state: Mutex<State>,
}

impl Fake {
    fn new() -> Self {
        Self {
            state: Mutex::new(State {
                calls: Vec::new(),
                settings: Settings::default(),
                state: DaemonState::Starting,
                fail: None,
            }),
        }
    }

    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.state.lock().unwrap())
    }

    fn calls(&self) -> Vec<String> {
        self.with(|s| s.calls.clone())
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

    async fn set_music(
        &self,
        preset: Option<MusicPreset>,
        gain: Gain,
        smoothness: Smoothness,
    ) -> Result<(), KreoHubError> {
        let effect = preset.map_or("keep".to_owned(), |preset| preset.to_string());
        let call = format!("set_music {effect} {} {}", gain.tenths(), smoothness.get());
        self.run(call, |settings| {
            settings.mode = Mode::Music;
            if preset.is_some() {
                settings.music = preset;
            }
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

/// Serves a fake under the unique name of a new connection, so tests run in parallel.
async fn private_pair() -> (Connection, KreoHub1Proxy<'static>) {
    let server = within(Connection::session()).await.unwrap();
    within(
        server
            .object_server()
            .at(OBJECT_PATH, KreoHubInterface::new(Fake::new())),
    )
    .await
    .unwrap();
    let unique = unique_name(&server);
    let client = within(Connection::session()).await.unwrap();
    let proxy = within(KreoHub1Proxy::builder(&client).destination(unique).build())
        .await
        .unwrap();
    (server, proxy)
}

fn unique_name(connection: &Connection) -> OwnedUniqueName {
    connection.unique_name().unwrap().to_owned()
}

async fn fake_of(server: &Connection) -> std::sync::Arc<Fake> {
    let iface = server
        .object_server()
        .interface::<_, KreoHubInterface<Fake>>(OBJECT_PATH)
        .await
        .unwrap();
    iface.get().await.service().clone()
}

#[tokio::test]
async fn proxy_calls_every_method_and_reads_state() {
    if !has_session_bus() {
        return;
    }
    let server = within(Connection::session()).await.unwrap();
    let iface = within(serve(&server, Fake::new())).await.unwrap();
    let client = within(Connection::session()).await.unwrap();
    let proxy = within(KreoHub1Proxy::new(&client)).await.unwrap();
    let fake = iface.get().await.service().clone();

    assert_eq!(
        within(proxy.get_settings()).await.unwrap(),
        ("audio".to_owned(), -1, -1, 19, 8)
    );
    assert_eq!(within(proxy.settings()).await.unwrap(), Settings::default());

    within(proxy.set_lighting(1)).await.unwrap();
    assert_eq!(
        within(proxy.get_settings()).await.unwrap(),
        ("lighting".to_owned(), 1, -1, 19, 8)
    );

    within(proxy.set_music(3, 12, 4)).await.unwrap();
    within(proxy.set_music(-1, 20, 1)).await.unwrap();
    let expected = Settings {
        mode: Mode::Music,
        lighting: LightingPreset::new(1),
        music: MusicPreset::new(3),
        gain: Gain::new(20).unwrap(),
        smoothness: Smoothness::new(1).unwrap(),
    };
    assert_eq!(within(proxy.settings()).await.unwrap(), expected);

    within(proxy.open_editor("macros")).await.unwrap();
    within(proxy.show_hub()).await.unwrap();
    assert_eq!(
        within(proxy.get_settings()).await.unwrap(),
        ("native".to_owned(), 1, 3, 20, 1)
    );

    assert_eq!(
        fake.calls(),
        [
            "set_lighting breathing",
            "set_music light-field-change 12 4",
            "set_music keep 20 1",
            "open_editor macros",
            "show_hub",
        ]
    );

    assert_eq!(within(proxy.state()).await.unwrap(), "starting");
    assert_eq!(
        within(proxy.daemon_state()).await.unwrap(),
        DaemonState::Starting
    );

    let mut changes = within(proxy.receive_state_changed()).await;
    fake.with(|s| s.state = DaemonState::Ready);
    within(notify_state_changed(&iface)).await.unwrap();
    loop {
        let change = within(changes.next()).await.unwrap();
        if within(change.get()).await.unwrap() == "ready" {
            break;
        }
    }
    assert_eq!(
        within(proxy.daemon_state()).await.unwrap(),
        DaemonState::Ready
    );

    let owner = within(client.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "GetNameOwner",
        &BUS_NAME,
    ))
    .await
    .unwrap();
    let owner: String = owner.body().deserialize().unwrap();
    assert_eq!(owner, server.unique_name().unwrap().as_str());
}

#[tokio::test]
async fn settings_changed_reaches_the_proxy() {
    if !has_session_bus() {
        return;
    }
    let (server, proxy) = private_pair().await;
    let emitter = SignalEmitter::new(&server, OBJECT_PATH).unwrap();
    let mut signals = within(proxy.receive_settings_changed()).await.unwrap();

    let settings = Settings {
        mode: Mode::Lighting,
        lighting: LightingPreset::new(16),
        music: MusicPreset::new(9),
        gain: Gain::new(5).unwrap(),
        smoothness: Smoothness::new(12).unwrap(),
    };
    within(emit_settings_changed(&emitter, &settings))
        .await
        .unwrap();
    within(emit_settings_changed(&emitter, &Settings::default()))
        .await
        .unwrap();

    let signal = within(signals.next()).await.unwrap();
    let args = signal.args().unwrap();
    assert_eq!(args.mode, "lighting");
    assert_eq!(
        (args.lighting, args.audio, args.gain, args.smoothness),
        (16, 9, 5, 12)
    );
    assert_eq!(args.to_settings().unwrap(), settings);

    let signal = within(signals.next()).await.unwrap();
    assert_eq!(
        signal.args().unwrap().to_settings().unwrap(),
        Settings::default()
    );
}

fn assert_invalid_argument(error: KreoHubError) {
    assert!(
        matches!(error, KreoHubError::InvalidArgument(_)),
        "expected InvalidArgument, got {error:?}"
    );
}

#[tokio::test]
async fn out_of_range_arguments_are_invalid() {
    if !has_session_bus() {
        return;
    }
    let (server, proxy) = private_pair().await;
    let fake = fake_of(&server).await;

    assert_invalid_argument(within(proxy.set_lighting(17)).await.unwrap_err());
    assert_invalid_argument(within(proxy.set_music(10, 19, 8)).await.unwrap_err());
    assert_invalid_argument(within(proxy.set_music(-2, 19, 8)).await.unwrap_err());
    assert_invalid_argument(within(proxy.set_music(-1, 4, 8)).await.unwrap_err());
    assert_invalid_argument(within(proxy.set_music(-1, 21, 8)).await.unwrap_err());
    assert_invalid_argument(within(proxy.set_music(-1, 19, 0)).await.unwrap_err());
    assert_invalid_argument(within(proxy.set_music(-1, 19, 13)).await.unwrap_err());
    assert_invalid_argument(within(proxy.open_editor("music")).await.unwrap_err());

    assert!(fake.calls().is_empty());
    assert_eq!(within(proxy.settings()).await.unwrap(), Settings::default());
}

#[tokio::test]
async fn errors_map_to_the_spec_names() {
    if !has_session_bus() {
        return;
    }
    let (server, proxy) = private_pair().await;
    let fake = fake_of(&server).await;
    let destination = unique_name(&server);
    let client = proxy.inner().connection().clone();

    let raw = |method: &'static str, body: u32| {
        let client = client.clone();
        let destination = destination.clone();
        async move {
            let error = within(client.call_method(
                Some(destination),
                OBJECT_PATH,
                Some(INTERFACE_NAME),
                method,
                &body,
            ))
            .await
            .unwrap_err();
            match error {
                zbus::Error::MethodError(name, message, _) => (name.to_string(), message),
                other => panic!("expected a method error, got {other:?}"),
            }
        }
    };

    let (name, message) = raw("SetLighting", 17).await;
    assert_eq!(name, "dev.upayan.KreoHub1.Error.InvalidArgument");
    assert_eq!(
        message.as_deref(),
        Some("\"17\" is not a lighting preset. Use a slug or an index from 0 to 16.")
    );

    fake.with(|s| s.fail = Some(HubError::NoDevice));
    let (name, message) = raw("SetLighting", 1).await;
    assert_eq!(name, "dev.upayan.KreoHub1.Error.NoDevice");
    assert_eq!(message.as_deref(), Some("Kreo KB Hub shows no keyboard."));

    fake.with(|s| s.fail = Some(HubError::Failed("The Hub did not answer.".into())));
    let (name, message) = raw("SetLighting", 1).await;
    assert_eq!(name, "dev.upayan.KreoHub1.Error.HubUnavailable");
    assert_eq!(message.as_deref(), Some("The Hub did not answer."));

    fake.with(|s| s.fail = Some(HubError::NoDevice));
    let error = within(proxy.set_music(0, 19, 8)).await.unwrap_err();
    assert!(
        matches!(&error, KreoHubError::NoDevice(text) if text == "Kreo KB Hub shows no keyboard."),
        "{error:?}"
    );

    fake.with(|s| s.fail = Some(HubError::Failed("open failed".into())));
    let error = within(proxy.open_editor("keys")).await.unwrap_err();
    assert!(
        matches!(&error, KreoHubError::HubUnavailable(text) if text == "open failed"),
        "{error:?}"
    );

    fake.with(|s| s.fail = Some(HubError::Failed("show failed".into())));
    let error = within(proxy.show_hub()).await.unwrap_err();
    assert!(
        matches!(&error, KreoHubError::HubUnavailable(text) if text == "show failed"),
        "{error:?}"
    );

    assert!(fake.calls().is_empty());
    assert_eq!(within(proxy.settings()).await.unwrap(), Settings::default());
}
