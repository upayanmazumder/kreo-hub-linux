# Setup

`kreo-hub setup [--installer PATH] [--skip-verify]` installs Kreo KB Hub into a private Wine prefix. `kreo-hub-wine` holds the steps.

## Installer

- URL: `https://cdn.shopify.com/s/files/1/0619/4325/1121/files/Kreo_KB_Software.exe?v=1787315351`
- SHA-256: `71e5ba913057a06d302d9156a04a1cf1bfb9e887255a10a1d96ab81bf3b7ef23`
- Version: Kreo KB Hub 2.0.0, Inno Setup installer.

Never redistribute the installer, its icons or any Hub file.

## Steps

1. The prefix is `$XDG_DATA_HOME/kreo-hub-linux/prefix`. The fallback for `$XDG_DATA_HOME` is `~/.local/share`. If `drive_c/Program Files (x86)/Kreo KB Hub/OemDrv.exe` exists there, print `Kreo KB Hub is already installed.` and exit 0.
2. Require `wine` on PATH. Else exit 1 with `Wine is not installed. Install the wine package of your distribution.`
3. Get the installer:
   - With `--installer PATH`, use that file.
   - Else download it with `curl -fL --retry 3` to `$XDG_CACHE_HOME/kreo-hub-linux/Kreo_KB_Software.exe`. The fallback for `$XDG_CACHE_HOME` is `~/.cache`.
   - Check the SHA-256 with the `sha2` crate.
   - On a mismatch without `--skip-verify`, exit 1 with `Installer checksum mismatch. Download Kreo_KB_Software.exe from https://kreo-tech.com/pages/downloads-1 and run: kreo-hub setup --installer <file>. Other Hub versions are untested.`
   - With `--skip-verify`, print a warning and continue.
4. Run `wineboot -i` with `WINEPREFIX=<prefix>` and `WINEDLLOVERRIDES="mscoree,mshtml=;winemenubuilder.exe=d"`. The `winemenubuilder` override prevents stray Wine menu entries.
5. Run `wine <installer> /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /NOICONS` with the same env.
   - If `OemDrv.exe` is missing afterwards, print `Accept the default folder in the installer.` and run the installer again without the silent flags.
6. Check that `OemDrv.exe` exists. Else exit 1. Print `Run: systemctl --user enable --now kreo-hub.service`.

## Tests

- `KREO_HUB_WINE` overrides the `wine` binary in tests only. `wineboot` resolves next to it.
- Test the checksum mismatch with a small file and `--installer`.
- Test the already-installed path with an empty `OemDrv.exe` in a temp prefix.
