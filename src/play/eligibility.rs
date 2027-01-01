//! What a flight may earn, and the speeds at which its points were earned.

use super::{Run, Seed, World};
use crate::{Options, progress::Progress, settings::Settings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Eligibility {
    Full,
    ProgressOnly,
    GodMode,
    Demo,
    Test,
}

impl Eligibility {
    pub(super) fn starting(o: &Options, settings: &Settings, progress: &Progress, chosen: Option<usize>, seed: Seed) -> Self {
        if settings.god || o.god {
            Self::GodMode
        } else if o.unattended() || o.bold || o.over.is_some() || o.at.is_some() || o.kit > 0 || o.nectar > 0
            || !o.gifts.is_empty() || (o.warp > 0.0 && o.warp != 1.0) || !progress.grown(seed) || (chosen.is_none() && o.level > 0)
        {
            Self::Test
        } else if chosen.is_some_and(|region| region > 0) {
            Self::ProgressOnly
        } else {
            Self::Full
        }
    }
}

pub(super) struct Speeds {
    current: u8,
    low: u8,
    high: u8,
}

impl Speeds {
    pub(super) fn new(speed: u8) -> Self {
        Self { current: speed, low: speed, high: speed }
    }

    pub(super) fn observe(&mut self, speed: u8) {
        self.current = speed;
        self.low = self.low.min(speed);
        self.high = self.high.max(speed);
    }
}

impl Run {
    pub fn world(&self) -> World {
        self.world
    }

    pub fn seed(&self) -> Seed {
        self.seed
    }

    pub fn chosen(&self) -> bool {
        self.chosen
    }

    pub fn completed(&self, won: bool) -> std::ops::Range<usize> {
        self.began..self.level + (won || self.cleared()) as usize
    }

    pub fn demonstrate(&mut self) {
        self.eligibility = Eligibility::Demo;
    }

    pub fn demo(&self) -> bool {
        self.eligibility == Eligibility::Demo
    }

    pub(super) fn assisted(&mut self) {
        if !self.demo() {
            self.eligibility = Eligibility::GodMode;
        }
    }

    pub fn counts(&self) -> bool {
        self.eligibility == Eligibility::Full
    }

    pub fn earnest(&self) -> bool {
        matches!(self.eligibility, Eligibility::Full | Eligibility::ProgressOnly)
    }

    pub fn no_score(&self) -> Option<&'static str> {
        match self.eligibility {
            Eligibility::Full => None,
            Eligibility::ProgressOnly => Some("BEGUN IN A LATER REGION"),
            Eligibility::Demo => Some("THE COMPUTER FLEW"),
            Eligibility::GodMode => Some("FLOWN IN GOD MODE"),
            Eligibility::Test => Some("TEST FLIGHT"),
        }
    }

    pub fn pace(&self) -> f32 {
        self.speeds.current as f32 / 100.0
    }

    pub fn speed_range(&self) -> (u8, u8) {
        (self.speeds.low, self.speeds.high)
    }

    /// Changing the speed never revalues points already on the board.
    pub fn earn(&mut self, points: u32) {
        self.score += (points as f32 * self.pace() * self.nerve.worth * self.nature.points).round() as u32;
    }
}
