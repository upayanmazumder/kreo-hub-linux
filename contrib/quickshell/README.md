# Quickshell page

`KreoHubPage.qml` is a Quickshell page for Kreo KB Hub. It shows the current mode, the lighting preset, the stored music effect, the gain and the smoothness.

The page runs only these commands:

- `kreo-hub get --json` reads the settings.
- `kreo-hub lighting <INDEX>` applies a lighting preset.
- `kreo-hub music --gain <GAIN> --smoothness <N>` turns on music lighting.
- `kreo-hub open <SECTION>` shows a Hub editor.

The keyboard stores the music effect. The page shows its name. Press "Change music effect in the Hub" to pick another effect in the Hub audio editor.

It imports only `QtQuick`, `QtQuick.Controls`, `QtQuick.Layouts`, `Quickshell` and `Quickshell.Io`. It needs Quickshell 0.2 or later for `StdioCollector`.

## Before you start

- Install kreo-hub-linux and run `kreo-hub setup`.
- Start the daemon: `systemctl --user enable --now kreo-hub.service`.
- Check that `kreo-hub get --json` prints the settings.

## illogical-impulse (ii)

ii keeps its Quickshell config in `~/.config/quickshell/ii`. Its settings pages live in `modules/settings/`.

1. Copy the page into the ii config:

   ```sh
   cp /usr/share/kreo-hub-linux/contrib/quickshell/KreoHubPage.qml \
       ~/.config/quickshell/ii/modules/settings/
   ```

2. Open `~/.config/quickshell/ii/settings.qml`. Find the list of pages and add one that loads `modules/settings/KreoHubPage.qml`. Copy an existing entry and change its name and file.
3. Restart the shell and open the ii settings. The page shows under the name that you gave it.

An ii update can replace `settings.qml`. Add the entry again after such an update.

## Other Quickshell configs

The page is a plain `Item`. Put it in any window, panel or popup:

```qml
KreoHubPage {
    anchors.fill: parent
}
```

Set `kreoHub` to a full path if `kreo-hub` is not on the `PATH` of the shell.

## Errors

The page shows the error that `kreo-hub` prints. It shows `kreo-hub.service is not running` when the daemon is not on the bus. Start the service and press the button again.
