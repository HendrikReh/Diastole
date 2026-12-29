//! Spares an iPhone, so that iOS need not slow it down when it gets hot.
//!
//! The game kept the graphics chip of an iPhone 14 busy without a break. After two minutes iOS called the phone seriously hot, and after
//! half an hour a third of the frames were gone. So a hot phone paints the world coarser, and where nobody flies every phone draws half the frames.
use std::time::Duration;

use bevy::{
    prelude::*,
    winit::{UpdateMode, WinitSettings},
};

use crate::{Options, Screen, touch::Fingers};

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
    app.init_resource::<Heat>();
    if app.world().resource::<Fingers>().on {
        app.add_systems(PreUpdate, feel.before(crate::darkroom)).add_systems(Update, calm.run_if(state_changed::<Screen>));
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
    let now = Heat { hot: opts.hot.is_some_and(|at| t >= at) || hot(heat.hot, level()) };
    if heat.set_if_neq(now) {
        info!("the phone is {}", if heat.hot { "hot: the picture gets coarser" } else { "cool again: the picture gets sharper" });
    }
}

/// What iOS says. A Mac always counts as cool here, because its chip has time to spare.
fn level() -> isize {
    #[cfg(target_os = "ios")]
    // SAFETY: Both messages take nothing, may be sent from any thread, and answer with these types since iOS 11.
    unsafe {
        let process: objc2::rc::Retained<objc2::runtime::AnyObject> = objc2::msg_send![objc2::class!(NSProcessInfo), processInfo];
        objc2::msg_send![&process, thermalState]
    }
    #[cfg(not(target_os = "ios"))]
    0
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
