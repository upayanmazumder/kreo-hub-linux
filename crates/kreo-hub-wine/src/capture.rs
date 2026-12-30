//! `PactlCapture` reads the Hub playback capture and the default sink with `pactl`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use kreo_hub_core::Capture;
use serde::Deserialize;

use crate::process;

/// The timeout for each `pactl` call.
const PACTL_TIMEOUT: Duration = Duration::from_secs(2);

const HUB_APPLICATION: &str = "OemDrv.exe";

/// The `pactl` JSON is not a list of source outputs.
#[derive(Debug, thiserror::Error)]
#[error("The pactl source output list is not valid JSON: {0}")]
pub struct PactlError(#[from] serde_json::Error);

#[derive(Deserialize)]
struct SourceOutput {
    #[serde(default)]
    properties: HashMap<String, serde_json::Value>,
}

impl SourceOutput {
    fn property(&self, key: &str) -> Option<&str> {
        self.properties.get(key).and_then(serde_json::Value::as_str)
    }

    fn is_hub_capture(&self) -> bool {
        self.property("application.name") == Some(HUB_APPLICATION)
            && self.property("stream.capture.sink") == Some("true")
    }
}

/// Reports whether `pactl -f json list source-outputs` output holds the Hub capture.
///
/// The Hub capture has `application.name` `OemDrv.exe` and `stream.capture.sink` `true`.
pub fn capture_present(json: &str) -> Result<bool, PactlError> {
    let outputs: Vec<SourceOutput> = serde_json::from_str(json)?;
    Ok(outputs.iter().any(SourceOutput::is_hub_capture))
}

/// Implements [`Capture`] with `pactl`.
#[derive(Debug, Clone)]
pub struct PactlCapture {
    pactl: PathBuf,
    timeout: Duration,
}

impl Default for PactlCapture {
    fn default() -> Self {
        Self::new("pactl")
    }
}

impl PactlCapture {
    /// Uses the `pactl` binary at `pactl` with a 2 s timeout per call.
    pub fn new(pactl: impl Into<PathBuf>) -> Self {
        Self {
            pactl: pactl.into(),
            timeout: PACTL_TIMEOUT,
        }
    }

    /// The `pactl` binary.
    pub fn pactl(&self) -> &Path {
        &self.pactl
    }

    fn output(&self, args: &[&str]) -> Option<String> {
        let mut command = Command::new(&self.pactl);
        command.args(args);
        let finished = process::run(&mut command, Some(self.timeout)).ok()?;
        finished.status.success().then_some(finished.stdout)
    }
}

impl Capture for PactlCapture {
    fn present(&mut self) -> bool {
        self.output(&["-f", "json", "list", "source-outputs"])
            .is_some_and(|json| capture_present(&json).unwrap_or(false))
    }

    fn default_sink(&mut self) -> Option<String> {
        let stdout = self.output(&["get-default-sink"])?;
        let sink = stdout.trim();
        (!sink.is_empty()).then(|| sink.to_owned())
    }
}
