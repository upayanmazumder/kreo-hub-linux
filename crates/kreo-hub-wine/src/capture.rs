//! `PactlCapture` reads the Hub playback capture, the Hub client and the default sink with
//! `pactl`. It also moves the Hub capture to another sink.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use kreo_hub_core::{Capture, CaptureError};
use serde::Deserialize;

use crate::process;

/// The timeout for each `pactl` call.
const PACTL_TIMEOUT: Duration = Duration::from_secs(2);

const HUB_APPLICATION: &str = "OemDrv.exe";

/// The `pactl` JSON is not a list of source outputs or clients.
#[derive(Debug, thiserror::Error)]
#[error("The pactl {list} list is not valid JSON: {source}")]
pub struct PactlError {
    list: &'static str,
    source: serde_json::Error,
}

/// One entry of a `pactl -f json list` output. Source outputs and clients both carry
/// `properties`.
#[derive(Deserialize)]
struct Entry {
    #[serde(default)]
    index: Option<u32>,
    #[serde(default)]
    properties: HashMap<String, serde_json::Value>,
}

impl Entry {
    fn property(&self, key: &str) -> Option<&str> {
        self.properties.get(key).and_then(serde_json::Value::as_str)
    }

    fn is_hub(&self) -> bool {
        self.property("application.name") == Some(HUB_APPLICATION)
    }

    fn is_hub_capture(&self) -> bool {
        self.is_hub() && self.property("stream.capture.sink") == Some("true")
    }
}

fn entries(json: &str, list: &'static str) -> Result<Vec<Entry>, PactlError> {
    serde_json::from_str(json).map_err(|source| PactlError { list, source })
}

/// Reports whether `pactl -f json list source-outputs` output holds the Hub capture.
///
/// The Hub capture has `application.name` `OemDrv.exe` and `stream.capture.sink` `true`.
pub fn capture_present(json: &str) -> Result<bool, PactlError> {
    Ok(entries(json, "source output")?
        .iter()
        .any(Entry::is_hub_capture))
}

/// The indexes of the Hub capture streams in `pactl -f json list source-outputs` output.
///
/// An entry without an index is skipped.
fn capture_indexes(json: &str) -> Result<Vec<u32>, PactlError> {
    Ok(entries(json, "source output")?
        .iter()
        .filter(|entry| entry.is_hub_capture())
        .filter_map(|entry| entry.index)
        .collect())
}

/// Reports whether `pactl -f json list clients` output holds the Hub client.
///
/// The Hub client has `application.name` `OemDrv.exe`.
pub fn client_present(json: &str) -> Result<bool, PactlError> {
    Ok(entries(json, "client")?.iter().any(Entry::is_hub))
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

    /// Runs `pactl move-source-output <index> <monitor>`.
    fn move_one(&self, index: u32, monitor: &str) -> Result<(), CaptureError> {
        let fail = |reason: String| {
            CaptureError(format!(
                "pactl did not move Kreo KB Hub capture {index} to {monitor}: {reason}"
            ))
        };
        let mut command = Command::new(&self.pactl);
        command.args(["move-source-output", &index.to_string(), monitor]);
        let finished = process::run(&mut command, Some(self.timeout))
            .map_err(|error| fail(error.to_string()))?;
        if finished.status.success() {
            return Ok(());
        }
        let stderr = finished.stderr.trim();
        Err(fail(if stderr.is_empty() {
            finished.status.to_string()
        } else {
            stderr.to_owned()
        }))
    }
}

impl Capture for PactlCapture {
    fn present(&mut self) -> bool {
        self.output(&["-f", "json", "list", "source-outputs"])
            .is_some_and(|json| capture_present(&json).unwrap_or(false))
    }

    fn client(&mut self) -> bool {
        self.output(&["-f", "json", "list", "clients"])
            .is_some_and(|json| client_present(&json).unwrap_or(false))
    }

    fn default_sink(&mut self) -> Option<String> {
        let stdout = self.output(&["get-default-sink"])?;
        let sink = stdout.trim();
        (!sink.is_empty()).then(|| sink.to_owned())
    }

    /// Moves every Hub capture stream to `<sink>.monitor`. It tries every stream and returns
    /// the first error.
    fn move_to(&mut self, sink: &str) -> Result<(), CaptureError> {
        let json = self
            .output(&["-f", "json", "list", "source-outputs"])
            .ok_or_else(|| CaptureError("pactl did not list the source outputs.".to_owned()))?;
        let indexes = capture_indexes(&json).map_err(|error| CaptureError(error.to_string()))?;
        let monitor = format!("{sink}.monitor");
        let mut first_error = None;
        for index in indexes {
            if let Err(error) = self.move_one(index, &monitor) {
                first_error.get_or_insert(error);
            }
        }
        first_error.map_or(Ok(()), Err)
    }
}
