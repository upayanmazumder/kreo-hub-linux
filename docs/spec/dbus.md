# D-Bus

`kreo-hubd` owns `dev.upayan.KreoHub1` on the session bus. The object path is `/dev/upayan/KreoHub1`. `kreo-hub-ipc` holds the interface types, the proxy and the error names.

## Interface `dev.upayan.KreoHub1`

| Member | Signature | Behavior |
| --- | --- | --- |
| `GetSettings()` | `-> (s mode, i lighting, i audio, u gain, u smoothness)` | Returns the saved settings. `audio` is the stored music effect that the follow rules read from the Hub. -1 means None. |
| `SetLighting(u index)` | | Applies the lighting preset and saves mode Lighting. |
| `SetMusic(u gain, u smoothness)` | | Applies and saves mode Music. The keyboard plays its stored music effect. |
| `OpenEditor(s section)` | | Section is one of `device keys lighting audio macros`. Saves mode Hub and shows the Hub. |
| `ShowHub()` | | Shows the Hub window. |
| Property `State` | `s`, emits changes | `starting`, `waiting-for-device` or `ready`. |
| Signal `SettingsChanged` | `(s, i, i, u, u)` | Same fields as `GetSettings`. Sent after every save. |

Mode strings and ranges follow [settings.md](settings.md).

## Errors

- `dev.upayan.KreoHub1.Error.InvalidArgument`: a lighting index, gain, smoothness or section is out of range.
- `dev.upayan.KreoHub1.Error.HubUnavailable`: the helper or the apply failed. The message is the helper or apply error text.
- `dev.upayan.KreoHub1.Error.NoDevice`: the keyboard is not connected.

## Tests

Run a round-trip test under `dbus-run-session` with `tests/dbus-session.conf`.
