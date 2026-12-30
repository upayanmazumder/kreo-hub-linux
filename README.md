# kreo-hub-linux

Run Kreo KB Hub on Linux. kreo-hub-linux installs the official Hub under Wine, keeps its window hidden, and adds a tray, a CLI and a settings app.
A background service keeps music lighting working when the playback output changes or the keyboard sleeps.

## What it does

- `kreo-hub setup` downloads the official Kreo KB Hub 2.0.0 installer, checks its SHA-256 and installs it into a private Wine prefix.
- `kreo-hubd` runs as a systemd user service. It starts the Hub, hides its window and drives it through a small Win32 helper.
- The tray, the `kreo-hub` command and the `kreo-hub-settings` app all talk to the service over D-Bus.
- The service restores your lighting or music mode after the keyboard wakes, after the playback output changes and after the Hub restarts.

All keyboard control goes through the Hub. kreo-hub-linux never talks to the keyboard directly.

## Supported devices

| Keyboard | Status |
| --- | --- |
| Kreo Swarm 75, 2.4 GHz receiver or USB cable | Supported and tested |
| Kreo Hive 75 | Untested |
| Kreo Hive 98 | Untested |

Tell us how your keyboard works in a [device report](#device-reports).

## How the Hub behaves

The hardware tests found these limits. They come from the Hub itself.

- The keyboard stores one music effect. Music lighting always plays that stored effect. To change it, run `kreo-hub open audio` and click an effect with the mouse in the Hub. Only a real mouse click makes the Hub store the effect.
- A lighting preset applies through the save button of the Hub. `kreo-hub lighting` takes about 3 s to finish.
- The X button of the Hub window quits the Hub. The service starts the Hub again and hides it.

## Install

The packages are for x86_64. Download them from the [releases page](https://github.com/upayanmazumder/kreo-hub-linux/releases).

### Arch Linux

Install `kreo-hub-linux` from the AUR. `kreo-hub-linux-git` builds the `main` branch.

```sh
paru -S kreo-hub-linux
```

### Debian and Ubuntu

The Hub is a 32-bit Windows program. Debian and Ubuntu ship 32-bit Wine as a separate package, so add it with the deb.

```sh
sudo dpkg --add-architecture i386
sudo apt update
sudo apt install ./kreo-hub-linux_<version>_amd64.deb wine32:i386
```

### Fedora

```sh
sudo dnf install ./kreo-hub-linux-<version>-1.x86_64.rpm
```

### NixOS

The repository is a flake. Add it to your inputs:

```nix
inputs.kreo-hub-linux.url = "github:upayanmazumder/kreo-hub-linux";
```

The module below reads `inputs`. NixOS does not pass `inputs` to modules by default, so pass it through `specialArgs`:

```nix
outputs = inputs@{ nixpkgs, ... }: {
  nixosConfigurations.my-host = nixpkgs.lib.nixosSystem {
    system = "x86_64-linux";
    specialArgs = { inherit inputs; };
    modules = [ ./configuration.nix ];
  };
};
```

Then add the package in a NixOS module. `services.udev.packages` installs the device access rule. `systemd.packages` installs the user service. `services.pipewire.configPackages` installs the PipeWire rule.

```nix
{ inputs, pkgs, ... }:
let
  kreo-hub-linux = inputs.kreo-hub-linux.packages.${pkgs.stdenv.hostPlatform.system}.default;
in
{
  environment.systemPackages = [ kreo-hub-linux ];
  services.udev.packages = [ kreo-hub-linux ];
  systemd.packages = [ kreo-hub-linux ];
  services.pipewire.configPackages = [ kreo-hub-linux ];
}
```

The package puts Wine, `pactl` and `curl` on the PATH of its programs.

### From source

You need Rust 1.97 or later, `make`, `x86_64-w64-mingw32-gcc`, the GTK 4 and libadwaita development files, Wine, `pactl` and `curl`.

```sh
make build-release dist-assets helper
sudo make install-files PREFIX=/usr
```

[docs/spec/install-layout.md](docs/spec/install-layout.md) lists the installed files.

## First run

1. Unplug the receiver or the cable and plug it in again. The new udev rule then gives you access to the keyboard.
2. Install the Hub into the private Wine prefix:

   ```sh
   kreo-hub setup
   ```

3. Enable and start the service:

   ```sh
   systemctl --user enable --now kreo-hub.service
   ```

4. Check the setup:

   ```sh
   kreo-hub doctor
   ```

The service starts with your graphical session. If your compositor does not start `graphical-session.target`, run `systemctl --user start kreo-hub.service` from its autostart.
The Hyprland and Quickshell snippets in [contrib/](contrib) cover this. The packages install them to `/usr/share/kreo-hub-linux/contrib/`.

## CLI

| Command | What it does |
| --- | --- |
| `kreo-hub setup [--installer PATH] [--skip-verify]` | Installs the Hub. |
| `kreo-hub doctor` | Checks Wine, the Hub, the device access, PipeWire and the service. |
| `kreo-hub status` | Prints the state of the service. |
| `kreo-hub get [--json]` | Prints the saved settings. This works without the service. |
| `kreo-hub presets` | Lists the lighting presets with their index and slug. |
| `kreo-hub lighting <SLUG\|INDEX>` | Applies a lighting preset, for example `kreo-hub lighting breathing`. |
| `kreo-hub music [--gain 0.5-2.0] [--smoothness 1-12]` | Turns on music lighting with the stored music effect. |
| `kreo-hub open <device\|keys\|lighting\|audio\|macros>` | Shows the Hub on one of its editor pages. |
| `kreo-hub show` | Shows the Hub window. |
| `kreo-hub completions <bash\|zsh\|fish>` | Prints a completion script. |

The packages install the man pages and the completions. Run `man kreo-hub` for details.

## Tray and settings app

`kreo-hubd` shows a tray icon. Use it to show the Hub, pick a lighting preset, start music lighting and open a Hub editor.
If you run `xembedsniproxy`, you also see the XEmbed tray icon of the Hub.

The settings app is "Kreo KB Hub Settings" in your app menu. You can also run `kreo-hub-settings`.

## Troubleshooting

Run `kreo-hub doctor` first. Each `fail` line names the part that is missing.

Read the service log:

```sh
journalctl --user -u kreo-hub
```

- `kreo-hub.service is not running`: start it with `systemctl --user start kreo-hub.service`.
- `Kreo KB Hub is not installed`: run `kreo-hub setup`.
- The checksum does not match: Kreo changed the installer. A new download does not match the pinned checksum either. Download `Kreo_KB_Software.exe` from https://kreo-tech.com/pages/downloads-1 yourself and run `kreo-hub setup --installer <file> --skip-verify`. This skips the checksum check, so use only a file from the Kreo site. Other Hub versions are untested.
- A hidraw node fails the access check: unplug the receiver and plug it in again.
- Music lighting stops when you switch the output: check that `doctor` finds the PipeWire rule. Then restart PipeWire with `systemctl --user restart pipewire-pulse.service`.

## Device reports

Open a [device report](https://github.com/upayanmazumder/kreo-hub-linux/issues/new?template=device-report.yml) for a Hive 75, a Hive 98 or any other Kreo keyboard. Add the output of `kreo-hub doctor`.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems as [SECURITY.md](SECURITY.md) describes.

Kreo is a trademark of Kreo Tech. This project is not affiliated with or endorsed by Kreo Tech. It never ships Kreo software. `kreo-hub setup` downloads the official installer from Kreo.

## License

MIT. See [LICENSE](LICENSE).
