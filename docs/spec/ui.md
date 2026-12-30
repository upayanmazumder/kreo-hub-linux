# Tray, settings app and contrib

## Tray

`kreo-hubd` runs its own StatusNotifierItem with ksni 0.4. The Hub window stays hidden.

- Icon name: `dev.upayan.KreoHub`. Tooltip: `Kreo KB Hub: <State>`.
- Menu items:
  - `Show Kreo KB Hub`
  - `Lighting ▸` with 17 radio items, one per lighting preset
  - `Music ▸` with 2 items:
    - `Use music lighting` calls `SetMusic` with the saved gain and smoothness.
    - `Change music effect in the Hub` runs `OpenEditor("audio")`.
  - `Editors ▸` with 5 items: Device, Keys, Lighting, Audio, Macros
  - `Settings…` spawns `kreo-hub-settings`
  - `Quit` exits 0, so `Restart=on-failure` does not restart the service
- Radio items show the saved settings. Tray actions send the same `Command` values as D-Bus.
- Document in the README: users who run `xembedsniproxy` also see the XEmbed icon of the Hub.

## Settings app

`kreo-hub-settings` is one libadwaita window. It uses relm4 0.11 with the `libadwaita` and `gnome_46` features. It talks to the daemon through the D-Bus proxy only.

- Group "Keyboard lighting": a preset combo and an Apply button.
- Group "Music lighting": the name of the stored music effect, a "Change music effect in the Hub" button that runs `OpenEditor("audio")`, a gain spin from 0.5 to 2.0 with step 0.1, a smoothness spin from 1 to 12, and an Apply button. It has no effect combo. The effect name shows `None` when the saved `audio` is -1.
- Group "Hub editors": 5 buttons for the editor sections.
- A status line shows `State` and the last error.
- The window refreshes on `SettingsChanged`, not on a timer.
- A banner shows when the daemon is not on the bus.

## contrib

- `contrib/quickshell/KreoHubPage.qml`: uses only `QtQuick`, `QtQuick.Controls`, `QtQuick.Layouts`, `Quickshell` and `Quickshell.Io`. It runs `kreo-hub get --json`, `lighting`, `music` and `open`. It behaves like the Sonder `KreoConfig.qml` page. `contrib/quickshell/README.md` explains the setup for illogical-impulse (ii) users.
- `contrib/hyprland/kreo-hub.conf` and `contrib/hyprland/kreo-hub.lua`: float the Hub window (`class ^(oemdrv\.exe)$`). Hide the `xembedsniproxy` window for users who run the proxy. Note that Hyprland without uwsm must start `graphical-session.target` or run `systemctl --user start kreo-hub.service` in `exec-once`.
