//! The controller thread. It owns the Hub, runs every command and ticks the supervisor.

use std::path::PathBuf;
use std::process::{Child, ExitStatus};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use kreo_hub_core::{Capture, Clock, Controller, Event, Hub, Settings, State};
use kreo_hub_wine::LaunchError;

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

/// The Hub process and whether the daemon stops it.
#[derive(Debug)]
struct Process {
    child: Child,
    /// A stop signal arrived. The daemon starts no new Hub.
    stopping: bool,
}

/// Why the Hub did not start again.
#[derive(Debug)]
pub(crate) enum RespawnError {
    /// A stop signal arrived first.
    Stopping,
    /// Wine did not start the Hub.
    Launch(LaunchError),
}

/// Starts `wine OemDrv.exe`.
pub(crate) type Launch = Box<dyn FnMut() -> Result<Child, LaunchError> + Send>;

/// The Hub process. The signal handler and the controller thread share it.
#[derive(Debug, Clone)]
pub(crate) struct HubChild(Arc<Mutex<Process>>);

impl HubChild {
    pub(crate) fn new(child: Child) -> Self {
        Self(Arc::new(Mutex::new(Process {
            child,
            stopping: false,
        })))
    }

    fn lock(&self) -> MutexGuard<'_, Process> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The exit status once the Hub has exited.
    pub(crate) fn exited(&self) -> Option<ExitStatus> {
        match self.lock().child.try_wait() {
            Ok(status) => status,
            Err(error) => {
                tracing::warn!("Kreo could not check the Kreo KB Hub process: {error}");
                None
            }
        }
    }

    /// Reports whether a stop signal arrived.
    pub(crate) fn stopping(&self) -> bool {
        self.lock().stopping
    }

    /// Kills the Hub and reaps it.
    pub(crate) fn kill(&self) {
        kill(&mut self.lock().child);
    }

    /// Kills the Hub for a stop signal. After this call the Hub does not start again.
    pub(crate) fn stop(&self) {
        let mut process = self.lock();
        process.stopping = true;
        kill(&mut process.child);
    }

    /// Starts a new Hub in place of the one that exited. The lock makes a stop signal either
    /// come first, so no Hub starts, or kill the new Hub.
    pub(crate) fn replace(&self, launch: &mut Launch) -> Result<(), RespawnError> {
        let mut process = self.lock();
        if process.stopping {
            return Err(RespawnError::Stopping);
        }
        process.child = launch().map_err(RespawnError::Launch)?;
        Ok(())
    }
}

fn kill(child: &mut Child) {
    // The Hub can exit before the kill. Both errors mean that it is gone.
    let _ = child.kill();
    let _ = child.wait();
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
    /// Starts the Hub again after it closed.
    launch: Launch,
    /// The number of Hub starts after the first. Messages from `wait-device` carry it, so a
    /// message about an earlier Hub changes nothing.
    generation: u64,
    /// The generation of the running `wait-device` thread.
    waiting: Option<u64>,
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
        launch: Launch,
    ) -> Self {
        Self {
            controller,
            waiter,
            sender: channel.sender,
            receiver: channel.receiver,
            bus,
            state_path,
            hub,
            launch,
            generation: 0,
            waiting: None,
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
                if let Flow::Exit(code) = self.hub_exited(status) {
                    return code;
                }
                next_tick = Instant::now() + TICK;
                continue;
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
            Message::DeviceConnected(generation) => {
                if !self.waiter_done(generation) {
                    return Flow::Continue;
                }
                let events = self.controller.device_connected();
                self.handle(events)
            }
            Message::DeviceWaitFailed(generation, error) => {
                if !self.waiter_done(generation) {
                    return Flow::Continue;
                }
                tracing::warn!("Kreo stopped waiting for the keyboard: {error}");
                self.close()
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

    /// Marks the `wait-device` thread of `generation` as done. Returns false when the message
    /// is about an earlier Hub.
    fn waiter_done(&mut self, generation: u64) -> bool {
        if generation != self.generation {
            return false;
        }
        self.waiting = None;
        true
    }

    /// Starts the Hub again when it exited and the daemon did not ask for it. A stop signal
    /// exits 0.
    fn hub_exited(&mut self, status: ExitStatus) -> Flow {
        if self.hub.stopping() {
            return Flow::Exit(0);
        }
        tracing::info!("Kreo KB Hub exited with {status}.");
        self.generation += 1;
        let hub = &self.hub;
        let launch = &mut self.launch;
        match self.controller.hub_closed(|| hub.replace(launch)) {
            Ok(events) => self.handle(events),
            Err(RespawnError::Stopping) => Flow::Exit(0),
            Err(RespawnError::Launch(error)) => {
                tracing::error!("{error}");
                Flow::Exit(1)
            }
        }
    }

    fn save(&self, settings: &Settings) {
        if let Err(error) = settings.save(&self.state_path) {
            tracing::warn!("{error}");
        }
        self.bus.settings_changed(settings);
    }

    /// Starts helper `wait-device` on its own thread. Returns false when the thread fails.
    fn spawn_waiter(&mut self) -> bool {
        if self.waiting == Some(self.generation) {
            return true;
        }
        let generation = self.generation;
        let mut hub = self.waiter.clone();
        let sender = self.sender.clone();
        let spawned = thread::Builder::new()
            .name("kreo-hub-wait-device".to_owned())
            .spawn(move || {
                let message = match hub.wait_device() {
                    Ok(()) => Message::DeviceConnected(generation),
                    Err(error) => Message::DeviceWaitFailed(generation, error),
                };
                // The controller thread can be gone when the daemon stops.
                let _ = sender.send(message);
            });
        match spawned {
            Ok(_) => {
                self.waiting = Some(generation);
                true
            }
            Err(error) => {
                tracing::error!("Kreo could not wait for the keyboard: {error}");
                false
            }
        }
    }

    /// Waits for the Hub to exit after `wait-device` failed, then starts it again. Kills it and
    /// exits 1 when it stays.
    fn close(&mut self) -> Flow {
        let deadline = Instant::now() + CLOSE_WAIT;
        while Instant::now() < deadline {
            if let Some(status) = self.hub.exited() {
                return self.hub_exited(status);
            }
            thread::sleep(CLOSE_POLL);
        }
        tracing::error!("Kreo KB Hub did not exit after it closed. Stopping it.");
        self.hub.kill();
        Flow::Exit(1)
    }
}
