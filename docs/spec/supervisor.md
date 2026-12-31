# Supervisor and controller

This spec ports the Sonder bash supervisor exactly. The `Controller` in `kreo-hub-core` holds the logic. `kreo-hubd` runs it.

## Traits

- `Hub`: one method per helper command in [helper.md](helper.md). `HelperHub` in `kreo-hub-wine` implements it.
- `Capture`: `present() -> bool`, `client() -> bool`, `default_sink() -> Option<String>` and `move_to(sink: &str) -> Result<bool>`. `PactlCapture` in `kreo-hub-wine` implements it.
- `Clock`: `now() -> Instant` and `sleep(Duration)`. The fake clock advances on `sleep` and never blocks.

## Observation

```rust
Observation { music: i8, lighting: i8, capture: bool, client: bool, sink: Option<String>, sink_changed_at: Instant }
```

- `music` and `lighting` come from helper `read`. -1 means the Hub shows no selection.
- `capture` comes from `Capture::present`.
- `client` comes from `Capture::client`.
- `sink_changed_at` updates when the default sink differs from the previous non-empty sink. Else it keeps the previous value.

Capture is present when `pactl -f json list source-outputs` has an entry with `application.name == "OemDrv.exe"` and `stream.capture.sink == "true"`.
The client is present when `pactl -f json list clients` has an entry with `application.name == "OemDrv.exe"`.
Use a 2 s timeout for each `pactl` call. A failed call gives false.

`move_to(sink)` runs `pactl move-source-output <index> <sink>.monitor` for each source output with `application.name == "OemDrv.exe"` and `stream.capture.sink == "true"`. It skips a stream whose `source` is already the index of `<sink>.monitor` in `pactl -f json list short sources`. It tries every other stream and returns the first error. A failed list call fails the move. It returns true when it moved a stream.

The client tells the two causes of lost capture apart. Both were measured on Sonder:

- The user turns the music switch off in the Hub. The capture stream ends. The Hub client stays with the same index.
- `pipewire-pulse` restarts, for example after a crash, an update or a session restart. The capture stream and the Hub client both go. The client comes back only when the Hub records again.

The Hub music switch is owner-drawn, so the helper cannot read its state. `pactl info` keeps the same `Cookie` across a restart.

## Follow rules

```rust
fn follow(prev: Option<&Observation>, cur: &Observation, s: &Settings, now: Instant) -> Option<Settings>
```

`follow` is a pure function. It returns None when `prev` is None. Apply the rules in this order:

1. If `cur.capture && mode != Music`, set mode = Music.
2. Else, if `!cur.capture && prev.capture && cur.client && mode == Music && now - cur.sink_changed_at > 15 s`, set mode = Hub. The sink did not change and the Hub client stays, so the user turned off music lighting in the Hub. Without the client, PipeWire lost the capture. The run loop then starts it again.
3. If `cur.music >= 0 && prev.music >= 0 && cur.music != prev.music && cur.music != s.music`, set music = cur.music. If `cur.capture`, also set mode = Music. Only this rule changes `music`.
4. If `cur.lighting >= 0 && prev.lighting >= 0 && cur.lighting != prev.lighting && cur.lighting != s.lighting`, set lighting = cur.lighting. If `!cur.capture`, also set mode = Lighting.

Compare `s.music` and `s.lighting` as -1 when they are None.
Return `Some` only when a value changed. The caller then saves the settings, logs `Kreo settings followed the Hub: <mode>.` and emits `SettingsChanged`.

Gain and smoothness cannot be read from the Hub. They stay as saved.

## Baseline

After every action that the controller makes, it takes a baseline observation. The baseline replaces `prev` and does not follow.
A failed `read` skips the observation and keeps `prev`.

## apply(mode)

- Lighting:
  1. If lighting is Some, run `preset lighting <i>`.
  2. If capture is present, run `toggle-audio`. Then wait for capture off, 10 times at 200 ms.
  3. On a timeout, fail with `Kreo audio lighting did not stop.`
- Music:
  1. Run `tune <gain> <smoothness>`.
  2. If capture is absent, run `toggle-audio` up to 2 times. After each, wait for capture on, 10 times at 200 ms.
  3. If capture is still absent, fail with `Kreo KB Hub did not start playback capture.`

  The Music apply never runs `preset audio`. The keyboard plays the music effect that it stores. The Hub stores a music effect only on a real mouse click in its list. See the known limits in [helper.md](helper.md).
- Hub: no action.

A helper failure stops the apply. Its stderr text is the error message.

## Daemon run loop

1. Preflight, up to 15 times at 1 s:
   - Every present hidraw node under `/sys/bus/hid/devices/{0003:3554:FA09,0003:258A:010C}.*/hidraw/hidraw*` is readable and writable as `/dev/hidrawN`.
   - `$DISPLAY` is set and `/tmp/.X11-unix/X<n>` exists.
   - `pactl get-default-sink` succeeds.
   On a timeout, exit 1 with `Waiting for keyboard access, XWayland, or playback output.`
2. If `OemDrv.exe` is missing from the prefix, print `Kreo KB Hub is not installed. Run: kreo-hub setup` and exit 78. The unit sets `RestartPreventExitStatus=78`.
3. If `Ver` in the Hub `Cfg.ini` is not `0x200`, log `Untested Kreo KB Hub version <v>. Tested: 2.0.0.` and continue.
4. Spawn `wine OemDrv.exe` with the Hub directory as cwd and the env from [helper.md](helper.md). Run helper `tray`.
   - Exit 3 sets connected = false.
   - Else apply the saved mode unless it is Hub. Then take a baseline.
   - Send `READY=1` and set `State=ready` or `State=waiting-for-device`.
5. Loop while the Hub child lives:
   - Not connected: set `State=waiting-for-device`. Run helper `wait-device` in its own thread. The thread posts `DeviceConnected` on the command channel, so commands that arrive meanwhile still run. Exit 1 from `wait-device` means that the Hub closed. Wait up to 10 s for the Hub to exit, then restart it as in step 6. If it does not exit, kill it and exit 1. On `DeviceConnected`: apply the saved mode, take a baseline, set connected = true and misses = 0, and set `State=ready`.
   - A message from a `wait-device` thread of an earlier Hub changes nothing.
   - Connected: tick every 3 s. Observe and follow.
     - If capture is present and the default sink is known, run `move_to(<default sink>)` on every tick. When it moved a stream, log `Kreo KB Hub playback capture moved to <sink>.` On a failure, log the error and continue. The next tick tries again. The same error in a row logs once.
     - If mode == Music and capture is absent: if `status` prints `disconnected`, set connected = false. Else increment misses.
     - At 3 misses, set misses = 0, log `Kreo KB Hub lost playback capture. Starting it again.` and run `apply(Music)` once. Its toggle steps start capture again. The apply takes a baseline.
     - Only when that apply fails, log the error and `Kreo KB Hub lost playback capture. Restarting the Hub.`, then exit 1. systemd then restarts the service.
     - Any other case resets misses to 0.
6. When the Hub child exits and the daemon did not ask for it, log `Kreo KB Hub closed. Restarting it.` and wait 1 s. Spawn the Hub again in the same process. Then run step 4 again: run helper `tray`, apply the saved mode unless it is Hub, and take a baseline. Do not send `READY=1` again. If the spawn fails, exit 1.
   - The Hub quits when the user closes its window and its "Exit" setting is active. The Hub does not keep the tray setting that `tray` selects.
7. On SIGTERM or SIGINT, kill the Hub child and exit 0. No Hub starts after the signal. A failed capture recovery in step 5 still exits 1.

## Default sink changes

The Hub asks Wine to pin its capture stream to one sink. `pw-dump` shows `target.object` set to that sink on the `OemDrv.exe` stream, so WirePlumber never moves the stream to a new default sink.
The PipeWire rule in [install-layout.md](install-layout.md) removes the don't-move flag, so a move is allowed. The daemon performs the move in its tick. Both steps were measured on Sonder.
Each tick checks the source of the stream, not only the name of the default sink. On Sonder, a stream captured the speakers again after a logged move to Bluetooth earbuds. The default sink did not change, so a check of its name alone missed it.

## Commands

- `SetLighting(i)`: lighting = i, apply Lighting, save mode Lighting, baseline.
- `SetMusic(gain, smoothness)`: set gain and smoothness, apply Music, save mode Music, baseline. `music` stays as the follow rules read it.
- `OpenEditor(section)`: helper `open <section>`, save mode Hub, baseline.
- `ShowHub`: helper `show`.

A failed apply saves nothing and returns the error.

## Tests

- `follow` rule tables with `rstest`. One row per rule and one row per non-match.
- `Controller` tests use `FakeHub`, `FakeCapture` and `FakeClock`. Waits advance the fake clock and never sleep.
- One test each for: every follow rule, the Lighting apply path, the Music apply path, the capture recovery after a PipeWire restart, the 3-miss restart after a failed recovery, the disconnect path and the Hub restart after a close.
- Rule 2 rows with and without the Hub client.
- One test for the capture move after a default sink change, and one each for a stream that returns to the old sink, a sink change that a baseline sees first, no capture, a missing sink and a failed move.
- `PactlCapture` tests with a fake `pactl` script check the `move-source-output` arguments and that a stream on the correct source does not move.
- `pactl` client JSON fixtures in `crates/kreo-hub-wine/tests/fixtures/`.
- The Music apply test checks that no `preset audio` runs.
