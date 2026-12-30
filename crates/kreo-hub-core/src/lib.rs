//! Presets, settings, the state file, observations, follow rules and the traits that the
//! controller drives.
//!
//! This crate does no I/O except the read and write of the state file.

mod follow;
mod hub;
mod preset;
mod settings;
mod state;

pub use follow::{Observation, SINK_SETTLE, follow};
pub use hub::{Capture, Clock, Hub, HubError, HubRead, HubStatus, Section, SectionError};
pub use preset::{LightingPreset, MusicPreset, PresetError};
pub use settings::{Gain, JsonError, Mode, ModeError, Settings, Smoothness};
pub use state::{DAMAGED, StateError, default_state_path, state_path};
