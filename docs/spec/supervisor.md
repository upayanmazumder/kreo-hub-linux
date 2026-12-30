# Supervisor and controller

This spec ports the Sonder bash supervisor exactly. The `Controller` in `kreo-hub-core` holds the logic. `kreo-hubd` runs it.

## Traits

- `Hub`: one method per helper command in [helper.md](helper.md). `HelperHub` in `kreo-hub-wine` implements it.
- `Capture`: `present() -> bool` and `default_sink() -> Option<String>`. `PactlCapture` in `kreo-hub-wine` implements it.
- `Clock`: `now() -> Instant` and `sleep(Duration)`. The fake clock advances on `sleep` and never blocks.

## Observation

```rust
Observation { music: i8, lighting: i8, capture: bool, sink: Option<String>, sink_changed_at: Instant }
```

- `music` and `lighting` come from helper `read`. -1 means the Hub shows no selection.
- `capture` comes from `Capture::present`.
- `sink_changed_at` updates when the default sink differs from the previous non-empty sink. Else it keeps the previous value.

Capture is present when `pactl -f json list source-outputs` has an entry with `application.name == "OemDrv.exe"` and `stream.capture.sink == "true"`. Use a 2 s timeout for each `pactl` call.

## Follow rules

```rust
fn follow(prev: Option<&Observation>, cur: &Observation, s: &Settings, now: Instant) -> Option<Settings>
```

`follow` is a pure function. It returns None when `prev` is None. Apply the rules in this order:

1. If `cur.capture && mode != Music`, set mode = Music.
2. Else, if `!cur.capture && prev.capture && mode == Music && now - cur.sink_changed_at > 15 s`, set mode = Hub. The sink did not change, so the user turned off music lighting in the Hub.
3. If `cur.music >= 0 && prev.music >= 0 && cur.music != prev.music && cur.music != s.music`, set music = cur.music. If `cur.capture`, also set mode = Music.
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
  1. If music is Some, run `preset audio <i>`.
  2. Run `tune <gain> <smoothness>`.
  3. If capture is absent, run `toggle-audio` up to 2 times. After each, wait for capture on, 10 times at 200 ms.
  4. If capture is still absent, fail with `Kreo KB Hub did not start playback capture.`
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
   - Not connected: set `State=waiting-for-device`. Run helper `wait-device` in its own thread. The thread posts `DeviceConnected` on the command channel, so commands that arrive meanwhile still run. Exit 1 from `wait-device` breaks the loop. On `DeviceConnected`: apply the saved mode, take a baseline, set connected = true and misses = 0, and set `State=ready`.
   - Connected: tick every 3 s. Observe and follow.
     - If mode == Music and capture is absent: if `status` prints `disconnected`, set connected = false. Else increment misses. At 3 misses, log `Kreo KB Hub lost playback capture. Restarting the Hub.` and exit 1. systemd then restarts the service.
     - Any other case resets misses to 0.
6. On SIGTERM or SIGINT, kill the Hub child and exit 0. When the Hub exits by itself, exit 0 if its status is 0, else exit 1.

## Commands

- `SetLighting(i)`: lighting = i, apply Lighting, save mode Lighting, baseline.
- `SetMusic(i, gain, smoothness)`: music = i, where -1 sets None so the apply keeps the current Hub effect. Set gain and smoothness, apply Music, save mode Music, baseline.
- `OpenEditor(section)`: helper `open <section>`, save mode Hub, baseline.
- `ShowHub`: helper `show`.

A failed apply saves nothing and returns the error.

## Tests

- `follow` rule tables with `rstest`. One row per rule and one row per non-match.
- `Controller` tests use `FakeHub`, `FakeCapture` and `FakeClock`. Waits advance the fake clock and never sleep.
- One test each for: every follow rule, the Lighting apply path, the Music apply path, the 3-miss restart and the disconnect path.
