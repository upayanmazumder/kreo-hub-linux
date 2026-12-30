//! The commands that call `dev.upayan.KreoHub1` on the session bus.

use std::io::Write;

use anyhow::Context;
use kreo_hub_core::{Gain, LightingPreset, MusicPreset, Section, Smoothness};
use kreo_hub_ipc::{BUS_NAME, KreoHub1Proxy, KreoHubError};
use zbus::Connection;
use zbus::names::BusName;
use zbus::proxy::CacheProperties;

use crate::cli::Effect;
use crate::error::{InvalidArgument, NotRunning};

/// The D-Bus error names that mean the daemon is not on the bus.
const NOT_ON_BUS: [&str; 2] = [
    "org.freedesktop.DBus.Error.ServiceUnknown",
    "org.freedesktop.DBus.Error.NameHasNoOwner",
];

/// A D-Bus command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Call {
    Lighting(LightingPreset),
    Music {
        effect: Option<Effect>,
        gain: Option<Gain>,
        smoothness: Option<Smoothness>,
    },
    Open(Section),
    Show,
    Status,
}

/// Runs `call` against the daemon. `status` prints to `out`.
pub(crate) fn run(call: Call, out: &mut dyn Write) -> anyhow::Result<()> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("Kreo could not start the D-Bus client.")?;
    let state = runtime.block_on(dispatch(call))?;
    if let Some(state) = state {
        writeln!(out, "{state}")?;
    }
    Ok(())
}

async fn dispatch(call: Call) -> anyhow::Result<Option<String>> {
    let proxy = connect().await?;
    match call {
        Call::Lighting(preset) => proxy
            .set_lighting(u32::from(preset.index()))
            .await
            .map_err(failure)?,
        Call::Music {
            effect,
            gain,
            smoothness,
        } => {
            let (index, gain, smoothness) = music_args(&proxy, effect, gain, smoothness).await?;
            proxy
                .set_music(index, gain, smoothness)
                .await
                .map_err(failure)?;
        }
        Call::Open(section) => proxy.open_editor(section.as_str()).await.map_err(failure)?,
        Call::Show => proxy.show_hub().await.map_err(failure)?,
        Call::Status => {
            let state = proxy.state().await.map_err(|error| failure(error.into()))?;
            return Ok(Some(state));
        }
    }
    Ok(None)
}

/// Fills omitted `music` values from the saved settings. `current` sends -1.
async fn music_args(
    proxy: &KreoHub1Proxy<'_>,
    effect: Option<Effect>,
    gain: Option<Gain>,
    smoothness: Option<Smoothness>,
) -> anyhow::Result<(i32, u32, u32)> {
    let saved = if effect.is_none() || gain.is_none() || smoothness.is_none() {
        Some(proxy.settings().await.map_err(failure)?)
    } else {
        None
    };
    let index = match effect {
        Some(Effect::Current) => -1,
        Some(Effect::Preset(preset)) => i32::from(preset.index()),
        None => i32::from(MusicPreset::to_wire(saved.as_ref().and_then(|s| s.music))),
    };
    let gain = gain
        .or(saved.as_ref().map(|s| s.gain))
        .unwrap_or_default()
        .tenths();
    let smoothness = smoothness
        .or(saved.as_ref().map(|s| s.smoothness))
        .unwrap_or_default()
        .get();
    Ok((index, u32::from(gain), u32::from(smoothness)))
}

/// Connects to the session bus. Fails with [`NotRunning`] when the daemon has no name.
async fn connect() -> anyhow::Result<KreoHub1Proxy<'static>> {
    let connection = Connection::session()
        .await
        .context("Kreo could not connect to the session bus.")?;
    let dbus = zbus::fdo::DBusProxy::new(&connection)
        .await
        .context("Kreo could not talk to the session bus.")?;
    let name = BusName::try_from(BUS_NAME).context("The bus name is not valid.")?;
    let owned = dbus
        .name_has_owner(name)
        .await
        .context("Kreo could not ask the session bus for the daemon.")?;
    if !owned {
        return Err(NotRunning.into());
    }
    KreoHub1Proxy::builder(&connection)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .map_err(|error| failure(error.into()))
}

/// Maps a D-Bus error to the exit code of the spec. The message is the error text.
fn failure(error: KreoHubError) -> anyhow::Error {
    match error {
        KreoHubError::InvalidArgument(text) => InvalidArgument(text).into(),
        KreoHubError::HubUnavailable(text) | KreoHubError::NoDevice(text) => {
            anyhow::Error::msg(text)
        }
        KreoHubError::ZBus(zbus::Error::MethodError(name, _, _))
            if NOT_ON_BUS.contains(&name.as_str()) =>
        {
            NotRunning.into()
        }
        KreoHubError::ZBus(zbus::Error::MethodError(_, Some(text), _)) => anyhow::Error::msg(text),
        KreoHubError::ZBus(error) => anyhow::Error::new(error),
    }
}
