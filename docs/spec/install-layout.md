# Install layout

`make install DESTDIR=... PREFIX=/usr` installs these files under `$DESTDIR$PREFIX`:

- `bin/kreo-hub`, `bin/kreo-hubd`, `bin/kreo-hub-settings`
- `lib/kreo-hub-linux/kreo-hub-helper.exe`
- `lib/systemd/user/kreo-hub.service`
- `lib/udev/rules.d/70-kreo-hub-linux.rules`
- `share/pipewire/pipewire-pulse.conf.d/60-kreo-hub-linux.conf`
- `share/applications/dev.upayan.KreoHub.desktop` with `Exec=kreo-hub-settings`
- `share/icons/hicolor/scalable/apps/dev.upayan.KreoHub.svg`. This is our own icon. Never use the vendor icon.
- `share/metainfo/dev.upayan.KreoHub.metainfo.xml`
- `share/kreo-hub-linux/contrib/...`
- `share/man/man1/kreo-hub.1`, `share/man/man8/kreo-hubd.8`, `share/man/man1/kreo-hub-settings.1`
- `share/bash-completion/completions/kreo-hub`, `share/zsh/site-functions/_kreo-hub`, `share/fish/vendor_completions.d/kreo-hub.fish`
- `share/licenses/kreo-hub-linux/LICENSE`

The source files live in `dist/`.

## udev rule

`dist/70-kreo-hub-linux.rules`, complete file:

```
# Kreo Swarm 75: 2.4 GHz receiver and USB cable. Grants the seated user hidraw access.
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="3554", ATTRS{idProduct}=="fa09", TAG+="uaccess"
SUBSYSTEM=="hidraw", ATTRS{idVendor}=="258a", ATTRS{idProduct}=="010c", TAG+="uaccess"
```

## PipeWire rule

`dist/60-kreo-hub-linux.conf`, complete file. It removes the don't-move flag from the Hub capture stream, so the stream can move to another output.

```
# Kreo KB Hub asks Wine to pin its playback capture stream to one output.
# Let WirePlumber move the stream when the default output changes.
pulse.rules = [
    {
        matches = [ { application.name = "OemDrv.exe" application.process.binary = "wine-preloader" } ]
        actions = { quirks = [ remove-capture-dont-move ] }
    }
]
```

`pipewire-pulse` loads this drop-in from `/usr/share/pipewire/pipewire-pulse.conf.d/`. This was measured on Sonder. The Hub still pins the stream to one output, so WirePlumber does not move it. The daemon moves it with `pactl` when the default output changes. See [supervisor.md](supervisor.md).

## systemd user unit

`dist/kreo-hub.service`, complete file:

```ini
[Unit]
Description=Kreo KB Hub on Linux
Documentation=man:kreo-hubd(8) https://github.com/upayanmazumder/kreo-hub-linux
PartOf=graphical-session.target
After=graphical-session.target pipewire-pulse.service
Wants=pipewire-pulse.service
StartLimitIntervalSec=300
StartLimitBurst=5

[Service]
Type=notify
NotifyAccess=main
ExecStart=/usr/bin/kreo-hubd
TimeoutStartSec=90
TimeoutStopSec=15
Nice=10
MemoryHigh=1G
MemoryMax=2G
TasksMax=256
NoNewPrivileges=yes
RestrictRealtime=yes
RestrictSUIDSGID=yes
Restart=on-failure
RestartSec=5s
RestartSteps=4
RestartMaxDelaySec=60s
RestartPreventExitStatus=78

[Install]
WantedBy=graphical-session.target
```

The daemon sets the Wine environment itself. `make install` replaces `/usr/bin` with `$PREFIX/bin`.

## Validation

CI runs `desktop-file-validate` on the desktop entry and `appstreamcli validate --no-net` on the metainfo file.
