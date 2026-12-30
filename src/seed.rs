//! The ships: four seeds, and how each of them flies. One is there from the start, the others grow when bosses fall.

use bevy::math::{Vec3, vec3};

use crate::{
    catalogue::RegionId,
    design::{Item, Nature},
    world::World,
};

/// What the player flies. Chosen from the title screen and kept until another one is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Seed {
    #[default]
    Samara,
    Dandelion,
    Burr,
    Coconut,
}

pub const SEEDS: [Seed; 4] = [Seed::Samara, Seed::Dandelion, Seed::Burr, Seed::Coconut];

/// How far from the edge of an enemy the hooks of the burr reach, and where flying close becomes ramming.
pub const HOOKS: f32 = 3.0;
/// How well a ship does in something, in seeds out of this many. The winged one has three of everything.
pub const MARKS: u8 = 5;

/// What the hull of a ship does with a graft: how far it moves it, and how large it lets it grow.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Joint(pub Vec3, pub f32);

impl Seed {
    /// Its name in options, settings and for the announcer.
    pub fn key(self) -> &'static str {
        match self {
            Seed::Samara => "samara",
            Seed::Dandelion => "dandelion",
            Seed::Burr => "burr",
            Seed::Coconut => "coconut",
        }
    }

    pub fn parse(s: &str) -> Option<Seed> {
        SEEDS.into_iter().find(|w| w.key() == s)
    }

    pub fn name(self) -> &'static str {
        match self {
            Seed::Samara => "Winged Seed",
            Seed::Dandelion => "Dandelion",
            Seed::Burr => "Burr",
            Seed::Coconut => "Coconut",
        }
    }

    /// What is good about it, and what that costs.
    pub fn terms(self) -> [&'static str; 2] {
        match self {
            Seed::Samara => ["Good at everything.", "Best at nothing."],
            Seed::Dandelion => ["Fast, and very hard to hit.", "Floats on, and hits hurt it badly."],
            Seed::Burr => ["Its hooks tear at whatever is close.", "The shield overheats sooner."],
            Seed::Coconut => ["A thick husk and a strong shield.", "Slow, and easy to hit."],
        }
    }

    /// What it is like before the land gives it anything. Gifts multiply this.
    pub fn nature(self) -> Nature {
        let n = Nature::default();
        match self {
            Seed::Samara => n,
            Seed::Dandelion => Nature { speed: 1.2, size: 0.6, hurt: 1.6, ..n },
            Seed::Burr => Nature { heating: 1.5, ..n },
            Seed::Coconut => Nature { hurt: 0.6, heating: 0.65, speed: 0.8, size: 1.4, ..n },
        }
    }

    /// How fast it answers the controls, and how fast it comes to rest when they are let go. Both are factors.
    pub fn grip(self) -> (f32, f32) {
        match self {
            Seed::Samara => (1.0, 1.0),
            Seed::Dandelion => (1.5, 0.35),
            Seed::Burr => (1.0, 1.0),
            Seed::Coconut => (0.7, 0.8),
        }
    }

    /// What its hooks do to each enemy within [`HOOKS`], in a second. The first gun does nine.
    pub fn hooks(self) -> f32 {
        if self == Seed::Burr { 18.0 } else { 0.0 }
    }

    /// Either world's corresponding boss can grow a ship.
    pub fn unlock(self, world: World) -> Option<RegionId> {
        use RegionId::*;
        let (living, bionic) = match self {
            Seed::Samara => return None,
            Seed::Dandelion => (Canopy, Skin),
            Seed::Burr => (Reef, Cradles),
            Seed::Coconut => (Ridge, Mind),
        };
        Some(if world == World::Living { living } else { bionic })
    }

    pub fn needs(self, world: World) -> usize {
        self.unlock(world).map_or(0, |id| world.route().iter().position(|r| r.id == id).expect("ship unlock in catalogue") + 1)
    }

    /// The hull, and in the bionic world the one of which the Unison took half.
    pub fn model(self, world: World) -> &'static str {
        match (self, world) {
            (Seed::Samara, World::Living) => "samara",
            (Seed::Samara, World::Bionic) => "splinter",
            (Seed::Dandelion, World::Living) => "seed_dandelion",
            (Seed::Dandelion, World::Bionic) => "half_dandelion",
            (Seed::Burr, World::Living) => "seed_burr",
            (Seed::Burr, World::Bionic) => "half_burr",
            (Seed::Coconut, World::Living) => "seed_coconut",
            (Seed::Coconut, World::Bionic) => "half_coconut",
        }
    }

    /// Grafts are made to fit the winged seed. Elsewhere they sit a little differently, or a husk would swallow them.
    pub fn joint(self, item: Item) -> Joint {
        let rest = Joint(Vec3::ZERO, 1.0);
        match (self, item) {
            (Seed::Dandelion, Item::Spines | Item::Hornets) => Joint(vec3(0.0, 0.0, 0.0), 0.88),
            (Seed::Coconut, Item::Spines) => Joint(vec3(0.0, 0.10, 0.34), 1.12),
            (Seed::Coconut, Item::Hornets) => Joint(vec3(0.0, 0.05, 0.10), 1.12),
            (Seed::Coconut, Item::Backthorn) => Joint(vec3(0.0, -0.05, 0.12), 1.05),
            (Seed::Coconut, Item::Lance) => Joint(vec3(0.0, 0.0, 0.16), 1.05),
            (Seed::Burr, Item::Spines) => Joint(vec3(0.0, 0.05, 0.18), 1.0),
            (Seed::Burr, Item::Hornets) => Joint(vec3(0.0, 0.0, 0.10), 1.0),
            (Seed::Burr, Item::Backthorn) => Joint(vec3(0.0, 0.0, 0.10), 1.0),
            _ => rest,
        }
    }

    /// For the screen where it is chosen: a sign, what it stands for, and how much of it there is.
    pub fn marks(self) -> [(&'static str, &'static str, u8); 4] {
        let n = self.nature();
        let mark = |better: f32| (3.0 + 3.2 * better.log2()).round().clamp(1.0, MARKS as f32) as u8;
        [("sign_wing", "SPEED", mark(n.speed)), ("sign_seed", "DODGING", mark(1.0 / n.size)), ("sign_heart", "BODY", mark(1.0 / n.hurt)), ("sign_shell", "SHIELD", mark(1.0 / n.heating))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::Gift;

    #[test]
    fn every_ship_is_better_at_something_and_worse_at_something_else() {
        assert_eq!(Seed::Samara.marks().map(|m| m.2), [3; 4]);
        for s in &SEEDS[1..] {
            let marks = s.marks().map(|m| m.2);
            assert!(marks.iter().any(|m| *m > 3) || s.hooks() > 0.0, "{s:?} has no reason to be flown: {marks:?}");
            assert!(marks.iter().any(|m| *m < 3), "{s:?} costs nothing: {marks:?}");
            assert!(marks.iter().sum::<u8>().abs_diff(12) <= 2, "{s:?} is out of balance: {marks:?}");
        }
    }

    #[test]
    fn the_first_ship_flies_as_it_always_has() {
        assert_eq!((Seed::default(), Seed::Samara.nature(), Seed::Samara.grip()), (Seed::Samara, Nature::default(), (1.0, 1.0)));
    }

    #[test]
    fn ships_grow_one_after_the_other() {
        assert!(Seed::default().needs(World::Living) == 0 && SEEDS.windows(2).all(|s| s[0].needs(World::Living) < s[1].needs(World::Living)));
        // Both worlds are long enough for all of them.
        assert!(World::ALL.iter().all(|w| SEEDS.iter().all(|s| s.needs(*w) < w.regions())));
    }

    #[test]
    fn gifts_leave_every_ship_flyable() {
        for s in SEEDS {
            for a in crate::design::GIFTS {
                let n = s.nature().with(&[a, Gift::Bark, Gift::Bones]);
                assert!(n.speed > 0.6 && n.speed < 1.8 && n.size < 1.5, "{s:?} with {a:?}: {n:?}");
            }
        }
    }

    #[test]
    fn hooks_reach_further_than_a_collision() {
        // `ram` counts from 0.55 around the ship.
        const { assert!(HOOKS > 0.55 + 1.5) };
    }

    #[test]
    fn names_and_words_fit_the_screen() {
        for s in SEEDS {
            assert_eq!(Seed::parse(s.key()), Some(s));
            assert!(s.terms().iter().all(|t| t.len() <= 38 && t.ends_with('.')), "{s:?}");
        }
    }
}
