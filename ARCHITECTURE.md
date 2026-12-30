# Architecture

## Crates

See the repository map in [AGENTS.md](AGENTS.md) for the one-line role of each crate.

## Dependency rule

- `kreo-hub-core` is a dependency of every crate.
- `kreo-hub-ipc` depends on `kreo-hub-core`. `kreo-hub`, `kreo-hub-settings` and `kreo-hubd` depend on `kreo-hub-ipc`.
- `kreo-hub-wine` depends on `kreo-hub-core`. `kreo-hubd` depends on `kreo-hub-wine`. `kreo-hub` depends on it for `setup` and `doctor` only.
- No other edges exist.

`kreo-hub-core` does no I/O except the read and write of the state file. It uses `thiserror`.

## Identifiers

- App ID: `dev.upayan.KreoHub`.
- D-Bus name and interface: `dev.upayan.KreoHub1`. Object path: `/dev/upayan/KreoHub1`.
- systemd user unit: `kreo-hub.service`.

## Runtime of `kreo-hubd`

```mermaid
flowchart LR
    D[zbus server on tokio] -->|Command + oneshot reply| C[Controller thread]
    T[ksni tray] -->|Command + oneshot reply| C
    W[wait-device thread] -->|DeviceConnected| C
    C -->|wine kreo-hub-helper.exe| H[Kreo KB Hub under Wine]
    C -->|pactl| P[PipeWire]
    C -->|State, SettingsChanged| D
```

- One controller thread owns the Hub. Only this thread runs the helper.
- D-Bus methods and tray actions send `Command` values over `std::sync::mpsc::sync_channel(16)`. Each command carries a `tokio::sync::oneshot` reply.
- The supervisor tick uses `recv_timeout(3 s)` on the same channel. This serializes every Hub action without a file lock.
- Helper child processes inherit no extra file descriptors. This is the Rust `Command` default.
- A separate thread runs the blocking helper `wait-device` call and posts `DeviceConnected`. Commands still run while the daemon waits for the keyboard.

## The Hub

kreo-hub-linux never ships Kreo software. `kreo-hub setup` downloads the official Inno Setup installer, checks its SHA-256 and installs it into a private Wine prefix.
The Hub draws its own controls. The helper finds them by class and position in the 1200x720 skin of Hub 2.0.0 and drives them with window messages.

## Contracts

- Helper: [docs/spec/helper.md](docs/spec/helper.md)
- Settings model and state file: [docs/spec/settings.md](docs/spec/settings.md)
- Supervisor and controller: [docs/spec/supervisor.md](docs/spec/supervisor.md)
- D-Bus: [docs/spec/dbus.md](docs/spec/dbus.md)
- CLI: [docs/spec/cli.md](docs/spec/cli.md)
- Setup: [docs/spec/setup.md](docs/spec/setup.md)
- Install layout: [docs/spec/install-layout.md](docs/spec/install-layout.md)
- Tray, settings app and contrib: [docs/spec/ui.md](docs/spec/ui.md)
- Testing: [docs/spec/testing.md](docs/spec/testing.md)
