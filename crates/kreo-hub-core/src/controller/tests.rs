use std::time::Duration;

use super::*;
use crate::fake::{Call, FakeCapture, FakeClock, FakeHub, Shared, World};
use crate::preset::MusicPreset;

mod apply;
mod supervise;

const TICK: Duration = Duration::from_secs(3);

struct Rig {
    world: Shared,
    clock: FakeClock,
    controller: Controller<FakeHub, FakeCapture, FakeClock>,
}

impl Rig {
    fn new(settings: Settings, setup: impl FnOnce(&mut World)) -> Self {
        let mut world = World::default();
        setup(&mut world);
        let world: Shared = std::rc::Rc::new(std::cell::RefCell::new(world));
        let clock = FakeClock::new();
        let controller = Controller::new(
            FakeHub(world.clone()),
            FakeCapture(world.clone()),
            clock.clone(),
            settings,
        );
        Self {
            world,
            clock,
            controller,
        }
    }

    /// Builds a rig and connects the device, then forgets the setup calls.
    fn connected(settings: Settings, setup: impl FnOnce(&mut World)) -> Self {
        let mut rig = Self::new(settings, setup);
        assert_eq!(
            rig.controller.device_connected(),
            [Event::StateChanged(State::Ready)]
        );
        rig.world.borrow_mut().calls.clear();
        rig
    }

    fn world(&self) -> std::cell::RefMut<'_, World> {
        self.world.borrow_mut()
    }

    /// The helper calls other than `read`.
    fn actions(&self) -> Vec<Call> {
        self.world
            .borrow()
            .calls
            .iter()
            .filter(|call| **call != Call::Read)
            .cloned()
            .collect()
    }

    fn tick(&mut self) -> Vec<Event> {
        self.clock.advance(TICK);
        self.controller.tick()
    }
}

fn lighting(index: u8) -> Option<LightingPreset> {
    LightingPreset::new(index)
}

fn music(index: u8) -> Option<MusicPreset> {
    MusicPreset::new(index)
}

fn saved(mode: Mode, music_index: u8, lighting_index: u8) -> Settings {
    Settings {
        mode,
        music: music(music_index),
        lighting: lighting(lighting_index),
        ..Settings::default()
    }
}

fn hub_read(world: &mut World, music: i8, lighting: i8) {
    world.read = crate::HubRead { music, lighting };
}

fn changed(mode: Mode, music_index: u8, lighting_index: u8) -> Vec<Event> {
    vec![Event::SettingsChanged(saved(
        mode,
        music_index,
        lighting_index,
    ))]
}
