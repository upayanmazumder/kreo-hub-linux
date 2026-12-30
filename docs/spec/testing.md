# Testing

## Unit and property tests

- `kreo-hub-core`: `rstest` tables for the follow rules. `proptest` round-trips for the settings TOML and JSON forms and for preset slug parsing.
- `kreo-hub-wine`: recorded `pactl -f json list source-outputs` fixtures in `crates/kreo-hub-wine/tests/fixtures/`. Parse the helper output and exit codes into `core` errors.

## Fakes

- `FakeHub` records helper calls and returns scripted results.
- `FakeCapture` returns scripted capture and sink values.
- `FakeClock` advances on `sleep` and never blocks.
- A fake helper script replaces Wine through `KREO_HUB_HELPER` and `KREO_HUB_WINE`. These variables are for tests and development only.

Do not use `sleep` in tests. Waits advance the fake clock.

## D-Bus

Run D-Bus tests under `dbus-run-session --config-file tests/dbus-session.conf`. The CLI tests start a test daemon on that private bus with a fake helper.

## CI Wine smoke test

The `helper` job installs `gcc-mingw-w64-x86-64` and `wine64`. It runs `make helper`, then:

- `wine target/helper/kreo-hub-helper.exe` exits 2.
- `wine target/helper/kreo-hub-helper.exe status` exits 1 and prints `Kreo KB Hub is not running.`

## Hardware checks

These run on a machine with a Swarm 75. Each must pass before Wave D.

1. `kreo-hub doctor` prints no `fail`.
2. The daemon starts. The Hub window stays hidden. The tray icon shows. `kreo-hub status` prints `ready`.
3. `kreo-hub lighting breathing` makes the keyboard breathe. `kreo-hub get --json` shows `"mode":"lighting","lighting":1`.
4. `kreo-hub music --effect audio-dance --gain 1.9 --smoothness 8` makes the keys react to music. `pactl -f json list source-outputs` lists `OemDrv.exe`.
5. After `pactl set-default-sink <other sink>`, the music effect keeps working.
6. A different music effect picked in the Hub window (`kreo-hub show`) appears in `get --json` within 6 s.
7. Music turned off in the Hub makes `mode` become `native` within 21 s. Capture stays off.
8. After the keyboard turns off and on, or sleeps and wakes, the saved mode returns without a command.
9. After `pkill -f OemDrv.exe`, the service restarts within 10 s and the mode returns.
10. `kreo-hub open macros` shows the Hub on the macro page. `mode` becomes `native`.
