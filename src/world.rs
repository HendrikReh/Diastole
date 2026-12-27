//! The two worlds of the game: everything that has another name, another body or another shot in the bionic one.
//! The rules in `design.rs` are the same for both. Regions count from 0 within their own world.

use bevy::{
    color::LinearRgba,
    math::{Vec2, vec2},
};

use crate::design::{Ammo, HALF_H, HALF_W, Kind, Level, REGIONS, TRENCH, levels, parse_level};

/// Where a flight takes place. The player chooses on the title screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum World {
    #[default]
    Living,
    /// A machine that calls itself the Unison has grown through everything alive, and makes it keep one time.
    Bionic,
}

/// What the interface says in one world.
pub struct Words {
    /// On the title screen: its name, and why anybody would fly there.
    pub name: &'static str,
    pub about: &'static str,
    pub path_opens: &'static str,
    pub region_done: &'static str,
    pub furious: &'static str,
    pub won: (&'static str, &'static str),
    pub lost: (&'static str, &'static str),
    /// What the ship has shot down, after a number.
    pub cleared: &'static str,
    /// Over the gifts, and in the high scores for whoever got to the end.
    pub grateful: &'static str,
    pub freed: &'static str,
    pub scores: &'static str,
}

const LIVING: Words = Words {
    name: "THE LIVING WORLD",
    about: "Something is choking its heart. Fly there.",
    path_opens: "THE PATH OPENS",
    region_done: "REGION HEALED",
    furious: "IT IS FURIOUS",
    won: ("THE HEART BEATS FREE", "Rain on the canopy, snow on the ridge. The world is breathing again."),
    lost: ("FALLEN", "Every seed that falls can grow. Try again."),
    cleared: "growths cleared",
    grateful: "THE LAND IS GRATEFUL",
    freed: "HEART FREED",
    scores: "Every great flight leaves a ring in the oldest tree.",
};

const BIONIC: Words = Words {
    name: "THE BIONIC WORLD",
    about: "One machine beats for all. Break the beat.",
    path_opens: "THE GATE OPENS",
    region_done: "REGION RELEASED",
    furious: "IT IS LOSING COUNT",
    won: ("THE BEAT IS BROKEN", "A million hearts start again, each at its own time."),
    lost: ("COUNTED IN", "One more wing for the Unison. Try again."),
    cleared: "parts taken out",
    grateful: "WHAT IS FREE IS GRATEFUL",
    freed: "BEAT BROKEN",
    scores: "Even here one tree still counts in rings.",
};

const LEVELS: [&str; 6] = [
    include_str!("../assets/levels/bionic/1_skin.txt"),
    include_str!("../assets/levels/bionic/2_mains.txt"),
    include_str!("../assets/levels/bionic/3_cradles.txt"),
    include_str!("../assets/levels/bionic/4_works.txt"),
    include_str!("../assets/levels/bionic/5_mind.txt"),
    include_str!("../assets/levels/bionic/6_engine.txt"),
];

/// Endings of the names of models that every region has its own of.
const LIVING_LANDS: [&str; REGIONS] = ["jungle", "swamp", "water", "desert", "mountain", "trench", "lava"];
pub const BIONIC_LANDS: [&str; 6] = ["skin", "mains", "cradle", "works", "mind", "engine"];

impl World {
    pub const ALL: [World; 2] = [World::Living, World::Bionic];

    /// Its name in options, settings and file names.
    pub fn key(self) -> &'static str {
        match self {
            World::Living => "living",
            World::Bionic => "bionic",
        }
    }

    pub fn parse(s: &str) -> Option<World> {
        Self::ALL.into_iter().find(|w| w.key() == s)
    }

    pub fn other(self) -> World {
        if self == World::Living { World::Bionic } else { World::Living }
    }

    pub fn words(self) -> &'static Words {
        match self {
            World::Living => &LIVING,
            World::Bionic => &BIONIC,
        }
    }

    pub fn levels(self) -> Vec<Level> {
        match self {
            World::Living => levels(),
            World::Bionic => LEVELS.iter().map(|s| parse_level(s).expect("built-in levels are covered by tests")).collect(),
        }
    }

    /// How many regions there are to fly over.
    pub fn regions(self) -> usize {
        match self {
            World::Living => LIVING_LANDS.len(),
            World::Bionic => BIONIC_LANDS.len(),
        }
    }

    /// No daylight gets there. The ship, its shield and its shots have to light the way.
    pub fn dark(self, region: usize) -> bool {
        self == World::Living && region == TRENCH
    }

    /// What a region is called in the names of its models.
    pub fn land(self, region: usize) -> &'static str {
        match self {
            World::Living => LIVING_LANDS[region.min(LIVING_LANDS.len() - 1)],
            World::Bionic => BIONIC_LANDS[region.min(BIONIC_LANDS.len() - 1)],
        }
    }

    /// The winged seed, or the same seed after the Unison took one of its wings.
    pub fn ship(self) -> &'static str {
        match self {
            World::Living => "samara",
            World::Bionic => "splinter",
        }
    }

    pub fn logo(self) -> &'static str {
        match self {
            World::Living => "logo",
            World::Bionic => "logo_bionic",
        }
    }

    /// The body of an enemy that comes in every region. Guns, guardians and bosses have one for each.
    pub fn body(self, kind: Kind) -> &'static str {
        if self == World::Living {
            return kind.stats().model;
        }
        match kind {
            Kind::Spore => "mite",
            Kind::Moth => "wiremoth",
            Kind::Dangler => "suture",
            Kind::Dart => "lancet",
            Kind::Puffball => "node",
            Kind::Gourd => "hauler",
            Kind::Bloom => "emitter",
            Kind::Bud => "satellite",
            _ => kind.stats().model,
        }
    }

    /// What blocks the way for a while: the plug that hides nectar, and the valve that opens with the beat.
    pub fn plug(self) -> &'static str {
        if self == World::Living { "scab" } else { "plug" }
    }

    pub fn valve(self) -> &'static str {
        if self == World::Living { "valve" } else { "shutter" }
    }

    /// Name shown in the shop's forecast of the stretch ahead.
    pub fn label(self, kind: Kind) -> &'static str {
        if self == World::Living {
            return kind.label();
        }
        match kind {
            Kind::Spore => "mites",
            Kind::Moth => "wire moths",
            Kind::Dangler => "sutures",
            Kind::Dart => "lancets",
            Kind::Puffball => "nodes",
            Kind::Gourd => "haulers",
            Kind::Bloom => "emitters",
            Kind::Spitter => "guns on the walls",
            _ => "something large",
        }
    }

    /// What it throws in a region. Every kind has its own, so that a shot tells where it came from.
    pub fn ammo(self, kind: Kind, region: usize) -> Option<Ammo> {
        if self == World::Living {
            return kind.ammo(region);
        }
        let region = region.min(5);
        Some(match kind {
            Kind::Moth => Ammo::Filing,
            Kind::Dangler => Ammo::Stitch,
            Kind::Puffball => Ammo::Pulse,
            Kind::Gourd => Ammo::Slug,
            Kind::Bloom => Ammo::Arc,
            Kind::Spitter => [Ammo::Rivet, Ammo::Coolant, Ammo::Larva, Ammo::Slag, Ammo::Glyph, Ammo::Tooth][region],
            Kind::Matron => Ammo::Lens(region),
            Kind::Bud => Ammo::Mote(region),
            Kind::MawCore | Kind::Sac | Kind::CapCore | Kind::Puff | Kind::HeartCore | Kind::Club => [Ammo::Glance, Ammo::Dose, Ammo::Clamp, Ammo::Cog, Ammo::Word, Ammo::Tick][region],
            Kind::Spore | Kind::Dart | Kind::Lure | Kind::Bell | Kind::ChainHead => return None,
        })
    }

    /// Whether waves are tied to one of their own, which keeps the time for all of them.
    pub fn tied(self) -> bool {
        self == World::Bionic
    }
}

/// The light that runs through everything in a region of the bionic world.
pub fn accent(region: usize) -> LinearRgba {
    let (r, g, b) = [(0.22, 1.0, 0.10), (1.0, 0.07, 0.05), (0.04, 0.86, 0.74), (1.0, 0.30, 0.03), (0.38, 0.22, 1.0), (0.72, 0.88, 1.0)][region.min(5)];
    LinearRgba::rgb(r, g, b)
}

// --- waves in unison -----------------------------------------------------------

/// Fewer than this are not tied together.
pub const CHOIR: u32 = 3;
/// Seconds from one shared shot to the next. In every region the Unison counts a little faster.
pub fn beat(region: usize) -> f32 {
    2.5 - 0.12 * region as f32
}

/// Which member of a wave keeps the time: the one in the middle, so that it is neither the first nor the last to come.
pub fn keeper(count: u32) -> Option<u32> {
    (count >= CHOIR).then_some(count / 2)
}

// --- great attacks of the bionic bosses ------------------------------------------

/// How fast the gaze of the Unblinking follows a ship, in radians per second. The slowest ship is faster than that.
pub const GAZE_TURN: f32 = 0.40;
pub const GAZE_BURN: f32 = 2.8;
/// How long the bars of a lattice are shown before they burn, and how long from one set to the next.
pub const LATTICE_TELL: f32 = 1.15;
pub const LATTICE_BURN: f32 = 0.45;
pub const LATTICE_STEP: f32 = 1.05;
/// Half the thickness of a bar.
pub const BAR: f32 = 0.42;

/// The bars of one set, from one edge to the other: where each starts and its direction in radians. One goes right through
/// the ship, so it has to move, and there is room on both sides.
pub fn lattice(ship: Vec2, upright: bool) -> Vec<(Vec2, f32)> {
    let (at, gap, half) = if upright { (ship.x, 8.5, HALF_W) } else { (ship.y, 7.0, HALF_H) };
    (-6..=6)
        .map(|k| at + k as f32 * gap)
        .filter(|p| p.abs() < half - 0.4)
        .map(|p| if upright { (vec2(p, HALF_H + 2.0), -std::f32::consts::FRAC_PI_2) } else { (vec2(-HALF_W - 3.0, p), 0.0) })
        .collect()
}

/// Half the width of the gap in a surge from the side, and how fast it comes.
pub const SURGE_GAP: f32 = 2.9;
pub const SURGE_SPEED: f32 = 7.5;
pub const SURGE_EVERY: f32 = 1.7;

/// The heights of a wall of shots that comes from the side, with one gap around `gap`.
pub fn surge(gap: f32) -> Vec<f32> {
    let n = 18;
    (0..n).map(|i| (i as f32 / (n - 1) as f32 * 2.0 - 1.0) * (HALF_H - 0.3)).filter(|y| (y - gap).abs() > SURGE_GAP).collect()
}

/// Where the next gap of a surge opens. It stays in the lower part, away from the boss. `roll` is random, 0 to 1.
pub fn next_height(gap: f32, roll: f32) -> f32 {
    let step = 3.0 + 3.0 * (roll * 2.0).fract();
    let to = gap + if roll < 0.5 { step } else { -step };
    if (-9.0..=1.0).contains(&to) { to } else { gap - (to - gap) }.clamp(-9.0, 1.0)
}

/// Seconds after which an echo bursts where the ship was, and into how many.
pub const ECHO_LAG: f32 = 1.0;
pub const ECHO_EVERY: f32 = 0.42;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::{Loadout, SHIP_R, forecast};

    #[test]
    fn a_world_is_found_by_its_key() {
        for w in World::ALL {
            assert_eq!(World::parse(w.key()), Some(w));
            assert!(w.other() != w && w.other().other() == w);
            assert!(w.words().about.len() < 60 && w.words().about.ends_with('.'));
        }
        assert_eq!(World::parse("other"), None);
        assert!(World::ALL.iter().all(|w| w.levels().len() == w.regions()));
    }

    #[test]
    fn worlds_share_no_region_and_no_shot() {
        let titles: Vec<String> = World::ALL.iter().flat_map(|w| w.levels()).map(|l| l.title).collect();
        assert!((0..titles.len()).all(|i| !titles[..i].contains(&titles[i])), "{titles:?}");
        let kinds = [Kind::Moth, Kind::Dangler, Kind::Puffball, Kind::Gourd, Kind::Bloom, Kind::Spitter, Kind::Matron, Kind::Bud, Kind::MawCore];
        for region in 0..World::Bionic.regions() {
            for k in kinds {
                assert_ne!(World::Living.ammo(k, region), World::Bionic.ammo(k, region), "{k:?}");
            }
        }
    }

    #[test]
    fn the_forecast_names_every_enemy() {
        for w in World::ALL {
            for l in w.levels() {
                let (kinds, _) = forecast(&l.rows);
                assert!(!kinds.is_empty() && kinds.iter().all(|k| w.label(*k) != "something large"), "{}", l.title);
            }
        }
    }

    #[test]
    fn a_wave_has_one_keeper_and_it_is_not_the_first() {
        assert_eq!([1, 2, 3, 4, 5, 9].map(keeper), [None, None, Some(1), Some(2), Some(2), Some(4)]);
    }

    /// Even the slowest ship gets out of the way of everything the bosses of this world do.
    #[test]
    fn the_great_attacks_can_be_escaped() {
        let speed = Loadout::default().speed();
        assert!(GAZE_TURN * 15.0 < speed, "the gaze keeps up with the ship");
        assert!(LATTICE_TELL * speed > BAR + SHIP_R + 1.0, "no time to leave a bar");
        assert!(ECHO_LAG * speed > 4.0 * SHIP_R, "no time to leave an echo");
        let (mut gap, mut seen) = (-6.0, vec![]);
        for i in 0..60 {
            let to = next_height(gap, (i as f32 * 0.618).fract());
            assert!((to - gap).abs() < SURGE_EVERY * speed && (to - gap).abs() > 0.4, "from {gap} to {to}");
            assert!((-9.0..=1.0).contains(&to));
            assert!(surge(to).iter().all(|y| (y - to).abs() > SHIP_R && y.abs() < HALF_H) && surge(to).len() > 8);
            gap = to;
            seen.push(to);
        }
        assert!(seen.iter().any(|y| *y > -2.0) && seen.iter().any(|y| *y < -7.0), "the gap wanders");
    }

    #[test]
    fn a_lattice_leaves_room_between_its_bars() {
        for ship in [vec2(0.0, -8.0), vec2(-20.0, -11.0), vec2(17.0, 3.0)] {
            for upright in [true, false] {
                let bars = lattice(ship, upright);
                assert!(bars.len() >= 3, "{ship} {upright}: only {}", bars.len());
                let along: Vec<f32> = bars.iter().map(|(from, _)| if upright { from.x } else { from.y }).collect();
                assert!(along.windows(2).all(|w| w[1] - w[0] > 2.0 * (BAR + SHIP_R) + 3.0));
                assert!(bars.iter().all(|(from, _)| from.x.abs() > HALF_W || from.y.abs() > HALF_H), "bars start outside the field");
            }
        }
    }
}
