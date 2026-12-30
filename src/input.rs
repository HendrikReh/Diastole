//! A flight command for one update, independent of the device and of menu navigation.

use bevy::prelude::*;
use crate::{Screen, controls::Controls, simulation::Phase};

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Intent {
    pub dir: Vec2,
    pub drag: Vec2,
    pub fire: bool,
    pub slow: bool,
    pub bomb: bool,
    pub shield: bool,
}

/// Sampling may run more or less often than simulation. Keep the latest held state, all travel and each press.
#[derive(Resource, Default)]
pub(crate) struct Buffer {
    held: Intent,
    drag: Vec2,
    bombs: u32,
    shields: u32,
}

impl Buffer {
    pub(crate) fn sample(&mut self, input: Intent) {
        self.held = Intent { dir: input.dir, fire: input.fire, slow: input.slow, ..default() };
        self.drag += input.drag;
        self.bombs += u32::from(input.bomb);
        self.shields += u32::from(input.shield);
    }

    pub(crate) fn take(&mut self) -> Intent {
        let input = Intent {
            drag: std::mem::take(&mut self.drag),
            bomb: self.bombs > 0,
            shield: self.shields > 0,
            ..self.held
        };
        self.bombs = self.bombs.saturating_sub(1);
        self.shields = self.shields.saturating_sub(1);
        input
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Buffer>().init_resource::<Intent>()
        .add_systems(PreUpdate, sample.after(Phase::Input))
        .add_systems(Update, consume.in_set(Phase::Commands).run_if(in_state(Screen::Playing)));
}

fn sample(screen: Res<State<Screen>>, controls: Res<Controls>, mut buffer: ResMut<Buffer>) {
    if *screen.get() == Screen::Playing {
        buffer.sample(controls.flight);
    } else {
        *buffer = default();
    }
}

fn consume(mut buffer: ResMut<Buffer>, mut current: ResMut<Intent>) {
    *current = buffer.take();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_are_consumed_once_and_drag_is_conserved() {
        let mut b = Buffer::default();
        b.sample(Intent { drag: Vec2::X, shield: true, bomb: true, ..default() });
        b.sample(Intent { drag: Vec2::Y, fire: true, slow: true, bomb: true, ..default() });
        let held = Intent { fire: true, slow: true, ..default() };
        assert_eq!(b.take(), Intent { drag: Vec2::ONE, shield: true, bomb: true, ..held });
        assert_eq!(b.take(), Intent { bomb: true, ..held });
        assert_eq!(b.take(), held);
        b.sample(default());
        assert_eq!(b.take(), Intent::default());
    }

    #[test]
    fn a_menu_press_cannot_fire_a_bomb_on_resume() {
        let mut app = crate::play::tests::flight(0);
        crate::play::tests::enter(&mut app, Screen::Paused);
        app.world_mut().resource_mut::<Controls>().flight.bomb = true;
        crate::play::tests::enter(&mut app, Screen::Playing);
        assert_eq!(app.world().resource::<crate::play::Run>().bombs, 2);
    }
}
