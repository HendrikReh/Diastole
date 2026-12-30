//! Guardians and bosses. Each is a set of independent damageable parts and
//! decorative props, posed every frame from the boss's age, so there is no
//! hidden hierarchy to keep in sync with collision.
//!
//! Bosses rise out of the land they have taken over, with arms that reach across the picture. Each has a great attack
//! of its own once its guard is down, and gets furious when its core is close to giving in.

mod matron;
mod wheel;
mod lidded;
mod chain;
mod striker;

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::{
    simulation::{Appearance, Pending, Phase, Rendered, Shake},
    Clock, Screen,
    art::Glow,
    audio::Sfx,
    burst::{self, BOSS_END, GUARDIAN_END, Make},
    design::*,
    fx::{Boom, Toast, What},
    play::{self, Enemy, HitPlayer, Killed, LevelThing, Player, Run, Shot, Unlit, Whirl, foe_shot, ring},
    voice::Say,
    world::{self, World},
};

#[derive(Clone, Copy)]
pub struct SpawnBoss {
    pub guardian: bool,
    pub level: usize,
    pub grit: f32,
    /// It only shows itself, as a part of this entity, and leaves everybody in peace.
    pub show: Option<Entity>,
}

pub struct BossDown {
    pub guardian: bool,
    pub pos: Vec2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Form {
    Matron,
    Wheel,
    Lidded,
    Striker,
    Chain,
}

#[derive(Component)]
pub struct Boss {
    form: Form,
    pub name: &'static str,
    pub hp0: f32,
    world: World,
    level: usize,
    age: f32,
    cd: f32,
    beat: i32,
    /// Time since every outer part was destroyed.
    bare: Option<f32>,
    /// Time since its core was close to giving in.
    fury: Option<f32>,
    /// Where on its health bar that happens. Zero for guardians, who keep their temper.
    pub mark: f32,
    /// Seconds until the next great attack, and how many there have been.
    great: f32,
    greats: usize,
    /// Old Bones dives at the ship: seconds since it reared up, and where it is heading.
    lunge: Option<(f32, f32)>,
    /// How far along it is on its way from side to side, in radians.
    course: f32,
    /// The time its arms live by. It runs faster when things go badly.
    writhe: f32,
    /// How bright it is, from 0 to 1. Only what lives in the dark can put its light out.
    lit: f32,
    /// Where on its body the light of the Long Chain is, in units behind the head.
    spark: f32,
    pos: Vec2,
    /// It is only there to be looked at.
    tame: bool,
}

impl Boss {
    pub fn at(&self) -> Vec2 {
        self.pos
    }

    fn guardian(&self) -> bool {
        self.form == Form::Matron
    }

    /// What it throws when nothing else is said. The buds of a guardian have their own.
    fn ammo(&self) -> Ammo {
        let core = match self.form {
            Form::Matron => Kind::Matron,
            Form::Wheel => Kind::MawCore,
            Form::Lidded => Kind::CapCore,
            Form::Striker => Kind::HeartCore,
            Form::Chain => Kind::ChainHead,
        };
        self.world.ammo(core, self.level).unwrap_or(Ammo::Spore)
    }

    /// Old Bones is built like no other: its core is in its crown, and its body is one long spine.
    fn bones(&self) -> bool {
        self.style() == Style::Bones && !self.guardian()
    }

    fn style(&self) -> Style {
        arms(self.world)[self.level].style
    }

    fn size(&self) -> f32 {
        if self.guardian() { 1.2 } else { 1.35 }
    }

    /// Seconds from the first tremor to the first shot.
    fn entrance(&self) -> f32 {
        if self.tame { 1.5 } else if self.guardian() { 2.6 } else { 3.6 }
    }
}

/// What a boss does with the whole field.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Great {
    /// Beams that turn like the spokes of a wheel.
    Rays,
    /// Heavy seeds that burst into rings.
    Seeds,
    /// Walls of shots with one gap each.
    Tide,
    /// It dives at the ship.
    Lunge,
    /// Frost gathers round the ship and closes in.
    Cage,
    /// Lights are laid around the ship one by one, turn, and draw together.
    Noose,
    // The machines of the bionic world.
    /// One beam that follows the ship.
    Gaze,
    /// Walls of shots from the sides, with one gap each.
    Surge,
    /// It lets out a brood that dives at the ship.
    Brood,
    /// Bars across the whole field, first one way and then the other.
    Lattice,
    /// Everywhere the ship has been bursts a moment later.
    Echo,
}

/// The heart has had all the others growing on it, and remembers what they did. The Metronome has counted for all of them.
fn great(world: World, level: usize, n: usize) -> Great {
    match (world, level) {
        (World::Living, JUNGLE) => Great::Rays,
        (World::Living, SWAMP) => Great::Seeds,
        (World::Living, REEF) => Great::Tide,
        (World::Living, DESERT) => Great::Lunge,
        (World::Living, RIDGE) => Great::Cage,
        (World::Living, TRENCH) => Great::Noose,
        (World::Living, _) => [Great::Rays, Great::Tide, Great::Cage, Great::Noose, Great::Seeds][n % 5],
        (World::Bionic, 0) => Great::Gaze,
        (World::Bionic, 1) => Great::Surge,
        (World::Bionic, 2) => Great::Brood,
        (World::Bionic, 3) => Great::Lattice,
        (World::Bionic, 4) => Great::Echo,
        (World::Bionic, _) => [Great::Lattice, Great::Surge, Great::Echo, Great::Gaze, Great::Brood][n % 5],
    }
}

/// How long one holds the boss's other fire back.
fn great_lasts(g: Great) -> f32 {
    match g {
        Great::Rays => RAY_TELL + RAY_BURN,
        Great::Seeds => 1.4,
        Great::Tide => 2.2,
        Great::Lunge => 2.9,
        Great::Cage => 1.2,
        Great::Noose => 2.0,
        Great::Gaze => RAY_TELL + world::GAZE_BURN,
        Great::Surge => 2.6,
        Great::Brood => 2.0,
        Great::Lattice => 2.9,
        Great::Echo => 1.6,
    }
}

/// A damageable piece; the boss dies with its core.
#[derive(Component)]
pub struct Piece {
    index: usize,
    pub core: bool,
}

#[derive(Component)]
struct Prop(usize);

/// One link of an arm. Arms are far below or behind the fight and touch nothing.
#[derive(Component)]
struct Link {
    arm: usize,
    k: usize,
    tip: bool,
}

/// The light a boss gives off, brighter with every heartbeat.
#[derive(Component)]
struct Lamp;

/// A beam: first a thread that shows where, then the real thing.
#[derive(Component)]
pub struct Beam {
    /// Below zero it is not there yet.
    age: f32,
    angle: f32,
    turn: f32,
    /// Where it starts, if not at the boss.
    from: Option<Vec2>,
    /// It follows the ship, no faster than this.
    hunt: f32,
    tell: f32,
    burn: f32,
}
const RAY_TELL: f32 = 1.0;
const RAY_BURN: f32 = 1.6;

impl Beam {
    pub fn geometry(&self, boss: Vec2) -> [u32; 3] {
        let start = self.from.unwrap_or(boss);
        [start.x, start.y, self.angle].map(f32::to_bits)
    }

    /// How far this place is from being burnt, if it is worth knowing yet.
    pub fn gap(&self, boss: Vec2, at: Vec2) -> Option<f32> {
        (self.age > 0.0).then(|| off_the_ray(self.from.unwrap_or(boss), self.angle, at) - world::BAR)
    }
}

/// Walls of shots still to come down.
#[derive(Component)]
struct Tide {
    left: u32,
    next: f32,
    gap: f32,
}

/// The same from the sides, by turns.
#[derive(Component)]
struct Surge {
    left: u32,
    next: f32,
    gap: f32,
    side: f32,
}

/// Leaves marks where the ship is.
#[derive(Component)]
struct Trail {
    left: u32,
    next: f32,
}

/// A mark that bursts, and until then does no harm.
#[derive(Component)]
struct Mark(f32, f32);

/// A seed that bursts into a ring.
#[derive(Component)]
struct Fuse {
    angle: f32,
    left: f32,
    into: u32,
}

/// A shot that waits before it flies.
#[derive(Component)]
struct Waiting {
    left: f32,
    vel: Vec2,
}

/// One light of a noose: how long it has been there, around what, and where on the circle.
#[derive(Component)]
struct Strung {
    age: f32,
    /// Seconds until it lights up.
    wait: f32,
    middle: Vec2,
    angle: f32,
    pull: f32,
}

/// What is left of a boss sinks back into the land.
#[derive(Component)]
struct Falling {
    vel: Vec3,
    spin: Vec3,
}

/// Delayed chain of explosions where a boss used to be.
#[derive(Component)]
struct Wreck {
    age: f32,
    next: f32,
    at: Vec2,
    guardian: bool,
    made: &'static Make,
}

#[derive(SystemSet, Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) struct BossStep;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, (
        (spawn, direct, reach.run_if(resource_exists::<Rendered>)).chain().run_if(in_state(Screen::Playing).or_else(in_state(Screen::Regions))),
        (beams, hazards, machinery, fall, wrecks, sink).chain().run_if(in_state(Screen::Playing)),
    ).chain().in_set(BossStep).in_set(Phase::Encounters));
}

/// Names of guardian and boss, and what the land says about the boss.
const CAST: [(&str, &str, &str); REGIONS] = [
    ("CANOPY MATRON", "THE SUNMAW", "IT ATE THE LIGHT"),
    ("BOG MATRON", "THE PALE CAP", "IT GROWS WHERE THE WOOD GAVE UP"),
    ("REEF MATRON", "THE DROWNED LOTUS", "THE REEF IS ITS GARDEN NOW"),
    ("DUNE MATRON", "OLD BONES", "IT NEVER LEARNED TO STAY DEAD"),
    ("RIDGE MATRON", "THE FROST BLOOM", "IT ONLY FLOWERS IN THE COLD"),
    ("LANTERN JAW", "THE LONG CHAIN", "EVERY LINK OF IT IS ALIVE"),
    ("EMBER MATRON", "THE OVERGROWN HEART", "IT IS CHOKING ON ITSELF"),
];

const MACHINES: [(&str, &str, &str); 6] = [
    ("PLATE WARDEN", "THE UNBLINKING", "IT HAS NOT LOOKED AWAY ONCE"),
    ("VALVE WARDEN", "THE SIPHON", "IT DRINKS FOR EVERYONE"),
    ("CRADLE WARDEN", "THE MIDWIFE", "NOTHING BORN HERE IS NEW"),
    ("BONE WARDEN", "THE MILLWHEEL", "IT GRINDS WHAT DOES NOT FIT"),
    ("MIND WARDEN", "THE CHOIR", "A THOUSAND MOUTHS, ONE WORD"),
    ("ENGINE WARDEN", "THE METRONOME", "IT DECIDES WHEN YOU BEAT"),
];

/// Guardian, boss, and what is said about the boss.
pub fn cast(world: World) -> &'static [(&'static str, &'static str, &'static str)] {
    if world == World::Living { &CAST } else { &MACHINES }
}

pub fn name(world: World, level: usize) -> &'static str {
    cast(world)[level].1
}

/// The arms of each region's creatures: link, tip, number of arms and links per arm for guardian and boss.
struct Arms {
    style: Style,
    link: &'static str,
    tip: Option<&'static str>,
    guardian: (usize, usize),
    boss: (usize, usize),
}

/// How arms move.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Style {
    Vine,
    Thread,
    Tentacle,
    Bones,
    /// Not arms at all: rings that turn against each other.
    Petals,
    /// Trailing behind a guardian. The first arm of the Long Chain is its own stem, and the others are threads that hang from it.
    Stem,
    /// Rooted in the ground, with something pumping through them.
    Vessel,
    /// Stiff, with elbows that lift and set down.
    Strut,
}

const ARMS: [Arms; REGIONS] = [
    Arms { style: Style::Vine, link: "limb_vine", tip: Some("limb_trap"), guardian: (5, 4), boss: (8, 8) },
    Arms { style: Style::Thread, link: "limb_thread", tip: Some("limb_cap"), guardian: (7, 4), boss: (11, 8) },
    Arms { style: Style::Tentacle, link: "limb_tentacle", tip: None, guardian: (6, 5), boss: (8, 15) },
    Arms { style: Style::Bones, link: "limb_tail", tip: None, guardian: (3, 7), boss: (1, 46) },
    Arms { style: Style::Petals, link: "limb_frost", tip: None, guardian: (1, 9), boss: (2, 14) },
    Arms { style: Style::Stem, link: "limb_stem", tip: None, guardian: (6, 6), boss: (9, 19) },
    Arms { style: Style::Vessel, link: "limb_vessel", tip: None, guardian: (5, 5), boss: (9, 12) },
];

const HARNESS: [Arms; 6] = [
    Arms { style: Style::Vine, link: "limb_cable", tip: Some("limb_lens"), guardian: (5, 4), boss: (9, 9) },
    Arms { style: Style::Vessel, link: "limb_hose", tip: None, guardian: (5, 5), boss: (8, 12) },
    Arms { style: Style::Strut, link: "limb_strut", tip: Some("limb_hook"), guardian: (4, 4), boss: (6, 9) },
    Arms { style: Style::Petals, link: "limb_tooth", tip: None, guardian: (1, 9), boss: (2, 16) },
    Arms { style: Style::Thread, link: "limb_nerve", tip: Some("limb_plug"), guardian: (7, 4), boss: (13, 9) },
    Arms { style: Style::Vessel, link: "limb_piston", tip: None, guardian: (5, 5), boss: (10, 12) },
];

fn arms(world: World) -> &'static [Arms] {
    if world == World::Living { &ARMS } else { &HARNESS }
}

/// Models of a boss of the bionic world: core, outer parts, and the rest of the body as in `spawn`.
struct Build {
    form: Form,
    core: &'static str,
    outer: &'static str,
    body: &'static [&'static str],
}

const BUILDS: [Build; 6] = [
    Build { form: Form::Lidded, core: "eyecore", outer: "relay", body: &["unblinking", "lid_iris", "lid_iris"] },
    Build { form: Form::Wheel, core: "siphoncore", outer: "canister", body: &["siphon", "needle"] },
    Build { form: Form::Striker, core: "wombcore", outer: "knuckle", body: &["midwife", "forceps", "forceps"] },
    Build { form: Form::Wheel, core: "millcore", outer: "ingot", body: &["millwheel", "hammer"] },
    Build { form: Form::Lidded, core: "choircore", outer: "mouthpiece", body: &["choir", "lid_mask", "lid_mask"] },
    Build { form: Form::Striker, core: "enginecore", outer: "bob", body: &["metronome", "pendulum", "pendulum"] },
];

fn spawn(mut commands: Commands, rendered: Option<Res<Rendered>>, mut run: ResMut<Run>, mut msgs: ResMut<Pending<SpawnBoss>>, mut sfx: MessageWriter<Sfx>, mut toast: MessageWriter<Toast>, mut say: MessageWriter<Say>) {
    for m in msgs.drain() {
        let (world, level) = (run.world(), m.level.min(run.world().regions() - 1));
        let build = (world == World::Bionic).then(|| &BUILDS[level]);
        if m.show.is_none() {
            say.write(if m.guardian { Say::guardian(m.level) } else { Say::boss(m.level) });
        }
        let mut parts = vec![];
        let (mother, boss, about) = cast(world)[level];
        let form = if m.guardian { Form::Matron } else { build.map_or([Form::Wheel, Form::Lidded, Form::Wheel, Form::Striker, Form::Lidded, Form::Chain, Form::Striker][level], |b| b.form) };
        let (core, outer, count): (Kind, Kind, usize) = match form {
            Form::Matron => (Kind::Matron, Kind::Bud, buds(level)),
            Form::Wheel => (Kind::MawCore, Kind::Sac, 6),
            Form::Lidded => (Kind::CapCore, Kind::Puff, 4),
            Form::Striker => (Kind::HeartCore, Kind::Club, 2),
            Form::Chain => (Kind::ChainHead, Kind::Bell, BELLS),
        };
        let props: &[&str] = match (form, level) {
            (Form::Matron, TRENCH) if build.is_none() => &["lantern"],
            (Form::Matron, _) => &[],
            _ if build.is_some() => build.map_or(&[], |b| b.body),
            (Form::Chain, _) => &["chainlight"],
            (Form::Wheel, JUNGLE) => &["sunmaw", "stinger"],
            (Form::Wheel, _) => &["lotus", "stinger"],
            (Form::Lidded, SWAMP) => &["palecap", "lid", "lid"],
            (Form::Lidded, _) => &["frostbloom", "lid_frost", "lid_frost"],
            (Form::Striker, DESERT) => &["oldbones", "boneclaw", "boneclaw", "bonecrown", "bonearm", "bonearm"],
            (Form::Striker, _) => &["heart", "club", "club"],
        };
        let away = Transform::from_xyz(0.0, 40.0, 0.0);
        // Boss kinds differ in health, so each region evens out its own.
        let grit = m.grit * if m.guardian { 1.0 } else if world == World::Living { BOSS_HP[level] } else { MACHINE_HP[level] };
        let (mut hp0, mut core_hp) = (0.0, 0.0);
        let mut piece = |kind: Kind, index: usize, is_core: bool, commands: &mut Commands| -> Entity {
            let e = run.enemy(kind, grit);
            hp0 += e.max;
            if is_core {
                core_hp = e.max;
            }
            let model = match (kind, level) {
                (Kind::Matron, _) if build.is_some() => WARDENS[level],
                (Kind::Matron, _) => MATRONS[level],
                (Kind::Bud, _) => world.body(kind),
                _ if build.is_some() => build.map_or("", |b| if is_core { b.core } else { b.outer }),
                (Kind::MawCore, REEF) => "lotuscore",
                (Kind::CapCore, RIDGE) => "frostcore",
                (Kind::HeartCore, DESERT) => "bonecore",
                (Kind::Club, DESERT) => "bonewrist",
                _ => kind.stats().model,
            };
            commands.spawn((LevelThing, e, Piece { index, core: is_core }, Appearance::Model(model), away)).id()
        };
        parts.push(piece(core, 0, true, &mut commands));
        for i in 0..count {
            parts.push(piece(outer, i, false, &mut commands));
        }
        if rendered.is_some() {
            for (i, p) in props.iter().enumerate() {
                parts.push(commands.spawn((LevelThing, Prop(i), Appearance::Model(p), away)).id());
            }
            let arms = &arms(world)[level];
            let (n, links) = if m.guardian { arms.guardian } else { arms.boss };
            for arm in 0..n {
                for k in 0..links {
                    let tip = k + 1 == links && arms.tip.is_some();
                    // The ribs of Old Bones sit where a chest would be.
                    let link = if arms.style == Style::Bones && !m.guardian && (3..19).contains(&k) { "limb_ribs" } else { arms.link };
                    let model = arms.tip.filter(|_| tip).unwrap_or(link);
                    parts.push(commands.spawn((LevelThing, Link { arm, k, tip }, Appearance::Model(model), away)).id());
                }
            }
            parts.push(commands.spawn((LevelThing, Lamp, PointLight { color: lamp_color(world, level), intensity: 0.0, range: 26.0, ..default() }, away)).id());
        }
        let boss_ = commands.spawn((
            LevelThing,
            Boss {
                form, name: if m.guardian { mother } else { boss }, hp0, world, level, age: 0.0, cd: 0.0, beat: 0, bare: None, fury: None,
                mark: if m.guardian { 0.0 } else { FURY * core_hp / hp0 }, great: 2.5, greats: 0, lunge: None, course: 0.0, writhe: 0.0, lit: 1.0, spark: 0.0, pos: vec2(0.0, 20.0), tame: m.show.is_some(),
            },
        )).id();
        if let Some(stage) = m.show {
            commands.entity(stage).add_children(&parts).add_child(boss_);
            continue;
        }
        sfx.write(Sfx("warning"));
        toast.write(Toast::big(if m.guardian { mother } else { boss }));
        if !m.guardian {
            toast.write(Toast::small(about));
            sfx.write(Sfx("roar"));
        }
    }
}

const MATRONS: [&str; REGIONS] = ["matron_jungle", "matron_swamp", "matron_water", "matron_desert", "matron_mountain", "matron_trench", "matron_lava"];
const LAMPS: [Color; REGIONS] = [
    Color::srgb(1.0, 0.72, 0.30), Color::srgb(0.55, 0.65, 1.0), Color::srgb(0.45, 0.80, 1.0),
    Color::srgb(1.0, 0.55, 0.30), Color::srgb(0.70, 0.88, 1.0), Color::srgb(0.62, 0.95, 0.80), Color::srgb(1.0, 0.35, 0.22),
];

const WARDENS: [&str; 6] = ["warden_skin", "warden_mains", "warden_cradle", "warden_works", "warden_mind", "warden_engine"];

/// The light it gives off.
pub fn lamp_color(world: World, level: usize) -> Color {
    if world == World::Living { LAMPS[level] } else { Color::LinearRgba(world::accent(level)) }
}

/// Evens out boss health from region to region on top of the general growth.
const BOSS_HP: [f32; REGIONS] = [1.0, 0.72, 1.25, 0.85, 1.05, 0.95, 0.90];
const MACHINE_HP: [f32; 6] = [0.46, 1.05, 0.73, 1.46, 1.05, 1.0];

fn buds(level: usize) -> usize {
    (3 + level / 2).min(5)
}

/// Lantern Jaw puts its light out again and again, and is somewhere else when it comes back: how bright it is, from 0 to 1.
fn lantern(age: f32) -> f32 {
    let t = age % 6.5;
    1.0 - smooth((t - 4.2) / 0.35) + smooth((t - 6.0) / 0.2)
}

/// Links of the Long Chain, how far apart they are, and how long its body is.
const BELLS: usize = 12;
const LINK: f32 = 2.3;
const LONG: f32 = BELLS as f32 * LINK;

/// The way the Long Chain swims: a figure of eight across the whole field.
fn trail(at: f32) -> Vec2 {
    vec2(16.5 * at.sin(), 5.4 + 3.5 * (2.0 * at + 0.5).sin())
}

/// Lays `count` points along that way, `step` apart and beginning at the head: where each one is, and the way ahead.
fn chain(head: f32, count: usize, step: f32) -> Vec<(Vec2, Vec2)> {
    let mut out = Vec::with_capacity(count);
    let (mut p, mut at, mut way, mut next) = (head, trail(head), 0.0, 0.0);
    while out.len() < count {
        p -= 0.02;
        let behind = trail(p);
        let d = behind.distance(at);
        while way + d >= next && out.len() < count {
            out.push((at.lerp(behind, (next - way) / d), (at - behind) / d));
            next += step;
        }
        (at, way) = (behind, way + d);
    }
    out
}

/// How far behind the head the light is that runs up the chain. It starts one link behind the tail, so that the last link sees it
/// coming like all the others, and rests a while in the head.
fn spark(age: f32, round: f32) -> f32 {
    (LONG + LINK) * (1.0 - (age / round).fract() / 0.86).max(0.0)
}

/// Whether that light has come to link `i` on its way between two pictures.
fn reached(from: f32, to: f32, i: usize) -> bool {
    let s = i as f32 * LINK;
    from > s && to <= s
}

/// How bright a light of a noose is, `wait` being when it is its turn. It hurts nobody before it is fully there.
fn lit(age: f32, wait: f32) -> f32 {
    smooth((age - wait) / 0.2)
}

/// Where the limbs of a striker are held, how far out its fist is, and the crown of Old Bones, before scaling.
const FIST: f32 = 3.7;
const CROWN: Vec2 = vec2(0.0, 2.15);

fn limb_pivot(i: usize) -> Vec2 {
    vec2(if i == 0 { -6.1 } else { 6.1 }, 2.6)
}

fn limb_shoulder(i: usize) -> Vec2 {
    vec2(if i == 0 { -1.7 } else { 1.7 }, 3.5)
}

/// Limbs hang straight down, swing outwards and come down again. They never swing inwards, where they would cover the head.
fn limb_angle(i: usize, swing: f32, age: f32) -> f32 {
    let side = if i == 0 { 1.0 } else { -1.0 };
    side * (0.04 - 0.80 * swing + 0.05 * (age * 2.0).sin())
}

/// Overshooting ease: a muscle that jerks with each beat.
fn tick_ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 3.2 * t * t * t + 2.2 * t * t
}

type Pieces<'w, 's> = Query<'w, 's, (&'static Piece, &'static mut Enemy, &'static mut Transform), Without<Prop>>;
type Props<'w, 's> = Query<'w, 's, (&'static Prop, &'static mut Transform), (Without<Piece>, Without<Player>)>;

/// The common part of a pose, after the entrance and the course have advanced.
struct Motion {
    across: f32,
    arrive: f32,
    big: f32,
    scale: Vec3,
    deep: f32,
    live: bool,
    ready: bool,
}

struct Volley {
    target: Vec2,
    speed: f32,
    ammo: Ammo,
}

impl Volley {
    fn aim(&self, from: Vec2) -> Vec2 {
        (self.target - from).normalize_or(Vec2::NEG_Y)
    }

    /// The Chain sights along its head and fires just beyond it.
    fn fan(&self, commands: &mut Commands, from: Vec2, sight: Vec2, angles: impl IntoIterator<Item = f32>) {
        let aim = self.aim(sight);
        for angle in angles {
            foe_shot(commands, from, Vec2::from_angle(angle).rotate(aim) * self.speed, self.ammo);
        }
    }

    fn broken_ring(&self, commands: &mut Commands, centre: Vec2, radius: f32, scale: f32, speed: f32, phase: f32, count: i32, skip_every: i32) {
        for i in 0..count {
            if i % skip_every != 0 {
                let a = phase + i as f32 / count as f32 * TAU;
                // Scale the offset last to keep the launch point identical at every angle.
                let direction = Vec2::from_angle(a);
                foe_shot(commands, centre + direction * radius * scale, direction * speed, self.ammo);
            }
        }
    }
}

fn direct(
    mut commands: Commands,
    clock: Res<Clock>,
    mut bosses: Query<&mut Boss>,
    mut pieces: Pieces,
    mut props: Props,
    player: Query<&Transform, (With<Player>, Without<Piece>, Without<Prop>)>,
    mut shake: ResMut<Shake>,
    mut sfx: MessageWriter<Sfx>,
    mut boom: MessageWriter<Boom>,
    mut toast: MessageWriter<Toast>,
    mut hits: ResMut<Pending<HitPlayer>>,
    mut run: ResMut<Run>,
    mut dust: Local<f32>,
) {
    let Ok(mut b) = bosses.single_mut() else { return };
    let dt = clock.dt;
    let was = b.age;
    b.age += dt;
    // A tame one never gets to its next shot.
    b.cd = if b.tame { 9.0 } else { b.cd - dt };
    b.writhe += dt * if b.fury.is_some() { 1.9 } else if b.bare.is_some() { 1.35 } else { 1.0 };
    let outer = pieces.iter().filter(|(p, ..)| !p.core).count();
    let core = pieces.iter().find(|(p, ..)| p.core).map_or(1.0, |(_, e, _)| e.hp / e.max);
    if outer == 0 {
        if b.bare.is_none() {
            b.cd = 1.2;
            shake.0 = 1.0;
            sfx.write(Sfx("heart"));
        }
        b.bare = Some(b.bare.unwrap_or(0.0) + dt);
    }
    if core < FURY && !b.guardian() {
        if b.fury.is_none() {
            shake.0 = 1.0;
            sfx.write(Sfx("roar"));
            toast.write(Toast::small(run.world().words().furious));
            for (size, out) in [(3.0, 0.0), (1.6, 3.0), (1.6, -3.0)] {
                boom.write(Boom::large(b.pos + Vec2::X * out, size, What::Made(burst::of(Kind::HeartCore, b.world, b.level))).over(2.0));
            }
            b.great = b.great.min(1.6);
        }
        b.fury = Some(b.fury.unwrap_or(0.0) + dt);
    }
    // Everything large uses the whole width, and hurries once its guard is down.
    let (reach, rate) = match b.form {
        // In the dark it hurries, and leaves by another way than it came.
        Form::Matron => (15.0, 0.38 + 0.75 * (1.0 - b.lit)),
        // At one speed along its whole way, however that bends.
        Form::Chain => (0.0, if b.fury.is_some() { 7.6 } else if b.bare.is_some() { 6.4 } else { 4.8 } * 0.02 / trail(b.course + 0.02).distance(trail(b.course))),
        Form::Wheel => (13.0, if b.bare.is_some() { 0.6 } else { 0.34 }),
        Form::Lidded => (12.0, if b.bare.is_some() { 0.42 } else { 0.32 }),
        Form::Striker => (10.0, if b.bare.is_some() { 0.55 } else { 0.3 }),
    };
    let entrance = b.entrance();
    if b.age > entrance && b.lunge.is_none() {
        b.course += rate * dt;
    }
    let across = if b.tame { 0.12 } else { 1.0 } * reach * b.course.sin();
    let (age, level) = (b.age, b.level as f32);
    let ship = player.single().ok().map(|t| t.translation.truncate());
    let target = ship.unwrap_or(vec2(0.0, -8.0));
    let arrive = smooth(age / entrance);
    let live = age > entrance;
    if live && was <= entrance {
        b.cd = 0.9;
    }
    let big = b.size();
    // Guardians fly in from above. Bosses come up out of the ground, blurred at first, and the ground gives way.
    let deep = if b.guardian() { 0.0 } else { -13.5 * (1.0 - arrive) };
    let scale = Vec3::splat(big * if b.guardian() { 1.0 } else { 0.6 + 0.4 * arrive });
    if !live && !b.guardian() && !b.tame {
        shake.0 = shake.0.max(0.30 + 0.35 * (1.0 - arrive));
        *dust -= dt;
        if *dust <= 0.0 && age < entrance * 0.8 {
            *dust = 0.17;
            boom.write(Boom::new(b.pos + Vec2::from_angle(fastrand::f32() * TAU) * (3.0 + 4.5 * fastrand::f32()), 0.5 + 0.7 * fastrand::f32()));
        }
    }
    // Out of reach until it has arrived.
    for (_, mut e, _) in &mut pieces {
        e.armored = !live;
        e.radius = if live { e.kind.stats().radius * big } else { -1.0 };
    }

    // The great attacks. Other fire waits for them.
    if live && b.bare.is_some_and(|t| t > 0.8) && ship.is_some() {
        b.great -= dt;
        if b.great <= 0.0 {
            let g = great(b.world, b.level, b.greats);
            b.greats += 1;
            let mad = b.fury.is_some();
            b.great = if mad { 6.0 } else { 8.5 };
            b.cd = b.cd.max(great_lasts(g));
            unleash(&mut commands, &mut run, g, &mut b, target, mad);
            sfx.write(Sfx(match g {
                Great::Rays | Great::Gaze => "ray",
                Great::Lattice => "warning",
                _ => "roar",
            }));
        }
    }
    let ready = live && b.cd <= 0.0;
    let motion = Motion { across, arrive, big, scale, deep, live, ready };
    let volley = Volley { target, speed: 6.0 + 0.4 * level, ammo: b.ammo() };

    match b.form {
        Form::Matron => matron::direct(&mut b, motion, volley, &mut pieces, &mut props, &mut commands, &mut sfx),
        Form::Wheel => wheel::direct(&mut b, motion, volley, &mut pieces, &mut props, &mut commands, &mut sfx),
        Form::Lidded => lidded::direct(&mut b, motion, volley, &mut pieces, &mut props, &mut commands),
        Form::Chain => chain::direct(&mut b, motion, volley, &mut pieces, &mut props, &mut commands, &mut sfx),
        Form::Striker => striker::direct(&mut b, motion, volley, &mut pieces, &mut props, &mut commands, &mut sfx,
            ship, dt, &mut hits, &mut shake, &mut boom),
    }
}

/// Starts one of the great attacks.
fn unleash(commands: &mut Commands, run: &mut Run, g: Great, b: &mut Boss, ship: Vec2, mad: bool) {
    let roll = run.random.boss.f32();
    let beam = |commands: &mut Commands, beam: Beam, glow: Glow| {
        commands.spawn((LevelThing, beam, Appearance::Beam(glow), Transform::from_scale(Vec3::ZERO)));
    };
    match g {
        Great::Rays => {
            let n = if mad { 5 } else { 4 };
            let turn: f32 = if roll < 0.5 { 0.42 } else { -0.42 };
            // The ship starts out in a gap, but has to move before the beam behind it arrives.
            let first = (ship - b.pos).to_angle() - turn.signum() * TAU / n as f32 * 0.35;
            for i in 0..n {
                let angle = first + i as f32 / n as f32 * TAU;
                beam(commands, Beam { age: 0.0, angle, turn, from: None, hunt: 0.0, tell: RAY_TELL, burn: RAY_BURN }, Glow::Ruby);
            }
        }
        Great::Seeds => {
            let n = if mad { 7 } else { 5 };
            for i in 0..n {
                let a = -PI * (0.12 + 0.76 * (i as f32 + 0.5) / n as f32);
                let vel = Vec2::from_angle(a) * (5.0 + 2.5 * ((i as f32 * 0.618 + roll).fract()));
                commands.spawn((
                    LevelThing,
                    Shot { vel, damage: 16.0, radius: 0.45, foe: true, homing: false, splash: 0.0, life: 9.0 },
                    Fuse { angle: run.random.boss.f32() * TAU, left: 1.15 + 0.12 * i as f32, into: if mad { 11 } else { 9 } },
                    Whirl(Ammo::Seed),
                    Appearance::Shot(Ammo::Seed),
                    Transform::from_translation((b.pos + Vec2::from_angle(a) * 3.0).extend(0.3)),
                ));
            }
        }
        Great::Tide => {
            commands.spawn((LevelThing, Tide { left: if mad { 4 } else { 3 }, next: 0.5, gap: next_gap(ship.x, roll) }));
        }
        Great::Lunge => b.lunge = Some((0.0, ship.x)),
        Great::Noose => {
            let (ammo, lights) = (Kind::ChainHead.ammo(TRENCH).unwrap_or(Ammo::Hoop), noose(roll));
            for (i, angle) in lights.iter().enumerate() {
                let wait = i as f32 / lights.len() as f32 * 0.8 * NOOSE_TELL;
                commands.spawn((
                    LevelThing,
                    Shot { vel: Vec2::ZERO, damage: 12.0, radius: 0.22, foe: true, homing: false, splash: 0.0, life: 9.0 },
                    Unlit,
                    Strung { age: 0.0, wait, middle: ship, angle: *angle, pull: if mad { 4.4 } else { 3.2 } },
                    Whirl(ammo),
                    Appearance::Shot(ammo),
                    Transform::from_translation((ship + Vec2::from_angle(*angle) * NOOSE_R).extend(0.3)).with_scale(Vec3::ZERO),
                ));
            }
        }
        Great::Gaze => {
            // It looks a little beside the ship, so that whoever keeps going gets away.
            let off = if roll < 0.5 { 0.30 } else { -0.30 };
            let sides: &[f32] = if mad { &[1.0, -1.0] } else { &[1.0] };
            for side in sides {
                let angle = (ship - b.pos).to_angle() + off * side * if mad { 1.5 } else { 1.0 };
                beam(commands, Beam { age: 0.0, angle, turn: 0.0, from: None, hunt: world::GAZE_TURN * if mad { 0.6 } else { 1.0 }, tell: RAY_TELL, burn: world::GAZE_BURN }, Glow::Signal);
            }
        }
        Great::Surge => {
            commands.spawn((LevelThing, Surge { left: if mad { 4 } else { 3 }, next: 0.6, gap: world::next_height(ship.y.clamp(-9.0, 1.0), roll), side: if ship.x > 0.0 { -1.0 } else { 1.0 } }));
        }
        Great::Brood => play::brood(commands, run, Kind::Dart, if mad { 7 } else { 5 }, b.pos.x),
        Great::Lattice => {
            for set in 0..if mad { 3 } else { 2 } {
                for (from, angle) in world::lattice(ship, (set % 2 == 0) == (roll < 0.5)) {
                    beam(commands, Beam { age: -world::LATTICE_STEP * set as f32, angle, turn: 0.0, from: Some(from), hunt: 0.0, tell: world::LATTICE_TELL, burn: world::LATTICE_BURN }, Glow::Signal);
                }
            }
        }
        Great::Echo => {
            commands.spawn((LevelThing, Trail { left: if mad { 11 } else { 8 }, next: 0.2 }));
        }
        Great::Cage => {
            for (at, dir) in cage(ship, roll) {
                commands.spawn((
                    LevelThing,
                    Shot { vel: Vec2::ZERO, damage: 12.0, radius: 0.24, foe: true, homing: false, splash: 0.0, life: 9.0 },
                    Waiting { left: if mad { 0.75 } else { 0.95 }, vel: dir * 7.0 },
                    Whirl(Ammo::Frost),
                    Appearance::Shot(Ammo::Frost),
                    Transform::from_translation(at.extend(0.3)).with_scale(Vec3::ZERO),
                ));
            }
        }
    }
}

/// Turns the beams with their boss and burns the ship if it is in the way.
fn beams(mut commands: Commands, clock: Res<Clock>, boss: Query<&Boss>, player: Query<&Transform, (With<Player>, Without<Beam>)>, mut q: Query<(Entity, &mut Transform, &mut Beam)>, mut hits: ResMut<Pending<HitPlayer>>, mut shake: ResMut<Shake>) {
    let Ok(b) = boss.single() else {
        q.iter().for_each(|(e, ..)| commands.entity(e).despawn());
        return;
    };
    for (e, mut t, mut r) in &mut q {
        r.age += clock.dt;
        let burn = r.age - r.tell;
        if burn > r.burn {
            commands.entity(e).despawn();
            continue;
        }
        if r.age < 0.0 {
            continue;
        }
        let from = r.from.unwrap_or(b.pos);
        let ship = player.single().ok().map(|p| p.translation.truncate());
        // The thread stands still, so that it can be trusted. Only the beam moves.
        if burn > 0.0 {
            r.angle += r.turn * clock.dt;
            if let Some(ship) = ship {
                let off = Vec2::from_angle(r.angle).angle_to(ship - from);
                r.angle += off.clamp(-r.hunt * clock.dt, r.hunt * clock.dt);
            }
            shake.0 = shake.0.max(0.35);
        }
        let k = if burn > 0.0 { (burn * if r.from.is_some() { 20.0 } else { 9.0 }).min(1.0) * ((r.burn - burn) * 6.0).min(1.0) } else { 0.0 };
        let width = if burn > 0.0 { world::BAR * k * (1.0 + 0.10 * (clock.t * 60.0).sin()) } else { 0.035 + 0.02 * (r.age * 24.0).sin() };
        let d = Vec2::from_angle(r.angle);
        let len = 52.0;
        t.translation = (from + d * (if r.from.is_some() { 0.0 } else { 1.6 } + len / 2.0)).extend(0.35);
        t.rotation = Quat::from_rotation_z(r.angle - PI / 2.0);
        t.scale = vec3(width.max(0.01), len, width.max(0.01));
        if k > 0.6 && ship.is_some_and(|s| off_the_ray(from, r.angle, s) < world::BAR + 0.38) {
            hits.write(HitPlayer(20.0, from));
        }
    }
}

/// Tides, seeds with a fuse and frost that waits.
fn hazards(
    mut commands: Commands,
    clock: Res<Clock>,
    mut run: ResMut<Run>,
    boss: Query<&Boss>,
    mut tides: Query<(Entity, &mut Tide)>,
    mut seeds: Query<(Entity, &mut Transform, &mut Fuse), Without<Waiting>>,
    mut frost: Query<(Entity, &mut Transform, &mut Shot, &mut Waiting), (Without<Fuse>, Without<Strung>)>,
    mut strung: Query<(Entity, &mut Transform, &mut Shot, &mut Strung, Has<Unlit>), Without<Fuse>>,
    mut boom: MessageWriter<Boom>,
    mut sfx: MessageWriter<Sfx>,
) {
    let dt = clock.dt;
    let own = boss.single().map_or(Ammo::Spore, Boss::ammo);
    for (e, mut t) in &mut tides {
        t.next -= dt;
        if t.left == 0 || boss.is_empty() {
            commands.entity(e).despawn();
        } else if t.next <= 0.0 {
            t.next += TIDE_EVERY;
            t.left -= 1;
            for x in tide(t.gap) {
                foe_shot(&mut commands, vec2(x, HALF_H + 0.8), Vec2::NEG_Y * TIDE_SPEED, own);
            }
            t.gap = next_gap(t.gap, run.random.boss.f32());
            sfx.write(Sfx("heart"));
        }
    }
    for (e, mut t, mut f) in &mut seeds {
        f.left -= dt;
        // Beats faster the closer it is to bursting.
        t.scale = Vec3::splat(1.1 + 0.18 * (f.left * f.left * 30.0).sin());
        if f.left <= 0.0 {
            let at = t.translation.truncate();
            ring(&mut commands, at, f.into, 4.4, f.angle, own);
            boom.write(Boom::spark(at, Glow::Violet));
            sfx.write(Sfx("spit"));
            commands.entity(e).despawn();
        }
    }
    for (e, mut t, mut s, mut w) in &mut frost {
        w.left -= dt;
        t.scale = Vec3::splat((t.scale.x + 3.0 * dt).min(1.25));
        if w.left <= 0.0 {
            s.vel = w.vel;
            commands.entity(e).remove::<Waiting>();
        }
    }
    for (e, mut t, mut s, mut l, dark) in &mut strung {
        l.age += dt;
        let there = lit(l.age, l.wait);
        t.scale = Vec3::splat(1.25 * there);
        if dark && there >= 1.0 {
            commands.entity(e).remove::<Unlit>();
        }
        // It is moved like any other shot, so it is told where to be with the next picture.
        let (r, turned) = tighten(l.age + dt, l.pull);
        let to = l.middle + Vec2::from_angle(l.angle + turned) * r;
        s.vel = (to - t.translation.truncate()) / dt.max(1e-4);
    }
}

/// Surges, and the marks that an echo leaves behind the ship.
fn machinery(
    mut commands: Commands,
    clock: Res<Clock>,
    mut run: ResMut<Run>,
    boss: Query<&Boss>,
    player: Query<&Transform, (With<Player>, Without<Mark>)>,
    mut surges: Query<(Entity, &mut Surge)>,
    mut trails: Query<(Entity, &mut Trail)>,
    mut marks: Query<(Entity, &mut Transform, &mut Mark)>,
    mut boom: MessageWriter<Boom>,
    mut sfx: MessageWriter<Sfx>,
) {
    let dt = clock.dt;
    let own = boss.single().map_or(Ammo::Glance, Boss::ammo);
    for (e, mut s) in &mut surges {
        s.next -= dt;
        if s.left == 0 || boss.is_empty() {
            commands.entity(e).despawn();
        } else if s.next <= 0.0 {
            s.next += world::SURGE_EVERY;
            s.left -= 1;
            for y in world::surge(s.gap) {
                foe_shot(&mut commands, vec2(s.side * (HALF_W + 0.8), y), Vec2::NEG_X * s.side * world::SURGE_SPEED, own);
            }
            s.gap = world::next_height(s.gap, run.random.boss.f32());
            s.side = -s.side;
            sfx.write(Sfx("heart"));
        }
    }
    for (e, mut t) in &mut trails {
        t.next -= dt;
        if t.left == 0 || boss.is_empty() {
            commands.entity(e).despawn();
        } else if t.next <= 0.0 {
            t.next += world::ECHO_EVERY;
            t.left -= 1;
            if let Ok(ship) = player.single() {
                commands.spawn((LevelThing, Mark(world::ECHO_LAG, run.random.boss.f32() * TAU), Appearance::Shot(Ammo::Echo), Transform::from_translation(ship.translation.with_z(-0.4)).with_scale(Vec3::ZERO)));
            }
        }
    }
    for (e, mut t, mut m) in &mut marks {
        m.0 -= dt;
        // It closes like an eye, and bursts when it is shut.
        t.scale = Vec3::splat(2.6 * (m.0 / world::ECHO_LAG).max(0.25) * smooth((world::ECHO_LAG - m.0) * 8.0));
        t.rotate_local_z(-4.0 * dt);
        if m.0 <= 0.0 {
            let at = t.translation.truncate();
            if !boss.is_empty() {
                ring(&mut commands, at, 7, 5.0, m.1, own);
                boom.write(Boom::spark(at, Glow::Signal));
                sfx.write(Sfx("spit"));
            }
            commands.entity(e).despawn();
        }
    }
}

/// The time machines live by: a step, and a rest.
fn clockwork(t: f32) -> f32 {
    const STEPS: f32 = 1.5;
    let k = t * STEPS;
    (k.floor() + tick_ease(k.fract() * 2.4)) / STEPS
}

/// Where an arm is at `s` units from the body, relative to the boss and before its size. `t` is the time it lives by.
fn along(style: Style, guardian: bool, arm: usize, arms: usize, s: f32, t: f32) -> Vec3 {
    let (i, root) = (arm as f32, (arm as f32 + 0.5) / arms as f32 * TAU);
    if guardian {
        // Streamers behind the mother flower.
        let a = root + t * 0.25 + 0.30 * (t * 1.7 - s * 0.8 + i * 2.0).sin() * (s / 4.0);
        return (Vec2::from_angle(a) * (1.3 + s * 0.85)).extend(-0.5 - 0.30 * s);
    }
    let (a, r, z) = match style {
        // Vines feel their way outwards.
        Style::Vine => (root + 0.32 * (t * 0.8 - s * 0.35 + i * 1.7).sin() * (s / 6.0).min(1.3), 3.0 + s * 0.90, -0.9 - 5.0 * smooth(s / 13.0)),
        // Threads barely stir.
        Style::Thread => (root + t * 0.05 + 0.40 * (t * 0.5 + i * 1.3 - s * 0.25).sin() * (s / 9.0), 3.2 + s * 0.85, -1.0 - 6.0 * smooth(s / 13.0)),
        // Tentacles curl and uncurl.
        Style::Tentacle => (root + 0.095 * s * (t * 0.55 + i * 0.9).sin() + 0.22 * (t * 1.2 - s * 0.45 + i * 2.0).sin(), 2.6 + s * (0.92 - 0.018 * s), -1.0 - 4.5 * smooth(s / 16.0)),
        // Struts have elbows: up to the knee, then down, and each lifts its foot in turn.
        Style::Strut => {
            let lift = (t * 1.1 + i * 2.1).sin().max(0.0);
            let knee = smooth(s / 6.5) - smooth((s - 6.5) / 8.0);
            (root + 0.16 * (t * 0.7 + i * 1.9).sin() * (s / 9.0), 2.6 + s * 0.92, -0.9 - 6.5 * smooth(s / 13.0) * (1.0 - 0.35 * lift) + 0.4 * knee * (1.0 - smooth(s / 4.0)))
        }
        // Vessels run into the ground.
        _ => (root + 0.14 * (s * 0.5 + i * 2.0 + t * 0.5).sin(), 2.4 + s * 0.98, -0.8 - 12.0 * smooth(s / 19.0)),
    };
    (Vec2::from_angle(a) * r).extend(z)
}

/// The body of Old Bones: down from the skull, then in great loops across the desert floor. `u` runs from 0 to 1.
fn coils(from: Vec3, u: f32, t: f32) -> Vec3 {
    let far = vec3(16.5 * (u * 7.4 + 0.5 + t * 0.10).sin(), 17.0 - 33.0 * u, -8.8 + 0.8 * (u * 21.0 - t * 1.1).sin());
    from.lerp(far, smooth(u / 0.22))
}

/// Size of a link of Old Bones: a neck, a chest and a long tail.
fn vertebra(k: usize) -> f32 {
    let k = k as f32;
    if k < 3.0 { 1.2 } else if k < 19.0 { 1.45 * (1.0 - 0.04 * (k - 10.0).abs()) } else { 0.98 * (1.0 - 0.80 * (k - 18.0) / 28.0) }
}

/// Lays the links of Old Bones end to end along its coils: where each one is, and the way back towards the skull.
fn spine(pos: Vec2, big: f32, deep: f32, grown: f32, count: usize, t: f32) -> Vec<(Vec3, Vec3)> {
    let from = (pos + vec2(0.0, 4.2 * big)).extend(deep - 1.35 * big);
    let point = |u: f32| coils(from, u, t) + Vec3::Z * deep * smooth(u * 4.0) * 0.5;
    let mut out = Vec::with_capacity(count);
    let (mut last, mut way, mut next) = (point(0.0), 0.0, 0.0);
    for i in 1..=900 {
        let p = point(i as f32 / 900.0);
        way += p.distance(last);
        while way >= next && out.len() < count {
            out.push((p, last - p));
            let k = out.len();
            next += 0.62 * (vertebra(k - 1) + vertebra(k)) * grown;
        }
        last = p;
    }
    out.resize(count, (last, Vec3::Y));
    out
}

/// Points a link along its arm while its upper side keeps facing the camera, so that no link is twisted against the next.
fn facing(way: Vec3) -> Quat {
    let y = way.normalize_or(Vec3::Y);
    let x = y.cross(Vec3::Z).normalize_or(Vec3::X);
    Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y)))
}

/// Poses the arms and the lamp.
fn reach(
    clock: Res<Clock>,
    bosses: Query<&Boss>,
    mut links: Query<(&Link, &mut Transform), Without<Lamp>>,
    mut lamp: Query<(&mut Transform, &mut PointLight), (With<Lamp>, Without<Link>)>,
) {
    let Ok(b) = bosses.single() else { return };
    let (guardian, big, style) = (b.guardian(), b.size(), b.style());
    let machine = b.world == World::Bionic;
    // What pumps, pumps smoothly. Everything else moves in steps.
    let t = if machine { clockwork(b.writhe) } else { b.writhe };
    let arrive = smooth(b.age / b.entrance());
    let deep = if guardian { 0.0 } else { -13.5 * (1.0 - arrive) };
    // Arms unfold last.
    let grown = if guardian { 1.0 } else { 0.25 + 0.75 * smooth((b.age - 1.4) / 2.6) };
    let arms = &arms(b.world)[b.level];
    let (n, count) = if guardian { arms.guardian } else { arms.boss };
    let bones = if b.bones() { spine(b.pos, big, deep, grown, count, t) } else { vec![] };
    // The stem of the Long Chain, and in between the places its threads hang from.
    let stem = if b.form == Form::Chain { chain(b.course, count.max(n), LONG / (count - 1) as f32) } else { vec![] };
    for (l, mut tf) in &mut links {
        let part = l.k as f32 / (count - 1).max(1) as f32;
        if b.form == Form::Chain {
            let sway = |s: f32| 0.35 * (b.age * 2.2 - s * 0.35).sin();
            if l.arm == 0 {
                let (at, way) = stem[l.k];
                tf.translation = (at + way.perp() * sway(l.k as f32 * LONG / (count - 1) as f32)).extend(deep - 0.75);
                tf.rotation = facing(way.extend(0.0));
                tf.scale = vec3(1.1, LONG / (count - 1) as f32 / 1.7 * 1.15, 1.1) * (0.5 + 0.5 * grown);
                continue;
            }
            // Threads trail behind and below, to one side and the other.
            let (at, way) = stem[(l.arm - 1) * (count - 1) / (n - 2)];
            let side = if l.arm % 2 == 0 { 1.0 } else { -1.0 };
            let point = |s: f32| {
                let out = way.perp() * side * (0.5 * s + 0.5 * (t * 1.1 - s * 0.7 + l.arm as f32).sin() * (s / 3.0).min(1.0)) - way * 0.35 * s;
                (at + out * grown).extend(deep - 0.9 - 0.75 * s * grown)
            };
            let s = l.k as f32 * 0.75;
            let (near, far) = (point(s), point(s + 0.75));
            tf.translation = (near + far) / 2.0;
            tf.rotation = facing(near - far);
            tf.scale = vec3(0.42 * (1.0 - 0.7 * part), near.distance(far) / 1.7 * 1.15, 0.42 * (1.0 - 0.7 * part));
            continue;
        }
        if style == Style::Petals {
            // Frozen petals circle the bloom, spread wide when it is angry.
            let side = if l.arm == 0 { 1.0 } else { -1.0 };
            let open = if b.fury.is_some() { 1.0 } else { 0.0 };
            let a = side * t * 0.35 + (l.k as f32 + 0.5 * l.arm as f32) / count as f32 * TAU;
            let r = if guardian { 3.1 } else { 5.2 + 2.0 * l.arm as f32 + open * 0.8 } + if machine { 0.0 } else { 0.25 * (t * 1.6 + a * 3.0).sin() };
            tf.translation = (b.pos + Vec2::from_angle(a) * r * big * grown).extend(deep - 1.2 - 0.9 * l.arm as f32);
            // Petals rock on their stems. The teeth of a gear do not.
            tf.rotation = Quat::from_rotation_z(a - PI / 2.0) * Quat::from_rotation_y(if machine { 0.0 } else { 0.5 * (t * 0.9 + a * 2.0).sin() });
            tf.scale = Vec3::splat(if guardian { 0.55 } else { 1.0 + 0.25 * l.arm as f32 });
            continue;
        }
        if b.bones() {
            // The head end of a link points back towards the skull.
            let (at, back) = bones[l.k];
            (tf.translation, tf.rotation, tf.scale) = (at, facing(back), Vec3::splat(vertebra(l.k)));
            continue;
        }
        let step = if guardian { 1.05 } else if style == Style::Tentacle { 1.1 } else { 1.55 };
        let place = |s: f32| {
            let p = along(style, guardian, l.arm, n, s * grown, t);
            // Vessels stay where they are rooted, however far the heart swings.
            let hold = if style == Style::Vessel && !guardian { smooth(s / 17.0) } else { 0.0 };
            vec3(b.pos.x * (1.0 - hold) + p.x * big, b.pos.y + p.y * big, deep * (1.0 - hold) + p.z)
        };
        let s = l.k as f32 * step;
        let (near, far) = (place(s - step / 2.0), place(s + step / 2.0));
        let way = far - near;
        // What grows at the end sits right on the last link.
        tf.translation = if l.tip { near - way * 0.15 } else { (near + far) / 2.0 };
        tf.rotation = facing(way);
        let mut thick = big * if guardian { 0.55 } else { 1.1 } * (1.0 - 0.55 * part);
        if style == Style::Vessel {
            // Each beat sends a swelling down the vessels.
            thick *= 1.0 + 0.32 * (b.writhe * 4.2 - s * 0.55).sin().max(0.0).powi(4);
        }
        let long = way.length() / 1.7 * 1.12;
        tf.scale = if l.tip { Vec3::splat(big * if guardian { 0.45 } else { 0.95 } * (1.0 + 0.10 * (t * 3.0 + l.arm as f32).sin())) } else { vec3(thick, long, thick) };
    }
    for (mut tf, mut lamp) in &mut lamp {
        // The light of the Long Chain is where it runs. All others give off theirs from above the middle, for what can be hurt is there,
        // and a light on top of it would point it out.
        tf.translation = if b.form == Form::Chain { chain(b.course, 2, b.spark.max(0.01))[1].0.extend(deep + 3.5) } else { (b.pos + vec2(0.0, 5.0)).extend(deep + 5.5) };
        let beat = (clock.t * if b.fury.is_some() { 9.0 } else { 5.0 }).sin().max(0.0).powi(3);
        let glow = if guardian { 0.35 } else if b.fury.is_some() { 1.5 } else { 0.8 };
        lamp.intensity = 900_000.0 * glow * arrive * (0.45 + 0.75 * beat);
        if b.world.dark(b.level) {
            // There it is the brightest thing for a long way, and does not flicker.
            lamp.intensity = 5_000_000.0 * arrive * b.lit * if b.fury.is_some() { 0.7 + 0.5 * beat } else { 1.0 };
        }
        lamp.color = if b.fury.is_some() { Color::srgb(1.0, 0.16, 0.10) } else { lamp_color(b.world, b.level) };
    }
}

fn fall(
    mut commands: Commands,
    mut clock: ResMut<Clock>,
    mut killed: ResMut<Pending<Killed>>,
    bosses: Query<(Entity, &Boss)>,
    pieces: Query<Entity, Or<(With<Piece>, With<Lamp>)>>,
    body: Query<(Entity, &Transform), Or<(With<Prop>, With<Link>)>>,
    run: Res<Run>,
    mut down: ResMut<Pending<BossDown>>,
    mut shake: ResMut<Shake>,
    mut sfx: MessageWriter<Sfx>,
    mut toast: MessageWriter<Toast>,
) {
    let core = |k: Kind| matches!(k, Kind::Matron | Kind::MawCore | Kind::CapCore | Kind::HeartCore | Kind::ChainHead);
    for k in killed.drain().filter(|k| core(k.kind)) {
        let Ok((e, b)) = bosses.single() else { continue };
        debug!("{} defeated by {:?}", b.name, k.by);
        commands.entity(e).despawn();
        pieces.iter().filter(|r| *r != k.entity).for_each(|r| commands.entity(r).try_despawn());
        // The body comes apart and sinks into the land.
        for (part, t) in &body {
            let out = (t.translation.truncate() - k.pos).normalize_or(Vec2::NEG_Y);
            let vel = (out * (1.0 + 3.5 * fastrand::f32())).extend(1.0 + 4.0 * fastrand::f32());
            let spin = vec3(fastrand::f32() - 0.5, fastrand::f32() - 0.5, fastrand::f32() - 0.5) * 2.4;
            commands.entity(part).remove::<(Prop, Link)>().insert(Falling { vel, spin });
        }
        commands.spawn((LevelThing, Wreck { age: 0.0, next: 0.0, at: k.pos, guardian: b.guardian(), made: burst::of(k.kind, b.world, b.level) }));
        down.write(BossDown { guardian: b.guardian(), pos: k.pos });
        let words = run.world().words();
        shake.0 = 1.0;
        sfx.write(Sfx(burst::sounds(b.world)[2]));
        if !b.guardian() {
            clock.hush = 1.3;
            sfx.write(Sfx("roar"));
        }
        toast.write(Toast::big(if b.guardian() { words.path_opens } else { words.region_done }));
        // Despawning is deferred. Only one core can end this encounter.
        break;
    }
}

fn sink(mut commands: Commands, clock: Res<Clock>, mut q: Query<(Entity, &mut Transform, &mut Falling)>) {
    for (e, mut t, mut f) in &mut q {
        f.vel.z -= 9.0 * clock.dt;
        t.translation += f.vel * clock.dt;
        t.rotate(Quat::from_scaled_axis(f.spin * clock.dt));
        if t.translation.z < -20.0 {
            commands.entity(e).despawn();
        }
    }
}

fn wrecks(mut commands: Commands, clock: Res<Clock>, mut q: Query<(Entity, &mut Wreck)>, mut boom: MessageWriter<Boom>, mut shake: ResMut<Shake>) {
    for (e, mut w) in &mut q {
        w.age += clock.dt;
        let (size, long) = if w.guardian { GUARDIAN_END } else { BOSS_END };
        if w.age > long {
            boom.write(Boom::large(w.at, size, What::End(w.made, w.guardian)));
            shake.0 = 1.0;
            commands.entity(e).despawn();
        } else if w.age > w.next {
            // Faster and faster, and larger.
            let k = w.age / long;
            w.next += 0.17 - 0.09 * k;
            let off = Vec2::from_angle(fastrand::f32() * TAU) * fastrand::f32().sqrt() * size * (0.6 + 0.6 * k);
            // On top of the body for as long as that is there.
            boom.write(Boom::large(w.at + off, 0.7 + 0.8 * k + 0.7 * fastrand::f32(), What::Crumble(w.made)).over(1.6 * (1.0 - k)));
            shake.0 = shake.0.max(0.55);
        }
    }
}

#[cfg(test)]
mod arenas;

#[cfg(test)]
mod tests {
    use super::*;

    /// Arms are scenery, however large: nothing that cannot hurt may cross the plane of the fight.
    #[test]
    fn arms_stay_below_the_fight() {
        // Old Bones, the rings and the body of the Long Chain have ways of their own.
        let bent = ARMS.iter().chain(&HARNESS).filter(|a| !matches!(a.style, Style::Bones | Style::Petals));
        for Arms { style, link, guardian, boss, .. } in bent {
            for (guardian, (arms, links)) in [(true, *guardian), (false, *boss)] {
                if *style == Style::Stem && !guardian {
                    continue;
                }
                for i in 0..arms * 40 {
                    let (arm, t) = (i % arms, i as f32 * 0.37);
                    for k in 0..links {
                        let p = along(*style, guardian, arm, arms, k as f32 * 1.55, t);
                        assert!(p.is_finite() && p.z < -0.4, "{link}, arm {arm}, link {k}: {p}");
                    }
                }
            }
        }
        for i in 0..400 {
            let p = coils(vec3(0.0, 12.0, -0.4), i as f32 / 400.0, i as f32 * 0.21);
            assert!(p.z < -0.3 && p.x.abs() < 24.0, "{p}");
        }
    }

    #[test]
    fn limbs_never_cover_the_head() {
        for i in 0..2 {
            for step in 0..=200 {
                let (swing, age) = (step as f32 / 100.0 - 0.2, step as f32 * 0.37);
                // From the elbow to the tips of the claws, which spread one unit to each side.
                for along in [1.0, FIST, 5.3, 7.0] {
                    let at = limb_pivot(i) + Vec2::from_angle(limb_angle(i, swing.clamp(0.0, 1.0), age)).rotate(vec2(0.0, -along));
                    assert!(at.x.abs() - 1.0 > 3.4, "limb {i} reaches {at} at swing {swing}");
                }
            }
        }
    }

    /// It must stay out of the lower half, where the ship has to be able to go, and hold together in every bend.
    #[test]
    fn the_long_chain_swims_in_one_piece() {
        for i in 0..500 {
            let body = chain(i as f32 * 0.05, BELLS + 1, LINK);
            assert_eq!(body.len(), BELLS + 1);
            assert!(body.iter().all(|(at, way)| at.x.abs() < HALF_W - 3.0 && (1.0..9.5).contains(&at.y) && (way.length() - 1.0).abs() < 1e-3), "{body:?}");
            assert!(body.windows(2).all(|w| (LINK * 0.8..LINK * 1.01).contains(&w[0].0.distance(w[1].0))), "torn apart: {body:?}");
        }
    }

    #[test]
    fn a_light_runs_up_the_chain() {
        let at: Vec<f32> = (0..300).map(|i| spark(i as f32 * 0.01, 3.0)).collect();
        assert!(at[0] > LONG && *at.last().unwrap() == 0.0 && at.windows(2).all(|w| w[1] <= w[0]));
    }

    /// At every pace of the fight, and at any frame rate down to the longest step the clock takes.
    #[test]
    fn every_link_fires_once_in_a_round() {
        for round in [3.0, 1.9, 1.5] {
            for dt in [1.0 / 120.0, 1.0 / 60.0, 1.0 / 30.0, 0.05] {
                let mut fired = [0; BELLS];
                let (mut last, rounds) = (0.0, 20);
                for step in 0..(round * rounds as f32 / dt) as usize {
                    let to = spark(step as f32 * dt, round);
                    (1..=BELLS).filter(|i| reached(last, to, *i)).for_each(|i| fired[i - 1] += 1);
                    last = to;
                }
                assert!(fired.iter().all(|n| (rounds - 1..=rounds).contains(n)), "rounds of {round} s, steps of {dt} s: {fired:?}");
            }
        }
    }

    #[test]
    fn a_noose_hurts_only_where_it_is_lit() {
        assert!(lit(0.0, 0.0) == 0.0 && lit(0.5, 0.6) == 0.0 && lit(0.7, 0.6) < 1.0 && lit(0.81, 0.6) == 1.0);
        assert!(lit(NOOSE_TELL, 0.8 * NOOSE_TELL * (1.0 - 1.0 / noose(0.0).len() as f32)) == 1.0, "all of it is there when it begins to tighten");
    }

    #[test]
    fn lantern_jaw_is_seen_most_of_the_time() {
        let lit: Vec<f32> = (0..1300).map(|i| lantern(i as f32 * 0.01)).collect();
        assert!(lit.iter().all(|l| (0.0..=1.0).contains(l)));
        let gone = lit.iter().filter(|l| **l < 0.5).count();
        assert!((200..450).contains(&gone), "{gone} of {}", lit.len());
    }

    #[test]
    fn every_boss_has_a_great_attack_of_its_own() {
        let mut seen = vec![];
        for world in World::ALL {
            let last = world.regions() - 1;
            let own: Vec<Great> = (0..last).map(|l| great(world, l, 0)).collect();
            assert!((0..last).all(|i| !own[i + 1..].contains(&own[i])));
            assert!((0..5).all(|n| own.contains(&great(world, last, n))) && great(world, last, 0) != great(world, last, 1));
            assert!(own.iter().all(|g| great_lasts(*g) < 5.0), "no time to shoot back");
            seen.extend(own);
        }
        assert!((0..seen.len()).all(|i| !seen[i + 1..].contains(&seen[i])), "the worlds share one: {seen:?}");
    }

    #[test]
    fn clockwork_steps_but_never_falls_behind() {
        let mut rests = 0;
        for i in 0..2000 {
            let (t, next) = (i as f32 * 0.01, (i + 1) as f32 * 0.01);
            assert!((clockwork(t) - t).abs() < 0.8, "{t}");
            rests += (clockwork(t) == clockwork(next)) as u32;
        }
        assert!(rests > 600, "it hardly ever rests: {rests}");
    }
}
