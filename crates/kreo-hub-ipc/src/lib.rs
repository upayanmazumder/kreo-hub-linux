//! D-Bus interface types, proxy and error names for `dev.upayan.KreoHub1`.
//!
//! The API follows `docs/spec/dbus.md`.
//! Clients use [`KreoHub1Proxy`].
//! The daemon implements [`KreoHubService`] and serves it with [`serve`].

mod error;
mod interface;
mod proxy;
mod service;
mod types;

pub use error::KreoHubError;
pub use interface::{KreoHubInterface, emit_settings_changed, notify_state_changed, serve};
pub use proxy::KreoHub1Proxy;
pub use service::KreoHubService;
pub use types::{DaemonState, SettingsTuple, StateError, settings_from_wire, settings_to_wire};

/// The well-known bus name of the daemon.
pub const BUS_NAME: &str = "dev.upayan.KreoHub1";

/// The object path of the daemon.
pub const OBJECT_PATH: &str = "/dev/upayan/KreoHub1";

/// The interface name.
pub const INTERFACE_NAME: &str = "dev.upayan.KreoHub1";
