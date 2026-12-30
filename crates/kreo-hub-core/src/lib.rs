//! Presets, settings, the state file, observations, follow rules, the traits that the
//! controller drives and the controller.
//!
//! This crate does no I/O except the read and write of the state file.

mod controller;
#[cfg(test)]
mod fake;
mod follow;
mod hub;
mod preset;
mod settings;
mod state;

pub use controller::{Command, Controller, ControllerError, Event, State};
pub use follow::{Observation, SINK_SETTLE, follow};
pub use hub::{
    Capture, CaptureError, Clock, Hub, HubError, HubRead, HubStatus, Section, SectionError,
};
pub use preset::{LightingPreset, MusicPreset, PresetError};
pub use settings::{Gain, JsonError, Mode, ModeError, Settings, Smoothness};
pub use state::{DAMAGED, StateError, default_state_path, state_path};
