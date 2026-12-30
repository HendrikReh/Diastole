//! The ship and the encounter can change independently. A menu suspends both.

use super::{HULL, Run, Shield};

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub(super) enum Ship {
    #[default]
    Ready,
    Flying,
    Waiting(f32),
    Lost,
}

#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub(super) enum Encounter {
    #[default]
    Scrolling,
    Guardian,
    Boss,
    Shop,
    Outro(f32),
    Cleared,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Destination {
    Shop,
    Gift,
    Victory,
    GameOver,
}

impl Run {
    pub(super) fn launch(&mut self) -> bool {
        if self.ship != Ship::Ready || self.lives == 0 {
            return false;
        }
        self.ship = Ship::Flying;
        true
    }

    pub fn flying(&self) -> bool {
        self.ship == Ship::Flying
    }

    pub fn cleared(&self) -> bool {
        matches!(self.encounter, Encounter::Outro(_) | Encounter::Cleared)
    }

    pub fn can_equip(&self) -> bool {
        self.flying() && !self.demo() && !self.cleared() && self.encounter != Encounter::Shop
    }

    pub(super) fn lose_ship(&mut self) {
        if self.flying() && !self.cleared() {
            self.lives -= 1;
            self.ship = Ship::Waiting(1.8);
        }
    }

    /// The caller creates exactly one replacement when this returns true.
    pub(super) fn replace_ship(&mut self, dt: f32) -> bool {
        let Ship::Waiting(left) = &mut self.ship else { return false };
        *left -= dt;
        if *left > 0.0 {
            return false;
        }
        if self.lives == 0 {
            self.ship = Ship::Lost;
            return false;
        }
        self.ship = Ship::Flying;
        self.hull = HULL;
        self.shield = Shield::default();
        self.bombs = self.bombs.max(1);
        self.breath = self.breath_max();
        true
    }

    pub(super) fn beaten(&mut self, guardian: bool) -> bool {
        self.encounter = match (self.encounter, guardian) {
            (Encounter::Guardian, true) => Encounter::Scrolling,
            (Encounter::Boss, false) => Encounter::Outro(6.0),
            _ => return false,
        };
        self.earn(1000 * (1 + self.level as u32));
        true
    }

    pub(super) fn tick_outro(&mut self, dt: f32) {
        if let Encounter::Outro(left) = &mut self.encounter {
            *left -= dt;
            if *left <= 0.0 {
                self.encounter = Encounter::Cleared;
            }
        }
    }

    /// Decide only after this tick's deaths and rewards. The final objective takes precedence over losing the last ship.
    pub(super) fn destination(&self) -> Option<Destination> {
        match self.encounter {
            Encounter::Cleared if self.is_last() => Some(Destination::Victory),
            Encounter::Outro(_) if self.is_last() => None,
            _ if self.ship == Ship::Lost => Some(Destination::GameOver),
            Encounter::Cleared if self.flying() => Some(Destination::Gift),
            Encounter::Shop if self.flying() => Some(Destination::Shop),
            _ => None,
        }
    }

    /// Only the shop following a gift consumes a completed region.
    pub fn leave_shop(&mut self) -> bool {
        match self.destination() {
            Some(Destination::Shop) => {
                self.encounter = Encounter::Scrolling;
                false
            }
            Some(Destination::Gift) => {
                self.level += 1;
                self.next_row = 0;
                self.until_row = 0.0;
                self.ship = Ship::Ready;
                self.encounter = Encounter::Scrolling;
                self.waves.clear();
                self.hull = HULL;
                self.shield = Shield::default();
                true
            }
            _ => false,
        }
    }
}
