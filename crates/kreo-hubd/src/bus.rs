//! The D-Bus side of the daemon. Methods become [`Message`] values for the controller thread.

use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use kreo_hub_core::{
    Command, Gain, LightingPreset, MusicPreset, Section, Settings, Smoothness, State,
};
use kreo_hub_ipc::{
    DaemonState, KreoHubError, KreoHubInterface, KreoHubService, emit_settings_changed,
    notify_state_changed, serve,
};
use tokio::runtime::Handle;
use tokio::sync::oneshot;
use zbus::Connection;
use zbus::object_server::InterfaceRef;

use crate::message::Message;

const STOPPING: &str = "The Kreo daemon is stopping.";

/// The values that D-Bus reads without a trip to the controller thread.
#[derive(Debug)]
pub(crate) struct Shared {
    state: Mutex<DaemonState>,
    settings: Mutex<Settings>,
}

impl Shared {
    pub(crate) fn new(settings: Settings) -> Self {
        Self {
            state: Mutex::new(DaemonState::Starting),
            settings: Mutex::new(settings),
        }
    }
}

/// A poisoned lock still holds a valid value. Writers replace it whole.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The core state on the wire.
pub(crate) fn daemon_state(state: State) -> DaemonState {
    match state {
        State::Starting => DaemonState::Starting,
        State::WaitingForDevice => DaemonState::WaitingForDevice,
        State::Ready => DaemonState::Ready,
    }
}

/// Implements `dev.upayan.KreoHub1` by sending commands to the controller thread.
pub(crate) struct DaemonService {
    sender: SyncSender<Message>,
    shared: Arc<Shared>,
}

impl DaemonService {
    pub(crate) fn new(sender: SyncSender<Message>, shared: Arc<Shared>) -> Self {
        Self { sender, shared }
    }

    async fn run(&self, command: Command) -> Result<(), KreoHubError> {
        let (reply, answer) = oneshot::channel();
        let sender = self.sender.clone();
        // A full channel blocks the send, so it runs off the async workers.
        tokio::task::spawn_blocking(move || sender.send(Message::Command(command, reply)))
            .await
            .map_err(|_| KreoHubError::hub_unavailable(STOPPING))?
            .map_err(|_| KreoHubError::hub_unavailable(STOPPING))?;
        answer
            .await
            .map_err(|_| KreoHubError::hub_unavailable(STOPPING))?
    }
}

impl KreoHubService for DaemonService {
    async fn get_settings(&self) -> Result<Settings, KreoHubError> {
        Ok(lock(&self.shared.settings).clone())
    }

    async fn set_lighting(&self, preset: LightingPreset) -> Result<(), KreoHubError> {
        self.run(Command::SetLighting(preset)).await
    }

    async fn set_music(
        &self,
        preset: Option<MusicPreset>,
        gain: Gain,
        smoothness: Smoothness,
    ) -> Result<(), KreoHubError> {
        self.run(Command::SetMusic(preset, gain, smoothness)).await
    }

    async fn open_editor(&self, section: Section) -> Result<(), KreoHubError> {
        self.run(Command::OpenEditor(section)).await
    }

    async fn show_hub(&self) -> Result<(), KreoHubError> {
        self.run(Command::ShowHub).await
    }

    async fn state(&self) -> DaemonState {
        *lock(&self.shared.state)
    }
}

/// The handle that the controller thread uses to publish state and settings.
pub(crate) struct Bus {
    runtime: Handle,
    // The interface reference does not keep the connection open by itself.
    _connection: Connection,
    iface: InterfaceRef<KreoHubInterface<DaemonService>>,
    shared: Arc<Shared>,
}

impl Bus {
    /// Connects to the session bus, serves the interface and requests the bus name.
    pub(crate) async fn connect(service: DaemonService) -> zbus::Result<Self> {
        let shared = Arc::clone(&service.shared);
        let connection = Connection::session().await?;
        let iface = serve(&connection, service).await?;
        Ok(Self {
            runtime: Handle::current(),
            _connection: connection,
            iface,
            shared,
        })
    }

    /// Sets `State` and emits its change. Call it from the controller thread.
    pub(crate) fn set_state(&self, state: State) {
        *lock(&self.shared.state) = daemon_state(state);
        if let Err(error) = self.runtime.block_on(notify_state_changed(&self.iface)) {
            tracing::warn!("Kreo could not announce the state {state}: {error}");
        }
    }

    /// Publishes saved settings and emits `SettingsChanged`. Call it from the controller thread.
    pub(crate) fn settings_changed(&self, settings: &Settings) {
        *lock(&self.shared.settings) = settings.clone();
        let emitter = self.iface.signal_emitter();
        if let Err(error) = self
            .runtime
            .block_on(emit_settings_changed(emitter, settings))
        {
            tracing::warn!("Kreo could not send SettingsChanged: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(State::Starting, "starting")]
    #[case(State::WaitingForDevice, "waiting-for-device")]
    #[case(State::Ready, "ready")]
    fn states_match(#[case] state: State, #[case] text: &str) {
        assert_eq!(daemon_state(state).as_str(), text);
        assert_eq!(state.as_str(), text);
    }
}
