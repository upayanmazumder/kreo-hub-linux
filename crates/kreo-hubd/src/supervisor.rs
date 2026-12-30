//! The controller thread. It owns the Hub, runs every command and ticks the supervisor.

use std::path::PathBuf;
use std::process::{Child, ExitStatus};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use kreo_hub_core::{Capture, Clock, Controller, Event, Hub, Settings, State};

use crate::bus::Bus;
use crate::message::{Message, wire_error};
use crate::notify;

/// The time between supervisor ticks.
const TICK: Duration = Duration::from_secs(3);
/// How long the Hub may take to exit after `wait-device` fails.
const CLOSE_WAIT: Duration = Duration::from_secs(10);
const CLOSE_POLL: Duration = Duration::from_millis(100);

/// The real clock.
pub(crate) struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep(&mut self, duration: Duration) {
        thread::sleep(duration);
    }
}

/// The Hub process. The signal handler and the controller thread share it.
#[derive(Debug, Clone)]
pub(crate) struct HubChild(Arc<Mutex<Child>>);

impl HubChild {
    pub(crate) fn new(child: Child) -> Self {
        Self(Arc::new(Mutex::new(child)))
    }

    fn lock(&self) -> MutexGuard<'_, Child> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The exit status once the Hub has exited.
    pub(crate) fn exited(&self) -> Option<ExitStatus> {
        match self.lock().try_wait() {
            Ok(status) => status,
            Err(error) => {
                tracing::warn!("Kreo could not check the Kreo KB Hub process: {error}");
                None
            }
        }
    }

    /// Kills the Hub and reaps it.
    pub(crate) fn kill(&self) {
        let mut child = self.lock();
        // The Hub can exit before the kill. Both errors mean that it is gone.
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn exit_code(status: ExitStatus) -> u8 {
    if status.success() {
        tracing::info!("Kreo KB Hub exited.");
        0
    } else {
        tracing::error!("Kreo KB Hub exited with {status}.");
        1
    }
}

enum Flow {
    Continue,
    Exit(u8),
}

/// The controller thread state.
pub(crate) struct Supervisor<H, C, K> {
    controller: Controller<H, C, K>,
    /// The helper for `wait-device`. It runs on its own thread.
    waiter: H,
    sender: SyncSender<Message>,
    receiver: Receiver<Message>,
    bus: Bus,
    state_path: PathBuf,
    hub: HubChild,
    /// A `wait-device` thread runs.
    waiting: bool,
}

/// The channel ends of the controller thread.
pub(crate) struct Channel {
    pub(crate) sender: SyncSender<Message>,
    pub(crate) receiver: Receiver<Message>,
}

impl<H, C, K> Supervisor<H, C, K>
where
    H: Hub + Clone + Send + 'static,
    C: Capture,
    K: Clock,
{
    pub(crate) fn new(
        controller: Controller<H, C, K>,
        waiter: H,
        channel: Channel,
        bus: Bus,
        state_path: PathBuf,
        hub: HubChild,
    ) -> Self {
        Self {
            controller,
            waiter,
            sender: channel.sender,
            receiver: channel.receiver,
            bus,
            state_path,
            hub,
            waiting: false,
        }
    }

    /// Runs helper `tray`, then the loop. Returns the exit code of the daemon.
    pub(crate) fn run(mut self) -> u8 {
        self.run_loop()
    }

    fn run_loop(&mut self) -> u8 {
        let events = self.controller.start();
        if let Flow::Exit(code) = self.handle(events) {
            return code;
        }
        notify::ready();

        let mut next_tick = Instant::now() + TICK;
        loop {
            if let Some(status) = self.hub.exited() {
                return exit_code(status);
            }
            let left = next_tick.saturating_duration_since(Instant::now());
            let flow = match self.receiver.recv_timeout(left) {
                Ok(message) => self.message(message),
                Err(RecvTimeoutError::Timeout) => {
                    next_tick = Instant::now() + TICK;
                    let events = self.controller.tick();
                    self.handle(events)
                }
                Err(RecvTimeoutError::Disconnected) => Flow::Exit(1),
            };
            if let Flow::Exit(code) = flow {
                return code;
            }
        }
    }

    fn message(&mut self, message: Message) -> Flow {
        match message {
            Message::Command(command, reply) => match self.controller.command(command) {
                Ok(events) => {
                    let flow = self.handle(events);
                    // The caller can be gone. The command still ran.
                    let _ = reply.send(Ok(()));
                    flow
                }
                Err(error) => {
                    let _ = reply.send(Err(wire_error(error)));
                    Flow::Continue
                }
            },
            Message::DeviceConnected => {
                self.waiting = false;
                let events = self.controller.device_connected();
                self.handle(events)
            }
            Message::DeviceWaitFailed(error) => {
                self.waiting = false;
                tracing::warn!("Kreo stopped waiting for the keyboard: {error}");
                Flow::Exit(self.close())
            }
        }
    }

    fn handle(&mut self, events: Vec<Event>) -> Flow {
        for event in events {
            match event {
                Event::SettingsChanged(settings) => self.save(&settings),
                Event::StateChanged(state) => {
                    self.bus.set_state(state);
                    if state == State::WaitingForDevice && !self.spawn_waiter() {
                        self.hub.kill();
                        return Flow::Exit(1);
                    }
                }
                Event::RestartNeeded => {
                    self.hub.kill();
                    return Flow::Exit(1);
                }
            }
        }
        Flow::Continue
    }

    fn save(&self, settings: &Settings) {
        if let Err(error) = settings.save(&self.state_path) {
            tracing::warn!("{error}");
        }
        self.bus.settings_changed(settings);
    }

    /// Starts helper `wait-device` on its own thread. Returns false when the thread fails.
    fn spawn_waiter(&mut self) -> bool {
        if self.waiting {
            return true;
        }
        let mut hub = self.waiter.clone();
        let sender = self.sender.clone();
        let spawned = thread::Builder::new()
            .name("kreo-hub-wait-device".to_owned())
            .spawn(move || {
                let message = match hub.wait_device() {
                    Ok(()) => Message::DeviceConnected,
                    Err(error) => Message::DeviceWaitFailed(error),
                };
                // The controller thread can be gone when the daemon stops.
                let _ = sender.send(message);
            });
        match spawned {
            Ok(_) => {
                self.waiting = true;
                true
            }
            Err(error) => {
                tracing::error!("Kreo could not wait for the keyboard: {error}");
                false
            }
        }
    }

    /// Waits for the Hub to exit after `wait-device` failed. Kills it when it stays.
    fn close(&self) -> u8 {
        let deadline = Instant::now() + CLOSE_WAIT;
        while Instant::now() < deadline {
            if let Some(status) = self.hub.exited() {
                return exit_code(status);
            }
            thread::sleep(CLOSE_POLL);
        }
        tracing::error!("Kreo KB Hub did not exit after it closed. Stopping it.");
        self.hub.kill();
        1
    }
}
