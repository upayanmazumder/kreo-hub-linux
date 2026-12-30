//! `kreo-hub-settings`: the GTK4 and libadwaita settings app of kreo-hub-linux.
//!
//! It talks to `kreo-hubd` through the `dev.upayan.KreoHub1` proxy only. See the Settings
//! app section of `docs/spec/ui.md`.

mod app;
mod backend;
mod convert;
mod window;

/// The application ID. It matches the desktop entry `dev.upayan.KreoHub.desktop`.
const APP_ID: &str = "dev.upayan.KreoHub";

fn main() {
    let app = relm4::RelmApp::new(APP_ID);
    app.run::<app::App>(());
}
