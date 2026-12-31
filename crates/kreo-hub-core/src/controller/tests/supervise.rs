//! Follow rules, misses, disconnects and start through the controller.

use std::time::Duration;

use super::*;
use crate::hub::CaptureError;

#[test]
fn rule1_capture_in_lighting_mode_follows_to_music() {
    let mut rig = Rig::connected(saved(Mode::Lighting, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    rig.world().capture = true;
    assert_eq!(rig.tick(), changed(Mode::Music, 0, 1));
    assert_eq!(rig.controller.settings(), &saved(Mode::Music, 0, 1));
}

#[test]
fn rule2_capture_off_with_a_settled_sink_follows_to_hub() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    rig.clock.advance(Duration::from_secs(13));
    // The user turned music off in the Hub. The Hub client stays.
    rig.world().capture = false;
    assert!(rig.world().client);
    assert_eq!(rig.tick(), changed(Mode::Hub, 0, 1));
    assert!(!rig.actions().contains(&Call::Status));
}

#[test]
fn rule2_waits_after_a_sink_change() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    rig.clock.advance(Duration::from_secs(13));
    rig.world().sink = Some("headphones".to_owned());
    rig.world().capture = false;
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.controller.settings().mode, Mode::Music);
    assert_eq!(rig.actions(), [Call::Status]);
}

#[test]
fn rule3_music_change_in_the_hub_follows() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    rig.world().read.music = 4;
    assert_eq!(rig.tick(), changed(Mode::Music, 4, 1));
}

#[test]
fn rule4_lighting_change_in_the_hub_follows_to_lighting() {
    let mut rig = Rig::connected(saved(Mode::Hub, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    rig.world().read.lighting = 5;
    assert_eq!(rig.tick(), changed(Mode::Lighting, 0, 5));
}

#[test]
fn no_change_in_the_hub_follows_nothing() {
    let mut rig = Rig::connected(saved(Mode::Lighting, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.tick(), []);
}

#[test]
fn failed_read_keeps_the_previous_observation() {
    let mut rig = Rig::connected(saved(Mode::Lighting, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    {
        let mut world = rig.world();
        world.read.lighting = 5;
        world
            .failing
            .push((Call::Read, HubError::Failed("read failed".to_owned())));
    }
    rig.controller.command(Command::ShowHub).unwrap();
    rig.world().failing.clear();
    assert_eq!(rig.tick(), changed(Mode::Lighting, 0, 5));
}

#[test]
fn pipewire_restart_starts_capture_again() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    rig.clock.advance(Duration::from_secs(60));
    {
        // A pipewire-pulse restart ends the capture stream and the Hub client.
        let mut world = rig.world();
        world.capture = false;
        world.client = false;
    }
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.tick(), []);
    assert_eq!(
        rig.actions(),
        [
            Call::Status,
            Call::Status,
            Call::Status,
            Call::Tune(19, 8),
            Call::ToggleAudio
        ]
    );
    assert!(rig.world().capture);
    assert!(rig.world().client);
    assert_eq!(rig.controller.settings(), &saved(Mode::Music, 0, 1));
    rig.world().calls.clear();
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.actions(), []);
}

#[test]
fn three_misses_with_a_failed_apply_restart_the_hub() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    {
        let mut world = rig.world();
        world.capture = false;
        world.client = false;
        world.dead_toggles = 2;
    }
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.tick(), [Event::RestartNeeded]);
    assert_eq!(
        rig.actions(),
        [
            Call::Status,
            Call::Status,
            Call::Status,
            Call::Tune(19, 8),
            Call::ToggleAudio,
            Call::ToggleAudio
        ]
    );
}

#[test]
fn capture_resets_the_misses() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    rig.world().capture = false;
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.tick(), []);
    rig.world().capture = true;
    assert_eq!(rig.tick(), []);
    {
        let mut world = rig.world();
        world.capture = false;
        world.dead_toggles = 2;
    }
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.tick(), [Event::RestartNeeded]);
}

#[test]
fn sink_change_with_capture_moves_capture_once() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    assert_eq!(rig.tick(), []);
    rig.world().sink = Some("headphones".to_owned());
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.world().moves, ["headphones"]);
    assert_eq!(rig.actions(), []);
}

#[test]
fn capture_that_returns_to_the_old_sink_moves_again() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    rig.world().sink = Some("headphones".to_owned());
    assert_eq!(rig.tick(), []);
    // PipeWire moves the stream back. The default sink stays.
    rig.world().captured_sink = "speakers".to_owned();
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.world().captured_sink, "headphones");
    assert_eq!(rig.world().moves, ["headphones", "headphones"]);
}

#[test]
fn sink_change_that_a_baseline_sees_first_moves_capture() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    rig.world().sink = Some("headphones".to_owned());
    rig.controller.command(Command::ShowHub).unwrap();
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.world().captured_sink, "headphones");
}

#[test]
fn sink_change_without_capture_moves_nothing() {
    let mut rig = Rig::connected(saved(Mode::Lighting, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    rig.world().sink = Some("headphones".to_owned());
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.world().moves, Vec::<String>::new());
}

#[test]
fn missing_sink_moves_nothing() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
    });
    rig.world().sink = None;
    assert_eq!(rig.tick(), []);
    rig.world().sink = Some("speakers".to_owned());
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.world().moves, Vec::<String>::new());
}

#[test]
fn failed_move_tries_again_on_the_next_tick() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
        world.capture = true;
        world.move_error = Some(CaptureError("pactl failed".to_owned()));
    });
    rig.world().sink = Some("headphones".to_owned());
    assert_eq!(rig.tick(), []);
    rig.world().move_error = None;
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.world().moves, ["headphones", "headphones"]);
    assert_eq!(rig.world().captured_sink, "headphones");
    assert_eq!(rig.controller.settings(), &saved(Mode::Music, 0, 1));
    assert_eq!(rig.actions(), []);
}

#[test]
fn disconnect_path() {
    let mut rig = Rig::connected(saved(Mode::Music, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    {
        let mut world = rig.world();
        world.capture = false;
        world.status = HubStatus::Disconnected;
    }
    assert_eq!(rig.tick(), [Event::StateChanged(State::WaitingForDevice)]);
    assert!(!rig.controller.connected());
    rig.world().calls.clear();
    assert_eq!(rig.tick(), []);
    assert_eq!(rig.world().calls, []);

    rig.world().status = HubStatus::Ready;
    assert_eq!(
        rig.controller.device_connected(),
        [Event::StateChanged(State::Ready)]
    );
    assert!(rig.controller.connected());
    assert_eq!(rig.actions(), [Call::Tune(19, 8), Call::ToggleAudio]);
    assert!(rig.world().capture);
}

#[test]
fn start_without_a_keyboard_waits_for_the_device() {
    let mut rig = Rig::new(saved(Mode::Lighting, 0, 1), |world| {
        world.failing.push((Call::Tray, HubError::NoDevice));
    });
    assert_eq!(
        rig.controller.start(),
        [Event::StateChanged(State::WaitingForDevice)]
    );
    assert!(!rig.controller.connected());
    assert_eq!(rig.actions(), [Call::Tray]);
}

#[test]
fn start_applies_the_saved_mode() {
    let mut rig = Rig::new(saved(Mode::Lighting, 0, 1), |_| {});
    assert_eq!(rig.controller.start(), [Event::StateChanged(State::Ready)]);
    assert!(rig.controller.connected());
    assert_eq!(rig.actions(), [Call::Tray, Call::PresetLighting(1)]);
}

#[test]
fn start_in_hub_mode_applies_nothing() {
    let mut rig = Rig::new(saved(Mode::Hub, 0, 1), |_| {});
    assert_eq!(rig.controller.start(), [Event::StateChanged(State::Ready)]);
    assert_eq!(rig.actions(), [Call::Tray]);
}

#[test]
fn state_strings_match_dbus() {
    assert_eq!(State::Starting.as_str(), "starting");
    assert_eq!(State::WaitingForDevice.as_str(), "waiting-for-device");
    assert_eq!(State::Ready.to_string(), "ready");
}

#[test]
fn closed_hub_starts_again_and_applies_the_saved_mode() {
    let mut rig = Rig::connected(saved(Mode::Music, 3, 1), |world| {
        hub_read(world, 3, 1);
        world.capture = true;
    });
    // The Hub quit, so capture stopped with it.
    rig.world().capture = false;
    let before = rig.clock.elapsed();
    let world = rig.world.clone();
    let clock = rig.clock.clone();
    let mut spawned_after = None;
    let events = rig.controller.hub_closed(|| {
        assert!(world.borrow().calls.is_empty());
        spawned_after = Some(clock.elapsed() - before);
        Ok::<(), ()>(())
    });
    assert_eq!(events, Ok(vec![Event::StateChanged(State::Ready)]));
    assert_eq!(spawned_after, Some(Duration::from_secs(1)));
    assert!(rig.controller.connected());
    assert_eq!(
        rig.actions(),
        [Call::Tray, Call::Tune(19, 8), Call::ToggleAudio]
    );
    assert!(rig.world().capture);
    assert_eq!(rig.controller.settings(), &saved(Mode::Music, 3, 1));
    assert_eq!(rig.tick(), []);
}

#[test]
fn closed_hub_without_a_keyboard_waits_for_the_device() {
    let mut rig = Rig::connected(saved(Mode::Lighting, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    rig.world().failing.push((Call::Tray, HubError::NoDevice));
    assert_eq!(
        rig.controller.hub_closed(|| Ok::<(), ()>(())),
        Ok(vec![Event::StateChanged(State::WaitingForDevice)])
    );
    assert!(!rig.controller.connected());
    assert_eq!(rig.actions(), [Call::Tray]);
}

#[test]
fn closed_hub_that_does_not_start_returns_the_error() {
    let mut rig = Rig::connected(saved(Mode::Lighting, 0, 1), |world| {
        hub_read(world, 0, 1);
    });
    assert_eq!(rig.controller.hub_closed(|| Err("no wine")), Err("no wine"));
    assert!(!rig.controller.connected());
    assert_eq!(rig.actions(), []);
}
