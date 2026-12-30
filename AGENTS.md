# AGENTS.md

kreo-hub-linux runs Kreo KB Hub 2.0.0 on Linux under Wine. It keeps the Hub window hidden and adds a tray, a D-Bus daemon, a CLI and a settings app.
A supervisor keeps music lighting working when the playback output changes or the keyboard sleeps. The supported keyboard is the Kreo Swarm 75.

Read [ARCHITECTURE.md](ARCHITECTURE.md) for the design. Follow [docs/spec/](docs/spec/) exactly.

## Repository map

- `crates/kreo-hub-core`: presets, settings, state file, observations, follow rules, `Hub`/`Capture`/`Clock` traits, the `Controller` state machine.
- `crates/kreo-hub-wine`: XDG paths, installer download and check, setup, Hub launch, `HelperHub`, `PactlCapture`.
- `crates/kreo-hub-ipc`: D-Bus interface types, proxy and error names for `dev.upayan.KreoHub1`.
- `crates/kreo-hubd`: daemon with the controller thread, D-Bus server, sd_notify and tray.
- `crates/kreo-hub`: CLI.
- `crates/kreo-hub-settings`: GTK4 and libadwaita settings app.
- `helper/kreo-hub-helper.c`: Win32 helper that drives the Hub controls. It builds as a PE `.exe` with mingw-w64.
- `xtask/`: man pages and completions.
- `dist/`, `contrib/`, `packaging/`, `tests/`: install files, snippets, packages, test fixtures.

## Commands

- `make help` lists all targets.
- `make check` runs the CI checks: format, clippy and tests.
- `make helper` builds `target/helper/kreo-hub-helper.exe`. It needs `x86_64-w64-mingw32-gcc`.
- Local checks use debug builds with `--workspace`. A `-p` subset or `--release` changes feature unification or the profile and rebuilds the dependencies.
- Do not set `RUSTFLAGS` for local checks. A different `RUSTFLAGS` value rebuilds everything.
- Set `RUSTC_WRAPPER=sccache` to share compiled dependencies between checkouts and makepkg runs.
- `make install DESTDIR=...` installs the files in `docs/spec/install-layout.md`.

## Rules

- One issue, one PR. Branch `<type>/<issue>-<slug>` from `origin/main`.
- Never push to `main`. Never force-push. Never change repository settings.
- The PR body starts with `Closes #N`.
- Commits and PR titles use Conventional Commits with a past-tense subject of 72 characters or less.
- Run `make check`. Report only the commands you ran.
- Change a spec only in the PR that needs it. Say so in the summary.
- Do not use `unwrap()` or `expect()` outside tests and `main` startup.
- Library crates use `thiserror`. Binaries use `anyhow`.
- Items are `pub(crate)` by default.
- Review functions above 50 lines and handwritten files above 400 lines.
- Do not write TODO comments.
- Write docs and UI text in short active sentences. Do not use semicolons.
- Add a dependency license to `deny.toml` only if it is OSI-approved permissive or MPL-2.0. Never add GPL, LGPL or AGPL.
- Never commit Kreo binaries, icons, installers or Hub files. `kreo-hub setup` downloads the official installer.
- Never add a native HID protocol. All keyboard control goes through the Hub.
- The helper must keep the commands, output and exit codes in `docs/spec/helper.md`.

## Testing

- Put unit tests next to the code. Put integration tests in `crates/<c>/tests/`.
- Use `rstest` for tables and `proptest` for parsers and the settings formats.
- Do not use `sleep` in tests. Use the fake clock, `tokio::time::pause` or channels.
- Run D-Bus tests under `dbus-run-session`.
- See `docs/spec/testing.md` for the fakes, the CI Wine smoke test and the hardware checks.
