//! `kreo-hubd` runs Kreo KB Hub under Wine, supervises it and serves `dev.upayan.KreoHub1`.
//!
//! The run loop follows `docs/spec/supervisor.md`.

mod bus;
mod message;
mod notify;
mod preflight;
mod supervisor;
mod tray;

use std::process::ExitCode;
use std::sync::{Arc, mpsc};
use std::thread;

use anyhow::{Context, anyhow};
use kreo_hub_core::{Controller, Settings, default_state_path};
use kreo_hub_wine::{
    HelperHub, LocateError, PactlCapture, Paths, TESTED_HUB_VERSION, Wine, hub_version, launch_hub,
};
use tokio::signal::unix::{Signal, SignalKind, signal};

use crate::bus::{Bus, DaemonService, Shared};
use crate::message::{CHANNEL_SIZE, Commands};
use crate::supervisor::{Channel, HubChild, Launch, Supervisor, SystemClock};
use crate::tray::{KreoTray, Quit};

/// The exit code when the Hub is not installed. The unit sets `RestartPreventExitStatus=78`.
const NOT_INSTALLED: u8 = 78;
const NOT_INSTALLED_TEXT: &str = "Kreo KB Hub is not installed. Run: kreo-hub setup";

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .without_time()
        .with_target(false)
        .with_level(false)
        .with_ansi(false)
        .init();
    match run() {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            tracing::error!("{error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> anyhow::Result<u8> {
    let mut capture = PactlCapture::default();
    let display = std::env::var_os("DISPLAY");
    if !preflight::wait(
        &preflight::Roots::default(),
        display.as_deref(),
        &mut capture,
    ) {
        tracing::error!("{}", preflight::WAITING);
        return Ok(1);
    }

    let paths = Paths::from_env().context("Kreo could not find its data directory. Set HOME.")?;
    if !paths.hub_installed() {
        tracing::error!("{NOT_INSTALLED_TEXT}");
        return Ok(NOT_INSTALLED);
    }
    warn_on_version(&paths);

    let wine = Wine::from_env().ok_or(LocateError::NoWine)?;
    let helper = HelperHub::from_env(paths.prefix())?;
    let state_path =
        default_state_path().context("Kreo could not find its state directory. Set HOME.")?;
    let settings = Settings::load(&state_path);

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .context("Kreo could not start its async runtime")?;
    let (sender, receiver) = mpsc::sync_channel(CHANNEL_SIZE);
    let commands = Commands::new(sender.clone());
    let service = DaemonService::new(commands.clone(), Arc::new(Shared::new(settings.clone())));
    let (mut bus, signals) = runtime.block_on(connect(service))?;

    let hub = HubChild::new(launch_hub(&wine, &paths)?);
    runtime.spawn(signals.stop(hub.clone()));
    let tray = KreoTray::new(settings.clone(), commands, quit(hub.clone()));
    if let Some(tray) = runtime.block_on(tray::spawn(tray)) {
        bus.attach_tray(tray);
    }
    let launch: Launch = Box::new(move || launch_hub(&wine, &paths));

    let controller = Controller::new(helper.clone(), capture, SystemClock, settings);
    let channel = Channel { sender, receiver };
    let supervisor = Supervisor::new(
        controller,
        helper,
        channel,
        bus,
        state_path,
        hub.clone(),
        launch,
    );
    let code = thread::Builder::new()
        .name("kreo-hub-controller".to_owned())
        .spawn(move || supervisor.run())
        .context("Kreo could not start the controller thread")?
        .join()
        .map_err(|_| anyhow!("The Kreo controller thread stopped on a panic."));
    if hub.exited().is_none() {
        hub.kill();
    }
    code
}

/// Listens for stop signals and serves the interface. Both happen before the Hub starts.
async fn connect(service: DaemonService) -> anyhow::Result<(Bus, Signals)> {
    let signals = Signals::new()?;
    let bus = Bus::connect(service)
        .await
        .context("Kreo could not own dev.upayan.KreoHub1 on the session bus")?;
    Ok((bus, signals))
}

/// The tray Quit item. It stops the Hub like a stop signal and exits 0, so
/// `Restart=on-failure` does not start the daemon again.
fn quit(hub: HubChild) -> Quit {
    Box::new(move || {
        tracing::info!("Kreo is stopping Kreo KB Hub.");
        hub.stop();
        std::process::exit(0);
    })
}

/// Logs a Hub version other than 2.0.0. The daemon still runs it.
fn warn_on_version(paths: &Paths) {
    let version = match hub_version(&paths.cfg_ini()) {
        Ok(Some(version)) => version,
        Ok(None) | Err(_) => "unknown".to_owned(),
    };
    if version != TESTED_HUB_VERSION {
        tracing::warn!("Untested Kreo KB Hub version {version}. Tested: 2.0.0.");
    }
}

/// SIGTERM and SIGINT. The handlers exist before the Hub starts.
struct Signals {
    term: Signal,
    int: Signal,
}

impl Signals {
    fn new() -> anyhow::Result<Self> {
        let listen = |kind| signal(kind).context("Kreo could not listen for stop signals");
        Ok(Self {
            term: listen(SignalKind::terminate())?,
            int: listen(SignalKind::interrupt())?,
        })
    }

    /// Kills the Hub and exits 0 on the first signal. The Hub does not start again.
    async fn stop(mut self, hub: HubChild) {
        tokio::select! {
            _ = self.term.recv() => {}
            _ = self.int.recv() => {}
        }
        tracing::info!("Kreo is stopping Kreo KB Hub.");
        hub.stop();
        std::process::exit(0);
    }
}
