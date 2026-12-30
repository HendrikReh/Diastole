//! Compatibility witnesses independent of today's order and display text.

use super::*;
use crate::{design::{GIFTS, ITEMS, Kind, parse_level}, scores::FREED, seed::SEEDS};
use std::collections::HashSet;

// The sequence here is the original save and recording order, including the later insertion of the Trench.
type Identity = (RegionId, &'static str, u8, BossId);

const OLD_LIVING: &[Identity] = &[
    (RegionId::Canopy, "jungle", 1, BossId::Sunmaw),
    (RegionId::Wood, "swamp", 2, BossId::PaleCap),
    (RegionId::Reef, "water", 3, BossId::Lotus),
    (RegionId::Desert, "desert", 4, BossId::OldBones),
    (RegionId::Ridge, "mountain", 5, BossId::FrostBloom),
    (RegionId::Trench, "trench", 8, BossId::LongChain),
    (RegionId::Lava, "lava", 6, BossId::Heart),
];
const OLD_BIONIC: &[Identity] = &[
    (RegionId::Skin, "skin", 1, BossId::Unblinking),
    (RegionId::Mains, "mains", 2, BossId::Siphon),
    (RegionId::Cradles, "cradle", 3, BossId::Midwife),
    (RegionId::Works, "works", 4, BossId::Millwheel),
    (RegionId::Mind, "mind", 5, BossId::Choir),
    (RegionId::Engine, "engine", 6, BossId::Metronome),
];

fn keys(names: impl IntoIterator<Item = &'static str>) -> bool {
    let mut seen = HashSet::new();
    names.into_iter().all(|name| !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_') && seen.insert(name))
}

fn identities(world: World, route: &[Region]) -> bool {
    let old = match world { World::Living => OLD_LIVING, World::Bionic => OLD_BIONIC };
    let (mut ids, mut codes, mut bosses, mut slots) = (HashSet::new(), HashSet::new(), HashSet::new(), HashSet::new());
    keys(route.iter().map(|r| r.key)) && route.iter().all(|r| {
        ids.insert(r.id) && bosses.insert(r.boss) && slots.insert(r.slot) && r.slot < route.len()
            && codes.insert(r.place) && r.place != FREED && r.place != 0
    }) && old.iter().enumerate().all(|(slot, expected)| {
        route.iter().any(|r| r.slot == slot && (r.id, r.key, r.place, r.boss) == *expected)
    })
}

#[test]
fn permanent_keys_are_unique_and_nonempty() {
    assert!(keys(World::ALL.map(World::key)));
    assert!(keys(SEEDS.map(crate::seed::Seed::key)));
    assert!(keys(ITEMS.map(crate::design::Item::key)));
    assert!(keys(GIFTS.map(crate::design::Gift::key)));
    use Kind::*;
    let kinds = [Spore, Moth, Dangler, Dart, Puffball, Gourd, Bloom, Spitter, Matron, Bud, Sac, MawCore, CapCore, Puff, Club, HeartCore, Lure, Bell, ChainHead];
    assert!(keys(kinds.map(Kind::key)));
    assert!(keys(World::ALL.into_iter().flat_map(World::route).map(|r| r.key)));
    assert!(!keys(["", "one"]) && !keys(["one", "one"]));
    assert_eq!(FREED, 7);
}

#[test]
fn reorder_and_retitle_preserve_identity_and_attacks() {
    for world in World::ALL {
        let mut route = world.route().to_vec();
        route.reverse();
        assert!(identities(world, &route));
        for r in &route {
            let previous = world.by_place(r.place).unwrap();
            let renamed = r.text.replacen(&parse_level(r.text).unwrap().title, "New title", 1);
            assert_eq!(parse_level(&renamed).unwrap().title, "New title");
            assert_eq!((r.key, r.id, r.boss), (previous.key, previous.id, previous.boss));
            for n in 0..10 {
                assert_eq!(r.boss.attack(n), previous.boss.attack(n));
            }
        }
        let mut bad = route.clone();
        bad[1].key = bad[0].key;
        assert!(!identities(world, &bad));
        bad = route.clone();
        bad[1].place = FREED;
        assert!(!identities(world, &bad));
        bad = route.clone();
        bad[1].boss = bad[0].boss;
        assert!(!identities(world, &bad));
        assert!(!identities(world, &route[1..]));
    }
}

fn references(r: &Region, models: &HashSet<&str>) -> Result<(), String> {
    let level = parse_level(r.text)?;
    if level.title.is_empty() || r.about.is_empty() || r.walls.is_empty() {
        return Err(format!("{} has incomplete level data", r.key));
    }
    let mut scene = crate::scene::models(r.id);
    let land = scene.next().unwrap();
    if land != format!("land_{}", r.key) || r.gun != format!("gun_{}", r.key)
        || r.walls.iter().enumerate().any(|(i, m)| *m != format!("wall_{}_{i}", r.key))
    {
        return Err(format!("wrong model key for {}", r.key));
    }
    for model in [land, r.gun].into_iter().chain(scene).chain(r.boss.models()).chain(r.walls.iter().copied()) {
        if !models.contains(model) {
            return Err(format!("{} needs unregistered model {model}", r.key));
        }
    }
    Ok(())
}

#[test]
fn generated_sets_follow_the_region_in_either_order() {
    let models: HashSet<_> = crate::art::models().collect();
    assert_eq!(models.len(), crate::art::models().count());
    for w in World::ALL {
        for name in SEEDS.map(|seed| seed.model(w)).into_iter().chain([w.bud(), w.turret(), w.valve(), w.plug()]) {
            assert!(models.contains(name), "{name}");
        }
        let mut route = w.route().to_vec();
        for _ in 0..2 {
            assert!(identities(w, &route));
            for r in &route {
                references(r, &models).unwrap();
                let guardian = if w == World::Living { "matron" } else { "warden" };
                assert_eq!(r.boss.models().next().unwrap(), format!("{guardian}_{}", r.key));
                assert_eq!(crate::voice::Say::boss(r).0, format!("boss_{}", r.slot + 1));
                assert_eq!(r.drop, format!("drop_{}", r.key));
                assert_eq!(r.covers, ["tune_", "tune_boss_"].map(|s| format!("{s}{}", r.key)));
                assert_eq!(r.music.0, format!("music_{}", r.key));
                assert_eq!(r.music.1, format!("music_boss_{}", r.key));
            }
            route.reverse();
        }
        let mut bad = route[0];
        bad.gun = route[1].gun;
        assert!(references(&bad, &models).is_err());
        bad = route[0];
        bad.text = "........... absent sine 3 0";
        assert!(references(&bad, &models).is_err());
        let mut missing = models.clone();
        missing.remove(route[0].boss.models().next().unwrap());
        assert!(references(&route[0], &missing).is_err());
        assert_eq!(w.ammo(Kind::Spitter, w.regions()), None);
    }
}

#[test]
fn attacks_are_explicit_including_both_finales() {
    use crate::boss::Great::*;
    for (old, ordinary, finale) in [
        (OLD_LIVING, &[Rays, Seeds, Tide, Lunge, Cage, Noose][..], [Rays, Tide, Cage, Noose, Seeds]),
        (OLD_BIONIC, &[Gaze, Surge, Brood, Lattice, Echo][..], [Lattice, Surge, Echo, Gaze, Brood]),
    ] {
        for (slot, &(_, _, _, boss)) in old.iter().enumerate() {
            for turn in 0..10 {
                assert_eq!(boss.attack(turn), ordinary.get(slot).copied().unwrap_or(finale[turn % finale.len()]));
            }
        }
    }
}

#[test]
fn wave_keys_resolve_to_registered_models_and_rules() {
    use crate::design::{Cue, FLIERS};
    let models: HashSet<_> = crate::art::models().collect();
    assert!(keys(FLIERS.iter().map(|f| f.machine)));
    for &flier in FLIERS {
        assert!(FLIERS.iter().all(|other| other.kind.key() != flier.machine));
        let level = parse_level(&format!("........... {} vee 3 0", flier.machine)).unwrap();
        assert!(matches!(level.rows[0].cues[..], [Cue::Wave { flier: f, .. }] if f == flier));
        for w in World::ALL {
            assert!(models.contains(w.flier(flier)));
            assert!(flier.kind.stats().hp > 0.0);
            assert_eq!(w.ammo(flier.kind, 0).is_some(), !matches!(flier.kind, Kind::Spore | Kind::Dart));
        }
    }
}
