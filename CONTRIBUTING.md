# Contributing

Thank you for helping. Read [AGENTS.md](AGENTS.md) and [ARCHITECTURE.md](ARCHITECTURE.md) first. The files in [docs/spec/](docs/spec/) are the contracts. Follow them exactly.

## Set up

You need Rust 1.97 or later, `make`, `dbus`, the GTK 4 and libadwaita development files, and `x86_64-w64-mingw32-gcc` for the helper.
`nix develop` gives you all of them, with Wine and `pactl`.

```sh
make help
make check
make helper
```

- `make check` runs the format check, clippy and the tests. CI runs the same commands.
- `make helper` builds `target/helper/kreo-hub-helper.exe`.
- `make install-check` installs into a temp directory and compares the files with [docs/spec/install-layout.md](docs/spec/install-layout.md).

## Pull requests

- Open or pick an issue first. One issue gets one pull request.
- Name the branch `<type>/<issue>-<slug>`, for example `fix/24-save-timeout`. Branch from `main`.
- Use Conventional Commits with a past-tense subject of 72 characters or less, for example `fix(helper): waited for the lighting save to finish`.
- Start the pull request body with `Closes #N`. Use `Part of #N` for one part of a larger issue.
- Fill in the pull request template. List only the commands you ran and their results.
- Change a spec only in the pull request that needs it. Say so in the summary.

## Code rules

- Do not use `unwrap()` or `expect()` outside tests and `main` startup.
- Library crates use `thiserror`. Binaries use `anyhow`.
- Items are `pub(crate)` by default.
- Do not write TODO comments.
- Write docs and UI text in short active sentences without semicolons.
- Add a dependency license to `deny.toml` only if it is OSI-approved permissive or MPL-2.0. Never add GPL, LGPL or AGPL.

## Tests

- Put unit tests next to the code and integration tests in `crates/<crate>/tests/`.
- Use the fake Hub, capture and clock from [docs/spec/testing.md](docs/spec/testing.md). Do not use `sleep` in tests.
- Run D-Bus tests under `dbus-run-session`. `make test` does this for you.
- Changes to the helper or the supervisor need the hardware checks in [docs/spec/testing.md](docs/spec/testing.md) on a real keyboard. Say in the pull request which checks you ran.

## Kreo software

Never commit Kreo binaries, icons, installers or Hub files. `kreo-hub setup` downloads the official installer.
Never add a native HID protocol. All keyboard control goes through the Hub.

## Device reports

You can help without code. Open a device report for your keyboard with the output of `kreo-hub doctor`.
