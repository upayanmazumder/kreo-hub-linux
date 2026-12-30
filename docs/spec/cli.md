# CLI

The binary is `kreo-hub`. It uses clap 4.6 and clap_complete.

## Commands

| Command | Behavior |
| --- | --- |
| `setup [--installer PATH] [--skip-verify]` | Installs the Hub. See [setup.md](setup.md). |
| `doctor` | Prints one check per line. Exits 1 if any check fails. |
| `get [--json]` | Reads the state file directly. Works without the daemon. |
| `lighting <SLUG\|INDEX>` | Calls `SetLighting`. |
| `music [--gain 0.5-2.0] [--smoothness 1-12]` | Calls `SetMusic`. Omitted values keep the saved values. The keyboard plays its stored music effect. Run `open audio` to change it in the Hub. |
| `open <device\|keys\|lighting\|audio\|macros>` | Calls `OpenEditor`. |
| `show` | Calls `ShowHub`. |
| `status` | Prints the `State` property. |
| `presets` | Prints a table with the index, slug and name of each preset. |
| `completions <bash\|zsh\|fish>` | Prints a completion script. |

- `get` without `--json` prints one `key: value` line per field, with preset names and gain as a decimal.
- `get --json` prints the JSON form in [settings.md](settings.md). `audio` is the stored music effect, or -1.
- `--gain` takes a decimal with one digit. The CLI sends it as tenths.

## doctor

Each line starts with `ok`, `fail` or `warn`, then the check name and a detail.

| Check | Result |
| --- | --- |
| `wine` on PATH | fail if absent. warn if older than 9.0. Tested: 11.23. |
| Prefix exists | fail if absent |
| Hub installed (`OemDrv.exe`) | fail if absent |
| Hub version (`Cfg.ini` `Ver`) | warn if not `0x200` |
| Helper present | fail if absent |
| udev rule in `/usr/lib/udev/rules.d` or `/etc/udev/rules.d` | fail if absent |
| hidraw access for connected Swarm 75 nodes | fail if a node is not readable and writable |
| PipeWire rule in `/usr/share/pipewire/pipewire-pulse.conf.d`, `/etc/pipewire/pipewire-pulse.conf.d` or `~/.config/pipewire/pipewire-pulse.conf.d` | fail if absent |
| `pactl get-default-sink` | fail if it fails |
| `systemctl --user is-enabled kreo-hub.service` | warn if not enabled |

## Exit codes

- 0: success.
- 1: failure.
- 2: invalid argument.

When the daemon is not on the bus, print `kreo-hub.service is not running. Run: systemctl --user start kreo-hub.service` and exit 1.
D-Bus errors print their message and exit 1. `InvalidArgument` exits 2.

## Tests

Use `assert_cmd`. Run the D-Bus commands against a test daemon on a private bus with a fake helper.
