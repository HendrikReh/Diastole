//! Guardians and bosses. Each is a set of independent damageable parts and
//! decorative props, posed every frame from the boss's age, so there is no
//! hidden hierarchy to keep in sync with collision.
//!
//! Bosses rise out of the land they have taken over, with arms that reach across the picture. Each has a great attack
//! of its own once its guard is down, and gets furious when its core is close to giving in.

use std::f32::consts::{PI, TAU};

use bevy::{light::NotShadowCaster, prelude::*};

use crate::{
    Clock, Screen,
    art::{Art, Glow},
    audio::Sfx,
    design::*,
    fx::{Boom, Toast},
    play::{self, Enemy, HitPlayer, Killed, LevelThing, PlaySet, Player, Run, Shot, Whirl, foe_shot, ring},
    scene::Shake,
    voice::Say,
    world::{self, World},
};

#[derive(Message, Clone, Copy)]
pub struct SpawnBoss {
    pub guardian: bool,
    pub level: usize,
    pub grit: f32,
}

#[derive(Message)]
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
    pos: Vec2,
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
        if self.guardian() { 2.6 } else { 3.6 }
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
        (World::Living, 0) => Great::Rays,
        (World::Living, 1) => Great::Seeds,
        (World::Living, 2) => Great::Tide,
        (World::Living, 3) => Great::Lunge,
        (World::Living, 4) => Great::Cage,
        (World::Living, _) => [Great::Rays, Great::Tide, Great::Cage, Great::Seeds][n % 4],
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
struct Mark(f32);

/// A seed that bursts into a ring.
#[derive(Component)]
struct Fuse {
    left: f32,
    into: u32,
}

/// A shot that waits before it flies.
#[derive(Component)]
struct Waiting {
    left: f32,
    vel: Vec2,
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
}

pub fn plugin(app: &mut App) {
    app.add_message::<SpawnBoss>()
        .add_message::<BossDown>()
        .add_systems(Update, (spawn, direct, reach, beams, hazards, machinery, fall, wrecks, sink).chain().after(PlaySet).run_if(in_state(Screen::Playing)));
}

/// Names of guardian and boss, and what the land says about the boss.
const CAST: [(&str, &str, &str); 6] = [
    ("CANOPY MATRON", "THE SUNMAW", "IT ATE THE LIGHT"),
    ("BOG MATRON", "THE PALE CAP", "IT GROWS WHERE THE WOOD GAVE UP"),
    ("REEF MATRON", "THE DROWNED LOTUS", "THE REEF IS ITS GARDEN NOW"),
    ("DUNE MATRON", "OLD BONES", "IT NEVER LEARNED TO STAY DEAD"),
    ("RIDGE MATRON", "THE FROST BLOOM", "IT ONLY FLOWERS IN THE COLD"),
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

fn cast(world: World) -> &'static [(&'static str, &'static str, &'static str); 6] {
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
    /// Rooted in the ground, with something pumping through them.
    Vessel,
    /// Stiff, with elbows that lift and set down.
    Strut,
}

const ARMS: [Arms; 6] = [
    Arms { style: Style::Vine, link: "limb_vine", tip: Some("limb_trap"), guardian: (5, 4), boss: (8, 8) },
    Arms { style: Style::Thread, link: "limb_thread", tip: Some("limb_cap"), guardian: (7, 4), boss: (11, 8) },
    Arms { style: Style::Tentacle, link: "limb_tentacle", tip: None, guardian: (6, 5), boss: (8, 15) },
    Arms { style: Style::Bones, link: "limb_tail", tip: None, guardian: (3, 7), boss: (1, 46) },
    Arms { style: Style::Petals, link: "limb_frost", tip: None, guardian: (1, 9), boss: (2, 14) },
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

fn arms(world: World) -> &'static [Arms; 6] {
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

fn spawn(mut commands: Commands, art: Res<Art>, run: Res<Run>, mut msgs: MessageReader<SpawnBoss>, mut sfx: MessageWriter<Sfx>, mut toast: MessageWriter<Toast>, mut say: MessageWriter<Say>) {
    for m in msgs.read() {
        let (world, level) = (run.world, m.level.min(5));
        let build = (world == World::Bionic).then(|| &BUILDS[level]);
        say.write(if m.guardian { Say::guardian(m.level) } else { Say::boss(m.level) });
        let (mother, boss, about) = cast(world)[level];
        let form = if m.guardian { Form::Matron } else { build.map_or([Form::Wheel, Form::Lidded, Form::Wheel, Form::Striker, Form::Lidded, Form::Striker][level], |b| b.form) };
        let (core, outer, count): (Kind, Kind, usize) = match form {
            Form::Matron => (Kind::Matron, Kind::Bud, buds(level)),
            Form::Wheel => (Kind::MawCore, Kind::Sac, 6),
            Form::Lidded => (Kind::CapCore, Kind::Puff, 4),
            Form::Striker => (Kind::HeartCore, Kind::Club, 2),
        };
        let props: &[&str] = match (form, level) {
            (Form::Matron, _) => &[],
            _ if build.is_some() => build.map_or(&[], |b| b.body),
            (Form::Wheel, 0) => &["sunmaw", "stinger"],
            (Form::Wheel, _) => &["lotus", "stinger"],
            (Form::Lidded, 1) => &["palecap", "lid", "lid"],
            (Form::Lidded, _) => &["frostbloom", "lid_frost", "lid_frost"],
            (Form::Striker, 3) => &["oldbones", "boneclaw", "boneclaw", "bonecrown", "bonearm", "bonearm"],
            (Form::Striker, _) => &["heart", "club", "club"],
        };
        let away = Transform::from_xyz(0.0, 40.0, 0.0);
        // Boss kinds differ in health, so each region evens out its own.
        let grit = m.grit * if m.guardian { 1.0 } else if world == World::Living { BOSS_HP[level] } else { MACHINE_HP[level] };
        let (mut hp0, mut core_hp) = (0.0, 0.0);
        let mut piece = |kind: Kind, index: usize, is_core: bool, commands: &mut Commands| {
            let e = Enemy::new(kind, grit);
            hp0 += e.max;
            if is_core {
                core_hp = e.max;
            }
            let model = match (kind, level) {
                (Kind::Matron, _) if build.is_some() => WARDENS[level],
                (Kind::Matron, _) => MATRONS[level],
                (Kind::Bud, _) => world.body(kind),
                _ if build.is_some() => build.map_or("", |b| if is_core { b.core } else { b.outer }),
                (Kind::MawCore, 2) => "lotuscore",
                (Kind::CapCore, 4) => "frostcore",
                (Kind::HeartCore, 3) => "bonecore",
                (Kind::Club, 3) => "bonewrist",
                _ => kind.stats().model,
            };
            commands.spawn((LevelThing, e, Piece { index, core: is_core }, art.model(model), away));
        };
        piece(core, 0, true, &mut commands);
        for i in 0..count {
            piece(outer, i, false, &mut commands);
        }
        for (i, p) in props.iter().enumerate() {
            commands.spawn((LevelThing, Prop(i), art.model(p), away));
        }
        let arms = &arms(world)[level];
        let (n, links) = if m.guardian { arms.guardian } else { arms.boss };
        for arm in 0..n {
            for k in 0..links {
                let tip = k + 1 == links && arms.tip.is_some();
                // The ribs of Old Bones sit where a chest would be.
                let link = if arms.style == Style::Bones && !m.guardian && (3..19).contains(&k) { "limb_ribs" } else { arms.link };
                let model = arms.tip.filter(|_| tip).unwrap_or(link);
                commands.spawn((LevelThing, Link { arm, k, tip }, art.model(model), away));
            }
        }
        commands.spawn((LevelThing, Lamp, PointLight { color: lamp_color(world, level), intensity: 0.0, range: 26.0, ..default() }, away));
        commands.spawn((
            LevelThing,
            Boss {
                form, name: if m.guardian { mother } else { boss }, hp0, world, level, age: 0.0, cd: 0.0, beat: 0, bare: None, fury: None,
                mark: if m.guardian { 0.0 } else { FURY * core_hp / hp0 }, great: 2.5, greats: 0, lunge: None, course: 0.0, writhe: 0.0, pos: vec2(0.0, 20.0),
            },
        ));
        sfx.write(Sfx("warning"));
        toast.write(Toast::big(if m.guardian { mother } else { boss }));
        if !m.guardian {
            toast.write(Toast::small(about));
            sfx.write(Sfx("roar"));
        }
    }
}

const MATRONS: [&str; 6] = ["matron_jungle", "matron_swamp", "matron_water", "matron_desert", "matron_mountain", "matron_lava"];
const LAMPS: [Color; 6] = [
    Color::srgb(1.0, 0.72, 0.30), Color::srgb(0.55, 0.65, 1.0), Color::srgb(0.45, 0.80, 1.0),
    Color::srgb(1.0, 0.55, 0.30), Color::srgb(0.70, 0.88, 1.0), Color::srgb(1.0, 0.35, 0.22),
];

const WARDENS: [&str; 6] = ["warden_skin", "warden_mains", "warden_cradle", "warden_works", "warden_mind", "warden_engine"];

fn lamp_color(world: World, level: usize) -> Color {
    if world == World::Living { LAMPS[level] } else { Color::LinearRgba(world::accent(level)) }
}

/// Evens out boss health from region to region on top of the general growth.
const BOSS_HP: [f32; 6] = [1.0, 0.72, 1.25, 0.85, 1.05, 0.95];
const MACHINE_HP: [f32; 6] = [0.46, 1.05, 0.73, 1.46, 1.05, 1.0];

fn buds(level: usize) -> usize {
    3 + level / 2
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

fn direct(
    mut commands: Commands,
    clock: Res<Clock>,
    art: Res<Art>,
    mut bosses: Query<&mut Boss>,
    mut pieces: Query<(&Piece, &mut Enemy, &mut Transform), Without<Prop>>,
    mut props: Query<(&Prop, &mut Transform), (Without<Piece>, Without<Player>)>,
    player: Query<&Transform, (With<Player>, Without<Piece>, Without<Prop>)>,
    mut shake: ResMut<Shake>,
    mut sfx: MessageWriter<Sfx>,
    mut boom: MessageWriter<Boom>,
    mut toast: MessageWriter<Toast>,
    mut hits: MessageWriter<HitPlayer>,
    mut run: ResMut<Run>,
    mut dust: Local<f32>,
) {
    let Ok(mut b) = bosses.single_mut() else { return };
    let dt = clock.dt;
    let was = b.age;
    b.age += dt;
    b.cd -= dt;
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
            toast.write(Toast::small(run.world.words().furious));
            for (size, out) in [(3.0, 0.0), (1.6, 3.0), (1.6, -3.0)] {
                boom.write(Boom::new(b.pos + Vec2::X * out, size));
            }
            b.great = b.great.min(1.6);
        }
        b.fury = Some(b.fury.unwrap_or(0.0) + dt);
    }
    // Everything large uses the whole width, and hurries once its guard is down.
    let (reach, rate) = match b.form {
        Form::Matron => (15.0, 0.38),
        Form::Wheel => (13.0, if b.bare.is_some() { 0.6 } else { 0.34 }),
        Form::Lidded => (12.0, if b.bare.is_some() { 0.42 } else { 0.32 }),
        Form::Striker => (10.0, if b.bare.is_some() { 0.55 } else { 0.3 }),
    };
    let entrance = b.entrance();
    if b.age > entrance && b.lunge.is_none() {
        b.course += rate * dt;
    }
    let across = reach * b.course.sin();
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
    let up = |top: f32, rest: f32| if deep == 0.0 { top + (rest - top) * arrive } else { rest };
    if !live && !b.guardian() {
        shake.0 = shake.0.max(0.30 + 0.35 * (1.0 - arrive));
        *dust -= dt;
        if *dust <= 0.0 && age < entrance * 0.8 {
            *dust = 0.17;
            boom.write(Boom::new(b.pos + Vec2::from_angle(fastrand::f32() * TAU) * (3.0 + 4.5 * fastrand::f32()), 0.5 + 0.7 * fastrand::f32()));
        }
    }
    // Out of reach until it has arrived.
    for (_, mut e, _) in &mut pieces {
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
            unleash(&mut commands, &art, &mut run, g, &mut b, target, mad);
            sfx.write(Sfx(match g {
                Great::Rays | Great::Gaze => "ray",
                Great::Lattice => "warning",
                _ => "roar",
            }));
        }
    }
    let ready = live && b.cd <= 0.0;
    let v = 6.0 + 0.4 * level;
    let mut shoot = |at: Vec2, vel: Vec2, ammo: Ammo| foe_shot(&mut commands, &art, at, vel, ammo);
    let own = b.ammo();
    let bud = b.world.ammo(Kind::Bud, b.level).unwrap_or(own);
    let aim = |from: Vec2| (target - from).normalize_or(Vec2::NEG_Y);

    match b.form {
        // Buds circle the matron on tethers that lengthen and shorten.
        Form::Matron => {
            let c = vec2(across, up(19.0, 6.5) + 1.2 * (age * 0.9).sin());
            b.pos = c;
            let reach = big * (3.2 + 1.5 * (age * 0.8).sin());
            let n = buds(b.level);
            for (p, mut e, mut t) in &mut pieces {
                t.scale = scale;
                if p.core {
                    e.armored = !live;
                    t.translation = c.extend(0.0);
                    t.rotation = Quat::from_rotation_y(0.25 * (age * 0.9).sin());
                    continue;
                }
                let a = age * (1.5 + 0.1 * level) + p.index as f32 / n as f32 * TAU;
                let at = c + Vec2::from_angle(a) * reach;
                t.translation = at.extend(0.2);
                if ready {
                    shoot(at, Vec2::from_angle(a) * v * 0.8, bud);
                    shoot(at, Vec2::from_angle(a + 0.35) * v * 0.8, bud);
                }
            }
            if ready {
                for i in -1..=1 {
                    shoot(c, Vec2::from_angle(i as f32 * 0.26).rotate(aim(c)) * v, own);
                }
                b.cd = if b.bare.is_some() { 0.6 } else { 1.15 } - 0.05 * level;
                sfx.write(Sfx("thud"));
            }
        }

        // A great flower that turns with each heartbeat under a rocking stinger.
        Form::Wheel => {
            let beat_len = if b.bare.is_some() { 0.62 } else { 0.95 };
            let phase = age / beat_len;
            let beat = phase.floor() as i32;
            let snap = tick_ease(phase.fract() * 3.2);
            let dive = b.bare.map_or(0.0, |t| -4.6 * smooth(((t * 0.45).sin() - 0.55) / 0.45));
            let c = vec2(across, 6.4 + dive);
            b.pos = c;
            // It unfolds as it rises.
            let turn = (beat as f32 + snap) * TAU / 30.0 * 2.0 + 5.0 * (1.0 - arrive);
            let rock = 0.13 * if beat % 2 == 0 { 2.0 * snap - 1.0 } else { 1.0 - 2.0 * snap };
            for (p, mut e, mut t) in &mut pieces {
                t.scale = scale;
                if p.core {
                    e.armored = b.bare.is_none() || !live;
                    t.translation = c.extend(deep + 0.6 * big);
                    continue;
                }
                let a = turn + p.index as f32 / 6.0 * TAU;
                t.translation = (c + Vec2::from_angle(a) * 2.45 * scale.x).extend(deep + 0.7 * big);
                e.armored = !live;
            }
            for (p, mut t) in &mut props {
                t.scale = scale;
                if p.0 == 0 {
                    t.translation = c.extend(deep);
                    t.rotation = Quat::from_rotation_z(turn);
                } else {
                    t.translation = (c + vec2(0.0, 5.0 * scale.x)).extend(deep + 0.4 * big);
                    t.rotation = Quat::from_rotation_z(rock);
                }
            }
            if live && beat != b.beat {
                b.beat = beat;
                sfx.write(Sfx("thud"));
                let side = if beat % 2 == 0 { -1.0 } else { 1.0 };
                let pallet = c + vec2(side * 4.1, 2.2) * big;
                for i in (0..3 + b.level / 2).filter(|_| b.cd <= 0.0) {
                    shoot(pallet, Vec2::from_angle((i as f32 - 1.0) * 0.22).rotate(aim(pallet)) * v, own);
                }
                if beat % 4 == 0 && b.cd <= 0.0 {
                    // Seeds thrown off the rim, with gaps to thread.
                    for i in (0..15).filter(|i| i % 5 != 0) {
                        let a = turn + i as f32 / 15.0 * TAU;
                        shoot(c + Vec2::from_angle(a) * 4.4 * big, Vec2::from_angle(a) * 4.6, own);
                    }
                }
            }
        }

        // The core can only be hurt while its lids are open.
        Form::Lidded => {
            let c = vec2(across, 6.3);
            b.pos = c;
            let cycle = if b.bare.is_some() { 5.0 } else { 6.5 };
            let ph = (age / cycle).fract();
            let open = smooth(ph / 0.08) - smooth((ph - 0.55) / 0.08);
            for (p, mut e, mut t) in &mut pieces {
                t.scale = scale;
                if p.core {
                    e.armored = open < 0.5 || !live;
                    t.translation = c.extend(deep + 0.35 * big);
                    t.rotation = Quat::from_rotation_z(age * 0.12);
                    continue;
                }
                let a = -age * 0.75 + p.index as f32 / 4.0 * TAU;
                let r = (5.0 + 0.9 * (age * 1.3).sin()) * scale.x;
                let at = c + Vec2::from_angle(a) * vec2(r, r * 0.86);
                t.translation = at.extend(deep + 0.4 * big);
                e.armored = !live;
                if ready && (b.beat as usize) % 4 == p.index {
                    for i in -1..=1 {
                        shoot(at, Vec2::from_angle(i as f32 * 0.2).rotate(aim(at)) * v, own);
                    }
                }
            }
            for (p, mut t) in &mut props {
                t.scale = scale;
                if p.0 == 0 {
                    t.translation = c.extend(deep - 0.4 * big);
                    t.rotation = Quat::from_rotation_z(-age * 0.05);
                } else {
                    let side = if p.0 == 1 { -1.0 } else { 1.0 };
                    t.translation = (c + vec2(side * (2.4 * open - 1.45) * scale.x, 0.0)).extend(deep + (1.75 - 1.7 * open) * big);
                    t.rotation = Quat::from_rotation_z(if side < 0.0 { 0.0 } else { PI });
                }
            }
            if ready {
                b.beat += 1;
                // Shut: a slow spiral. Open: aimed fans from the core itself.
                if open < 0.5 {
                    let arms = if b.bare.is_some() { 6 } else { 4 };
                    for i in 0..arms {
                        let a = b.beat as f32 * 0.23 + i as f32 / arms as f32 * TAU;
                        shoot(c + Vec2::from_angle(a) * 2.3 * big, Vec2::from_angle(a) * 4.8, own);
                    }
                    b.cd = 0.24;
                } else {
                    for i in -2..=2 {
                        shoot(c, Vec2::from_angle(i as f32 * 0.24).rotate(aim(c)) * v, own);
                    }
                    b.cd = 0.95;
                }
            }
        }

        // Two great limbs strike in turn; each blow rings out as a wave of shots.
        Form::Striker => {
            let rage = b.bare.is_some();
            // The skull is long: held lower, its crown stays clear of the health bar.
            let rest = if b.bones() { 5.7 } else { 6.8 };
            let mut c = vec2(across, rest);
            if let Some((t, to)) = &mut b.lunge {
                *t += dt;
                let t = *t;
                // Rears up and follows the ship, then comes down where it was, stays a moment, and goes home.
                if t < 0.9 {
                    *to = target.x.clamp(-17.0, 17.0);
                }
                let (near, down) = (smooth(t / 0.9) - smooth((t - 1.9) / 1.0), smooth((t - 0.95) / 0.30) - smooth((t - 1.75) / 1.1));
                let shiver = if t < 0.95 { 0.18 * (t * 70.0).sin() } else { 0.0 };
                c = vec2(across + (*to - across) * near + shiver, rest + 2.4 * smooth(t / 0.8) * (1.0 - smooth((t - 0.95) / 0.2)) - (rest + 5.8) * down);
                let struck = t >= 1.25 && t - dt < 1.25;
                if down > 0.3 && t < 1.9 && ship.is_some_and(|s| s.distance(c + vec2(0.0, -2.0)) < 3.3) {
                    hits.write(HitPlayer(30.0, c));
                }
                if t > 2.9 {
                    b.lunge = None;
                }
                if struck {
                    shake.0 = 1.0;
                    sfx.write(Sfx("boom_big"));
                    boom.write(Boom::new(c - Vec2::Y * 4.0, 2.6));
                    ring(&mut commands, &art, c, 22, 5.6, 0.0, own);
                    b.pos = c;
                    return;
                }
            }
            b.pos = c;
            let len = 2.3;
            let phase = age / len;
            let beat = phase.floor() as i32;
            let f = phase.fract();
            // Slow wind-up, violent release, small rebound.
            let swing = if f < 0.72 { smooth(f / 0.72) } else { 1.0 - smooth((f - 0.72) / 0.10) };
            let angle = |i: usize| {
                let active = (beat % 2 == 0) == (i == 0);
                limb_angle(i, if active { swing } else { 0.0 }, age)
            };
            let pivot = |i: usize| c + limb_pivot(i) * scale.x;
            let head = |i: usize| pivot(i) + Vec2::from_angle(angle(i)).rotate(vec2(0.0, -FIST * scale.x));
            // Old Bones carries its core in the crown of its skull. The skull lies low, so that the core is level with the fight.
            let bones = b.bones();
            let (heart, low) = if bones { (c + CROWN * scale.x, -1.35 * big) } else { (c, 0.0) };
            let mut alive = [false; 2];
            for (p, mut e, mut t) in &mut pieces {
                t.scale = scale;
                if p.core {
                    e.armored = !rage || !live;
                    t.translation = heart.extend(deep + low + if bones { 1.86 } else { 1.1 } * big);
                } else {
                    alive[p.index] = true;
                    e.armored = !live;
                    t.translation = head(p.index).extend(deep + if bones { 0.0 } else { 0.9 * big });
                    if bones {
                        t.rotation = Quat::from_rotation_z(angle(p.index));
                    }
                }
            }
            for (p, mut t) in &mut props {
                t.scale = scale;
                if p.0 == 0 {
                    t.translation = c.extend(deep + low);
                    t.rotation = Quat::from_rotation_x(0.05 * (age * 9.0).sin() * (1.0 - f));
                } else if p.0 == 3 {
                    // The crown holds until both arms are gone, and bursts.
                    t.translation = heart.extend(deep + low + 1.98 * big - if rage { 40.0 } else { 0.0 });
                } else if p.0 > 3 {
                    let (from, to) = (c + limb_shoulder(p.0 - 4) * scale.x, pivot(p.0 - 4));
                    t.translation = ((from + to) / 2.0).extend(deep - 0.9 * big);
                    t.rotation = Quat::from_rotation_z((from - to).to_angle() - PI / 2.0);
                } else {
                    let i = p.0 - 1;
                    // A broken limb drops out of the frame.
                    let gone = if alive[i] { 0.0 } else { 30.0 };
                    t.translation = pivot(i).extend(deep + 0.2 - gone);
                    t.rotation = Quat::from_rotation_z(angle(i));
                }
            }
            if live && f > 0.81 && beat != b.beat && b.lunge.is_none() {
                b.beat = beat;
                let i = if beat % 2 == 0 { 0 } else { 1 };
                if alive[i] || rage {
                    shake.0 = (shake.0 + 0.5).min(1.0);
                    sfx.write(Sfx("heart"));
                    let from = if rage { c } else { c + vec2(if i == 0 { -3.2 } else { 3.2 }, 0.0) * big };
                    boom.write(Boom::spark(from, Glow::Amber));
                    ring(&mut commands, &art, from, if rage { 26 } else { 20 }, 5.4, beat as f32 * 0.7, own);
                    b.cd = 0.5;
                    return;
                }
            }
            if ready {
                b.cd = if rage { 0.5 } else { 1.1 };
                let from = c - Vec2::Y * 1.0;
                let spread: &[f32] = if rage { &[-0.5, -0.25, 0.0, 0.25, 0.5] } else { &[-0.15, 0.15] };
                for a in spread {
                    shoot(from, Vec2::from_angle(*a).rotate(aim(from)) * v, own);
                }
            }
        }
    }
}

/// Starts one of the great attacks.
fn unleash(commands: &mut Commands, art: &Art, run: &mut Run, g: Great, b: &mut Boss, ship: Vec2, mad: bool) {
    let roll = fastrand::f32();
    let beam = |commands: &mut Commands, beam: Beam, glow: Glow| {
        commands.spawn((LevelThing, NotShadowCaster, beam, Mesh3d(art.ray.clone()), art.glow(glow), Transform::from_scale(Vec3::ZERO)));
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
                    NotShadowCaster,
                    Shot { vel, damage: 16.0, radius: 0.45, foe: true, homing: false, splash: 0.0, life: 9.0 },
                    Fuse { left: 1.15 + 0.12 * i as f32, into: if mad { 11 } else { 9 } },
                    Whirl(Ammo::Seed),
                    art.foe(Ammo::Seed),
                    Transform::from_translation((b.pos + Vec2::from_angle(a) * 3.0).extend(0.3)),
                ));
            }
        }
        Great::Tide => {
            commands.spawn((LevelThing, Tide { left: if mad { 4 } else { 3 }, next: 0.5, gap: next_gap(ship.x, roll) }));
        }
        Great::Lunge => b.lunge = Some((0.0, ship.x)),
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
        Great::Brood => play::brood(commands, art, run, Kind::Dart, if mad { 7 } else { 5 }, b.pos.x),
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
                    NotShadowCaster,
                    Shot { vel: Vec2::ZERO, damage: 12.0, radius: 0.24, foe: true, homing: false, splash: 0.0, life: 9.0 },
                    Waiting { left: if mad { 0.75 } else { 0.95 }, vel: dir * 7.0 },
                    Whirl(Ammo::Frost),
                    art.foe(Ammo::Frost),
                    Transform::from_translation(at.extend(0.3)).with_scale(Vec3::ZERO),
                ));
            }
        }
    }
}

/// Turns the beams with their boss and burns the ship if it is in the way.
fn beams(mut commands: Commands, clock: Res<Clock>, boss: Query<&Boss>, player: Query<&Transform, (With<Player>, Without<Beam>)>, mut q: Query<(Entity, &mut Transform, &mut Beam)>, mut hits: MessageWriter<HitPlayer>, mut shake: ResMut<Shake>) {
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
    art: Res<Art>,
    boss: Query<&Boss>,
    mut tides: Query<(Entity, &mut Tide)>,
    mut seeds: Query<(Entity, &mut Transform, &mut Fuse), Without<Waiting>>,
    mut frost: Query<(Entity, &mut Transform, &mut Shot, &mut Waiting), Without<Fuse>>,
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
                foe_shot(&mut commands, &art, vec2(x, HALF_H + 0.8), Vec2::NEG_Y * TIDE_SPEED, own);
            }
            t.gap = next_gap(t.gap, fastrand::f32());
            sfx.write(Sfx("heart"));
        }
    }
    for (e, mut t, mut f) in &mut seeds {
        f.left -= dt;
        // Beats faster the closer it is to bursting.
        t.scale = Vec3::splat(1.1 + 0.18 * (f.left * f.left * 30.0).sin());
        if f.left <= 0.0 {
            let at = t.translation.truncate();
            ring(&mut commands, &art, at, f.into, 4.4, fastrand::f32() * TAU, own);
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
}

/// Surges, and the marks that an echo leaves behind the ship.
fn machinery(
    mut commands: Commands,
    clock: Res<Clock>,
    art: Res<Art>,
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
                foe_shot(&mut commands, &art, vec2(s.side * (HALF_W + 0.8), y), Vec2::NEG_X * s.side * world::SURGE_SPEED, own);
            }
            s.gap = world::next_height(s.gap, fastrand::f32());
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
                commands.spawn((LevelThing, NotShadowCaster, Mark(world::ECHO_LAG), art.foe(Ammo::Echo), Transform::from_translation(ship.translation.with_z(-0.4)).with_scale(Vec3::ZERO)));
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
                ring(&mut commands, &art, at, 7, 5.0, fastrand::f32() * TAU, own);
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
    for (l, mut tf) in &mut links {
        let part = l.k as f32 / (count - 1).max(1) as f32;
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
        tf.translation = b.pos.extend(deep + 5.5);
        let beat = (clock.t * if b.fury.is_some() { 9.0 } else { 5.0 }).sin().max(0.0).powi(3);
        let glow = if guardian { 0.35 } else if b.fury.is_some() { 1.5 } else { 0.8 };
        lamp.intensity = 900_000.0 * glow * arrive * (0.45 + 0.75 * beat);
        lamp.color = if b.fury.is_some() { Color::srgb(1.0, 0.16, 0.10) } else { lamp_color(b.world, b.level) };
    }
}

fn fall(
    mut commands: Commands,
    mut clock: ResMut<Clock>,
    mut killed: MessageReader<Killed>,
    bosses: Query<(Entity, &Boss)>,
    pieces: Query<Entity, Or<(With<Piece>, With<Lamp>)>>,
    body: Query<(Entity, &Transform), Or<(With<Prop>, With<Link>)>>,
    mut run: ResMut<Run>,
    mut down: MessageWriter<BossDown>,
    mut shake: ResMut<Shake>,
    mut sfx: MessageWriter<Sfx>,
    mut toast: MessageWriter<Toast>,
) {
    let core = |k: Kind| matches!(k, Kind::Matron | Kind::MawCore | Kind::CapCore | Kind::HeartCore);
    for k in killed.read().filter(|k| core(k.kind)) {
        let Ok((e, b)) = bosses.single() else { continue };
        commands.entity(e).despawn();
        pieces.iter().filter(|r| *r != k.entity).for_each(|r| commands.entity(r).try_despawn());
        // The body comes apart and sinks into the land.
        for (part, t) in &body {
            let out = (t.translation.truncate() - k.pos).normalize_or(Vec2::NEG_Y);
            let vel = (out * (1.0 + 3.5 * fastrand::f32())).extend(1.0 + 4.0 * fastrand::f32());
            let spin = vec3(fastrand::f32() - 0.5, fastrand::f32() - 0.5, fastrand::f32() - 0.5) * 2.4;
            commands.entity(part).remove::<(Prop, Link)>().insert(Falling { vel, spin });
        }
        commands.spawn((LevelThing, Wreck { age: 0.0, next: 0.0, at: k.pos }));
        down.write(BossDown { guardian: b.guardian(), pos: k.pos });
        run.earn(1000 * (1 + b.level as u32));
        let words = run.world.words();
        shake.0 = 1.0;
        sfx.write(Sfx("boom_boss"));
        if !b.guardian() {
            clock.hush = 1.3;
            sfx.write(Sfx("roar"));
        }
        toast.write(Toast::big(if b.guardian() { words.path_opens } else { words.region_done }));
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
        if w.age > 2.1 {
            for (off, size) in [(Vec2::ZERO, 5.0), (vec2(3.5, 1.5), 2.8), (vec2(-3.5, 1.0), 2.8), (vec2(0.5, -3.5), 2.5)] {
                boom.write(Boom::new(w.at + off, size));
            }
            shake.0 = 1.0;
            commands.entity(e).despawn();
        } else if w.age > w.next {
            w.next += 0.10;
            let off = Vec2::from_angle(fastrand::f32() * TAU) * fastrand::f32().sqrt() * (3.5 + 2.0 * w.age);
            boom.write(Boom::new(w.at + off, 0.9 + 1.2 * fastrand::f32()));
            shake.0 = shake.0.max(0.55);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Arms are scenery, however large: nothing that cannot hurt may cross the plane of the fight.
    #[test]
    fn arms_stay_below_the_fight() {
        // Old Bones and the rings have ways of their own.
        let bent = ARMS.iter().chain(&HARNESS).filter(|a| !matches!(a.style, Style::Bones | Style::Petals));
        for Arms { style, link, guardian, boss, .. } in bent {
            for (guardian, (arms, links)) in [(true, *guardian), (false, *boss)] {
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

    #[test]
    fn every_boss_has_a_great_attack_of_its_own() {
        let mut seen = vec![];
        for world in World::ALL {
            let own: Vec<Great> = (0..5).map(|l| great(world, l, 0)).collect();
            assert!((0..5).all(|i| !own[i + 1..].contains(&own[i])));
            assert!((0..5).all(|n| own.contains(&great(world, 5, n))) && great(world, 5, 0) != great(world, 5, 1));
            assert!(own.iter().all(|g| great_lasts(*g) < 5.0), "no time to shoot back");
            seen.extend(own);
        }
        assert!((0..10).all(|i| !seen[i + 1..].contains(&seen[i])), "the worlds share one: {seen:?}");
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
