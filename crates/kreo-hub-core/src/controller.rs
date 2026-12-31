//! The controller applies modes, makes the settings follow the Hub and decides when the Hub
//! needs a restart. `kreo-hubd` runs it on one thread and saves the settings on each event.

use std::fmt;
use std::time::Duration;

use crate::follow::{Observation, follow};
use crate::hub::{Capture, CaptureError, Clock, Hub, HubError, HubStatus, Section};
use crate::preset::LightingPreset;
use crate::settings::{Gain, Mode, Settings, Smoothness};

/// The number of capture checks after a toggle.
const WAIT_TRIES: u32 = 10;
/// The time between capture checks.
const WAIT_STEP: Duration = Duration::from_millis(200);
/// The number of `toggle-audio` tries in the Music apply.
const MUSIC_TOGGLES: u32 = 2;
/// The number of ticks without capture in music mode that start the capture recovery.
const MAX_MISSES: u8 = 3;
/// The wait before the Hub starts again after it closed.
const RESPAWN_WAIT: Duration = Duration::from_secs(1);

/// The log line when the Hub loses playback capture and the Music apply starts it again.
const RECOVER_CAPTURE: &str = "Kreo KB Hub lost playback capture. Starting it again.";
/// The log line when the Hub loses playback capture and the Music apply fails.
const LOST_CAPTURE: &str = "Kreo KB Hub lost playback capture. Restarting the Hub.";
/// The start of the log line when the Hub capture moves to the default sink.
const MOVED_CAPTURE: &str = "Kreo KB Hub playback capture moved to";
/// The log line when the Hub exits and the daemon did not ask for it.
const HUB_CLOSED: &str = "Kreo KB Hub closed. Restarting it.";

/// The value of the D-Bus `State` property.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    Starting,
    WaitingForDevice,
    Ready,
}

impl State {
    /// The D-Bus string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::WaitingForDevice => "waiting-for-device",
            Self::Ready => "ready",
        }
    }
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What the daemon must do after a controller call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Save these settings and emit `SettingsChanged`.
    SettingsChanged(Settings),
    /// Set the `State` property.
    StateChanged(State),
    /// Exit 1 so that systemd restarts the Hub.
    RestartNeeded,
}

/// A request from D-Bus or the tray.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Shows a lighting preset.
    SetLighting(LightingPreset),
    /// Starts music lighting with the music effect that the keyboard stores.
    SetMusic(Gain, Smoothness),
    /// Shows the Hub on a section page and hands control to the Hub.
    OpenEditor(Section),
    /// Shows the Hub window.
    ShowHub,
}

/// A failed apply or command.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ControllerError {
    /// A helper call failed.
    #[error(transparent)]
    Hub(#[from] HubError),
    /// Capture stayed on after the Lighting apply turned it off.
    #[error("Kreo audio lighting did not stop.")]
    AudioDidNotStop,
    /// Capture stayed off after the Music apply turned it on.
    #[error("Kreo KB Hub did not start playback capture.")]
    CaptureDidNotStart,
}

/// The state machine that drives the Hub.
pub struct Controller<H, C, K> {
    hub: H,
    capture: C,
    clock: K,
    settings: Settings,
    prev: Option<Observation>,
    connected: bool,
    misses: u8,
    /// The error of the last capture move. The same error logs once.
    move_error: Option<CaptureError>,
}

impl<H: Hub, C: Capture, K: Clock> Controller<H, C, K> {
    /// Builds a controller with the saved settings. It is not connected until `start` or
    /// `device_connected` runs.
    pub fn new(hub: H, capture: C, clock: K, settings: Settings) -> Self {
        Self {
            hub,
            capture,
            clock,
            settings,
            prev: None,
            connected: false,
            misses: 0,
            move_error: None,
        }
    }

    /// The saved settings.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Reports whether the Hub shows a connected keyboard.
    pub fn connected(&self) -> bool {
        self.connected
    }

    /// Runs helper `tray` after the Hub starts. Applies the saved mode when a keyboard is
    /// connected and takes a baseline.
    pub fn start(&mut self) -> Vec<Event> {
        if let Err(HubError::NoDevice) = self.hub.tray() {
            self.connected = false;
            return vec![Event::StateChanged(State::WaitingForDevice)];
        }
        if self.settings.mode != Mode::Hub {
            self.apply_saved();
        }
        self.baseline();
        self.connected = true;
        self.misses = 0;
        vec![Event::StateChanged(State::Ready)]
    }

    /// Handles `DeviceConnected` from the `wait-device` thread.
    pub fn device_connected(&mut self) -> Vec<Event> {
        self.apply_saved();
        self.baseline();
        self.connected = true;
        self.misses = 0;
        vec![Event::StateChanged(State::Ready)]
    }

    /// Handles a Hub that exited when the daemon did not ask for it. Waits 1 s, starts the Hub
    /// again with `spawn`, then runs [`Controller::start`]. A failed `spawn` returns its error.
    pub fn hub_closed<E>(
        &mut self,
        spawn: impl FnOnce() -> Result<(), E>,
    ) -> Result<Vec<Event>, E> {
        tracing::warn!("{HUB_CLOSED}");
        self.connected = false;
        self.misses = 0;
        self.prev = None;
        self.clock.sleep(RESPAWN_WAIT);
        spawn()?;
        Ok(self.start())
    }

    /// Applies `mode` with the saved presets and tuning, then takes a baseline.
    pub fn apply(&mut self, mode: Mode) -> Result<(), ControllerError> {
        let settings = self.settings.clone();
        let result = self.run_apply(mode, &settings);
        self.baseline();
        result
    }

    /// Runs one supervisor tick: observe, follow, then count capture misses in music mode.
    ///
    /// At 3 misses it runs the Music apply once. Only a failed apply asks for a restart.
    pub fn tick(&mut self) -> Vec<Event> {
        if !self.connected {
            return Vec::new();
        }
        let mut events = Vec::new();
        let capture = self.capture.present();
        if let Some(cur) = self.observe(capture) {
            if capture && let Some(sink) = cur.sink.as_deref() {
                self.follow_sink(sink);
            }
            if let Some(next) = follow(self.prev.as_ref(), &cur, &self.settings, self.clock.now()) {
                tracing::info!("Kreo settings followed the Hub: {}.", next.mode);
                self.settings = next.clone();
                events.push(Event::SettingsChanged(next));
            }
            self.prev = Some(cur);
        }
        if self.settings.mode == Mode::Music && !capture {
            if let Ok(HubStatus::Disconnected) = self.hub.status() {
                self.connected = false;
                events.push(Event::StateChanged(State::WaitingForDevice));
            } else {
                self.misses += 1;
                if self.misses >= MAX_MISSES {
                    self.misses = 0;
                    if self.recover_capture().is_err() {
                        events.push(Event::RestartNeeded);
                    }
                }
            }
        } else {
            self.misses = 0;
        }
        events
    }

    /// Moves the Hub capture to the default sink when it captures another sink.
    ///
    /// The Hub pins its capture stream to one sink, so WirePlumber does not move it. Each tick
    /// checks the stream, because PipeWire can move it back after a successful move. A failed
    /// move only logs, and the next tick tries again.
    fn follow_sink(&mut self, sink: &str) {
        match self.capture.move_to(sink) {
            Ok(moved) => {
                if moved {
                    tracing::info!("{MOVED_CAPTURE} {sink}.");
                }
                self.move_error = None;
            }
            Err(error) => {
                if self.move_error.as_ref() != Some(&error) {
                    tracing::warn!("{error}");
                }
                self.move_error = Some(error);
            }
        }
    }

    /// Runs the Music apply after capture stopped in music mode, for example after a PipeWire
    /// restart. The toggle steps start capture again.
    fn recover_capture(&mut self) -> Result<(), ControllerError> {
        tracing::warn!("{RECOVER_CAPTURE}");
        let result = self.apply(Mode::Music);
        if let Err(error) = &result {
            tracing::warn!("{error}");
            tracing::error!("{LOST_CAPTURE}");
        }
        result
    }

    /// Runs a command. A failed apply saves nothing and returns the error.
    pub fn command(&mut self, command: Command) -> Result<Vec<Event>, ControllerError> {
        let next = match command {
            Command::SetLighting(preset) => {
                let next = Settings {
                    lighting: Some(preset),
                    ..self.settings.clone()
                };
                self.apply_command(Mode::Lighting, next)?
            }
            Command::SetMusic(gain, smoothness) => {
                let next = Settings {
                    gain,
                    smoothness,
                    ..self.settings.clone()
                };
                self.apply_command(Mode::Music, next)?
            }
            Command::OpenEditor(section) => {
                let result = self.hub.open(section);
                self.baseline();
                result?;
                Settings {
                    mode: Mode::Hub,
                    ..self.settings.clone()
                }
            }
            Command::ShowHub => {
                let result = self.hub.show();
                self.baseline();
                result?;
                return Ok(Vec::new());
            }
        };
        self.settings = next.clone();
        Ok(vec![Event::SettingsChanged(next)])
    }

    /// Applies `mode` with `next`, takes a baseline, and returns `next` in `mode` on success.
    fn apply_command(&mut self, mode: Mode, next: Settings) -> Result<Settings, ControllerError> {
        let result = self.run_apply(mode, &next);
        self.baseline();
        result?;
        Ok(Settings { mode, ..next })
    }

    /// Applies the saved mode. A failure only logs, because the daemon keeps running.
    fn apply_saved(&mut self) {
        let settings = self.settings.clone();
        if let Err(error) = self.run_apply(settings.mode, &settings) {
            tracing::warn!("{error}");
        }
    }

    fn run_apply(&mut self, mode: Mode, settings: &Settings) -> Result<(), ControllerError> {
        match mode {
            Mode::Lighting => self.apply_lighting(settings),
            Mode::Music => self.apply_music(settings),
            Mode::Hub => Ok(()),
        }
    }

    fn apply_lighting(&mut self, settings: &Settings) -> Result<(), ControllerError> {
        if let Some(preset) = settings.lighting {
            self.hub.preset_lighting(preset)?;
        }
        if self.capture.present() {
            self.hub.toggle_audio()?;
            if !self.wait_for_capture(false) {
                return Err(ControllerError::AudioDidNotStop);
            }
        }
        Ok(())
    }

    /// Runs no `preset audio`. The Hub stores a music effect only on a real mouse click, so
    /// the keyboard plays its stored effect.
    fn apply_music(&mut self, settings: &Settings) -> Result<(), ControllerError> {
        self.hub.tune(settings.gain, settings.smoothness)?;
        if self.capture.present() {
            return Ok(());
        }
        for _ in 0..MUSIC_TOGGLES {
            self.hub.toggle_audio()?;
            if self.wait_for_capture(true) {
                return Ok(());
            }
        }
        Err(ControllerError::CaptureDidNotStart)
    }

    /// Checks capture up to 10 times at 200 ms. Returns whether it reached `on`.
    fn wait_for_capture(&mut self, on: bool) -> bool {
        for _ in 0..WAIT_TRIES {
            self.clock.sleep(WAIT_STEP);
            if self.capture.present() == on {
                return true;
            }
        }
        false
    }

    /// Replaces `prev` with a new observation that does not follow.
    fn baseline(&mut self) {
        let capture = self.capture.present();
        if let Some(cur) = self.observe(capture) {
            self.prev = Some(cur);
        }
    }

    /// Reads the Hub and the default sink. A failed `read` gives None.
    fn observe(&mut self, capture: bool) -> Option<Observation> {
        let read = self.hub.read().ok()?;
        let client = self.capture.client();
        let sink = self.capture.default_sink();
        Some(Observation::new(
            self.prev.as_ref(),
            read,
            capture,
            client,
            sink,
            self.clock.now(),
        ))
    }
}

#[cfg(test)]
mod tests;
