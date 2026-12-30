//! The apply paths and the commands.

use std::time::Duration;

use super::*;

#[test]
fn lighting_apply_path() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    let before = rig.clock.elapsed();
    let events = rig
        .controller
        .command(Command::SetLighting(LightingPreset::new(3).unwrap()))
        .unwrap();
    assert_eq!(events, changed(Mode::Lighting, 0, 3));
    assert_eq!(rig.actions(), [Call::PresetLighting(3), Call::ToggleAudio]);
    assert!(!rig.world().capture);
    assert_eq!(rig.clock.elapsed() - before, Duration::from_millis(200));
}

#[test]
fn lighting_apply_without_capture_does_not_toggle() {
    let mut rig = Rig::connected(saved(Mode::Hub, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    rig.controller
        .command(Command::SetLighting(LightingPreset::new(3).unwrap()))
        .unwrap();
    assert_eq!(rig.actions(), [Call::PresetLighting(3)]);
}

#[test]
fn lighting_apply_fails_when_audio_does_not_stop() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    rig.world().dead_toggles = 1;
    let before = rig.clock.elapsed();
    let error = rig
        .controller
        .command(Command::SetLighting(LightingPreset::new(3).unwrap()))
        .unwrap_err();
    assert_eq!(error, ControllerError::AudioDidNotStop);
    assert_eq!(error.to_string(), "Kreo audio lighting did not stop.");
    assert_eq!(rig.clock.elapsed() - before, Duration::from_secs(2));
}

#[test]
fn music_apply_path() {
    let mut rig = Rig::connected(saved(Mode::Lighting, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    rig.world().dead_toggles = 1;
    let before = rig.clock.elapsed();
    let gain = Gain::new(10).unwrap();
    let smoothness = Smoothness::new(4).unwrap();
    let events = rig
        .controller
        .command(Command::SetMusic(music(2), gain, smoothness))
        .unwrap();
    let expected = Settings {
        gain,
        smoothness,
        ..saved(Mode::Music, 2, 1)
    };
    assert_eq!(events, [Event::SettingsChanged(expected.clone())]);
    assert_eq!(rig.controller.settings(), &expected);
    assert_eq!(
        rig.actions(),
        [
            Call::PresetMusic(2),
            Call::Tune(10, 4),
            Call::ToggleAudio,
            Call::ToggleAudio
        ]
    );
    assert_eq!(rig.clock.elapsed() - before, Duration::from_millis(2200));
}

#[test]
fn music_apply_with_capture_does_not_toggle() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    rig.controller
        .command(Command::SetMusic(
            music(2),
            Gain::default(),
            Smoothness::default(),
        ))
        .unwrap();
    assert_eq!(rig.actions(), [Call::PresetMusic(2), Call::Tune(19, 8)]);
}

#[test]
fn music_apply_fails_when_capture_does_not_start() {
    let mut rig = Rig::connected(saved(Mode::Lighting, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    rig.world().dead_toggles = 2;
    let before = rig.clock.elapsed();
    let error = rig
        .controller
        .command(Command::SetMusic(
            music(2),
            Gain::default(),
            Smoothness::default(),
        ))
        .unwrap_err();
    assert_eq!(error, ControllerError::CaptureDidNotStart);
    assert_eq!(
        error.to_string(),
        "Kreo KB Hub did not start playback capture."
    );
    let toggles = rig
        .actions()
        .into_iter()
        .filter(|call| *call == Call::ToggleAudio)
        .count();
    assert_eq!(toggles, 2);
    assert_eq!(rig.clock.elapsed() - before, Duration::from_secs(4));
}

#[test]
fn set_music_without_an_effect_keeps_the_hub_effect() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    let events = rig
        .controller
        .command(Command::SetMusic(
            None,
            Gain::default(),
            Smoothness::default(),
        ))
        .unwrap();
    let expected = Settings {
        music: None,
        ..saved(Mode::Music, 0, 1)
    };
    assert_eq!(events, [Event::SettingsChanged(expected)]);
    assert_eq!(rig.actions(), [Call::Tune(19, 8)]);
}

#[test]
fn failed_apply_saves_nothing() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    rig.world().dead_toggles = 1;
    let result = rig
        .controller
        .command(Command::SetLighting(LightingPreset::new(3).unwrap()));
    assert!(result.is_err());
    assert_eq!(rig.controller.settings(), &saved(Mode::Music, 0, 1));
    // The baseline after the failed apply holds the new Hub lighting, so the tick does not
    // follow it into the settings.
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.controller.settings().lighting, lighting(1));
}

#[test]
fn helper_failure_stops_the_apply() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    let stderr = "Kreo KB Hub is not running.".to_owned();
    rig.world()
        .failing
        .push((Call::PresetLighting(3), HubError::Failed(stderr.clone())));
    let error = rig
        .controller
        .command(Command::SetLighting(LightingPreset::new(3).unwrap()))
        .unwrap_err();
    assert_eq!(error.to_string(), stderr);
    assert_eq!(rig.actions(), [Call::PresetLighting(3)]);
    assert_eq!(rig.controller.settings(), &saved(Mode::Music, 0, 1));
}

#[test]
fn apply_uses_the_saved_settings() {
    let mut rig = Rig::connected(saved(Mode::Hub, 2, 6), |world| {
        world.capture = true;
    });
    assert_eq!(rig.controller.apply(Mode::Lighting), Ok(()));
    assert_eq!(rig.actions(), [Call::PresetLighting(6), Call::ToggleAudio]);
    assert_eq!(rig.controller.settings(), &saved(Mode::Hub, 2, 6));
}

#[test]
fn open_editor_saves_hub_mode() {
    let mut rig = Rig::connected(saved(Mode::Lighting, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    let events = rig
        .controller
        .command(Command::OpenEditor(Section::Macros))
        .unwrap();
    assert_eq!(events, changed(Mode::Hub, 0, 1));
    assert_eq!(rig.actions(), [Call::Open(Section::Macros)]);
}

#[test]
fn failed_open_editor_saves_nothing() {
    let mut rig = Rig::connected(saved(Mode::Lighting, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    rig.world().failing.push((
        Call::Open(Section::Keys),
        HubError::Failed("Kreo KB Hub is not running.".to_owned()),
    ));
    assert!(
        rig.controller
            .command(Command::OpenEditor(Section::Keys))
            .is_err()
    );
    assert_eq!(rig.controller.settings().mode, Mode::Lighting);
}

#[test]
fn show_hub_changes_no_settings() {
    let mut rig = Rig::connected(saved(Mode::Lighting, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    assert_eq!(rig.controller.command(Command::ShowHub), Ok(Vec::new()));
    assert_eq!(rig.actions(), [Call::Show]);
}
