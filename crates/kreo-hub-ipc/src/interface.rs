//! The server-side interface.

use std::sync::Arc;

use kreo_hub_core::Settings;
use zbus::Connection;
use zbus::object_server::{InterfaceRef, SignalEmitter};

use crate::types::{gain_arg, lighting_arg, music_arg, section_arg, smoothness_arg};
use crate::{
    BUS_NAME, INTERFACE_NAME, KreoHubError, KreoHubService, OBJECT_PATH, SettingsTuple,
    settings_to_wire,
};

/// Serves a [`KreoHubService`] as `dev.upayan.KreoHub1`.
pub struct KreoHubInterface<S: KreoHubService> {
    service: Arc<S>,
}

impl<S: KreoHubService> KreoHubInterface<S> {
    /// Wraps a service.
    pub fn new(service: S) -> Self {
        Self::from_arc(Arc::new(service))
    }

    /// Wraps a shared service.
    pub fn from_arc(service: Arc<S>) -> Self {
        Self { service }
    }

    /// Returns the service.
    pub fn service(&self) -> &Arc<S> {
        &self.service
    }
}

#[zbus::interface(name = "dev.upayan.KreoHub1")]
impl<S: KreoHubService> KreoHubInterface<S> {
    #[zbus(out_args("mode", "lighting", "audio", "gain", "smoothness"))]
    async fn get_settings(&self) -> Result<SettingsTuple, KreoHubError> {
        let settings = self.service.get_settings().await?;
        Ok(settings_to_wire(&settings))
    }

    async fn set_lighting(&self, index: u32) -> Result<(), KreoHubError> {
        self.service.set_lighting(lighting_arg(index)?).await
    }

    async fn set_music(&self, index: i32, gain: u32, smoothness: u32) -> Result<(), KreoHubError> {
        let preset = music_arg(index)?;
        let gain = gain_arg(gain)?;
        let smoothness = smoothness_arg(smoothness)?;
        self.service.set_music(preset, gain, smoothness).await
    }

    async fn open_editor(&self, section: String) -> Result<(), KreoHubError> {
        self.service.open_editor(section_arg(&section)?).await
    }

    async fn show_hub(&self) -> Result<(), KreoHubError> {
        self.service.show_hub().await
    }

    #[zbus(property)]
    async fn state(&self) -> String {
        self.service.state().await.as_str().to_owned()
    }

    #[zbus(signal)]
    async fn settings_changed(
        emitter: &SignalEmitter<'_>,
        mode: String,
        lighting: i32,
        audio: i32,
        gain: u32,
        smoothness: u32,
    ) -> zbus::Result<()>;
}

/// Serves `service` at [`OBJECT_PATH`] and requests [`BUS_NAME`].
///
/// Returns the interface handle for signals and property changes.
pub async fn serve<S: KreoHubService>(
    connection: &Connection,
    service: S,
) -> zbus::Result<InterfaceRef<KreoHubInterface<S>>> {
    let server = connection.object_server();
    server
        .at(OBJECT_PATH, KreoHubInterface::new(service))
        .await?;
    connection.request_name(BUS_NAME).await?;
    server.interface(OBJECT_PATH).await
}

/// Emits `SettingsChanged`. The daemon sends it after every save.
pub async fn emit_settings_changed(
    emitter: &SignalEmitter<'_>,
    settings: &Settings,
) -> zbus::Result<()> {
    emitter
        .emit(
            INTERFACE_NAME,
            "SettingsChanged",
            &settings_to_wire(settings),
        )
        .await
}

/// Emits `PropertiesChanged` for `State` after the daemon changes it.
pub async fn notify_state_changed<S: KreoHubService>(
    iface: &InterfaceRef<KreoHubInterface<S>>,
) -> zbus::Result<()> {
    let emitter = iface.signal_emitter();
    iface.get().await.state_changed(emitter).await
}
