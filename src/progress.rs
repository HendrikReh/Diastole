//! Which regions the player has finished. Only those can be chosen in the overview, unless god mode is on.

use bevy::prelude::*;

use crate::{
    Options,
    catalogue::{Region, RegionId},
    scores::{self, Scores},
    seed::Seed,
    storage::{self, Save},
    world::World,
};

/// A line for each world with the names of its lands, so that the order of the regions may change.
const FILE: Save = Save::new("regions.txt", |text| {
    let known = parse(text).len();
    let listed = text.lines().map(|l| l.split_once('=').map_or(1, |(_, lands)| lands.split_whitespace().count())).sum::<usize>();
    storage::quality((0..listed).map(|i| i < known))
});

#[derive(Resource, Default)]
pub struct Progress {
    finished: Vec<RegionId>,
    /// The autopilot plays along, but nothing it does is kept.
    keep: bool,
}

impl Progress {
    fn load(demo: bool) -> Self {
        if demo {
            return Self::default();
        }
        let mut p = Progress { finished: FILE.read().map_or(vec![], |t| parse(&t)), keep: true };
        // Flights from before this file was kept have left their mark in the high scores.
        for world in World::ALL {
            p.import(world.route(), Scores::load(false, world).furthest());
        }
        p
    }

    fn import(&mut self, route: &[Region], finished: usize) {
        for region in route.iter().filter(|r| r.slot < finished) {
            self.add(region.id);
        }
    }

    fn add(&mut self, id: RegionId) -> bool {
        let new = !self.finished.contains(&id);
        if new {
            self.finished.push(id);
        }
        new
    }

    /// Whether a ship has grown: the boss it waits for has fallen, no matter in which world.
    pub fn grown(&self, seed: Seed) -> bool {
        World::ALL.into_iter().any(|world| seed.unlock(world).is_none_or(|id| self.finished.contains(&id)))
    }

    /// The boss of a region is beaten. Says whether that opens something, which the first region always was.
    pub fn finish(&mut self, world: World, region: usize) -> bool {
        let new = self.add(world.region(region).id);
        if new && self.keep {
            FILE.write(&self.write());
        }
        new && region > 0
    }

    /// Whether a flight can begin there. Every flight can begin in the first region.
    pub fn open(&self, world: World, region: usize, god: bool) -> bool {
        god || region == 0 || self.finished.contains(&world.region(region).id)
    }

    fn write(&self) -> String {
        World::ALL.map(|w| format!("{} ={}\n", w.key(), self.finished.iter().filter_map(|id| w.route().iter().find(|r| r.id == *id)).map(|r| format!(" {}", r.key)).collect::<String>())).concat()
    }
}

/// What it does not understand is left out.
fn parse(text: &str) -> Vec<RegionId> {
    text.lines()
        .filter_map(|l| l.split_once('='))
        .filter_map(|(w, lands)| World::parse(w.trim()).map(|w| (w, lands)))
        .flat_map(|(w, lands)| lands.split_whitespace().filter_map(move |l| w.route().iter().find(|r| r.key == l).map(|r| r.id)))
        .collect()
}

pub fn plugin(app: &mut App) {
    let demo = app.world().get_resource::<Options>().is_some_and(|o| o.demo);
    app.insert_resource(Progress::load(demo));
}

/// How many regions a flight has finished that ended with this number in the table.
pub fn finished_by(world: World, place: u8) -> usize {
    if place == scores::FREED {
        // Old victories predate any future additions to either campaign.
        return match world { World::Living => 7, World::Bionic => 6 };
    }
    world.by_place(place).map_or(0, |r| r.slot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{design::{RIDGE, TRENCH}, seed::SEEDS};

    #[test]
    fn only_finished_regions_are_open() {
        let mut p = Progress::default();
        let open = |p: &Progress, god| (0..World::Living.regions()).filter(|r| p.open(World::Living, *r, god)).collect::<Vec<_>>();
        assert_eq!(open(&p, false), [0], "a new player starts at the beginning");
        assert_eq!(open(&p, true).len(), World::Living.regions(), "god mode opens all of them");
        assert_eq!([0, 1, 1].map(|r| p.finish(World::Living, r)), [false, true, false], "only the first time is news");
        assert_eq!(open(&p, false), [0, 1], "getting to a region is not enough");
        assert!(!p.open(World::Bionic, 1, false), "each world has its own");
    }

    #[test]
    fn ships_grow_when_their_boss_falls() {
        let mut p = Progress::default();
        let grown = |p: &Progress| SEEDS.map(|s| p.grown(s));
        assert_eq!(grown(&p), [true, false, false, false], "the first one is there from the start");
        p.finish(World::Living, 0);
        p.finish(World::Living, 1);
        assert_eq!(grown(&p), [true, true, false, false]);
        p.finish(World::Bionic, 2);
        assert_eq!(grown(&p), [true, true, true, false], "it does not matter in which world");
        p.finish(World::Living, 4);
        assert_eq!(grown(&p), [true; 4]);
    }

    #[test]
    fn the_file_survives_damage() {
        let mut p = Progress::default();
        [(World::Living, 0), (World::Living, TRENCH), (World::Bionic, 4)].into_iter().for_each(|(w, r)| _ = p.finish(w, r));
        assert_eq!(p.write(), "living = jungle trench\nbionic = mind\n");
        assert_eq!(parse(&p.write()), p.finished);
        assert_eq!(parse("living = moon swamp\nsky = jungle\nrubbish\nbionic =\n"), [RegionId::Wood]);
    }

    #[test]
    fn v03_history_opens_regions_without_a_qualifying_score() {
        storage::scratch_profile(|dir| {
            std::fs::write(dir.join("regions.txt"), "living = lava\nbionic = cradle\n").unwrap();
            let p = Progress::load(false);
            assert_eq!(p.finished, [RegionId::Lava, RegionId::Cradles]);
            assert!(p.grown(Seed::Burr) && !p.grown(Seed::Coconut));
        });
    }

    #[test]
    fn reordering_preserves_legacy_unlocks_and_ships() {
        for world in World::ALL {
            let mut reversed = world.route().to_vec();
            reversed.reverse();
            for place in [1, 2, 3, 4, 5, 6, scores::FREED, 8, 99] {
                let mut original = Progress::default();
                let mut changed = Progress::default();
                let count = finished_by(world, place);
                original.import(world.route(), count);
                changed.import(&reversed, count);
                assert_eq!(SEEDS.map(|seed| original.grown(seed)), SEEDS.map(|seed| changed.grown(seed)));
                assert_eq!(changed.finished.len(), count);
                for region in world.route() {
                    assert_eq!(original.finished.contains(&region.id), changed.finished.contains(&region.id));
                }
                assert_eq!(parse(&changed.write()), changed.finished);
            }
        }
    }

    /// The number in the table is where a flight ended, so that region itself was not finished.
    #[test]
    fn old_flights_open_what_they_had_finished() {
        let at = |region| World::Living.region(region).place;
        assert_eq!([at(0), at(RIDGE), at(TRENCH), scores::FREED].map(|p| finished_by(World::Living, p)), [0, RIDGE, TRENCH, World::Living.regions()]);
        assert_eq!((finished_by(World::Bionic, scores::FREED), finished_by(World::Bionic, 99)), (World::Bionic.regions(), 0));
    }
}
