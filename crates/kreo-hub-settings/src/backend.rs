//! The D-Bus side of the app. One task owns the proxy and runs jobs in order.
//!
//! This module uses no GTK types. It reports to the window through an `emit` callback.

use futures_util::StreamExt;
use kreo_hub_core::{Section, Settings};
use kreo_hub_ipc::{INTERFACE_NAME, KreoHub1Proxy, KreoHubError};
use tokio::sync::mpsc;
use zbus::DBusError;
use zbus::fdo::{PropertiesChanged, PropertiesProxy};
use zbus::proxy::CacheProperties;

/// The D-Bus error names that mean the daemon is not on the bus.
const NOT_ON_BUS: [&str; 2] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
];

/// The name of the state property.
const STATE: &str = "State";

/// What the daemon reports when it appears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub(crate) settings: Settings,
    pub(crate) state: String,
}

/// A call for the D-Bus task. The values are the D-Bus arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Job {
    /// Calls `SetLighting`.
    SetLighting(u32),
    /// Calls `SetMusic`.
    SetMusic { gain: u32, smoothness: u32 },
    /// Calls `OpenEditor`.
    OpenEditor(Section),
}

/// A result from the D-Bus task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Event {
    /// The daemon is on the bus.
    Online(Snapshot),
    /// `SettingsChanged` arrived.
    Settings(Settings),
    /// `State` changed.
    State(String),
    /// The daemon is not on the bus.
    Offline,
    /// A call failed. The text is the error message.
    Failed(String),
}

/// Connects to the session bus and runs the D-Bus task until the job channel closes.
pub(crate) async fn run(jobs: mpsc::UnboundedReceiver<Job>, emit: impl Fn(Event)) {
    let connection = match zbus::Connection::session().await {
        Ok(connection) => connection,
        Err(err) => {
            emit(Event::Offline);
            emit(Event::Failed(format!(
                "Kreo could not connect to the session bus: {err}"
            )));
            return;
        }
    };
    let proxy = KreoHub1Proxy::builder(&connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await;
    match proxy {
        Ok(proxy) => watch(proxy, jobs, emit).await,
        Err(err) => {
            emit(Event::Offline);
            emit(Event::Failed(err.to_string()));
        }
    }
}

/// Follows the daemon through `proxy` and runs jobs until the job channel closes.
///
/// It reports the settings and the state when the daemon appears, every `SettingsChanged`,
/// every change of `State` and the loss of the daemon.
pub(crate) async fn watch(
    proxy: KreoHub1Proxy<'static>,
    mut jobs: mpsc::UnboundedReceiver<Job>,
    emit: impl Fn(Event),
) {
    let streams = async {
        let owners = proxy.inner().receive_owner_changed().await?;
        let settings = proxy.receive_settings_changed().await?;
        let states = properties_proxy(&proxy)
            .await?
            .receive_properties_changed()
            .await?;
        zbus::Result::Ok((owners, settings, states))
    };
    let (mut owners, mut settings, mut states) = match streams.await {
        Ok(streams) => streams,
        Err(err) => {
            emit(Event::Offline);
            emit(Event::Failed(err.to_string()));
            return;
        }
    };
    report_presence(&proxy, &emit).await;
    loop {
        tokio::select! {
            owner = owners.next() => match owner {
                Some(Some(_)) => report_presence(&proxy, &emit).await,
                Some(None) => emit(Event::Offline),
                None => return,
            },
            signal = settings.next() => match signal {
                Some(signal) => report_settings(
                    signal
                        .args()
                        .map_err(KreoHubError::from)
                        .and_then(|args| args.to_settings()),
                    &emit,
                ),
                None => return,
            },
            change = states.next() => match change {
                Some(change) => report_state(&proxy, &change, &emit).await,
                None => return,
            },
            job = jobs.recv() => match job {
                Some(job) => run_job(&proxy, job, &emit).await,
                None => return,
            },
        }
    }
}

/// Reports the settings of a `SettingsChanged` signal.
fn report_settings(parsed: Result<Settings, KreoHubError>, emit: &impl Fn(Event)) {
    match parsed {
        Ok(settings) => emit(Event::Settings(settings)),
        Err(err) => emit(Event::Failed(describe(&err))),
    }
}

/// Builds a proxy for the `PropertiesChanged` signal of the daemon object.
///
/// The property streams of zbus need the property cache. The app reads every value from the
/// daemon instead, so it follows the signal itself.
async fn properties_proxy(
    proxy: &KreoHub1Proxy<'static>,
) -> zbus::Result<PropertiesProxy<'static>> {
    let inner = proxy.inner();
    PropertiesProxy::builder(inner.connection())
        .destination(inner.destination().to_owned())
        .path(inner.path().to_owned())
        .cache_properties(CacheProperties::No)
        .build()
        .await
}

/// Reports `State` from a `PropertiesChanged` signal. An invalidated `State` is read again.
async fn report_state(
    proxy: &KreoHub1Proxy<'_>,
    change: &PropertiesChanged,
    emit: &impl Fn(Event),
) {
    let args = match change.args() {
        Ok(args) => args,
        Err(err) => {
            emit(Event::Failed(err.to_string()));
            return;
        }
    };
    if args.interface_name().as_str() != INTERFACE_NAME {
        return;
    }
    if let Some(value) = args.changed_properties().get(STATE) {
        match String::try_from(value.clone()) {
            Ok(state) => emit(Event::State(state)),
            Err(err) => emit(Event::Failed(err.to_string())),
        }
    } else if args.invalidated_properties().contains(&STATE) {
        match proxy.state().await {
            Ok(state) => emit(Event::State(state)),
            Err(err) => emit(Event::Failed(err.to_string())),
        }
    }
}

async fn run_job(proxy: &KreoHub1Proxy<'_>, job: Job, emit: &impl Fn(Event)) {
    let result = match job {
        Job::SetLighting(index) => proxy.set_lighting(index).await,
        Job::SetMusic { gain, smoothness } => proxy.set_music(gain, smoothness).await,
        Job::OpenEditor(section) => proxy.open_editor(section.as_str()).await,
    };
    if let Err(err) = result {
        if is_absent(&err) {
            emit(Event::Offline);
        } else {
            emit(Event::Failed(describe(&err)));
        }
    }
}

async fn report_presence(proxy: &KreoHub1Proxy<'_>, emit: &impl Fn(Event)) {
    match read_snapshot(proxy).await {
        Ok(snapshot) => emit(Event::Online(snapshot)),
        Err(err) if is_absent(&err) => emit(Event::Offline),
        Err(err) => {
            emit(Event::Offline);
            emit(Event::Failed(describe(&err)));
        }
    }
}

async fn read_snapshot(proxy: &KreoHub1Proxy<'_>) -> Result<Snapshot, KreoHubError> {
    let settings = proxy.settings().await?;
    let state = proxy.state().await?;
    Ok(Snapshot { settings, state })
}

/// Returns whether an error means that nobody owns the daemon name.
///
/// zbus reports these names as [`zbus::fdo::Error`]. The method error form covers replies that
/// reach the proxy by another path.
fn is_absent(err: &KreoHubError) -> bool {
    match err {
        KreoHubError::ZBus(zbus::Error::FDO(err)) => matches!(
            **err,
            zbus::fdo::Error::ServiceUnknown(_) | zbus::fdo::Error::NameHasNoOwner(_)
        ),
        KreoHubError::ZBus(zbus::Error::MethodError(name, _, _)) => {
            NOT_ON_BUS.contains(&name.as_str())
        }
        _ => false,
    }
}

/// Returns the message of an error without the D-Bus error name.
fn describe(err: &KreoHubError) -> String {
    match err {
        KreoHubError::InvalidArgument(text)
        | KreoHubError::HubUnavailable(text)
        | KreoHubError::NoDevice(text) => text.clone(),
        KreoHubError::ZBus(zbus::Error::MethodError(_, Some(text), _)) => text.clone(),
        KreoHubError::ZBus(zbus::Error::FDO(err)) => err
            .description()
            .map_or_else(|| err.to_string(), str::to_owned),
        KreoHubError::ZBus(err) => err.to_string(),
    }
}

#[cfg(test)]
mod tests;
