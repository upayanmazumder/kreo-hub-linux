# Helper

`helper/kreo-hub-helper.c` is a Win32 console program. It runs under Wine next to Kreo KB Hub 2.0.0.
It finds the owner-drawn Hub controls by window class and by position in the 1200x720 skin. It drives them with `SendMessageTimeoutA`.

## Port

The first version is a copy of the Sonder `control.c`. Issue #2 ports it with the same logic. Change only these messages:

- The invalid-argument message becomes `kreo-hub-helper: invalid command or argument.`
- The unavailable message becomes `Kreo KB Hub controls are unavailable. Check that the Hub runs and the Swarm 75 is connected.`

Keep `Kreo KB Hub is not running.` as it is.

## Build

```sh
x86_64-w64-mingw32-gcc -std=c11 -O2 -Wall -Wextra -Werror -mconsole \
    -o target/helper/kreo-hub-helper.exe helper/kreo-hub-helper.c
```

`make helper` runs this command. Link only the libraries that the code needs, for example `-lcomctl32` if the tree view macros need it.

## Location

- Install path: `/usr/lib/kreo-hub-linux/kreo-hub-helper.exe`.
- The daemon uses `$KREO_HUB_HELPER` if it is set. Use this only in tests and development.
- Else the daemon uses `<exe_dir>/../lib/kreo-hub-linux/kreo-hub-helper.exe`, where `<exe_dir>` is the directory of the running binary.

## Commands

Exit 2 means an invalid command or argument for every command. The helper prints the invalid-argument message on stderr.

| Command | stdout | Exit |
| --- | --- | --- |
| `tray` | none | 0 hidden to tray, 3 no keyboard (Hub hidden for 1 s), 1 failure |
| `status` | `ready` or `disconnected` | 0, or 1 if the Hub is not running |
| `read` | `<audio_index> <lighting_index>`, where -1 means not filled | 0, 3 no keyboard, 1 Hub not running |
| `show` | none | 0, 1 |
| `wait-device` | none | 0 keyboard connected, 1 Hub closed |
| `open <device\|keys\|lighting\|audio\|macros>` | none | 0, 1 |
| `preset lighting <0-16>` / `preset audio <0-9>` | none | 0, 1 |
| `tune <5-20> <1-12>` | none | 0, 1 |
| `toggle-audio` | none | 0, 1 |

- `preset lighting <i>` selects the effect and saves it to the keyboard. The Hub shows a selected light effect as a preview only, so the helper then clicks the save button on the Light effect page. It exits 1 if the save button is missing. The save writes the effect to the keyboard before the click returns, so the helper waits up to 8 s for the save. Every other control uses a 1 s timeout.
- `preset audio <i>` selects the effect only. The music page has no save button.
- `show`, `status` and `read` print `Kreo KB Hub is not running.` on stderr when the Hub window is missing.
- Other failures print the unavailable message on stderr.
- `tray` and `show` retry 50 times at 200 ms. Other commands try once.
- `wait-device` polls once per second until the Hub shows a connected keyboard.

## Run line

```sh
wine <unix path to kreo-hub-helper.exe> <args>
```

Set these variables for every call:

- `WINEPREFIX=<prefix>`
- `WINEDEBUG=-all`
- `WINEDLLOVERRIDES=mscoree,mshtml=`

Timeouts: 10 s per call, also for `preset`. `tray` and `show` use 20 s. `wait-device` has no timeout. Kill the child on a timeout and treat it as exit 1.

## Known limits

- The Hub stores a music effect in the keyboard only on a real mouse click. `TVM_SELECTITEM` plays the effect at once but does not store it. Posted `WM_LBUTTONDOWN` and `WM_LBUTTONUP` messages to the tree do not select an item.
- The Hub keeps a music effect that the helper sets until the Hub restores its stored effect. The Hub does this when it opens its music page again, and the follow rules then adopt the stored effect.
- `apply(Music)` sets the music effect again after each Hub start and each keyboard connect.

## Build contingency

The Sonder build used 64-bit `winegcc`. A 64-bit PE build should behave the same.
If the hardware test shows `preset` or `read` failing only with the PE build, rebuild with `i686-w64-mingw32-gcc` and test again.
If both PE builds fail, build with `winegcc` at package build time. Then install `kreo-hub-helper.exe` and `kreo-hub-helper.exe.so` in the same directory and add `wine` to the build dependencies.
