//! Fakes of the Hub, playback capture and the clock for controller tests.
//!
//! `FakeHub` and `FakeCapture` share one `World`. A helper call changes the world the way the
//! Hub would. Tests read the calls and set the results through the shared handle.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::hub::{Capture, CaptureError, Clock, Hub, HubError, HubRead, HubStatus, Section};
use crate::preset::{LightingPreset, MusicPreset};
use crate::settings::{Gain, Smoothness};

/// One recorded helper call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Call {
    Tray,
    Status,
    Read,
    Show,
    WaitDevice,
    Open(Section),
    PresetLighting(u8),
    PresetMusic(u8),
    Tune(u8, u8),
    ToggleAudio,
}

/// The state of the fake Hub and the playback output.
#[derive(Debug)]
pub(crate) struct World {
    /// Every helper call in order.
    pub(crate) calls: Vec<Call>,
    /// Calls that fail with the error instead of running.
    pub(crate) failing: Vec<(Call, HubError)>,
    /// What `read` returns.
    pub(crate) read: HubRead,
    /// What `status` returns.
    pub(crate) status: HubStatus,
    /// What `Capture::present` returns.
    pub(crate) capture: bool,
    /// What `Capture::client` returns. Capture that starts brings the client back.
    pub(crate) client: bool,
    /// What `Capture::default_sink` returns.
    pub(crate) sink: Option<String>,
    /// The number of `toggle-audio` calls that change nothing before toggles work.
    pub(crate) dead_toggles: u32,
    /// The sink that the Hub captures.
    pub(crate) captured_sink: String,
    /// Every sink that `Capture::move_to` tried to move the capture to, in order.
    pub(crate) moves: Vec<String>,
    /// The error that `Capture::move_to` returns, if any.
    pub(crate) move_error: Option<CaptureError>,
}

impl Default for World {
    fn default() -> Self {
        Self {
            calls: Vec::new(),
            failing: Vec::new(),
            read: HubRead {
                music: 0,
                lighting: 0,
            },
            status: HubStatus::Ready,
            capture: false,
            client: true,
            sink: Some("speakers".to_owned()),
            dead_toggles: 0,
            captured_sink: "speakers".to_owned(),
            moves: Vec::new(),
            move_error: None,
        }
    }
}

/// A shared handle to the world.
pub(crate) type Shared = Rc<RefCell<World>>;

/// A Hub that records calls and returns scripted results.
pub(crate) struct FakeHub(pub(crate) Shared);

impl FakeHub {
    /// Records the call and returns its scripted error, if any.
    fn call(&self, call: Call) -> Result<(), HubError> {
        let mut world = self.0.borrow_mut();
        world.calls.push(call.clone());
        match world.failing.iter().find(|(failing, _)| *failing == call) {
            Some((_, error)) => Err(error.clone()),
            None => Ok(()),
        }
    }
}

impl Hub for FakeHub {
    fn tray(&mut self) -> Result<(), HubError> {
        self.call(Call::Tray)
    }

    fn status(&mut self) -> Result<HubStatus, HubError> {
        self.call(Call::Status)?;
        Ok(self.0.borrow().status)
    }

    fn read(&mut self) -> Result<HubRead, HubError> {
        self.call(Call::Read)?;
        Ok(self.0.borrow().read)
    }

    fn show(&mut self) -> Result<(), HubError> {
        self.call(Call::Show)
    }

    fn wait_device(&mut self) -> Result<(), HubError> {
        self.call(Call::WaitDevice)
    }

    fn open(&mut self, section: Section) -> Result<(), HubError> {
        self.call(Call::Open(section))
    }

    fn preset_lighting(&mut self, preset: LightingPreset) -> Result<(), HubError> {
        self.call(Call::PresetLighting(preset.index()))?;
        self.0.borrow_mut().read.lighting = i8::try_from(preset.index()).unwrap_or(-1);
        Ok(())
    }

    fn preset_music(&mut self, preset: MusicPreset) -> Result<(), HubError> {
        self.call(Call::PresetMusic(preset.index()))?;
        self.0.borrow_mut().read.music = i8::try_from(preset.index()).unwrap_or(-1);
        Ok(())
    }

    fn tune(&mut self, gain: Gain, smoothness: Smoothness) -> Result<(), HubError> {
        self.call(Call::Tune(gain.tenths(), smoothness.get()))
    }

    fn toggle_audio(&mut self) -> Result<(), HubError> {
        self.call(Call::ToggleAudio)?;
        let mut world = self.0.borrow_mut();
        if world.dead_toggles > 0 {
            world.dead_toggles -= 1;
        } else {
            world.capture = !world.capture;
            world.client |= world.capture;
        }
        Ok(())
    }
}

/// Playback capture that returns the world's values.
pub(crate) struct FakeCapture(pub(crate) Shared);

impl Capture for FakeCapture {
    fn present(&mut self) -> bool {
        self.0.borrow().capture
    }

    fn client(&mut self) -> bool {
        self.0.borrow().client
    }

    fn default_sink(&mut self) -> Option<String> {
        self.0.borrow().sink.clone()
    }

    fn move_to(&mut self, sink: &str) -> Result<bool, CaptureError> {
        let mut world = self.0.borrow_mut();
        if world.captured_sink == sink {
            return Ok(false);
        }
        world.moves.push(sink.to_owned());
        if let Some(error) = &world.move_error {
            return Err(error.clone());
        }
        world.captured_sink = sink.to_owned();
        Ok(true)
    }
}

/// A clock that advances on `sleep` and never blocks. Clones share the time.
#[derive(Debug, Clone)]
pub(crate) struct FakeClock {
    start: Instant,
    elapsed: Rc<Cell<Duration>>,
}

impl FakeClock {
    pub(crate) fn new() -> Self {
        Self {
            start: Instant::now(),
            elapsed: Rc::new(Cell::new(Duration::ZERO)),
        }
    }

    /// Moves the clock forward. Every clone sees the new time.
    pub(crate) fn advance(&self, duration: Duration) {
        self.elapsed.set(self.elapsed.get() + duration);
    }

    /// The time that passed since the clock started.
    pub(crate) fn elapsed(&self) -> Duration {
        self.elapsed.get()
    }
}

impl Clock for FakeClock {
    fn now(&self) -> Instant {
        self.start + self.elapsed.get()
    }

    fn sleep(&mut self, duration: Duration) {
        self.advance(duration);
    }
}
