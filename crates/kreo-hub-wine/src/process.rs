//! Runs a child process with an optional timeout and collects its output.

use std::io::{self, Read};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(10);

/// The time to wait for the output pipes after the child exits. A grandchild can hold them open.
const PIPE_GRACE: Duration = Duration::from_millis(500);

/// A child that exited.
#[derive(Debug)]
pub(crate) struct Finished {
    pub(crate) status: ExitStatus,
    pub(crate) stdout: String,
    pub(crate) stderr: String,
}

/// A child that did not run to the end.
#[derive(Debug, thiserror::Error)]
pub(crate) enum RunError {
    #[error("{0}")]
    Spawn(#[source] io::Error),
    #[error("the child did not exit in time")]
    Timeout,
}

enum Stream {
    Out,
    Err,
}

/// Runs `command` with no stdin and piped output. On a timeout it kills the child.
pub(crate) fn run(command: &mut Command, timeout: Option<Duration>) -> Result<Finished, RunError> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(RunError::Spawn)?;

    let (sender, receiver) = mpsc::channel();
    if let Some(out) = child.stdout.take() {
        read_in_thread(out, Stream::Out, sender.clone());
    }
    if let Some(err) = child.stderr.take() {
        read_in_thread(err, Stream::Err, sender);
    }

    let status = match timeout {
        None => child.wait().map_err(RunError::Spawn)?,
        Some(timeout) => wait_until(&mut child, Instant::now() + timeout)?,
    };

    let mut finished = Finished {
        status,
        stdout: String::new(),
        stderr: String::new(),
    };
    let deadline = Instant::now() + PIPE_GRACE;
    for _ in 0..2 {
        let left = deadline.saturating_duration_since(Instant::now());
        match receiver.recv_timeout(left) {
            Ok((Stream::Out, text)) => finished.stdout = text,
            Ok((Stream::Err, text)) => finished.stderr = text,
            Err(_) => break,
        }
    }
    Ok(finished)
}

fn wait_until(child: &mut Child, deadline: Instant) -> Result<ExitStatus, RunError> {
    loop {
        if let Some(status) = child.try_wait().map_err(RunError::Spawn)? {
            return Ok(status);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            // The child can exit between the check and the kill. Both errors mean it is gone.
            let _ = child.kill();
            let _ = child.wait();
            return Err(RunError::Timeout);
        }
        thread::sleep(left.min(POLL));
    }
}

fn read_in_thread(
    mut pipe: impl Read + Send + 'static,
    stream: Stream,
    sender: mpsc::Sender<(Stream, String)>,
) {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        // A read error keeps the bytes read so far.
        let _ = pipe.read_to_end(&mut bytes);
        let _ = sender.send((stream, String::from_utf8_lossy(&bytes).into_owned()));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.arg("-c").arg(script);
        command
    }

    #[test]
    fn collects_output_and_status() {
        let finished = run(&mut sh("echo out; echo err >&2; exit 4"), None).unwrap();
        assert_eq!(finished.status.code(), Some(4));
        assert_eq!(finished.stdout, "out\n");
        assert_eq!(finished.stderr, "err\n");
    }

    #[test]
    fn kills_on_timeout() {
        let result = run(
            &mut sh("exec tail -f /dev/null"),
            Some(Duration::from_millis(50)),
        );
        assert!(matches!(result, Err(RunError::Timeout)));
    }

    #[test]
    fn spawn_failure() {
        let result = run(&mut Command::new("/nonexistent/kreo-hub-test"), None);
        assert!(matches!(result, Err(RunError::Spawn(_))));
    }
}
