# Settings model

All types live in `kreo-hub-core`.

## Presets

`LightingPreset(u8)`, 0..=16. Slug and Hub name, in index order:

| Index | Slug | Hub name |
| --- | --- | --- |
| 0 | `static` | Static |
| 1 | `breathing` | Breathing |
| 2 | `color-cycle` | Color Cycle |
| 3 | `reactive-line` | Reactive Line |
| 4 | `raindrops` | Raindrops |
| 5 | `color-wheel` | Color Wheel |
| 6 | `reactive-ripples` | Reactive Ripples |
| 7 | `twinkling-stars` | Twinkling Stars |
| 8 | `retro-snake` | Retro Snake |
| 9 | `neon-stream` | Neon Stream |
| 10 | `reaction-single-key` | Reaction Single Key |
| 11 | `sinewave` | Sinewave |
| 12 | `color-windmill` | Color Windmill |
| 13 | `color-waterfall` | Color Waterfall |
| 14 | `blossom` | Blossom |
| 15 | `static-per-key` | Static Per Key |
| 16 | `off` | Off |

`MusicPreset(u8)`, 0..=9:

| Index | Slug | Hub name |
| --- | --- | --- |
| 0 | `audio-dance` | Audio dance - soft |
| 1 | `dazzling` | Dazzling - rock |
| 2 | `clouds-rise` | Clouds rise and snow fly - routine |
| 3 | `light-field-change` | Light Field Change - voice |
| 4 | `gurgling-stream` | The gurgling stream - regular |
| 5 | `blooming` | Blooming - passion |
| 6 | `pearl-falling` | Pearl falling jade plate - rock |
| 7 | `clouds-follow-moon` | Clouds follow the moon - passion |
| 8 | `mountains-flowing` | Mountains and Flowing Waters - regular |
| 9 | `raining-silk` | Raining like silk - regular |

Both preset types parse from a slug or from a decimal index.

## Tuning

- `Gain(u8)`: 5..=20 tenths. The UI shows 0.5 to 2.0.
- `Smoothness(u8)`: 1..=12.

## Mode

`Mode { Music, Lighting, Hub }`. The wire strings are `audio`, `lighting` and `native`. These keep the Quickshell JSON compatible.

- Music: the keyboard reacts to playback. The Hub captures the playback output.
- Lighting: the keyboard shows a lighting preset. Capture is off.
- Hub: the user controls the Hub directly. The controller applies nothing.

## Settings

```rust
Settings { mode, lighting: Option<LightingPreset>, music: Option<MusicPreset>, gain, smoothness }
```

Defaults: mode Music, lighting None, music None, gain 19, smoothness 8.

## State file

Path: `$XDG_STATE_HOME/kreo-hub-linux/settings.toml`. The fallback for `$XDG_STATE_HOME` is `~/.local/state`.

```toml
mode = "audio"
lighting = 1
music = 0
gain = 19
smoothness = 8
```

- Omit `lighting` and `music` when they are None.
- Write a temp file in the same directory, then rename it over the state file.
- A missing file gives the defaults.
- A damaged or out-of-range file logs `Kreo settings are damaged. Using defaults.` and gives the defaults.

## JSON form

The CLI `get --json` prints this form on one line. D-Bus uses the same values.

```json
{"mode":"audio","lighting":-1,"audio":-1,"gain":19,"smoothness":8}
```

-1 means None.
