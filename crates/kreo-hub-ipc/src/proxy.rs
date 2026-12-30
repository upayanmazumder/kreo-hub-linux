//! The client proxy.

use std::str::FromStr;

use kreo_hub_core::Settings;

use crate::{DaemonState, KreoHubError, SettingsTuple, settings_from_wire};

/// The client side of `dev.upayan.KreoHub1`.
///
/// The macro generates [`KreoHub1Proxy`]. Methods return [`KreoHubError`], so a client can
/// match the error names of the spec.
#[zbus::proxy(
    interface = "dev.upayan.KreoHub1",
    default_service = "dev.upayan.KreoHub1",
    default_path = "/dev/upayan/KreoHub1"
)]
pub trait KreoHub1 {
    /// Returns the saved settings as `(mode, lighting, audio, gain, smoothness)`. -1 means None.
    fn get_settings(&self) -> Result<SettingsTuple, KreoHubError>;

    /// Applies the lighting preset and saves mode Lighting.
    fn set_lighting(&self, index: u32) -> Result<(), KreoHubError>;

    /// Applies and saves mode Music. -1 keeps the current Hub effect.
    fn set_music(&self, index: i32, gain: u32, smoothness: u32) -> Result<(), KreoHubError>;

    /// Saves mode Hub and shows the Hub on the section page.
    fn open_editor(&self, section: &str) -> Result<(), KreoHubError>;

    /// Shows the Hub window.
    fn show_hub(&self) -> Result<(), KreoHubError>;

    /// `starting`, `waiting-for-device` or `ready`.
    #[zbus(property)]
    fn state(&self) -> zbus::Result<String>;

    /// The settings changed. The daemon sends it after every save.
    #[zbus(signal)]
    fn settings_changed(
        &self,
        mode: String,
        lighting: i32,
        audio: i32,
        gain: u32,
        smoothness: u32,
    ) -> zbus::Result<()>;
}

impl KreoHub1Proxy<'_> {
    /// Returns the saved settings as [`Settings`].
    pub async fn settings(&self) -> Result<Settings, KreoHubError> {
        settings_from_wire(self.get_settings().await?)
    }

    /// Reads `State` as a [`DaemonState`]. An unknown state returns `InvalidArgument`.
    pub async fn daemon_state(&self) -> Result<DaemonState, KreoHubError> {
        let text = self.state().await?;
        DaemonState::from_str(&text).map_err(KreoHubError::invalid_argument)
    }
}

impl SettingsChangedArgs<'_> {
    /// Converts the signal body to [`Settings`].
    pub fn to_settings(&self) -> Result<Settings, KreoHubError> {
        settings_from_wire((
            self.mode.clone(),
            self.lighting,
            self.audio,
            self.gain,
            self.smoothness,
        ))
    }
}
