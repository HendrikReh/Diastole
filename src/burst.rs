//! What things are made of, and how that looks when it is struck or bursts. Plain data, tested here; `fx.rs` acts it out.
//!
//! Every creature, wall and weapon has a [`Make`]: colours, the pieces that fly off, and at least three looks, which take turns.

use bevy::math::{Vec3, vec3};

use crate::{
    design::{Kind, REGIONS, SHIELD_TINTS},
    seed::Seed,
    world::{World, accent},
};

/// Flat drawings of light, each a function in `fx.wesl`, in the same order as the cases there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// The first instant, white hot.
    Flash,
    /// A flower that opens and withers.
    Bloom,
    /// A liquid crown with drops at its ends.
    Splash,
    /// A cloud of dust or spores.
    Puff,
    /// Frost that shoots out in needles.
    Crystal,
    /// Roots or vessels that branch outwards.
    Roots,
    /// Something thin that burns away from the middle.
    Burn,
    /// A wave in a membrane.
    Ring,
    /// Needles thrown back towards whoever shot.
    Prick,
    /// What bounces off something hard.
    Glance,
    /// Where the laser cooks.
    Sizzle,
    /// Seeds in the spiral of a sunflower.
    Seeds,
    /// The ghost of a moth.
    Wings,
    /// The print that a mushroom leaves.
    Gills,
    Bubbles,
    /// A shell that comes apart.
    Crack,
    /// Needles in every direction.
    Burr,
    // What machines burst into.
    /// A discharge that jumps from place to place.
    Arc,
    /// The blades of a shutter that fly open.
    Iris,
    /// A field of cells that go out one by one.
    Cells,
    /// Sparks of steel, which fork at their ends.
    Weld,
    /// A wheel that turns two more teeth and breaks.
    Cog,
    /// The face of a clock that stops.
    Dial,
}

impl Shape {
    #[cfg(test)]
    const ALL: [Shape; 23] = [
        Shape::Flash, Shape::Bloom, Shape::Splash, Shape::Puff, Shape::Crystal, Shape::Roots, Shape::Burn, Shape::Ring, Shape::Prick, Shape::Glance,
        Shape::Sizzle, Shape::Seeds, Shape::Wings, Shape::Gills, Shape::Bubbles, Shape::Crack, Shape::Burr,
        Shape::Arc, Shape::Iris, Shape::Cells, Shape::Weld, Shape::Cog, Shape::Dial,
    ];
}

/// Colours of light.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tint {
    Rose,
    Magenta,
    Violet,
    Gold,
    Orange,
    Lime,
    Leaf,
    Teal,
    Sky,
    Frost,
    Moon,
    Cream,
    Dust,
    Blood,
    Fire,
    Steel,
    /// Burnt oil, with a sheen on it.
    Oil,
    /// Metal hot enough to melt.
    Spark,
    /// The shield’s own five, from cold to bursting.
    Shield(u8),
    /// The light of a region of the bionic world.
    Signal(u8),
}

/// How many colours there are besides those of the shield and the signals.
const PLAIN: usize = 18;
pub const TINTS: usize = PLAIN + SHIELD_TINTS.len() + crate::catalogue::BIONIC.len();

impl Tint {
    const PLAIN: [Tint; PLAIN] = [
        Tint::Rose, Tint::Magenta, Tint::Violet, Tint::Gold, Tint::Orange, Tint::Lime, Tint::Leaf, Tint::Teal, Tint::Sky, Tint::Frost,
        Tint::Moon, Tint::Cream, Tint::Dust, Tint::Blood, Tint::Fire, Tint::Steel, Tint::Oil, Tint::Spark,
    ];

    pub fn all() -> [Tint; TINTS] {
        std::array::from_fn(|i| match (i.checked_sub(PLAIN), i.checked_sub(PLAIN + SHIELD_TINTS.len())) {
            (_, Some(region)) => Tint::Signal(region as u8),
            (Some(heat), _) => Tint::Shield(heat as u8),
            _ => Self::PLAIN[i],
        })
    }

    /// Its row in the shader’s table.
    pub fn row(self) -> usize {
        match self {
            Tint::Shield(i) => PLAIN + (i as usize).min(SHIELD_TINTS.len() - 1),
            Tint::Signal(r) => PLAIN + SHIELD_TINTS.len() + (r as usize).min(crate::catalogue::BIONIC.len() - 1),
            t => Self::PLAIN.iter().position(|p| *p == t).unwrap_or(0),
        }
    }

    /// The colour of a shield that hot.
    pub fn shield(heat: f32) -> Tint {
        Tint::Shield((heat.clamp(0.0, 1.0) * (SHIELD_TINTS.len() - 1) as f32).round() as u8)
    }

    /// Where it is hottest, the colour itself, and where it is in shade.
    pub fn rgb(self) -> [Vec3; 3] {
        let three = |hot, main, deep| [hot, main, deep];
        match self {
            Tint::Rose => three(vec3(1.0, 0.72, 0.72), vec3(1.0, 0.16, 0.30), vec3(0.30, 0.02, 0.09)),
            Tint::Magenta => three(vec3(1.0, 0.55, 0.88), vec3(0.88, 0.05, 0.42), vec3(0.22, 0.0, 0.14)),
            Tint::Violet => three(vec3(0.88, 0.66, 1.0), vec3(0.52, 0.13, 1.0), vec3(0.11, 0.02, 0.28)),
            Tint::Gold => three(vec3(1.0, 0.90, 0.50), vec3(1.0, 0.50, 0.06), vec3(0.32, 0.10, 0.01)),
            Tint::Orange => three(vec3(1.0, 0.70, 0.26), vec3(1.0, 0.25, 0.025), vec3(0.28, 0.04, 0.0)),
            Tint::Lime => three(vec3(0.94, 1.0, 0.55), vec3(0.42, 0.90, 0.06), vec3(0.07, 0.22, 0.01)),
            Tint::Leaf => three(vec3(0.68, 0.95, 0.34), vec3(0.14, 0.52, 0.07), vec3(0.02, 0.11, 0.02)),
            Tint::Teal => three(vec3(0.66, 1.0, 0.92), vec3(0.05, 0.80, 0.64), vec3(0.0, 0.17, 0.17)),
            Tint::Sky => three(vec3(0.70, 0.88, 1.0), vec3(0.12, 0.42, 1.0), vec3(0.02, 0.07, 0.28)),
            Tint::Frost => three(vec3(0.94, 0.99, 1.0), vec3(0.28, 0.66, 1.0), vec3(0.04, 0.18, 0.46)),
            Tint::Moon => three(vec3(0.94, 0.97, 1.0), vec3(0.45, 0.64, 1.0), vec3(0.06, 0.09, 0.24)),
            Tint::Cream => three(vec3(1.0, 0.95, 0.80), vec3(1.0, 0.74, 0.40), vec3(0.36, 0.17, 0.05)),
            Tint::Dust => three(vec3(1.0, 0.86, 0.60), vec3(0.72, 0.44, 0.22), vec3(0.22, 0.11, 0.05)),
            Tint::Blood => three(vec3(1.0, 0.46, 0.34), vec3(0.88, 0.03, 0.045), vec3(0.17, 0.0, 0.01)),
            Tint::Fire => three(vec3(1.0, 0.86, 0.36), vec3(1.0, 0.20, 0.015), vec3(0.10, 0.012, 0.004)),
            Tint::Steel => three(vec3(0.92, 0.96, 1.0), vec3(0.34, 0.40, 0.47), vec3(0.05, 0.06, 0.08)),
            Tint::Oil => three(vec3(0.62, 0.50, 0.86), vec3(0.20, 0.13, 0.24), vec3(0.025, 0.015, 0.035)),
            Tint::Spark => three(vec3(1.0, 0.97, 0.88), vec3(1.0, 0.72, 0.28), vec3(0.30, 0.09, 0.01)),
            Tint::Signal(r) => {
                let c = accent(r as usize);
                let c = vec3(c.red, c.green, c.blue);
                three(c.lerp(Vec3::ONE, 0.6), c, c * 0.18)
            }
            Tint::Shield(i) => {
                let c = SHIELD_TINTS[(i as usize).min(SHIELD_TINTS.len() - 1)];
                three(c.lerp(Vec3::ONE, 0.6), c, c * 0.2)
            }
        }
    }
}

/// How the pieces leave.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flight {
    /// Out to all sides.
    Spray,
    /// Out and round, like seeds from a spinning head.
    Twirl,
    /// Slowly, to hang in the air.
    Drift,
    /// Most of them to one side.
    Gush,
}

/// One way to burst: what is seen first, what follows, and how the pieces leave.
pub struct Look(pub Shape, pub Shape, pub Flight);

pub struct Make {
    pub name: &'static str,
    pub tints: [Tint; 3],
    /// Pieces, as in `BITS` in `art.rs`. What is named twice is thrown twice as often.
    pub bits: &'static [&'static str],
    pub looks: &'static [Look],
    /// How hard the land pulls at the pieces. Petals sail, bones drop.
    pub weight: f32,
}

use {Flight::*, Shape::*, Tint::*};

const fn make(name: &'static str, tints: [Tint; 3], bits: &'static [&'static str], weight: f32, looks: &'static [Look]) -> Make {
    Make { name, tints, bits, looks, weight }
}

// What flies in waves is the same in every region.
static POLLEN: Make = make("pollen", [Gold, Orange, Rose], &["spine", "spine", "pip"], 6.0, &[Look(Burr, Seeds, Spray), Look(Seeds, Puff, Twirl), Look(Puff, Burr, Drift), Look(Splash, Burr, Spray)]);
static MOTH: Make = make("moth", [Magenta, Violet, Gold], &["wing", "wing", "petal"], 2.5, &[Look(Wings, Puff, Drift), Look(Bloom, Seeds, Twirl), Look(Puff, Wings, Drift), Look(Wings, Seeds, Twirl)]);
static VINE: Make = make("vine", [Lime, Rose, Lime], &["drop", "drop", "leaf"], 9.0, &[Look(Splash, Bubbles, Gush), Look(Bubbles, Splash, Spray), Look(Splash, Roots, Spray), Look(Roots, Bubbles, Gush)]);
static DART: Make = make("dart", [Teal, Cream, Gold], &["tuft", "tuft", "rind"], 2.0, &[Look(Burr, Seeds, Drift), Look(Seeds, Burr, Twirl), Look(Crack, Puff, Gush)]);
static PUFFBALL: Make = make("puffball", [Orange, Cream, Rose], &["cap", "crumb", "crumb"], 5.0, &[Look(Puff, Seeds, Drift), Look(Gills, Puff, Spray), Look(Puff, Gills, Twirl), Look(Seeds, Puff, Spray)]);
static GOURD: Make = make("gourd", [Teal, Gold, Orange], &["rind", "rind", "pip"], 9.0, &[Look(Crack, Splash, Spray), Look(Splash, Seeds, Gush), Look(Burr, Crack, Spray), Look(Crack, Seeds, Twirl)]);
static BLOSSOM: Make = make("blossom", [Blood, Gold, Teal], &["petal", "petal", "leaf"], 2.0, &[Look(Bloom, Seeds, Twirl), Look(Seeds, Bloom, Spray), Look(Bloom, Puff, Drift), Look(Splash, Bloom, Spray)]);

// What belongs to one region.
static PITCHER: Make = make("pitcher", [Magenta, Lime, Rose], &["leaf", "leaf", "petal"], 4.0, &[Look(Splash, Bloom, Spray), Look(Bloom, Splash, Twirl), Look(Roots, Splash, Gush)]);
static TOADSTOOL: Make = make("toadstool", [Orange, Cream, Sky], &["cap", "cap", "crumb"], 5.0, &[Look(Gills, Puff, Spray), Look(Puff, Seeds, Drift), Look(Puff, Gills, Twirl), Look(Splash, Puff, Gush)]);
static ANEMONE: Make = make("anemone", [Violet, Sky, Rose], &["feeler", "feeler", "drop"], 2.5, &[Look(Bubbles, Splash, Drift), Look(Burr, Bubbles, Twirl), Look(Splash, Bubbles, Spray), Look(Bloom, Bubbles, Drift)]);
static MARROW: Make = make("marrow", [Cream, Blood, Rose], &["bone", "sliver", "sliver", "tooth"], 12.0, &[Look(Crack, Puff, Spray), Look(Burr, Crack, Gush), Look(Puff, Crack, Spray), Look(Crack, Splash, Twirl)]);
static RIME: Make = make("rime", [Sky, Frost, Teal], &["ice", "ice", "frost"], 8.0, &[Look(Crystal, Crack, Spray), Look(Crack, Crystal, Gush), Look(Crystal, Puff, Twirl), Look(Burr, Crystal, Spray)]);
static TUBEWORM: Make = make("tubeworm", [Blood, Rose, Cream], &["feeler", "feeler", "sliver"], 3.0, &[Look(Burr, Splash, Spray), Look(Splash, Burr, Gush), Look(Bloom, Roots, Drift)]);
static LANTERN: Make = make("lantern", [Violet, Frost, Rose], &["tooth", "ice", "feeler"], 7.0, &[Look(Crack, Bubbles, Spray), Look(Burr, Crack, Gush), Look(Splash, Crack, Spray)]);
/// The false nectar: gold on the outside, teeth within.
static LURE: Make = make("lure", [Gold, Teal, Blood], &["tooth", "sliver", "drop"], 6.0, &[Look(Bubbles, Burr, Spray), Look(Splash, Crack, Gush), Look(Burr, Splash, Spray)]);
static CINDER: Make = make("cinder", [Fire, Orange, Blood], &["coal", "coal", "ember"], 8.0, &[Look(Burn, Burr, Spray), Look(Roots, Burn, Gush), Look(Burn, Puff, Twirl), Look(Splash, Burn, Spray)]);

static SUNFLOWER: Make = make("sunflower", [Orange, Gold, Rose], &["sunpetal", "sunpetal", "leaf", "gob"], 3.0, &[Look(Bloom, Seeds, Twirl), Look(Seeds, Splash, Spray), Look(Splash, Bloom, Spray)]);
// Neither violet nor blue, as its shots are: its arms burst above them.
static PALECAP: Make = make("palecap", [Cream, Teal, Dust], &["gill", "gill", "crumb"], 3.5, &[Look(Gills, Puff, Drift), Look(Puff, Gills, Spray), Look(Seeds, Gills, Twirl)]);
static LOTUS: Make = make("lotus", [Sky, Rose, Teal], &["bluepetal", "bluepetal", "drop"], 2.0, &[Look(Bloom, Bubbles, Twirl), Look(Bubbles, Bloom, Drift), Look(Splash, Bloom, Spray)]);
// Not in blue, the colour of its shots.
static BELL: Make = make("bell", [Violet, Rose, Cream], &["bluepetal", "drop", "feeler"], 2.0, &[Look(Bubbles, Bloom, Drift), Look(Bloom, Bubbles, Twirl), Look(Gills, Bubbles, Drift), Look(Splash, Bubbles, Spray)]);
static HEART: Make = make("heart", [Blood, Rose, Fire], &["gob", "gob", "vessel", "ember"], 9.0, &[Look(Splash, Roots, Gush), Look(Roots, Splash, Spray), Look(Bloom, Splash, Spray), Look(Roots, Burn, Twirl)]);

// Walls, and what a boss throws up when it breaks through the ground.
static LANDS: [Make; REGIONS] = [
    make("canopy", [Leaf, Dust, Lime], &["splinter", "twig", "leaf"], 8.0, &[Look(Puff, Crack, Spray), Look(Crack, Puff, Gush), Look(Burr, Puff, Spray)]),
    make("bog", [Leaf, Orange, Cream], &["splinter", "crumb", "cap"], 8.0, &[Look(Puff, Splash, Spray), Look(Splash, Puff, Gush), Look(Crack, Puff, Spray)]),
    make("reef", [Teal, Rose, Sky], &["coral", "coral", "drop"], 6.0, &[Look(Bubbles, Puff, Drift), Look(Crack, Bubbles, Spray), Look(Puff, Bubbles, Drift)]),
    make("dunes", [Dust, Cream, Dust], &["clod", "clod", "sliver"], 11.0, &[Look(Puff, Crack, Spray), Look(Crack, Puff, Gush), Look(Puff, Burr, Drift)]),
    make("ridge", [Sky, Frost, Moon], &["snow", "snow", "flint", "ice"], 8.0, &[Look(Puff, Crystal, Drift), Look(Crystal, Puff, Spray), Look(Crack, Puff, Spray)]),
    make("abyss", [Sky, Moon, Violet], &["flint", "flint", "sliver"], 6.0, &[Look(Puff, Bubbles, Drift), Look(Crack, Puff, Gush), Look(Bubbles, Crack, Spray)]),
    make("crust", [Fire, Dust, Orange], &["coal", "flint"], 10.0, &[Look(Burn, Puff, Spray), Look(Crack, Burn, Gush), Look(Puff, Burn, Spray)]),
];

static RESIN: Make = make("resin", [Gold, Orange, Cream], &["amber"], 9.0, &[Look(Splash, Crack, Spray), Look(Crack, Splash, Gush), Look(Bubbles, Crack, Spray)]);
static VALVE: Make = make("valve", [Blood, Rose, Blood], &["gob"], 9.0, &[Look(Splash, Roots, Spray), Look(Roots, Splash, Gush), Look(Splash, Bubbles, Spray)]);
/// The ship: gold wings around a green seed.
static SEED: Make = make("seed", [Gold, Teal, Lime], &["sunpetal", "leaf", "pip", "splinter"], 4.0, &[Look(Bloom, Seeds, Twirl), Look(Seeds, Bloom, Spray), Look(Roots, Bloom, Drift)]);
/// The dandelion is blown away.
static CLOCK: Make = make("clock", [Cream, Gold, Lime], &["tuft", "tuft", "tuft", "leaf"], 1.6, &[Look(Seeds, Puff, Twirl), Look(Puff, Seeds, Drift), Look(Seeds, Bloom, Drift)]);
static BUR: Make = make("bur", [Lime, Rose, Gold], &["spine", "spine", "leaf", "splinter"], 5.0, &[Look(Burr, Seeds, Spray), Look(Seeds, Burr, Twirl), Look(Burr, Roots, Gush)]);
/// The coconut cracks, and its milk runs out.
static HUSK: Make = make("husk", [Cream, Gold, Lime], &["rind", "splinter", "leaf", "drop"], 8.0, &[Look(Crack, Splash, Spray), Look(Splash, Crack, Gush), Look(Crack, Bubbles, Spray)]);
/// The bomb: a pod that flowers all at once.
pub static POD: Make = make("pod", [Gold, Lime, Orange], &["sunpetal", "leaf", "pip"], 2.5, &[Look(Bloom, Seeds, Spray), Look(Seeds, Bloom, Twirl), Look(Bloom, Burr, Twirl), Look(Burr, Bloom, Spray)]);

// --- the bionic world ------------------------------------------------------------
// The machine breaks: sparks, wheels, glass. What was caught in it comes free, so there is something soft in most of them.

/// The same thing in each region, in the light of that region.
macro_rules! lit {
    ($make:expr) => {
        [$make(Signal(0)), $make(Signal(1)), $make(Signal(2)), $make(Signal(3)), $make(Signal(4)), $make(Signal(5))]
    };
}

type Lit = [Make; crate::catalogue::BIONIC.len()];

const fn mite(own: Tint) -> Make {
    make("mite", [own, Steel, Spark], &["blade", "blade", "rivet", "glass"], 9.0, &[Look(Weld, Cells, Spray), Look(Arc, Weld, Twirl), Look(Iris, Weld, Spray), Look(Cells, Arc, Gush)])
}
/// In between, the wings show that were taken from it.
const fn wiremoth(own: Tint) -> Make {
    make("wire moth", [Spark, own, Steel], &["chip", "chip", "wire"], 4.0, &[Look(Cells, Arc, Drift), Look(Wings, Weld, Drift), Look(Arc, Cells, Twirl), Look(Weld, Wings, Spray)])
}
const fn suture(own: Tint) -> Make {
    make("suture", [Rose, Steel, own], &["needle", "wire", "skin"], 8.0, &[Look(Splash, Weld, Gush), Look(Roots, Arc, Spray), Look(Weld, Splash, Spray), Look(Arc, Roots, Gush)])
}
const fn lancet(own: Tint) -> Make {
    make("lancet", [Steel, own, Moon], &["blade", "glass", "spring"], 8.0, &[Look(Weld, Crack, Gush), Look(Iris, Weld, Twirl), Look(Crack, Arc, Spray)])
}
const fn node(own: Tint) -> Make {
    make("node", [own, Spark, Oil], &["cog", "spring", "rivet"], 9.0, &[Look(Dial, Weld, Spray), Look(Cog, Arc, Twirl), Look(Arc, Dial, Spray), Look(Weld, Cog, Twirl)])
}
const fn hauler(own: Tint) -> Make {
    make("hauler", [Orange, Steel, own], &["plating", "scrap", "skin", "lamp"], 12.0, &[Look(Burn, Weld, Spray), Look(Crack, Burn, Gush), Look(Weld, Crack, Spray), Look(Cog, Burn, Twirl)])
}
const fn emitter(own: Tint) -> Make {
    make("emitter", [Spark, own, Violet], &["blade", "lamp", "washer"], 8.0, &[Look(Iris, Arc, Twirl), Look(Arc, Iris, Spray), Look(Cells, Weld, Spray), Look(Arc, Dial, Gush)])
}
const fn step(own: Tint) -> Make {
    make("beat", [own, Spark, own], &["lamp", "wire", "wire"], 5.0, &[Look(Dial, Arc, Spray), Look(Arc, Dial, Twirl), Look(Dial, Cells, Spray)])
}

static MITE: Lit = lit!(mite);
static WIREMOTH: Lit = lit!(wiremoth);
static SUTURE: Lit = lit!(suture);
static LANCET: Lit = lit!(lancet);
static NODE: Lit = lit!(node);
static HAULER: Lit = lit!(hauler);
static EMITTER: Lit = lit!(emitter);
static BEAT: Lit = lit!(step);

// Guns, wardens and what circles them.
static FITTINGS: Lit = [
    make("riveter", [Lime, Steel, Spark], &["rivet", "rivet", "plating"], 10.0, &[Look(Weld, Crack, Spray), Look(Crack, Weld, Gush), Look(Iris, Weld, Twirl), Look(Weld, Arc, Spray)]),
    make("sprinkler", [Blood, Steel, Rose], &["washer", "wire", "glass"], 9.0, &[Look(Splash, Weld, Gush), Look(Weld, Splash, Spray), Look(Bubbles, Weld, Spray), Look(Crack, Splash, Gush)]),
    make("hatchery", [Teal, Cream, Steel], &["glass", "skin", "drop"], 6.0, &[Look(Splash, Crack, Spray), Look(Bubbles, Iris, Drift), Look(Crack, Splash, Gush), Look(Iris, Bubbles, Twirl)]),
    make("ladle", [Fire, Spark, Steel], &["scrap", "scrap", "sliver"], 11.0, &[Look(Burn, Weld, Spray), Look(Weld, Burn, Gush), Look(Splash, Weld, Spray), Look(Crack, Burn, Twirl)]),
    make("scribe", [Violet, Moon, Spark], &["chip", "chip", "glass"], 6.0, &[Look(Cells, Arc, Spray), Look(Arc, Cells, Twirl), Look(Crack, Arc, Gush), Look(Cells, Weld, Drift)]),
    make("sprocket", [Moon, Gold, Steel], &["cog", "cog", "spring"], 10.0, &[Look(Cog, Weld, Twirl), Look(Weld, Cog, Spray), Look(Dial, Cog, Twirl), Look(Crack, Weld, Gush)]),
];

// Bosses. None has the colour of its own shots, as they burst above them.
static ENGINES: Lit = [
    make("unblinking", [Frost, Rose, Steel], &["glass", "glass", "blade", "skin"], 7.0, &[Look(Iris, Crack, Spray), Look(Iris, Arc, Twirl), Look(Crack, Iris, Gush), Look(Arc, Crack, Spray)]),
    make("siphon", [Frost, Gold, Steel], &["washer", "wire", "glass", "plating"], 9.0, &[Look(Splash, Weld, Gush), Look(Weld, Splash, Spray), Look(Bubbles, Arc, Spray), Look(Splash, Cog, Twirl)]),
    make("midwife", [Rose, Cream, Steel], &["skin", "skin", "needle", "gob"], 7.0, &[Look(Splash, Iris, Gush), Look(Roots, Splash, Spray), Look(Bubbles, Weld, Drift), Look(Iris, Splash, Twirl)]),
    make("millwheel", [Moon, Rose, Steel], &["cog", "bone", "sliver", "scrap"], 12.0, &[Look(Cog, Crack, Twirl), Look(Crack, Weld, Spray), Look(Cog, Weld, Gush), Look(Weld, Cog, Spray)]),
    make("choir", [Gold, Teal, Steel], &["chip", "skin", "glass", "wire"], 6.0, &[Look(Cells, Arc, Drift), Look(Dial, Cells, Spray), Look(Arc, Cells, Gush), Look(Cells, Dial, Twirl)]),
    make("metronome", [Fire, Gold, Oil], &["cog", "spring", "strut", "gob"], 10.0, &[Look(Dial, Cog, Twirl), Look(Cog, Dial, Spray), Look(Burn, Dial, Gush), Look(Dial, Arc, Spray)]),
];

// Walls and ground.
static HALLS: Lit = [
    make("hull", [Steel, Leaf, Spark], &["plating", "plating", "rivet"], 10.0, &[Look(Weld, Crack, Spray), Look(Crack, Weld, Gush), Look(Puff, Weld, Spray)]),
    make("pipework", [Steel, Blood, Dust], &["plating", "washer", "wire"], 10.0, &[Look(Splash, Weld, Gush), Look(Puff, Splash, Spray), Look(Crack, Weld, Spray)]),
    make("vat", [Teal, Cream, Steel], &["glass", "glass", "strut"], 8.0, &[Look(Crack, Bubbles, Spray), Look(Splash, Crack, Gush), Look(Bubbles, Weld, Drift)]),
    make("mill", [Dust, Cream, Orange], &["sliver", "bone", "scrap"], 11.0, &[Look(Puff, Crack, Spray), Look(Crack, Weld, Gush), Look(Weld, Puff, Spray)]),
    make("archive", [Violet, Moon, Steel], &["chip", "chip", "glass"], 7.0, &[Look(Cells, Weld, Spray), Look(Crack, Cells, Gush), Look(Arc, Crack, Spray)]),
    make("gearwork", [Steel, Moon, Gold], &["cog", "strut", "rivet"], 11.0, &[Look(Cog, Weld, Twirl), Look(Weld, Crack, Spray), Look(Crack, Cog, Gush)]),
];

static PLUG: Make = make("plug", [Gold, Steel, Oil], &["scrap", "rivet", "amber"], 10.0, &[Look(Crack, Weld, Spray), Look(Splash, Crack, Gush), Look(Weld, Splash, Spray)]);
static SHUTTER: Make = make("shutter", [Steel, Spark, Steel], &["rivet", "washer"], 10.0, &[Look(Weld, Arc, Spray), Look(Arc, Weld, Gush), Look(Weld, Crack, Spray)]);
/// The ship of that world: a seed with one wing of metal.
static SPLINTER: Make = make("splinter", [Gold, Steel, Lime], &["sunpetal", "leaf", "plating", "spring"], 6.0, &[Look(Bloom, Weld, Twirl), Look(Seeds, Arc, Spray), Look(Iris, Bloom, Drift)]);

/// What an enemy is made of. Guardians, guns and bosses belong to their region.
pub fn of(kind: Kind, world: World, region: usize) -> &'static Make {
    let region = world.region(region).slot;
    if world == World::Bionic {
        return match kind {
            Kind::Spore => &MITE[region],
            Kind::Moth => &WIREMOTH[region],
            Kind::Dangler => &SUTURE[region],
            Kind::Dart => &LANCET[region],
            Kind::Puffball => &NODE[region],
            Kind::Gourd => &HAULER[region],
            Kind::Bloom => &EMITTER[region],
            Kind::Spitter | Kind::Matron | Kind::Bud => &FITTINGS[region],
            _ => &ENGINES[region],
        };
    }
    match kind {
        Kind::Spore => &POLLEN,
        Kind::Moth => &MOTH,
        Kind::Dangler => &VINE,
        Kind::Dart => &DART,
        Kind::Puffball => &PUFFBALL,
        Kind::Gourd => &GOURD,
        Kind::Bloom => &BLOSSOM,
        Kind::Lure => &LURE,
        Kind::Spitter => [&PITCHER, &TOADSTOOL, &ANEMONE, &MARROW, &RIME, &TUBEWORM, &CINDER][region],
        Kind::Matron | Kind::Bud => [&BLOSSOM, &TOADSTOOL, &ANEMONE, &MARROW, &RIME, &LANTERN, &CINDER][region],
        _ => [&SUNFLOWER, &PALECAP, &LOTUS, &MARROW, &RIME, &BELL, &HEART][region],
    }
}

/// What the walls and the ground are made of.
pub fn land(world: World, region: usize) -> &'static Make {
    let lands: &[Make] = if world == World::Living { &LANDS } else { &HALLS };
    &lands[world.region(region).slot]
}

/// What hides nectar.
pub fn plug(world: World) -> &'static Make {
    if world == World::Living { &RESIN } else { &PLUG }
}

/// What opens and shuts with the beat.
pub fn valve(world: World) -> &'static Make {
    if world == World::Living { &VALVE } else { &SHUTTER }
}

pub fn ship(seed: Seed, world: World) -> &'static Make {
    match (world, seed) {
        (World::Living, Seed::Samara) => &SEED,
        (World::Living, Seed::Dandelion) => &CLOCK,
        (World::Living, Seed::Burr) => &BUR,
        (World::Living, Seed::Coconut) => &HUSK,
        // There is as much metal in one of them as in the next.
        (World::Bionic, _) => &SPLINTER,
    }
}

/// What is left of its wings: the left one, and the right one, which is of metal in the bionic world.
pub fn wings(seed: Seed, world: World) -> [&'static str; 2] {
    let grown = match seed {
        Seed::Samara => "samara",
        Seed::Dandelion => "tuft",
        Seed::Burr => "spine",
        Seed::Coconut => "leaf",
    };
    [grown, if world == World::Bionic { "vane" } else { grown }]
}

/// What it sounds like when something small, something large and a boss bursts.
pub fn sounds(world: World) -> [&'static str; 3] {
    if world == World::Living { ["boom_small", "boom_big", "boom_boss"] } else { ["wreck_small", "wreck_big", "wreck_boss"] }
}

/// Whoever kept the time for a wave is gone, and its threads snap.
pub fn beat(region: usize) -> &'static Make {
    &BEAT[World::Bionic.region(region).slot]
}

/// The player’s weapons, by what their hits look like.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Weapon {
    Thorn,
    Spine,
    Backthorn,
    Hornet,
    Lance,
    Burr,
    Bomb,
}

impl Weapon {
    pub fn tint(self) -> Tint {
        match self {
            Weapon::Thorn | Weapon::Backthorn | Weapon::Bomb => Gold,
            Weapon::Spine | Weapon::Burr => Teal,
            Weapon::Hornet => Violet,
            Weapon::Lance => Moon,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Weapon::Thorn => "thorn",
            Weapon::Spine => "spine",
            Weapon::Backthorn => "backthorn",
            Weapon::Hornet => "hornet",
            Weapon::Lance => "lance",
            Weapon::Burr => "burr",
            Weapon::Bomb => "bomb",
        }
    }

    /// They take turns.
    pub fn shapes(self) -> &'static [Shape] {
        match self {
            Weapon::Thorn => &[Prick, Splash, Prick, Burr],
            Weapon::Spine => &[Burr, Prick, Glance],
            Weapon::Backthorn => &[Prick, Burr],
            Weapon::Hornet => &[Ring, Burr, Bloom],
            Weapon::Lance => &[Sizzle, Prick],
            Weapon::Burr => &[Burr, Prick],
            Weapon::Bomb => &[Bloom, Burr, Splash],
        }
    }
}

// --- sizes ---------------------------------------------------------------------

/// How large the end of an enemy is. A small one is 1, a boss gets a finale on top.
pub fn size(kind: Kind) -> f32 {
    let s = kind.stats();
    (s.radius * 1.1 + s.hp * 0.012).min(3.0)
}

/// The size of the last burst of a guardian and of a boss, and how many seconds they take to come apart.
pub const GUARDIAN_END: (f32, f32) = (3.8, 1.3);
pub const BOSS_END: (f32, f32) = (6.0, 2.3);

/// How far the light of a burst reaches.
pub fn reach(size: f32) -> f32 {
    0.7 + 2.2 * size
}

/// Seconds until it has faded.
pub fn lasts(size: f32) -> f32 {
    0.42 + 0.20 * size
}

pub fn pieces(size: f32) -> usize {
    (3.0 + 6.0 * size) as usize
}

/// How strong a hit looks, from 0 to 1, by the damage it does.
pub fn force(damage: f32) -> f32 {
    1.0 - (-0.42 * damage.max(0.0)).exp()
}

/// Remembers which look came last, so that none comes twice in a row.
#[derive(Default)]
pub struct Deck(Vec<(&'static str, usize)>);

impl Deck {
    /// Which of `n` comes next. `roll` is any number.
    pub fn draw(&mut self, what: &'static str, n: usize, roll: usize) -> usize {
        let Some(last) = self.0.iter_mut().find(|l| l.0 == what) else {
            self.0.push((what, roll % n));
            return roll % n;
        };
        last.1 = if n > 1 { (last.1 + 1 + roll % (n - 1)) % n } else { 0 };
        last.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{art::BITS, design::TRENCH};

    const KINDS: [Kind; 19] = [
        Kind::Spore, Kind::Moth, Kind::Dangler, Kind::Dart, Kind::Puffball, Kind::Gourd, Kind::Bloom, Kind::Spitter, Kind::Matron, Kind::Bud, Kind::Sac,
        Kind::MawCore, Kind::CapCore, Kind::Puff, Kind::Club, Kind::HeartCore, Kind::Lure, Kind::Bell, Kind::ChainHead,
    ];

    fn everything() -> Vec<&'static Make> {
        let places = || World::ALL.into_iter().flat_map(|w| (0..w.regions()).map(move |r| (w, r)));
        let enemies = KINDS.into_iter().flat_map(|k| places().map(move |(w, r)| of(k, w, r)));
        let rest = World::ALL.into_iter().flat_map(|w| [plug(w), valve(w)].into_iter().chain(crate::seed::SEEDS.map(|s| ship(s, w))));
        enemies.chain(places().map(|(w, r)| land(w, r))).chain(rest).chain((0..BEAT.len()).map(beat)).chain([&POD]).collect()
    }

    /// What was drawn last is remembered by name.
    #[test]
    fn no_two_things_share_a_name() {
        let all = everything();
        for (i, a) in all.iter().enumerate() {
            // The machines of a wave come in the light of every region.
            assert!(all[i + 1..].iter().all(|b| a.name != b.name || a.bits == b.bits), "{}", a.name);
        }
        for w in World::ALL {
            let own = |w: World| KINDS.into_iter().flat_map(move |k| (0..w.regions()).map(move |r| of(k, w, r).name));
            assert!(own(w).all(|name| own(w.other()).all(|n| n != name)), "both worlds burst alike");
        }
    }

    #[test]
    fn everything_bursts_in_at_least_three_ways() {
        for m in everything() {
            assert!(m.looks.len() >= 3, "{} always looks the same", m.name);
            for (i, a) in m.looks.iter().enumerate() {
                assert!(a.0 != a.1, "{}: the second shape repeats the first", m.name);
                assert!(m.looks[i + 1..].iter().all(|b| (a.0, a.1) != (b.0, b.1)), "{} has the same look twice", m.name);
            }
            assert!(!m.bits.is_empty() && m.bits.iter().all(|b| BITS.iter().any(|(name, _)| name == b)), "{} throws a piece that does not exist", m.name);
        }
    }

    #[test]
    fn no_look_comes_twice_in_a_row() {
        let mut deck = Deck::default();
        for m in everything() {
            let (mut last, mut seen) = (usize::MAX, vec![0; m.looks.len()]);
            for roll in 0..60 {
                let i = deck.draw(m.name, m.looks.len(), roll * 7 + roll / 3);
                assert_ne!(i, last, "{}", m.name);
                (last, seen[i]) = (i, seen[i] + 1);
            }
            assert!(seen.iter().all(|n| *n > 0), "{} never shows some of its looks: {seen:?}", m.name);
        }
    }

    /// They are violet and pale blue, and its arms burst above them, close to the ship.
    #[test]
    fn the_pale_cap_does_not_burst_in_the_colours_of_its_shots() {
        let m = of(Kind::CapCore, World::Living, 1);
        assert!(!m.tints.iter().any(|t| matches!(t, Violet | Magenta | Sky | Frost | Moon)), "{:?}", m.tints);
    }

    /// Nothing is told apart by its colour alone, but the regions are.
    #[test]
    fn every_region_bursts_in_its_own_way() {
        for w in World::ALL {
            let regions = w.regions();
            for kind in [Kind::Spitter, Kind::Matron, Kind::MawCore] {
                for a in 0..regions {
                    assert!((a + 1..regions).all(|b| of(kind, w, a).name != of(kind, w, b).name), "{kind:?}");
                }
            }
            assert!((0..regions).all(|a| (a + 1..regions).all(|b| land(w, a).name != land(w, b).name)));
            let flyers: Vec<_> = KINDS[..7].iter().map(|k| of(*k, w, 0).name).collect();
            assert!((0..7).all(|i| !flyers[i + 1..].contains(&flyers[i])), "two kinds in the waves burst alike");
        }
    }

    /// Green, red, teal, orange, violet and pale blue, in the order of the regions.
    #[test]
    fn no_machine_bursts_in_the_colour_of_its_shots() {
        let shots: [&[Tint]; 6] = [&[Lime, Leaf], &[Blood, Rose, Magenta, Fire], &[Teal, Leaf], &[Orange, Gold, Fire, Spark, Cream, Dust], &[Violet, Magenta, Rose], &[Sky, Frost, Moon, Steel]];
        for (region, own) in shots.into_iter().enumerate() {
            let m = of(Kind::HeartCore, World::Bionic, region);
            assert!(!m.tints.iter().any(|t| own.contains(t) || matches!(t, Signal(_))) && !m.bits.contains(&"lamp"), "{}: {:?}", m.name, m.tints);
        }
    }

    /// They would burst like those of another world otherwise, and nothing would say so.
    #[test]
    fn machines_burst_like_machines() {
        for m in KINDS.into_iter().flat_map(|k| (0..World::Bionic.regions()).map(move |r| of(k, World::Bionic, r))) {
            let hard = m.looks.iter().filter(|l| [l.0, l.1].iter().any(|s| *s as usize >= Arc as usize)).count();
            assert!(hard * 2 >= m.looks.len(), "{} looks alive", m.name);
        }
    }

    #[test]
    fn larger_things_burst_larger_and_longer() {
        let order = [size(Kind::Spore), size(Kind::Gourd), size(Kind::Club), GUARDIAN_END.0, BOSS_END.0];
        assert!(order.is_sorted_by(|a, b| a < b), "{order:?}");
        for w in order.windows(2) {
            assert!(reach(w[0]) < reach(w[1]) && lasts(w[0]) < lasts(w[1]) && pieces(w[0]) < pieces(w[1]));
        }
        assert!(GUARDIAN_END.1 < BOSS_END.1);
        // Small ones are gone before the next shots arrive.
        assert!(lasts(size(Kind::Gourd)) < 0.8);
    }

    /// Its shots are pale blue.
    #[test]
    fn the_long_chain_does_not_burst_in_the_colour_of_its_shots() {
        let m = of(Kind::Bell, World::Living, TRENCH);
        assert!(m.name == of(Kind::ChainHead, World::Living, TRENCH).name && !m.tints.iter().any(|t| matches!(t, Sky | Frost | Moon | Teal)), "{:?}", m.tints);
    }

    #[test]
    fn stronger_hits_look_stronger() {
        let hits = [0.8, 0.9, 1.0, 1.4, 2.2, 45.0].map(force);
        assert!(hits.is_sorted_by(|a, b| a < b) && hits[0] > 0.2 && hits[5] <= 1.0, "{hits:?}");
    }

    #[test]
    fn weapons_vary_too() {
        for w in [Weapon::Thorn, Weapon::Spine, Weapon::Backthorn, Weapon::Hornet, Weapon::Lance, Weapon::Burr, Weapon::Bomb] {
            assert!(w.shapes().len() >= 2, "{w:?}");
        }
    }

    /// The shader finds shapes and colours by their numbers.
    #[test]
    fn the_shader_draws_every_shape() {
        let shader = include_str!("fx.wesl");
        for (i, s) in Shape::ALL.into_iter().enumerate() {
            assert_eq!(s as usize, i);
            let name = format!("{s:?}").to_lowercase();
            assert!(shader.contains(&format!("case {i}u: {{ ink = {name}(s); }}")), "no case for {name}");
        }
        assert!(shader.contains(&format!("const TINTS: u32 = {TINTS}u;")));
        assert!(Tint::all().iter().enumerate().all(|(i, t)| t.row() == i));
    }
}
