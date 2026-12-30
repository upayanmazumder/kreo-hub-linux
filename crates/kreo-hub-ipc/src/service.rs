//! The server-side contract that the daemon implements.

use std::future::Future;

use kreo_hub_core::{Gain, LightingPreset, MusicPreset, Section, Settings, Smoothness};

use crate::{DaemonState, KreoHubError};

/// The behavior behind `dev.upayan.KreoHub1`.
///
/// [`KreoHubInterface`](crate::KreoHubInterface) checks the ranges and delegates every D-Bus
/// method and property to this trait. Arguments arrive parsed, so an implementation sees no
/// D-Bus types.
pub trait KreoHubService: Send + Sync + 'static {
    /// `GetSettings()`: returns the saved settings.
    fn get_settings(&self) -> impl Future<Output = Result<Settings, KreoHubError>> + Send;

    /// `SetLighting(u index)`: applies the lighting preset and saves mode Lighting.
    fn set_lighting(
        &self,
        preset: LightingPreset,
    ) -> impl Future<Output = Result<(), KreoHubError>> + Send;

    /// `SetMusic(i index, u gain, u smoothness)`: applies and saves mode Music. None keeps the
    /// current Hub effect.
    fn set_music(
        &self,
        preset: Option<MusicPreset>,
        gain: Gain,
        smoothness: Smoothness,
    ) -> impl Future<Output = Result<(), KreoHubError>> + Send;

    /// `OpenEditor(s section)`: saves mode Hub and shows the Hub on the section page.
    fn open_editor(
        &self,
        section: Section,
    ) -> impl Future<Output = Result<(), KreoHubError>> + Send;

    /// `ShowHub()`: shows the Hub window.
    fn show_hub(&self) -> impl Future<Output = Result<(), KreoHubError>> + Send;

    /// The `State` property.
    fn state(&self) -> impl Future<Output = DaemonState> + Send;
}
