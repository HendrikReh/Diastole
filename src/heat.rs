//! Graphics selection, world resolution and pacing on Mac and phone.
//!
//! The game kept the graphics chip of an iPhone 14 busy without a break. After two minutes iOS called the phone seriously hot, and after
//! half an hour a third of the frames were gone. So a hot phone paints the world coarser, and where nobody flies every phone draws half the frames.
use std::time::Duration;

use bevy::{
    prelude::*,
    winit::{UpdateMode, WinitSettings},
};

use crate::{Options, Screen, settings::{Graphics, Settings}, touch::Fingers};

#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quality {
    High,
    Fast,
}

/// Touch on a Mac uses the phone's cheaper surfaces and shadows, but keeps the Mac's Auto starting point.
#[derive(Resource, Clone, Copy)]
pub struct Policy {
    pub compact: bool,
    phone: bool,
}

impl Policy {
    fn initial(self, choice: Graphics) -> Quality {
        match choice {
            Graphics::Fast => Quality::Fast,
            Graphics::Auto if self.phone => Quality::Fast,
            Graphics::High | Graphics::Auto => Quality::High,
        }
    }
}

#[derive(Default)]
pub struct Adaptation {
    choice: Graphics,
    slow: f32,
}

impl Adaptation {
    fn update(&mut self, policy: Policy, choice: Graphics, current: Quality, screen: Screen, dt: f32) -> Quality {
        if self.choice != choice {
            self.choice = choice;
            self.slow = 0.0;
            return policy.initial(choice);
        }
        if choice == Graphics::Auto && current == Quality::High && screen == Screen::Playing {
            self.slow = (self.slow + if dt > 1.0 / 42.0 { dt } else { -dt * 0.5 }).max(0.0);
            if self.slow > 3.0 {
                return Quality::Fast;
            }
        }
        current
    }
}

pub fn toggle_quality(keys: Res<ButtonInput<KeyCode>>, time: Res<Time>, screen: Res<State<Screen>>, mut settings: ResMut<Settings>, policy: Res<Policy>, mut q: ResMut<Quality>, mut state: Local<Adaptation>) {
    if keys.just_pressed(KeyCode::F2) {
        settings.graphics = if *q == Quality::High { Graphics::Fast } else { Graphics::High };
        settings.save();
    }
    let next = state.update(*policy, settings.graphics, *q, *screen.get(), time.delta_secs());
    if q.set_if_neq(next) {
        info!("graphics: {next:?}");
    }
}

/// How many of the window's pixels a phone paints the world with, along each side. That is two for a point instead of three.
const COARSE: f32 = 2.0 / 3.0;
/// The same for a hot phone.
const COARSER: f32 = 0.5;
/// Seconds between two looks at how hot the phone is. iOS changes its mind once in minutes.
const LOOK: f32 = 2.0;
/// From one frame to the next where nobody flies: two refreshes of the display.
const CALM: Duration = Duration::from_micros(33_333);

/// How hot the phone is, as far as the game cares.
#[derive(Resource, Default, PartialEq, Debug)]
pub struct Heat {
    pub hot: bool,
}

impl Heat {
    pub fn coarse(&self) -> f32 {
        if self.hot { COARSER } else { COARSE }
    }
}

pub fn plugin(app: &mut App) {
    let policy = Policy { compact: app.world().resource::<Fingers>().on, phone: cfg!(target_os = "ios") };
    let quality = policy.initial(app.world().resource::<Settings>().graphics);
    app.insert_resource(policy).insert_resource(quality).init_resource::<Heat>();
    if policy.compact {
        app.add_systems(PreUpdate, feel.before(crate::darkroom)).add_systems(Update, calm.run_if(state_changed::<Screen>.and_then(|o: Res<Options>| o.steady.is_empty())));
    }
}

/// Apple counts from 0 for cool over fair and serious to 3 for critical. Once hot, the phone has to be cool again before the picture gets
/// sharp, or it would go back and forth.
fn hot(was: bool, level: isize) -> bool {
    level >= if was { 1 } else { 2 }
}

fn feel(time: Res<Time>, opts: Res<Options>, mut heat: ResMut<Heat>, mut next: Local<f32>) {
    let t = time.elapsed_secs();
    if t < *next {
        return;
    }
    *next = t + LOOK;
    let now = Heat { hot: opts.hot.is_some_and(|at| t >= at) || hot(heat.hot, crate::platform::thermal_level()) };
    if heat.set_if_neq(now) {
        info!("the phone is {}", if heat.hot { "hot: the picture gets coarser" } else { "cool again: the picture gets sharper" });
    }
}

/// Menus over a flight, and the stops between two regions. A touch still wakes the game at once.
fn rests(screen: Screen) -> bool {
    matches!(screen, Screen::Paused | Screen::Settings | Screen::About | Screen::Gift | Screen::Shop)
}

fn calm(screen: Res<State<Screen>>, mut pace: ResMut<WinitSettings>) {
    *pace = if rests(*screen.get()) { WinitSettings { focused_mode: UpdateMode::reactive(CALM), unfocused_mode: UpdateMode::reactive_low_power(CALM) } } else { WinitSettings::game() };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returning_to_auto_uses_the_same_default_as_startup() {
        for (compact, phone, auto) in [(false, false, Quality::High), (true, false, Quality::High), (true, true, Quality::Fast)] {
            let policy = Policy { compact, phone };
            for from in [Graphics::Fast, Graphics::High, Graphics::Auto] {
                for (to, expected) in [(Graphics::Fast, Quality::Fast), (Graphics::High, Quality::High), (Graphics::Auto, auto)] {
                    let mut state = Adaptation { choice: from, slow: 0.0 };
                    assert_eq!(state.update(policy, to, policy.initial(from), Screen::Settings, 0.0), expected);
                }
            }
        }
    }

    #[test]
    fn only_sustained_late_play_drops_auto_and_manual_choices_reset_it() {
        let mac = Policy { compact: false, phone: false };
        let mut state = Adaptation::default();
        let mut q = Quality::High;
        for (screen, dt, count, expected) in [
            (Screen::Paused, 0.1, 50, Quality::High),
            (Screen::Playing, 0.1, 25, Quality::High),
            (Screen::Playing, 0.01, 200, Quality::High),
            (Screen::Playing, 0.1, 10, Quality::High),
            (Screen::Playing, 0.1, 10, Quality::Fast),
            (Screen::Playing, 0.01, 500, Quality::Fast),
        ] {
            for _ in 0..count {
                q = state.update(mac, Graphics::Auto, q, screen, dt);
            }
            assert_eq!(q, expected);
        }
        assert_eq!(state.update(mac, Graphics::High, q, Screen::Playing, 0.1), Quality::High);
        assert_eq!(state.slow, 0.0);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn uncapped_mac_hands_over_a_full_frame_and_keeps_captures_separate() {
        use bevy::camera::{CameraOutputMode, RenderTarget};

        for (uncapped, compact, capture, expected_size, late) in [
            (false, false, false, None, false),
            (true, false, false, Some(UVec2::new(1920, 1080)), true),
            (true, false, true, Some(UVec2::new(1920, 1080)), false),
            (true, true, false, Some(UVec2::new(1280, 720)), true),
            (false, true, true, Some(UVec2::new(1280, 720)), false),
        ] {
            let mut app = App::new();
            app.insert_resource(Options { uncapped, shots: capture.then(|| "shots".into()), ..default() })
                .insert_resource(Policy { compact, phone: false })
                .init_resource::<Heat>()
                .init_resource::<Assets<Image>>()
                .add_systems(PreUpdate, crate::darkroom);
            let world = app.world_mut();
            world.spawn(Window { resolution: crate::settings::resolution((1920, 1080)), ..default() });
            let camera = world.spawn(Camera3d::default()).id();
            app.update();
            let world = app.world_mut();
            let size = match world.get::<RenderTarget>(camera).unwrap() {
                RenderTarget::Window(_) => None,
                RenderTarget::Image(target) => Some(world.resource::<Assets<Image>>().get(&target.handle).unwrap().size()),
                _ => panic!("unexpected world target"),
            };
            assert_eq!(size, expected_size);
            let output = world.query::<(&Camera, &RenderTarget)>().iter(world)
                .find(|(_, target)| matches!(target, RenderTarget::Window(_))).unwrap().0;
            assert_eq!(matches!(output.output_mode, CameraOutputMode::Skip), late);
            if late {
                assert!(matches!(output.clear_color, ClearColorConfig::None));
            }
        }
    }

    #[test]
    fn a_hot_phone_has_to_cool_before_the_picture_gets_sharp() {
        let levels = [0, 1, 2, 1, 3, 1, 0, 1];
        let mut now = false;
        let felt = levels.map(|l| {
            now = hot(now, l);
            now
        });
        assert_eq!(felt, [false, false, true, true, true, true, false, false]);
    }

    #[test]
    fn a_flight_never_rests() {
        assert!(!rests(Screen::Playing) && rests(Screen::Paused) && rests(Screen::Shop));
    }
}
