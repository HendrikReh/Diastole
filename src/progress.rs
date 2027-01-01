//! Which regions the player has finished. Only those can be chosen in the overview, unless god mode is on.

use bevy::prelude::*;

use crate::{
    Options,
    catalogue::{Region, RegionId},
    scores::{self, Scores},
    seed::Seed,
    storage::{self, Quality, Save, Source},
    world::World,
};

const LEGACY: Save = Save::new("regions.txt", |text| {
    let mut valid = vec![];
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let Some((world, keys)) = line.split_once('=').and_then(|(w, keys)| World::parse(w.trim()).map(|w| (w, keys))) else {
            valid.push(false);
            continue;
        };
        if keys.trim().is_empty() {
            valid.push(true);
        }
        valid.extend(keys.split_whitespace().map(|key| world.route().iter().any(|r| r.key == key)));
    }
    storage::quality(valid)
});

const FILE: Save = Save::new("regions.json", |text| decode(text).map_or_else(|q| q, |(_, q)| q));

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
        let finished = FILE.import(Self::legacy).and_then(|text| decode(&text).ok()).map_or_else(Vec::new, |(ids, _)| ids);
        Self { finished, keep: true }
    }

    fn legacy() -> Option<String> {
        let mut progress = Self::default();
        match LEGACY.legacy() {
            Source::Present(text) => {
                for id in parse(&text) {
                    progress.add(id);
                }
            }
            // Only a profile without a history needs reconstruction. Never consult a new leaderboard here.
            Source::Missing => {
                let mut found = false;
                for world in World::ALL {
                    if let Some(count) = Scores::legacy_progress(world) {
                        progress.import(world.route(), count);
                        found = true;
                    }
                }
                if !found {
                    return None;
                }
            }
            Source::Unavailable => return None,
        }
        Some(progress.write())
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
        let finished: Vec<_> = self.finished.iter().map(|id| {
            let (world, region) = World::ALL.into_iter().find_map(|w| w.route().iter().find(|r| r.id == *id).map(|r| (w, r))).expect("registered region");
            serde_json::json!({"world": world.key(), "region": region.key})
        }).collect();
        storage::pretty(serde_json::json!({"version": storage::VERSION, "finished": finished}))
    }
}

fn decode(text: &str) -> Result<(Vec<RegionId>, Quality), Quality> {
    let doc = storage::document(text)?;
    let rows = doc["finished"].as_array().ok_or(Quality::Broken)?;
    let mut finished = vec![];
    for row in rows {
        if let Some(world) = row["world"].as_str().and_then(World::parse)
            && let Some(region) = world.route().iter().find(|r| row["region"] == r.key)
            && !finished.contains(&region.id)
        {
            finished.push(region.id);
        }
    }
    let quality = if finished.len() == rows.len() { Quality::Good } else if finished.is_empty() { return Err(Quality::Broken) } else { Quality::Partial };
    Ok((finished, quality))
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
    use crate::{design::{RIDGE, TRENCH}, seed::SEEDS, storage::damage::{document, mostly, object}};
    use proptest::{collection::vec, prelude::{Just, Strategy, prop_oneof}, proptest, sample::select};
    use serde_json::Value;

    fn places() -> impl Strategy<Value = (World, &'static str)> {
        select(World::ALL.into_iter().flat_map(|w| w.route().iter().map(move |r| (w, r.key))).collect::<Vec<_>>())
    }

    fn rows() -> impl Strategy<Value = Value> {
        places().prop_flat_map(|(world, key)| (mostly(Just(world.key().into())), mostly(Just(key.into())))).prop_map(|(world, region)| object([("world", world), ("region", region)]))
    }

    /// No region counts twice, and what was read can be kept.
    fn sound(finished: Vec<RegionId>) {
        assert!((1..finished.len()).all(|i| !finished[..i].contains(&finished[i])), "{finished:?}");
        let p = Progress { finished, keep: false };
        if !p.finished.is_empty() {
            assert_eq!(decode(&p.write()), Ok((p.finished.clone(), Quality::Good)));
        }
    }

    proptest! {
        #[test]
        fn a_damaged_history_opens_only_what_it_names(text in document("finished", Just(Value::Null), rows())) {
            if let Ok((finished, _)) = decode(&text) {
                let doc: Value = serde_json::from_str(&text).unwrap();
                for id in &finished {
                    let (world, key) = World::ALL.into_iter().find_map(|w| w.route().iter().find(|r| r.id == *id).map(|r| (w.key(), r.key))).unwrap();
                    assert!(doc["finished"].as_array().unwrap().iter().any(|row| row["world"] == world && row["region"] == key), "{key} in {world}");
                }
                sound(finished);
            }
        }

        #[test]
        fn an_old_history_comes_over_without_repeats(lines in vec(prop_oneof![9 => (places(), vec(places(), 0..5)).prop_map(|((world, key), more)| format!("{} = {key} {}", world.key(), more.iter().map(|m| m.1).collect::<Vec<_>>().join(" "))), 1 => ".{0,30}"], 0..5)) {
            let mut p = Progress::default();
            parse(&lines.join("\n")).into_iter().for_each(|id| _ = p.add(id));
            sound(p.finished);
        }
    }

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
        assert_eq!(parse("living = jungle trench\nbionic = mind\n"), p.finished);
        assert_eq!(decode(&p.write()).unwrap().0, p.finished);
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
    fn legacy_scores_cannot_override_history_or_invent_a_victory() {
        for (history, place) in [(Some("living = swamp\nbionic =\n"), 7), (None, 99)] {
            storage::scratch_profile(|dir| {
                if let Some(text) = history {
                    std::fs::write(dir.join("regions.txt"), text).unwrap();
                }
                std::fs::write(dir.join("scores.txt"), format!("900000\t{place}\t100\tASH\t+\n")).unwrap();
                let p = Progress::load(false);
                assert!(!p.grown(Seed::Coconut));
                assert_eq!(p.finished.contains(&RegionId::Wood), history.is_some());
            });
        }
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
                assert_eq!(decode(&changed.write()).unwrap().0, changed.finished);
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
