//! The run itself: scrolling map, waves, the ship, shots, damage and pickups.

pub mod economy;
mod eligibility;
mod lifecycle;
mod random;
pub mod presentation;

use eligibility::{Eligibility, Speeds};

use lifecycle::{Destination, Encounter, Ship};
use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use crate::{
    simulation::{Appearance, Pending, Phase, Rendered, Shake},
    Clock, Screen, arms,
    art::Glow,
    audio::Sfx,
    boss::{BossDown, SpawnBoss},
    burst::{self, Weapon},
    input::Intent,
    design::*,
    fx::{Boom, Fallen, Toast, What},
    nerve,
    progress::Progress,
    scene::CAM_Z,
    seed::{HOOKS, Joint, SEEDS, Seed},
    settings::Settings,
    shield::{self, JOLT, Veil},
    unison::{self, Cut, Tied},
    voice::Say,
    world::{self, World},
};

pub const HULL: f32 = 100.0;

/// How many wall blocks each region of the bionic world has.
const BLOCKS: usize = 2;
/// The two wall blocks of each region.
const WALLS: [&[&str]; REGIONS] = [
    &["wall_jungle_0", "wall_jungle_1"],
    &["wall_swamp_0", "wall_swamp_1"],
    &["wall_water_0", "wall_water_1"],
    &["wall_desert_0", "wall_desert_1", "wall_desert_2", "wall_desert_3"],
    &["wall_mountain_0", "wall_mountain_1"],
    &["wall_trench_0", "wall_trench_1"],
    &["wall_lava_0", "wall_lava_1"],
];
const GUNS: [&str; REGIONS] = ["gun_jungle", "gun_swamp", "gun_water", "gun_desert", "gun_mountain", "gun_trench", "gun_lava"];
const EDGES: [&str; 3] = ["edge_trench_0", "edge_trench_1", "edge_trench_2"];
pub const NUMERALS: [&str; REGIONS] = ["I", "II", "III", "IV", "V", "VI", "VII"];

/// Everything belonging to the current level; cleared between levels.
#[derive(Component)]
pub struct LevelThing;

#[derive(Resource)]
pub struct Run {
    pub(crate) random: random::Streams,
    enemies_spawned: u32,
    world: World,
    seed: Seed,
    /// The ship that has grown during this flight.
    pub sprouted: Option<Seed>,
    pub level: usize,
    pub levels: Vec<Level>,
    pub next_row: usize,
    /// Distance until the next map row enters.
    until_row: f32,
    pub scroll_speed: f32,
    ship: Ship,
    encounter: Encounter,
    pub score: u32,
    speeds: Speeds,
    cash: u32,
    paid: HashSet<(Item, u8)>,
    lives: u8,
    pub loadout: Loadout,
    pub shield: Shield,
    /// What healed land has given, and what the ship has become through it.
    pub gifts: Vec<Gift>,
    pub nature: Nature,
    pub nerve: Nerve,
    /// The most it was, and how many shots just missed: in this fight, and in those before it.
    dared: (f32, u32),
    dared_before: (f32, u32),
    pub bombs: u8,
    pub hull: f32,
    pub breath: f32,
    pub kills: u32,
    waves: HashMap<u32, (u32, u32)>,
    wave_id: u32,
    /// Nothing hurts the ship now.
    pub god: bool,
    eligibility: Eligibility,
    /// Chosen in the overview of the regions, which is where the player goes back to afterwards.
    chosen: bool,
    /// The overview has just said its name, so nobody needs to hear it again.
    pub introduced: bool,
    began: usize,
}

impl Run {
    /// A flight in the living world.
    #[cfg(test)]
    pub fn new(level: usize) -> Self {
        Run { eligibility: Eligibility::Full, ..Run::in_world(World::Living, level) }
    }

    pub fn in_world(world: World, level: usize) -> Self {
        let levels = world.levels();
        let loadout = Loadout::default();
        Run {
            random: random::Streams::new(0),
            enemies_spawned: 0,
            world,
            seed: Seed::default(),
            sprouted: None,
            level: level.min(levels.len() - 1),
            levels,
            next_row: 0,
            until_row: 0.0,
            scroll_speed: 0.0,
            ship: Ship::Ready,
            encounter: Encounter::Scrolling,
            score: 0,
            speeds: Speeds::new(100),
            cash: 0,
            paid: HashSet::new(),
            lives: 3,
            loadout,
            shield: Shield::default(),
            gifts: vec![],
            nature: Nature::default(),
            nerve: Nerve::default(),
            dared: (1.0, 0),
            dared_before: (1.0, 0),
            bombs: 2,
            hull: HULL,
            breath: loadout.breath_max(),
            kills: 0,
            waves: HashMap::new(),
            wave_id: 0,
            god: false,
            eligibility: Eligibility::Test,
            chosen: false,
            introduced: false,
            began: 0,
        }
    }

    /// The title and Regions start the same flight. Only the latter supplies a region and its usual equipment.
    pub fn start(o: &crate::Options, settings: &Settings, progress: &Progress, chosen: Option<usize>) -> Self {
        let seed = settings.flies(progress, o);
        let region = chosen.unwrap_or(o.level);
        let kit = o.kit.max(chosen.map_or(0, head_start));
        let mut run = Run {
            seed, nature: seed.nature(), began: region, chosen: chosen.is_some(),
            random: random::Streams::new(o.seed.unwrap_or_else(|| fastrand::u64(..))),
            eligibility: Eligibility::starting(o, settings, progress, chosen, seed), speeds: Speeds::new(settings.speed),
            ..Run::in_world(settings.world, region)
        };
        info!("flight seed {}", run.random.seed);
        run.loadout = Loadout::at_level(kit);
        run.breath = run.breath_max();
        run.cash = o.nectar;
        o.gifts.iter().for_each(|g| run.take(*g));
        if let Some(won) = o.over {
            run.began = 0;
            run.level = if won { run.levels.len() - 1 } else { run.level };
            (run.score, run.kills, run.dared) = (61_240 * (run.level as u32 + 1), 88 * (run.level as u32 + 1), (3.4, 37));
        }
        if let Some(cue) = o.at {
            run.next_row = run.here().rows.iter().position(|r| r.cues.contains(&cue)).unwrap_or(0);
        }
        run
    }

    /// A shot has just missed.
    pub fn dare(&mut self) {
        self.nerve.near_miss(self.shield.on, self.nature.thrill);
        self.dared = (self.dared.0.max(self.nerve.worth), self.dared.1 + 1);
    }

    /// Whether the computer flies: in the demo, or for a test run.
    pub fn watching(&self, opts: &crate::Options) -> bool {
        self.demo() || opts.demo
    }

    pub fn gift_offer(&mut self) -> Vec<Gift> {
        Gift::offer(&self.gifts, |n| self.random.gift.usize(..n))
    }

    pub fn automatic_gift(&mut self, cards: usize) -> usize {
        self.random.pilot.usize(..cards.max(1))
    }

    pub fn take(&mut self, gift: Gift) {
        self.gifts.push(gift);
        self.nature = self.seed.nature().with(&self.gifts);
        self.breath = self.breath_max();
    }

    pub fn speed(&self) -> f32 {
        self.loadout.speed() * self.nature.speed
    }

    /// Seconds of slowed time in a full breath.
    pub fn breath_max(&self) -> f32 {
        self.loadout.breath_max() * self.nature.breath
    }

    /// How far the ship can be hit from its middle.
    pub fn heart(&self) -> f32 {
        HEART * self.nature.size
    }

    pub fn heal(&mut self, life: f32) {
        self.hull = (self.hull + life).min(HULL);
    }

    /// A fight is over, and daring is counted anew.
    fn settle(&mut self) {
        (self.dared_before, self.dared) = (self.daring(), (1.0, 0));
    }

    /// The most daring was worth in the whole flight, and how many shots just missed.
    pub fn daring(&self) -> (f32, u32) {
        (self.dared_before.0.max(self.dared.0), self.dared_before.1 + self.dared.1)
    }

    pub fn here(&self) -> &Level {
        &self.levels[self.level]
    }

    /// No daylight gets here.
    pub fn dark(&self) -> bool {
        self.world.dark(self.level)
    }

    pub fn is_last(&self) -> bool {
        self.level + 1 == self.levels.len()
    }

    /// Enemy toughness grows with each level.
    pub fn grit(&self) -> f32 {
        1.0 + 0.2 * self.level as f32
    }

}

#[derive(Component, Default)]
pub struct Player {
    pub vel: Vec2,
    pub invuln: f32,
    /// Freshly launched: scenery makes room instead of crushing it.
    grace: f32,
    /// How long it has been caught without a way out.
    caught: f32,
    /// Where the mouse has sent the ship.
    steer: Option<Vec2>,
    gun: f32,
    volley: u8,
    chime: f32,
    tail: f32,
    hornet: f32,
}

/// The visible ship, separate from [`Player`] so it can bank freely.
#[derive(Component)]
pub struct Hull;

#[derive(Component)]
struct Mount(Item);

#[derive(Component)]
#[require(Pass)]
pub struct Shot {
    pub vel: Vec2,
    pub damage: f32,
    pub radius: f32,
    pub foe: bool,
    pub homing: bool,
    /// Bursts on impact, hurting everything this close.
    pub splash: f32,
    pub life: f32,
}

/// On a shot that cannot be seen yet. It hits nobody, and flying past it is not daring.
#[derive(Component)]
pub struct Unlit;

#[derive(Component)]
pub struct Enemy {
    /// Authored spawn order within this flight, independent of graphics entities and ECS storage.
    pub order: u32,
    pub kind: Kind,
    pub hp: f32,
    pub max: f32,
    pub radius: f32,
    /// Sparks off shots without taking damage.
    pub armored: bool,
}

impl Run {
    pub fn enemy(&mut self, kind: Kind, grit: f32) -> Enemy {
        let s = kind.stats();
        self.enemies_spawned += 1;
        Enemy { order: self.enemies_spawned, kind, hp: s.hp * grit, max: s.hp * grit, radius: s.radius, armored: false }
    }
}

/// Which weapon a shot of the player's came from.
#[derive(Component)]
pub(crate) struct Fired(pub Weapon);

/// The light that a swimmer carries in the dark. It goes out when the swimmer dies.
#[derive(Component)]
struct Wick;

/// Follows a wave path.
#[derive(Component)]
struct Flyer {
    path: Path,
    x0: f32,
    index: u32,
    age: f32,
    cd: f32,
    wave: u32,
    /// Set once a diver has picked its line.
    lunge: Option<Vec2>,
}

/// Moves down with the map.
#[derive(Component)]
struct Fixed;

/// Solid scenery; the box is centred on the transform.
#[derive(Component)]
pub struct Solid {
    pub half: Vec2,
    pub active: bool,
}

#[derive(Component)]
pub(crate) struct Scab(pub f32);

#[derive(Component)]
struct Valve(f32);

#[derive(Component)]
struct TurretGun(f32);

/// Follows the ship with its mouth, swells, and spits.
#[derive(Component)]
struct Spitter {
    /// Until the next shot. Below [`SPIT_TELL`] it has made up its mind.
    cd: f32,
    /// Direction of the mouth, in radians.
    aim: f32,
    left: u32,
    /// Recoil, 1 right after a shot.
    kick: f32,
}

/// The glow that gathers in front of a spitter's mouth.
#[derive(Component)]
struct Charge;

/// Hangs still like nectar until the ship comes close.
#[derive(Component)]
struct Lure {
    /// Seconds since it woke up.
    awake: Option<f32>,
    /// Where it snaps, and how far out it is.
    aim: Vec2,
    out: f32,
}

/// One half of the jaws around it: the upper one, or the lower.
#[derive(Component)]
struct Jaw(f32);

/// The ship's own light. Where no daylight gets, it reaches much further.
#[derive(Component)]
struct Lantern;

#[derive(Component, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pickup {
    Cash(u32),
    Capsule,
    Repair,
}

#[derive(Component)]
struct Loose {
    vel: Vec2,
    age: f32,
}

/// Damage, and where it came from.
pub struct HitPlayer(pub f32, pub Vec2);
/// Damage that no shield and no moment of grace helps against.
const CRUSHED: f32 = f32::INFINITY;

pub struct Killed {
    pub entity: Entity,
    pub kind: Kind,
    pub pos: Vec2,
}

/// Brief white-hot flash on a struck model. It stays a moment after fading so
/// that steady fire makes a model flicker instead of keeping it white.
#[derive(Component)]
pub struct Flash(pub f32);

pub fn plugin(app: &mut App) {
    app.init_resource::<crate::shop::Halted>()
        .add_systems(OnEnter(Screen::Playing), ensure_player)
        .add_systems(OnEnter(Screen::Gift), clear_arena)
        .add_systems(OnEnter(Screen::Shop), clear_shots)
        .add_systems(Update, (
            keep_pace.in_set(Phase::Commands),
            (
                (fly, spend_breath, fire, arms::laser, arms::throw_bomb, arms::blasts, arms::drones, hooks, shield::switch).chain(),
                (scroll, valves, flyers, turrets, spitters, lures, home, move_shots, whirl).chain(),
            ).chain().in_set(Phase::Movement),
            (shots_vs_world, nerve::near_misses, crumble, ram).chain().in_set(Phase::Contacts),
            take_hits.in_set(Phase::Damage),
            (bury_the_dead, pickups, respawn, outro).chain().in_set(Phase::Deaths),
        ).run_if(in_state(Screen::Playing)))
        .add_systems(PostUpdate, (defeat, route).chain().in_set(Phase::Progression).run_if(in_state(Screen::Playing)))
        .add_systems(PostUpdate, remember_god_mode.run_if(in_state(Screen::Settings)));
}

fn clear_arena(mut commands: Commands, fired: Query<Entity, Or<(With<Shot>, With<arms::Ray>, With<arms::Drone>, With<Pickup>)>>) {
    fired.iter().for_each(|e| commands.entity(e).despawn());
}

fn clear_shots(mut commands: Commands, halted: Res<crate::shop::Halted>, shots: Query<Entity, With<Shot>>) {
    // Nobody gets rid of shots by going shopping in the middle of a fight.
    if !halted.0 {
        shots.iter().for_each(|e| commands.entity(e).despawn());
    }
}

pub fn depart(run: &mut Run, commands: &mut Commands, left: &Query<Entity, With<LevelThing>>, next: &mut NextState<Screen>) {
    if run.leave_shop() {
        left.iter().for_each(|e| commands.entity(e).try_despawn());
    }
    next.set(Screen::Playing);
}

fn ensure_player(
    mut commands: Commands,
    mut run: ResMut<Run>,
    mut hits: ResMut<Pending<HitPlayer>>,
    mut toast: MessageWriter<Toast>,
    mut say: MessageWriter<Say>,
) {
    if !run.launch() {
        return;
    }
    hits.clear();
    if run.next_row == 0 {
        if !std::mem::take(&mut run.introduced) {
            say.write(Say::region(run.level));
        }
        toast.write(Toast::big(format!("{}  {}", NUMERALS[run.level.min(REGIONS - 1)], run.here().title.to_uppercase())));
    }
    spawn_player(&mut commands, &run, 1.5);
}

fn spawn_player(commands: &mut Commands, run: &Run, invuln: f32) {
    let mut player = commands.spawn((LevelThing, Player { invuln, grace: invuln, ..default() }, Transform::from_xyz(0.0, -HALF_H - 3.0, 0.0)));
    // Barbs deal damage even when there is no visible hull.
    if run.seed.hooks() > 0.0 {
        let model = if run.world == World::Living { "seed_hook" } else { "half_hook" };
        for slot in 0..HELD {
            player.with_child((Barb { slot, on: None, out: 0.0 }, Appearance::Model(model), Transform::from_scale(Vec3::ZERO)));
        }
    }
}

/// Where a graft sits on this hull.
pub fn fitted(seed: Seed, item: Item) -> Transform {
    let Joint(at, size) = seed.joint(item);
    Transform::from_translation(at).with_scale(Vec3::splat(size))
}

// --- the ship ----------------------------------------------------------------

// Equip can give away grafts between two visits to Settings in a single pause.
fn remember_god_mode(settings: Res<Settings>, run: Option<ResMut<Run>>) {
    if settings.god && let Some(mut run) = run {
        run.assisted();
    }
}

fn keep_pace(settings: Res<Settings>, opts: Res<crate::Options>, mut run: ResMut<Run>) {
    run.speeds.observe(settings.speed);
    run.god = settings.god || opts.god || run.demo();
    if run.god {
        run.assisted();
    }
}

fn fly(
    clock: Res<Clock>,
    input: Res<Intent>,
    run: Res<Run>,
    mut q: Query<(&mut Transform, &mut Player)>,
    mut hull: Query<&mut Transform, (With<Hull>, Without<Player>)>,
    solids: Query<(&Transform, &Solid), (Without<Player>, Without<Hull>)>,
    mut hits: ResMut<Pending<HitPlayer>>,
    mut toast: MessageWriter<Toast>,
) {
    let Ok((mut t, mut p)) = q.single_mut() else { return };
    // The ship ignores slowed time: that is the whole point of holding your breath.
    let dt = clock.real;
    p.invuln = (p.invuln - dt).max(0.0);
    p.grace = (p.grace - dt).max(0.0);
    let speed = run.speed();
    let here = t.translation.truncate();
    if input.dir != Vec2::ZERO {
        p.steer = None;
    } else if input.drag != Vec2::ZERO {
        // The ship follows the mouse, but no faster than its engine allows.
        let goal = p.steer.unwrap_or(here) + input.drag;
        let field = vec2(HALF_W - 0.9, HALF_H - 1.1);
        p.steer = Some((here + (goal - here).clamp_length_max(7.0)).clamp(-field, field));
    }
    let (quick, rest) = run.seed.grip();
    let (want, grip) = match p.steer {
        // The hand on the mouse wants to know where the ship is, so there it only floats a little.
        Some(goal) => (((goal - here) * 14.0).clamp_length_max(speed), 40.0 * rest.max(0.5)),
        None => (input.dir.clamp_length_max(1.0) * speed, (14.0 + 3.0 * run.loadout.sap as f32) * if input.dir == Vec2::ZERO { rest } else { quick }),
    };
    p.vel = p.vel + (want - p.vel) * (1.0 - (-grip * dt).exp());
    let mut pos = t.translation.truncate() + p.vel * dt;
    if t.translation.y < -HALF_H + 1.0 && p.invuln > 0.0 {
        pos.y = (t.translation.y + 9.0 * dt).max(pos.y); // launch
    }
    let mut boxes: Vec<(Vec2, Vec2)> = solids.iter().filter(|(_, s)| s.active).map(|(st, s)| (st.translation.truncate(), s.half)).collect();
    // Resolve corners in level order, including after a valve changes archetype.
    boxes.sort_unstable_by(|a, b| position(a.0, b.0));
    let floor = -HALF_H + 1.1;
    let launching = p.invuln > 0.0 && t.translation.y < floor;
    let (to, stuck) = squeeze(pos, if launching { -HALF_H - 4.0 } else { floor }, &boxes);
    pos = to;
    p.caught = if stuck && !launching { p.caught + dt } else { 0.0 };
    if p.caught > 0.0 && (p.grace > 0.0 || run.god || run.cleared()) {
        // The scenery makes room: over to the nearest open column.
        let open = (0..COLS).map(|c| vec2(column_x(c), pos.y)).filter(|at| !caught(*at, &boxes));
        if let Some(at) = open.min_by(|a, b| (a.x - pos.x).abs().total_cmp(&(b.x - pos.x).abs())) {
            pos = at;
            p.invuln = p.invuln.max(1.2);
        }
        p.caught = 0.0;
    } else if p.caught > 0.12 {
        p.caught = 0.0;
        hits.write(HitPlayer(CRUSHED, pos));
        toast.write(Toast::small("CRUSHED"));
    }
    t.translation = pos.extend(0.0);
    if let Ok(mut h) = hull.single_mut() {
        let bank = Quat::from_euler(EulerRot::XYZ, -p.vel.y * 0.014, p.vel.x * 0.055, -p.vel.x * 0.008);
        h.rotation = h.rotation.slerp(bank, 1.0 - (-12.0 * dt).exp());
    }
}

fn spend_breath(mut clock: ResMut<Clock>, input: Res<Intent>, mut run: ResMut<Run>, mut sfx: MessageWriter<Sfx>, mut on: Local<bool>) {
    let max = run.breath_max();
    let use_it = input.slow && run.breath > if *on { 0.0 } else { 0.3 };
    if use_it != *on {
        sfx.write(Sfx(if use_it { "slow_in" } else { "slow_out" }));
        *on = use_it;
    }
    let rate = if use_it { -1.0 } else { 0.16 * run.nature.refill };
    run.breath = (run.breath + rate * clock.real).clamp(0.0, max);
    clock.want_slow = use_it;
}

/// A hook of the burr, and what it holds on to.
#[derive(Component)]
struct Barb {
    // Hooks may still be partly extended when a new target comes in range.
    slot: usize,
    on: Option<Entity>,
    /// From 0 to 1, how far it is out.
    out: f32,
}
/// How many it can hold at once, and how thick they are drawn.
const HELD: usize = 5;
const THICK: f32 = 1.7;

/// The burr catches on whatever it brushes past, and tears at it.
fn hooks(
    mut commands: Commands,
    clock: Res<Clock>,
    run: Res<Run>,
    ship: Query<&Transform, (With<Player>, Without<Barb>)>,
    mut enemies: Query<(Entity, &Transform, &mut Enemy), (Without<Player>, Without<Barb>)>,
    mut barbs: Query<(&mut Barb, &mut Transform, Option<&mut Visibility>)>,
    mut boom: MessageWriter<Boom>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Ok(ship) = ship.single() else { return };
    if barbs.is_empty() {
        return;
    }
    let (at, bite) = (ship.translation.truncate(), run.seed.hooks() * run.nature.bite * clock.real);
    let gap = |t: &Transform, e: &Enemy| t.translation.truncate().distance(at) - e.radius;
    let mut close: Vec<_> = enemies.iter().filter(|(_, t, e)| e.hp > 0.0 && !e.armored && gap(t, e) < HOOKS).map(|(id, t, e)| (id, gap(t, e), e.order)).collect();
    close.sort_unstable_by(|a, b| a.1.total_cmp(&b.1).then(a.2.cmp(&b.2)));
    close.truncate(HELD);
    for (mut b, ..) in &mut barbs {
        b.on = b.on.filter(|on| close.iter().any(|c| c.0 == *on));
    }
    for (id, ..) in close {
        if !barbs.iter().any(|(b, ..)| b.on == Some(id))
            && let Some((mut b, ..)) = barbs.iter_mut().filter(|(b, ..)| b.on.is_none()).min_by_key(|(b, ..)| b.slot)
        {
            b.on = Some(id);
            sfx.write(Sfx("hook"));
        }
    }
    for (mut b, mut pose, seen) in &mut barbs {
        let held = b.on.and_then(|on| enemies.get_mut(on).ok());
        b.out = (b.out + clock.real * if held.is_some() { 9.0 } else { -7.0 }).clamp(0.0, 1.0);
        if let Some((id, t, mut e)) = held {
            let way = t.translation.truncate() - at;
            // To where the enemy begins, or a little deeper.
            let long = (way.length() - e.radius * 0.6).max(0.6);
            pose.translation = vec3(0.0, 0.0, 0.25);
            pose.rotation = Quat::from_rotation_z(Vec2::Y.angle_to(way));
            pose.scale = vec3(THICK, long, THICK);
            if b.out >= 1.0 {
                e.hp -= bite;
                if fastrand::f32() < 11.0 * clock.real {
                    commands.entity(id).insert_if_new(Flash(0.05));
                    boom.write(Boom::hit(at + way.normalize_or_zero() * long, Weapon::Burr, way, 0.9, Some(burst::of(e.kind, run.world, run.level))).over(t.translation.z));
                }
            }
        }
        let full = pose.scale.y.max(0.6);
        // It shoots out and draws back along its own length.
        pose.scale = vec3(THICK * b.out, full * if b.on.is_some() { b.out.max(0.05) } else { 1.0 }, THICK * b.out);
        if let Some(mut seen) = seen {
            seen.set_if_neq(if b.out > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
        }
    }
}

/// How bright the ship's light is in the dark.
const LANTERN: f32 = 13_000_000.0;

pub(crate) fn player_shot(commands: &mut Commands, pos: Vec2, angle: f32, speed: f32, damage: f32, from: Weapon) -> Entity {
    let glow = match from {
        Weapon::Spine | Weapon::Burr => Glow::Teal,
        Weapon::Hornet => Glow::Violet,
        _ => Glow::Amber,
    };
    let dir = Vec2::from_angle(angle).rotate(Vec2::Y);
    commands
        .spawn((
            LevelThing,
            Shot { vel: dir * speed, damage, radius: 0.22, foe: false, homing: false, splash: 0.0, life: 3.0 },
            Fired(from),
            Appearance::Bolt(glow),
            Transform::from_translation(pos.extend(0.05)).with_rotation(Quat::from_rotation_z(angle)),
        ))
        .id()
}

#[derive(Component)]
struct LitVolley;

fn fire(
    mut commands: Commands,
    clock: Res<Clock>,
    input: Res<Intent>,
    run: Res<Run>,
    mut q: Query<(&Transform, &mut Player)>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Ok((t, mut p)) = q.single_mut() else { return };
    let (dt, at, l) = (clock.real, t.translation.truncate(), run.loadout);
    let ready = dt * run.nature.rate;
    p.gun -= ready;
    p.chime -= ready;
    p.tail -= ready;
    p.hornet -= ready;
    if !input.fire {
        return;
    }
    if p.gun <= 0.0 {
        p.gun = 0.11;
        p.volley = (p.volley + 1) % 3;
        for (i, (o, a)) in l.thorn_volley().into_iter().enumerate() {
            let e = player_shot(&mut commands, at + o, a, 30.0, 1.0, Weapon::Thorn);
            // Every third volley carries a light into the dark. One for each shot would be too many.
            if i == 0 && p.volley == 0 && run.dark() {
                commands.entity(e).insert(LitVolley);
            }
        }
        sfx.write(Sfx("shot"));
    }
    if l.spines > 0 && p.chime <= 0.0 {
        p.chime = 0.26;
        for (o, a) in l.spine_volley() {
            player_shot(&mut commands, at + o, a, 25.0, 0.9, Weapon::Spine);
        }
    }
    if l.tail > 0 && p.tail <= 0.0 {
        p.tail = 0.24;
        for i in 0..l.tail {
            let a = if l.tail == 1 { 0.0 } else { (i as f32 - 0.5) * 0.4 };
            player_shot(&mut commands, at - Vec2::Y * 1.2, std::f32::consts::PI + a, 25.0, 1.4, Weapon::Backthorn);
        }
    }
    if l.hornets > 0 && p.hornet <= 0.0 {
        p.hornet = 0.95;
        for i in 0..l.hornets * 2 {
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let e = player_shot(&mut commands, at + vec2(side * 1.16, -0.2), -side * (0.5 + 0.3 * (i / 2) as f32), 13.0, 2.2, Weapon::Hornet);
            commands.entity(e).entry::<Shot>().and_modify(|mut s| {
                s.homing = true;
                s.splash = 1.9;
                s.life = 2.6;
            });
        }
        sfx.write(Sfx("hornet"));
    }
}

// --- the map -------------------------------------------------------------------

fn scroll(
    mut commands: Commands,
    clock: Res<Clock>,
    mut run: ResMut<Run>,
    mut fixed: Query<(Entity, &mut Transform), With<Fixed>>,
    enemies: Query<(), With<Enemy>>,
    mut boss: ResMut<Pending<SpawnBoss>>,
    mut toast: MessageWriter<Toast>,
) {
    // Ease to a stop for guardians and bosses, and back up again afterwards.
    let want = if run.encounter != Encounter::Scrolling { 0.0 } else { run.here().speed };
    run.scroll_speed += (want - run.scroll_speed) * (1.0 - (-2.5 * clock.dt).exp());
    let step = run.scroll_speed * clock.dt;
    for (e, mut t) in &mut fixed {
        t.translation.y -= step;
        if t.translation.y < -HALF_H - 6.0 {
            commands.entity(e).despawn();
        }
    }
    if run.encounter != Encounter::Scrolling {
        return;
    }
    run.until_row -= step;
    if run.until_row > 0.0 || run.next_row >= run.here().rows.len() {
        return;
    }
    let row = run.here().rows[run.next_row].clone();
    // Shops wait for a quiet moment.
    if row.cues.contains(&Cue::Shop) && (!enemies.is_empty() || !run.flying()) {
        return;
    }
    let y = HALF_H + 5.0 + run.until_row;
    run.until_row += CELL;
    run.next_row += 1;
    for (c, cell) in row.cells.iter().enumerate() {
        spawn_cell(&mut commands, &mut run, *cell, column_x(c), y);
        // Where it is dark, polyps along the open edges show how far a block reaches.
        if run.dark() && cell.blocks() {
            for side in open_sides(&run.here().rows, run.next_row - 1, c) {
                let turned = Quat::from_rotation_z(side as f32 * std::f32::consts::FRAC_PI_2);
                commands.spawn((LevelThing, Fixed, Appearance::Model(EDGES[fastrand::usize(..EDGES.len())]), Transform::from_xyz(column_x(c), y, 0.0).with_rotation(turned)));
            }
        }
    }
    for cue in row.cues {
        match cue {
            Cue::Wave { kind, path, count, x } => {
                run.wave_id += 1;
                let id = run.wave_id;
                run.waves.insert(id, (count, count));
                let keeper = world::keeper(count).filter(|_| run.world.tied());
                if path == Path::Rise {
                    toast.write(Toast::small("BEHIND YOU"));
                }
                for i in 0..count {
                    let mut flyer = spawn_flyer(&mut commands, &mut run, kind, path, x, i, id);
                    if let Some(k) = keeper {
                        flyer.insert(Tied { wave: id, keeper: i == k, adrift: None });
                    }
                }
            }
            Cue::Guardian | Cue::Boss => {
                run.encounter = if cue == Cue::Guardian { Encounter::Guardian } else { Encounter::Boss };
                boss.write(SpawnBoss { guardian: cue == Cue::Guardian, level: run.level, grit: run.grit(), show: None });
            }
            Cue::Shop => run.encounter = Encounter::Shop,
        }
    }
}

fn spawn_cell(commands: &mut Commands, run: &mut Run, cell: Cell, x: f32, y: f32) {
    let (world, region, grit) = (run.world, run.level, run.grit());
    let at = Transform::from_xyz(x, y, 0.0);
    let block = || Solid { half: Vec2::splat(CELL / 2.0), active: true };
    match cell {
        Cell::Open => {}
        Cell::Wall | Cell::Turret | Cell::Gun => {
            let (model, gun) = if world == World::Living {
                let models = WALLS[region.min(WALLS.len() - 1)];
                (models[fastrand::usize(..models.len())].to_string(), GUNS[region.min(GUNS.len() - 1)].to_string())
            } else {
                let land = world.land(region);
                (format!("wall_{land}_{}", fastrand::usize(..BLOCKS)), format!("gun_{land}"))
            };
            // Quarter turns hide the repetition between the two blocks.
            let turned = at.with_rotation(Quat::from_rotation_z(fastrand::u8(..4) as f32 * std::f32::consts::FRAC_PI_2));
            commands.spawn((LevelThing, Fixed, block(), Appearance::Named(model), turned));
            if cell == Cell::Turret {
                commands.spawn((
                    LevelThing, Fixed, run.enemy(Kind::Bloom, grit), TurretGun(1.0 + run.random.encounter.f32()), Appearance::Model(world.body(Kind::Bloom)),
                    Transform::from_xyz(x, y, 1.0).with_scale(Vec3::splat(1.25)),
                ));
            } else if cell == Cell::Gun {
                commands.spawn((
                    LevelThing, Fixed, run.enemy(Kind::Spitter, grit), Spitter { cd: 1.2 + 1.6 * run.random.encounter.f32(), aim: -std::f32::consts::FRAC_PI_2, left: spit(region).shots, kick: 0.0 },
                    Appearance::Named(gun), Transform::from_xyz(x, y, 1.0).with_scale(Vec3::splat(SPITTER)),
                ));
            }
        }
        Cell::Scab => {
            commands.spawn((LevelThing, Fixed, Scab(9.0 * grit), Solid { half: vec2(1.95, 0.95), active: true }, Appearance::Model(world.plug()), at));
        }
        Cell::Valve => {
            commands.spawn((LevelThing, Fixed, Valve(run.random.encounter.u8(..2) as f32 * 0.5), Solid { half: vec2(1.95, 0.55), active: true }, Appearance::Model(world.valve()), at));
        }
        Cell::Stash => {
            for (dx, dy) in [(-0.9, 0.0), (0.9, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                commands.spawn((LevelThing, Fixed, Pickup::Cash(25), Appearance::Model("bignectar"), Transform::from_xyz(x + dx, y + dy, 0.0)));
            }
        }
        Cell::Lure => {
            commands.spawn((LevelThing, Fixed, run.enemy(Kind::Lure, grit), Lure { awake: None, aim: Vec2::NEG_Y, out: 0.0 }, Appearance::Model(Kind::Lure.stats().model), at));
        }
    }
}

/// Valves work with the heartbeat: shut for one half of the cycle, sunk for the other.
fn valves(clock: Res<Clock>, mut q: Query<(&mut Transform, &mut Solid, &Valve)>) {
    for (mut t, mut s, sh) in &mut q {
        let phase = (clock.t / 3.0 + sh.0).fract();
        let sink = smooth(phase / 0.12) - smooth((phase - 0.55) / 0.12);
        t.translation.z = -5.0 * sink;
        s.active = sink < 0.4;
    }
}

fn turrets(
    mut commands: Commands,
    clock: Res<Clock>,
    run: Res<Run>,
    player: Query<&Transform, With<Player>>,
    mut q: Query<(&Transform, &mut TurretGun)>,
    mut sfx: MessageWriter<Sfx>,
) {
    let ship = player.single().map_or(0.0, |t| t.translation.x);
    for (t, mut g) in &mut q {
        g.0 -= clock.dt;
        let at = t.translation.truncate();
        if g.0 <= 0.0 && at.y < HALF_H && at.y > -HALF_H * 0.6 && (at.x - ship).abs() < EARSHOT {
            g.0 = 2.9 - 0.14 * run.level as f32;
            let n = 8 + run.level as u32;
            let ammo = run.world.ammo(Kind::Bloom, run.level).unwrap_or(Ammo::Petal);
            for i in 0..n {
                let d = Vec2::from_angle(clock.t + i as f32 / n as f32 * std::f32::consts::TAU);
                foe_shot(&mut commands, at + d * clear_of_block(d), d * 4.6, ammo);
            }
            sfx.write(Sfx("thud"));
        }
    }
}

const SPITTER: f32 = 1.25;

/// Spitters turn towards the ship, and shoot when no wall is in the way.
fn spitters(
    mut commands: Commands,
    clock: Res<Clock>,
    run: Res<Run>,
    player: Query<&Transform, (With<Player>, Without<Spitter>, Without<Charge>)>,
    solids: Query<(&Transform, &Solid), (Without<Spitter>, Without<Charge>)>,
    mut q: Query<(&mut Transform, &mut Spitter, Option<&Children>), Without<Charge>>,
    mut glows: Query<&mut Transform, With<Charge>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let rules = spit(run.level);
    let Some(ammo) = run.world.ammo(Kind::Spitter, run.level) else { return };
    let ship = player.single().ok().map(|t| t.translation.truncate());
    for (mut t, mut g, children) in &mut q {
        let at = t.translation.truncate();
        g.kick *= (-7.0 * clock.dt).exp();
        if g.cd >= SPIT_TELL {
            let Some(ship) = ship else { continue };
            let off = Vec2::from_angle(g.aim).angle_to(ship - at);
            g.aim += off.clamp(-SPIT_TURN * clock.dt, SPIT_TURN * clock.dt);
            g.cd -= clock.dt;
            let ready = || {
                let open = solids.iter().filter(|(_, s)| s.active).all(|(st, s)| {
                    let block = st.translation.truncate();
                    block.distance_squared(at) < 1.0 || !line_crosses_box(at, ship, block, s.half)
                });
                off.abs() < 0.2 && may_spit(at, ship) && open
            };
            if g.cd < SPIT_TELL && !ready() {
                g.cd = SPIT_TELL;
            }
        } else {
            g.cd -= clock.dt;
            if g.cd <= 0.0 {
                let d = Vec2::from_angle(g.aim);
                foe_shot(&mut commands, at + d * clear_of_block(d), d * rules.speed, ammo);
                sfx.write(Sfx("spit"));
                g.kick = 1.0;
                g.left -= 1;
                g.cd = SPIT_GAP;
                if g.left == 0 {
                    (g.left, g.cd) = (rules.shots, rules.wait);
                }
            }
        }
        // It draws breath before it spits, and shrinks with each shot.
        let swell = if g.cd < SPIT_TELL { 1.0 - g.cd / SPIT_TELL } else { 0.0 };
        t.rotation = Quat::from_rotation_z(g.aim + std::f32::consts::FRAC_PI_2);
        t.scale = SPITTER * vec3(1.0 + 0.16 * swell + 0.10 * g.kick, 1.0 - 0.10 * swell - 0.20 * g.kick, 1.0 + 0.16 * swell);
        for c in children.into_iter().flatten() {
            if let Ok(mut glow) = glows.get_mut(*c) {
                glow.scale = Vec3::splat(1.1 * swell);
            }
        }
    }
}

/// How far below its light the mouth waits.
const LURE_DEEP: f32 = -3.4;

/// What looks like nectar is held by jaws. They come up out of the dark when the ship is near, follow it, and snap.
fn lures(
    clock: Res<Clock>,
    player: Query<&Transform, (With<Player>, Without<Lure>, Without<Jaw>)>,
    mut q: Query<(&mut Transform, &mut Lure, Option<&Children>), Without<Jaw>>,
    mut jaws: Query<(&mut Transform, &Jaw), Without<Lure>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let ship = player.single().ok().map(|t| t.translation.truncate());
    for (mut t, mut l, children) in &mut q {
        let home = t.translation.truncate() - l.aim * l.out;
        let to = ship.map_or(Vec2::NEG_Y * 99.0, |s| s - home);
        if l.awake.is_none() && to.length() < LURE_NEAR && home.y.abs() < HALF_H {
            l.awake = Some(0.0);
            l.aim = to.normalize_or(Vec2::NEG_Y);
            sfx.write(Sfx("hiss"));
        }
        let mut open = 0.0;
        if let Some(was) = l.awake {
            let now = was + clock.dt;
            if now < LURE_TELL {
                let turn = l.aim.angle_to(to.normalize_or(Vec2::NEG_Y)).clamp(-5.0 * clock.dt, 5.0 * clock.dt);
                l.aim = Vec2::from_angle(turn).rotate(l.aim);
            } else if was < LURE_TELL {
                sfx.write(Sfx("spit"));
            }
            (open, l.out) = lure(now);
            l.awake = (now < LURE_REST).then_some(now);
        }
        // Asleep it only swings a little, as if in a current.
        let swing = 0.14 * (clock.t * 1.1 + home.x).sin();
        t.translation = (home + l.aim * l.out).extend(0.0);
        t.rotation = Quat::from_rotation_z(if l.awake.is_some() { l.aim.to_angle() + std::f32::consts::FRAC_PI_2 } else { swing });
        // What lies deeper looks closer to the middle of the picture. The jaws stay behind their light all the same.
        let behind = t.rotation.inverse() * (t.translation / CAM_Z);
        let up = l.awake.map_or(0.0, |a| smooth(a / (0.6 * LURE_TELL)) * (1.0 - smooth((a - 0.75 * LURE_REST) / (0.25 * LURE_REST))));
        for c in children.into_iter().flatten() {
            if let Ok((mut j, side)) = jaws.get_mut(*c) {
                let deep = LURE_DEEP * (1.0 - up) - 0.25;
                j.translation = vec3(0.0, 1.15, deep) - behind * deep;
                j.rotation = Quat::from_rotation_z(side.0 * (0.16 + 0.75 * open));
                j.scale = Vec3::splat(0.75 + 0.25 * up);
            }
        }
    }
}

// --- waves -----------------------------------------------------------------------

fn spawn_flyer<'a>(commands: &'a mut Commands, run: &mut Run, kind: Kind, path: Path, x0: f32, index: u32, wave: u32) -> EntityCommands<'a> {
    let x0 = path.lane(x0, index);
    commands.spawn((
        LevelThing,
        run.enemy(kind, run.grit()),
        Flyer { path, x0, index, age: -path.interval() * index as f32, cd: 1.0 + run.random.encounter.f32() * 1.6, wave, lunge: None },
        Appearance::Model(run.world.body(kind)),
        Transform::from_xyz(0.0, 60.0, 0.0),
    ))
}

/// Divers that a boss lets out. Nothing ties them: they only want the ship.
pub fn brood(commands: &mut Commands, run: &mut Run, kind: Kind, count: u32, x: f32) {
    run.wave_id += 1;
    run.waves.insert(run.wave_id, (count, count));
    for i in 0..count {
        spawn_flyer(commands, run, kind, Path::Dive, x, i, run.wave_id);
    }
}

fn flyers(
    mut commands: Commands,
    clock: Res<Clock>,
    run: Res<Run>,
    player: Query<&Transform, (With<Player>, Without<Flyer>)>,
    mut q: Query<(Entity, &mut Transform, &mut Flyer, &Enemy, Option<&Tied>)>,
) {
    let target = player.single().map_or(vec2(0.0, -8.0), |t| t.translation.truncate());
    let pace = 1.0 + 0.06 * run.level as f32;
    for (e, mut t, mut f, en, tied) in &mut q {
        f.age += clock.dt * pace;
        if f.age < 0.0 {
            continue;
        }
        let was = t.translation.truncate();
        let (mut at, mut roll) = f.path.at(f.x0, f.index, f.age);
        if f.path == Path::Dive && f.age > 1.9 {
            let v = *f.lunge.get_or_insert_with(|| (target - was).normalize_or(Vec2::NEG_Y) * 17.0);
            at = was + v * clock.dt * pace;
            roll = v.to_angle() + std::f32::consts::FRAC_PI_2;
        } else if f.path == Path::Dive {
            let v = target - was;
            roll = v.to_angle() + std::f32::consts::FRAC_PI_2;
        }
        t.translation = at.extend(0.0);
        t.rotation = Quat::from_rotation_z(roll);
        if let Some(lost) = tied.and_then(|t| t.adrift) {
            // Nobody counts for it any more.
            t.rotate_local_x(1.7 * lost);
            t.rotate_local_y(2.6 * lost);
        }
        if en.kind == Kind::Dart {
            t.rotate_local_y(f.age * if f.lunge.is_some() { 16.0 } else { 5.0 });
        } else if en.kind == Kind::Puffball {
            let hop = ((f.age.fract() * 2.0).min(1.0) * std::f32::consts::PI).sin();
            t.translation.z = hop * 2.6;
        }
        if at.y < -HALF_H - 3.5 || at.y > HALF_H + 14.0 || at.x.abs() > HALF_W + 6.0 || f.age > 22.0 {
            commands.entity(e).despawn();
            continue;
        }
        if at.y.abs() > HALF_H - 0.5 || at.x.abs() > HALF_W || (at.x - target.x).abs() > EARSHOT {
            continue;
        }
        f.cd -= clock.dt;
        let ready = match tied {
            Some(t) => t.adrift.is_none() && unison::strikes(clock.t, clock.dt, t.wave, run.level),
            None => f.cd <= 0.0,
        };
        if !ready {
            continue;
        }
        let v = 6.6 + 0.4 * run.level as f32;
        let aim = (target - at).normalize_or(Vec2::NEG_Y);
        let Some(ammo) = run.world.ammo(en.kind, run.level) else { continue };
        f.cd = match en.kind {
            Kind::Moth => {
                foe_shot(&mut commands, at, aim * v, ammo);
                2.8 - 0.18 * run.level as f32
            }
            Kind::Dangler => {
                for a in [-0.28, 0.0, 0.28] {
                    foe_shot(&mut commands, at, Vec2::from_angle(a).rotate(aim) * v, ammo);
                }
                2.4
            }
            Kind::Puffball => {
                ring(&mut commands, at, 6 + run.level as u32, 5.0, f.age, ammo);
                2.2
            }
            Kind::Gourd => {
                for a in [-0.45, -0.15, 0.15, 0.45] {
                    foe_shot(&mut commands, at, Vec2::from_angle(a).rotate(Vec2::NEG_Y) * v, ammo);
                }
                1.9
            }
            _ => 9.0,
        };
    }
}

/// How an enemy's shot turns and moves on its way.
#[derive(Component)]
pub struct Whirl(pub Ammo);

/// Turns a model that points up the screen into the direction of flight.
fn heading(vel: Vec2) -> Quat {
    Quat::from_rotation_z(vel.to_angle() - std::f32::consts::FRAC_PI_2)
}

fn whirl(clock: Res<Clock>, mut q: Query<(&mut Transform, &Shot, &Whirl)>) {
    for (mut t, s, w) in &mut q {
        // However it is stretched just now, this is how large it is meant to be.
        let (size, long) = ((t.scale.x * t.scale.y).sqrt(), w.0.throb(s.life));
        t.scale = vec3(size / long, size * long, size);
        if let Some(spin) = w.0.spin() {
            t.rotate_local_z(spin * clock.dt);
        } else {
            let (far, fast) = w.0.rock();
            t.rotation = heading(s.vel) * Quat::from_rotation_y(far * (s.life * fast).sin());
        }
    }
}

pub fn foe_shot(commands: &mut Commands, at: Vec2, vel: Vec2, ammo: Ammo) {
    commands.spawn((
        LevelThing,
        Shot { vel, damage: 12.0, radius: 0.20, foe: true, homing: false, splash: 0.0, life: 9.0 },
        Whirl(ammo),
        Appearance::Shot(ammo),
        Transform::from_translation(at.extend(0.3)).with_rotation(heading(vel) * Quat::from_rotation_z(if ammo.spin().is_some() { fastrand::f32() * 6.0 } else { 0.0 })),
    ));
}

pub fn ring(commands: &mut Commands, at: Vec2, n: u32, speed: f32, phase: f32, ammo: Ammo) {
    for i in 0..n {
        let a = phase + i as f32 / n as f32 * std::f32::consts::TAU;
        foe_shot(commands, at, Vec2::from_angle(a) * speed, ammo);
    }
}

// --- shots and damage --------------------------------------------------------------

fn home(clock: Res<Clock>, mut shots: Query<(&mut Shot, &Transform)>, enemies: Query<(&Transform, &Enemy)>) {
    for (mut s, t) in shots.iter_mut().filter(|(s, _)| s.homing) {
        let at = t.translation.truncate();
        let near = enemies
            .iter()
            .filter(|(et, e)| !e.armored && et.translation.y.abs() < HALF_H)
            .map(|(et, _)| et.translation.truncate())
            .min_by(|a, b| a.distance_squared(at).total_cmp(&b.distance_squared(at)).then_with(|| position(*a, *b)));
        if let Some(target) = near {
            let speed = (s.vel.length() + 22.0 * clock.real).min(24.0);
            let dir = s.vel.normalize_or(Vec2::Y);
            let turn = dir.angle_to(target - at).clamp(-7.5 * clock.real, 7.5 * clock.real);
            s.vel = Vec2::from_angle(turn).rotate(dir) * speed;
        }
    }
}

fn move_shots(mut commands: Commands, clock: Res<Clock>, run: Res<Run>, mut q: Query<(Entity, &mut Transform, &mut Shot)>) {
    for (e, mut t, mut s) in &mut q {
        let dt = if s.foe { clock.dt * run.nature.shots } else { clock.real };
        t.translation += (s.vel * dt).extend(0.0);
        s.life -= dt;
        if !s.foe {
            t.rotation = Quat::from_rotation_z(s.vel.to_angle() - std::f32::consts::FRAC_PI_2);
        }
        let p = t.translation;
        if s.life <= 0.0 || p.y.abs() > HALF_H + 1.5 || p.x.abs() > HALF_W + 2.5 {
            commands.entity(e).despawn();
        }
    }
}

fn position(a: Vec2, b: Vec2) -> std::cmp::Ordering {
    a.y.total_cmp(&b.y).then_with(|| a.x.total_cmp(&b.x))
}

pub(crate) fn trajectory(a: (&Transform, &Shot), b: (&Transform, &Shot)) -> std::cmp::Ordering {
    position(a.0.translation.truncate(), b.0.translation.truncate())
        .then_with(|| position(a.1.vel, b.1.vel))
        .then_with(|| a.1.damage.total_cmp(&b.1.damage))
        .then_with(|| a.1.splash.total_cmp(&b.1.splash))
        .then_with(|| a.1.radius.total_cmp(&b.1.radius))
}

fn shots_vs_world(
    mut commands: Commands,
    run: Res<Run>,
    shots: Query<(Entity, &Transform, &Shot, Option<&Fired>), Without<Unlit>>,
    mut enemies: Query<(Entity, &Transform, &mut Enemy)>,
    mut solids: Query<(Entity, &Transform, &Solid, Option<&mut Scab>, Has<Valve>)>,
    player: Query<(&Transform, &Player)>,
    mut hits: ResMut<Pending<HitPlayer>>,
    mut boom: MessageWriter<Boom>,
    mut sfx: MessageWriter<Sfx>,
) {
    // Two friendly shots can compete for the same target. Only hostile shots that hit compete for invulnerability.
    let mut ours: Vec<_> = shots.iter().filter(|(_, _, s, _)| !s.foe).collect();
    ours.sort_unstable_by(|a, b| trajectory((a.1, a.2), (b.1, b.2)));
    let mut incoming = Vec::new();
    for (e, t, s, from) in shots.iter().filter(|(_, _, s, _)| s.foe).chain(ours) {
        let at = t.translation.truncate();
        let by = from.map_or(Weapon::Thorn, |f| f.0);
        let bite = s.damage * run.nature.bite;
        if s.foe {
            if let Ok((pt, _)) = player.single()
                && pt.translation.truncate().distance(at) < run.heart() + s.radius
            {
                incoming.push(HitPlayer(s.damage, at));
                commands.entity(e).despawn();
                continue;
            }
        } else {
            let target = enemies.iter_mut()
                .filter(|(_, et, en)| en.hp > 0.0 && et.translation.truncate().distance(at) <= en.radius + s.radius)
                .min_by_key(|(_, _, en)| en.order);
            if let Some((ee, et, mut en)) = target {
                if en.armored {
                    boom.write(Boom::small(at, What::Glance(s.vel)).over(et.translation.z));
                    sfx.write(Sfx("thud"));
                } else {
                    en.hp -= bite;
                    commands.entity(ee).insert_if_new(Flash(0.05));
                    boom.write(Boom::hit(at, by, s.vel, bite, Some(burst::of(en.kind, run.world, run.level))).over(et.translation.z));
                    sfx.write(Sfx("hit"));
                }
                if s.splash > 0.0 {
                    let mut high = 0.0f32;
                    for (_, et, mut en) in &mut enemies {
                        if !en.armored && et.translation.truncate().distance(at) < en.radius + s.splash {
                            en.hp -= bite * 0.6;
                            high = high.max(et.translation.z);
                        }
                    }
                    boom.write(Boom::large(at, 0.7, What::Sting).over(high));
                }
                commands.entity(e).despawn();
                continue;
            }
        }
        let wall = solids.iter_mut()
            .filter(|(_, st, solid, ..)| solid.active && circle_vs_box(at, s.radius * 0.5, st.translation.truncate(), solid.half).is_some())
            .min_by(|a, b| position(a.1.translation.truncate(), b.1.translation.truncate()));
        if let Some((se, st, _, scab, valve)) = wall {
            let on = if scab.is_some() { Some(burst::plug(run.world)) } else { valve.then(|| burst::valve(run.world)) };
            if let Some(mut p) = scab
                && !s.foe
            {
                p.0 -= bite;
                commands.entity(se).insert_if_new(Flash(0.05));
            }
            // What grows on the block feels it.
            let on_it = |t: &Transform| t.translation.truncate().distance_squared(st.translation.truncate()) < 1.0;
            if !s.foe
                && let Some((ge, gt, mut gun)) = enemies.iter_mut().filter(|(_, gt, g)| g.kind.rooted() && g.hp > 0.0 && on_it(gt)).min_by_key(|(_, _, g)| g.order)
            {
                gun.hp -= bite;
                commands.entity(ge).insert_if_new(Flash(0.05));
                let edge = gt.translation.truncate() - s.vel.normalize_or_zero() * gun.radius * 0.7;
                boom.write(Boom::hit(edge, by, s.vel, bite, Some(burst::of(gun.kind, run.world, run.level))).over(gt.translation.z));
                sfx.write(Sfx("hit"));
            }
            boom.write(if s.foe { Boom::spark(at, Glow::Ruby) } else { Boom::hit(at, by, s.vel, bite, on) });
            commands.entity(e).despawn();
        }
    }
    incoming.sort_unstable_by(|a, b| position(a.1, b.1).then_with(|| a.0.total_cmp(&b.0)));
    for hit in incoming {
        hits.write(hit);
    }
}

/// Resin plugs give way, whatever wore them down, and spill what they held.
fn crumble(mut commands: Commands, mut run: ResMut<Run>, q: Query<(Entity, &Transform, &Scab)>, mut boom: MessageWriter<Boom>) {
    let mut broken: Vec<_> = q.iter().filter(|(_, _, s)| s.0 <= 0.0).collect();
    broken.sort_unstable_by(|a, b| position(a.1.translation.truncate(), b.1.translation.truncate()));
    for (e, t, _) in broken {
        let at = t.translation.truncate();
        boom.write(Boom::large(at, 1.4, What::Made(burst::plug(run.world))).over(0.4));
        commands.entity(e).despawn();
        for _ in 0..3 {
            spawn_pickup(&mut commands, &mut run.random.reward, at, Pickup::Cash(10));
        }
    }
}

/// Ship against hulls.
fn ram(clock: Res<Clock>, player: Query<(&Transform, &Player)>, mut enemies: Query<(&Transform, &mut Enemy), Without<Player>>, mut hits: ResMut<Pending<HitPlayer>>) {
    let Ok((t, p)) = player.single() else { return };
    let mut contacts = Vec::new();
    for (et, mut e) in &mut enemies {
        if e.hp > 0.0 && et.translation.truncate().distance(t.translation.truncate()) < e.radius + 0.55 {
            if p.invuln <= 0.0 {
                contacts.push((e.order, HitPlayer(e.kind.stats().contact, et.translation.truncate())));
            }
            if !e.armored {
                e.hp -= 30.0 * clock.real;
            }
        }
    }
    contacts.sort_unstable_by_key(|hit| hit.0);
    for (_, hit) in contacts {
        hits.write(hit);
    }
}

fn take_hits(
    mut commands: Commands,
    mut hits: ResMut<Pending<HitPlayer>>,
    mut run: ResMut<Run>,
    mut q: Query<(Entity, &Transform, &mut Player)>,
    mut veil: Query<&mut Veil>,
    mut shake: ResMut<Shake>,
    mut boom: MessageWriter<Boom>,
    mut sfx: MessageWriter<Sfx>,
    mut toast: MessageWriter<Toast>,
    mut say: MessageWriter<Say>,
) {
    let Ok((e, t, mut p)) = q.single_mut() else {
        hits.clear();
        return;
    };
    let at = t.translation.truncate();
    for h in hits.drain() {
        let crushed = h.0 == CRUSHED;
        if (p.invuln > 0.0 && !crushed) || run.cleared() {
            continue;
        }
        run.nerve = Nerve::default();
        let (level, heating) = (run.loadout.husk, run.nature.heating);
        if !crushed && run.shield.takes(h.0 * heating, level) {
            p.invuln = JOLT;
            veil.iter_mut().for_each(|mut v| v.strike(h.1 - at));
            shake.0 = (shake.0 + 0.3).min(1.0);
            boom.write(Boom::small(at, What::Shield(h.1 - at, run.shield.heat)));
            sfx.write(Sfx("lance"));
            if run.shield.burst {
                p.invuln = 0.9;
                boom.write(Boom::large(at, 1.3, What::Torn));
                toast.write(Toast::small("SHIELD OVERHEATED"));
                say.write(Say("overheat".into()));
                sfx.write(Sfx("hiss"));
            }
            continue;
        }
        p.invuln = 0.9;
        shake.0 = (shake.0 + 0.6).min(1.0);
        if !run.god {
            run.hull = (run.hull - h.0 * run.nature.hurt).max(0.0);
        }
        sfx.write(Sfx("hurt"));
        boom.write(Boom::small(at, What::Hurt(h.1 - at)));
        if run.hull <= 0.0 {
            boom.write(Boom::large(at, 3.0, What::Lost));
            shake.0 = 1.0;
            commands.entity(e).despawn();
            run.lose_ship();
            info!("ship lost in region {} at row {} of {}", run.level + 1, run.next_row, run.here().rows.len());
            break;
        }
    }
}

fn bury_the_dead(
    mut commands: Commands,
    mut run: ResMut<Run>,
    q: Query<(Entity, &Transform, &Enemy, Option<&Flyer>, Option<&Tied>)>,
    rendered: Option<Res<Rendered>>,
    wicks: Query<(Entity, &ChildOf), With<Wick>>,
    mut killed: ResMut<Pending<Killed>>,
    mut cuts: ResMut<Pending<Cut>>,
    mut boom: MessageWriter<Boom>,
    mut shake: ResMut<Shake>,
) {
    let mut dead: Vec<_> = q.iter().filter(|(_, _, en, ..)| en.hp <= 0.0).collect();
    dead.sort_unstable_by_key(|(_, _, en, ..)| en.order);
    for (e, t, en, flyer, tied) in dead {
        let (s, at) = (en.kind.stats(), t.translation.truncate());
        if let Some(t) = tied.filter(|t| t.keeper) {
            cuts.write(Cut(t.wave, at));
        }
        run.earn(s.score);
        run.kills += 1;
        if run.flying() {
            let feast = run.nature.feast;
            run.heal(feast);
        }
        killed.write(Killed { entity: e, kind: en.kind, pos: at });
        boom.write(Boom::dead(t.translation, en.kind, run.world, run.level));
        shake.0 = (shake.0 + s.hp * 0.012).min(0.9);
        let (big, small) = (s.cash / 25, s.cash % 25 / 5);
        (0..big).for_each(|_| spawn_pickup(&mut commands, &mut run.random.reward, at, Pickup::Cash(25)));
        (0..small).for_each(|_| spawn_pickup(&mut commands, &mut run.random.reward, at, Pickup::Cash(5)));
        if let Some(f) = flyer
            && let Some((left, total)) = run.waves.get_mut(&f.wave)
        {
            *left -= 1;
            // Clearing a whole formation earns a capsule.
            if *left == 0 && *total >= 4 {
                spawn_pickup(&mut commands, &mut run.random.reward, at, Pickup::Capsule);
            }
        }
        // Now and then the whole body falls out of the burst and down to the ground.
        if rendered.is_some() && flyer.is_some() && fastrand::u8(..5) < 2 {
            commands.entity(e).remove::<(Enemy, Flyer, Tied)>().insert(Fallen::new(Vec2::NEG_Y * 3.0));
            wicks.iter().filter(|(_, of)| of.parent() == e).for_each(|(w, _)| commands.entity(w).despawn());
        } else {
            commands.entity(e).despawn();
        }
    }
}

fn spawn_pickup(commands: &mut Commands, reward: &mut fastrand::Rng, at: Vec2, p: Pickup) {
    let model = match p {
        Pickup::Cash(v) if v >= 10 => "bignectar",
        Pickup::Cash(_) => "nectar",
        Pickup::Capsule => "capsule",
        Pickup::Repair => "salve",
    };
    let kick = if p == Pickup::Capsule { Vec2::ZERO } else { Vec2::from_angle(reward.f32() * std::f32::consts::TAU) * (2.0 + 4.0 * reward.f32()) };
    commands.spawn((LevelThing, p, Loose { vel: kick, age: 0.0 }, Appearance::Model(model), Transform::from_translation(at.extend(0.2))));
}

fn pickups(
    mut commands: Commands,
    clock: Res<Clock>,
    mut run: ResMut<Run>,
    player: Query<&Transform, (With<Player>, Without<Pickup>)>,
    mut q: Query<(Entity, &mut Transform, &Pickup, Option<&mut Loose>)>,
    mut sfx: MessageWriter<Sfx>,
    mut toast: MessageWriter<Toast>,
    mut say: MessageWriter<Say>,
) {
    let ship = player.single().ok().map(|t| t.translation.truncate());
    let mut collected = Vec::new();
    for (e, mut t, p, loose) in &mut q {
        let at = t.translation.truncate();
        if let Some(mut l) = loose {
            l.age += clock.dt;
            let calm = l.vel * (-3.0 * clock.dt).exp();
            l.vel = calm;
            let sink = Vec2::NEG_Y * 2.4 * smooth(l.age);
            // Nectar leans towards a nearby ship.
            let pull = ship.map_or(Vec2::ZERO, |s| {
                let d = s - at;
                if d.length() < 5.0 && l.age > 0.25 { d.normalize_or_zero() * (18.0 - 3.0 * d.length()) } else { Vec2::ZERO }
            });
            t.translation += ((l.vel + sink + pull) * clock.dt).extend(0.0);
            t.translation.x = t.translation.x.clamp(-HALF_W + 0.5, HALF_W - 0.5);
            if t.translation.y < -HALF_H - 1.5 {
                commands.entity(e).despawn();
                continue;
            }
        }
        if ship.is_none_or(|s| s.distance(at) > 1.35) {
            continue;
        }
        commands.entity(e).despawn();
        collected.push(*p);
    }
    collected.sort_unstable();
    for pickup in collected {
        match pickup {
            Pickup::Cash(v) => {
                run.cash = run.cash.saturating_add((v as f32 * run.nature.nectar).round() as u32);
                run.earn(v);
                run.breath = (run.breath + 0.05).min(run.breath_max());
                sfx.write(Sfx("nectar"));
            }
            Pickup::Repair => {
                let salve = run.nature.salve;
                run.heal(40.0 * salve);
                sfx.write(Sfx("power"));
                toast.write(Toast::small("HEALED"));
            }
            Pickup::Capsule => {
                let msg: String = match run.random.reward.u8(..10) {
                    0..=2 if run.loadout.thorns < 3 => {
                        run.loadout.thorns += 1;
                        say.write(Say::upgrade(Item::Thorns, run.loadout));
                        format!("CAPSULE: GUN LEVEL {}", run.loadout.thorns)
                    }
                    0..=4 if run.hull < HULL - 10.0 => {
                        let salve = run.nature.salve;
                        run.heal(30.0 * salve);
                        say.write(Say::upgrade(Item::Repair, run.loadout));
                        "CAPSULE: LIFE".into()
                    }
                    5 | 6 if run.shield.heat > 0.3 => {
                        run.shield = Shield::default();
                        say.write(Say("shield".into()));
                        "CAPSULE: COLD SHIELD".into()
                    }
                    7 if run.bombs < BOMB_MAX => {
                        run.bombs += 1;
                        say.write(Say::upgrade(Item::Bomb, run.loadout));
                        "CAPSULE: ONE BOMB".into()
                    }
                    8 => {
                        run.breath = run.breath_max();
                        say.write(Say("air".into()));
                        "CAPSULE: FULL BREATH".into()
                    }
                    _ => {
                        run.cash = run.cash.saturating_add(60);
                        "CAPSULE: 60 NECTAR".into()
                    }
                };
                sfx.write(Sfx("power"));
                toast.write(Toast::small(msg));
            }
        }
    }
}

fn respawn(
    mut commands: Commands,
    clock: Res<Clock>,
    mut run: ResMut<Run>,
    shots: Query<(Entity, &Shot)>,
) {
    if !run.replace_ship(clock.real) {
        return;
    }
    shots.iter().filter(|(_, s)| s.foe).for_each(|(e, _)| commands.entity(e).despawn());
    spawn_player(&mut commands, &run, 3.0);
}

fn defeat(
    mut commands: Commands,
    mut run: ResMut<Run>,
    mut down: ResMut<Pending<BossDown>>,
    shots: Query<(Entity, &Transform, &Shot)>,
    mut boom: MessageWriter<Boom>,
    mut toast: MessageWriter<Toast>,
    mut say: MessageWriter<Say>,
    mut progress: ResMut<Progress>,
) {
    for d in down.drain() {
        if !run.beaten(d.guardian) {
            continue;
        }
        info!("{} of region {} beaten, {} points, {} near misses, at best x{:.1}", if d.guardian { "guardian" } else { "boss" }, run.level + 1, run.score, run.dared.1, run.dared.0);
        run.settle();
        for (e, t, _) in shots.iter().filter(|(.., s)| s.foe) {
            boom.write(Boom::small(t.translation.truncate(), What::Flower));
            commands.entity(e).despawn();
        }
        if d.guardian {
            spawn_pickup(&mut commands, &mut run.random.reward, d.pos, Pickup::Capsule);
            spawn_pickup(&mut commands, &mut run.random.reward, d.pos + Vec2::X, Pickup::Repair);
        } else {
            if run.earnest() {
                let had = SEEDS.map(|s| progress.grown(s));
                if progress.finish(run.world, run.level) {
                    toast.write(Toast::small("OPEN IN REGIONS FROM NOW ON"));
                }
                // The same boss may also have let a ship grow.
                if let Some((new, _)) = SEEDS.into_iter().zip(had).find(|(s, had)| !had && progress.grown(*s)) {
                    run.sprouted = Some(new);
                    info!("a new ship has grown: {}", new.name());
                    toast.write(Toast::small(format!("A NEW SHIP HAS GROWN: {}", new.name().to_uppercase())));
                    say.write(Say("ship".into()));
                }
            }
        }
    }
}

fn outro(clock: Res<Clock>, mut run: ResMut<Run>) {
    run.tick_outro(clock.real);
}

fn route(run: Res<Run>, mut next: ResMut<NextState<Screen>>) {
    // A pause takes precedence for this frame. The encounter still owns the destination on resume.
    if !matches!(*next, NextState::Unchanged) {
        return;
    }
    next.set(match run.destination() {
        Some(Destination::Victory) => Screen::Victory,
        Some(Destination::GameOver) => Screen::GameOver,
        Some(Destination::Shop) => Screen::Shop,
        Some(Destination::Gift) => Screen::Gift,
        None => return,
    });
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{art::Art, controls::Controls, scene::Theme};

    pub(crate) fn flight(level: usize) -> App {
        encounter(level, false)
    }

    pub(crate) fn encounter(level: usize, guardian: bool) -> App {
        aboard(level, guardian, Seed::default())
    }

    pub(crate) fn mount(app: &mut App, item: Item) -> (Transform, Visibility) {
        let world = app.world_mut();
        let (_, at, seen) = world.query::<(&Mount, &Transform, &Visibility)>().iter(world).find(|(m, ..)| m.0 == item).unwrap();
        (*at, *seen)
    }

    pub(crate) fn aboard(level: usize, guardian: bool, seed: Seed) -> App {
        let mut app = App::new();
        app.add_plugins(bevy::state::app::StatesPlugin).init_state::<Screen>()
            .insert_resource(Run { seed, nature: seed.nature(), encounter: if guardian { Encounter::Guardian } else { Encounter::Boss }, until_row: 100.0, ..Run::new(level) })
            .insert_resource(Art::for_tests()).insert_resource(Theme(World::Living, level))
            .insert_resource(Shake(0.0)).insert_resource(Clock { real: 0.05, dt: 0.05, ..default() })
            .init_resource::<crate::Options>().init_resource::<Settings>().init_resource::<Controls>()
            .init_resource::<Time>().init_resource::<Progress>()
            .init_resource::<Assets<shield::Membrane>>().init_resource::<Assets<nerve::Corona>>()
            .add_plugins((crate::simulation::plugin, presentation::plugin));
        enter(&mut app, Screen::Playing);
        app
    }

    pub(crate) fn enter(app: &mut App, screen: Screen) {
        app.world_mut().resource_mut::<NextState<Screen>>().set(screen);
        app.update();
    }

    pub(crate) fn count<T: Component>(app: &mut App) -> usize {
        let world = app.world_mut();
        world.query::<&T>().iter(world).count()
    }

    #[test]
    fn flight_actions_reach_the_first_active_update() {
        let mut app = flight(0);
        app.world_mut().resource_mut::<Controls>().flight = Intent { dir: Vec2::X, fire: true, bomb: true, ..default() };
        let start = std::time::Instant::now();
        app.update();
        let elapsed = start.elapsed();
        let w = app.world_mut();
        let x = w.query_filtered::<&Transform, With<Player>>().single(w).unwrap().translation.x;
        println!("first update elapsed {elapsed:?}, x {x}, bombs {}", w.resource::<Run>().bombs);
        assert!(x > 0.0);
        assert_eq!(w.resource::<Run>().bombs, 1);
        assert!(count::<Shot>(&mut app) > 0);
    }

    #[test]
    fn one_shot_uses_spawn_order_even_when_entities_are_inserted_backwards() {
        let trial = |reverse| {
            let mut app = flight(0);
            let world = app.world_mut();
            let mut run = world.resource_mut::<Run>();
            let mut pair = [run.enemy(Kind::Spore, 1.0), run.enemy(Kind::Spore, 1.0)];
            if reverse {
                pair.reverse();
            }
            for enemy in pair {
                world.spawn((enemy, Transform::default()));
            }
            world.spawn((Shot { vel: Vec2::ZERO, damage: 0.5, radius: 0.1, foe: false, homing: false, splash: 0.0, life: 1.0 }, Transform::default()));
            app.update();
            let w = app.world_mut();
            let mut health: Vec<_> = w.query::<&Enemy>().iter(w).filter(|e| e.kind == Kind::Spore).map(|e| (e.order, e.hp)).collect();
            health.sort_by_key(|e| e.0);
            assert_eq!(health, [(1, 1.5), (2, 2.0)]);
            w.resource_mut::<Run>().gift_offer()
        };
        assert_eq!(trial(true), trial(false));
    }

    #[test]
    #[ignore = "local timing of projectile ordering"]
    fn profile_trajectory_order() {
        use std::{hint::black_box, time::Instant};
        let shot = Shot { vel: Vec2::Y, damage: 0.5, radius: 0.1, foe: false, homing: false, splash: 0.0, life: 1.0 };
        let mut rng = fastrand::Rng::with_seed(42);
        for size in [32, 128, 512] {
            let positions: Vec<_> = (0..size).map(|_| Transform::from_xyz(rng.f32(), rng.f32(), 0.0)).collect();
            let source: Vec<_> = positions.iter().map(|t| (t, &shot)).collect();
            let mut work = source.clone();
            let start = Instant::now();
            for _ in 0..10_000 {
                work.copy_from_slice(&source);
                work.sort_unstable_by(|a, b| trajectory(*a, *b));
                black_box(&work);
            }
            println!("{size} shots, {:?} per copy and sort", start.elapsed() / 10_000);
        }
    }

    #[test]
    fn a_late_hit_waits_through_pause_and_is_applied_once() {
        let mut app = flight(0);
        app.world_mut().resource_mut::<Pending<HitPlayer>>().write(HitPlayer(CRUSHED, Vec2::ZERO));
        enter(&mut app, Screen::Paused);
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(app.world().resource::<Run>().lives(), 3);
        enter(&mut app, Screen::Playing);
        assert_eq!(app.world().resource::<Run>().lives(), 2);
        for _ in 0..50 {
            app.update();
        }
        assert_eq!(app.world().resource::<Run>().lives(), 2);
        assert_eq!(count::<Player>(&mut app), 1);
    }

    #[test]
    fn resuming_waits_for_the_next_ship() {
        for lives in [1, 2] {
            let mut app = flight(0);
            assert_eq!(count::<Player>(&mut app), 1);
            app.world_mut().resource_mut::<Run>().lives = lives;
            app.world_mut().resource_mut::<Pending<HitPlayer>>().write(HitPlayer(CRUSHED, Vec2::ZERO));
            app.update();
            assert_eq!(count::<Player>(&mut app), 0);
            for _ in 0..3 {
                let left = app.world().resource::<Run>().ship;
                enter(&mut app, Screen::Paused);
                enter(&mut app, Screen::Settings);
                enter(&mut app, Screen::Paused);
                assert_eq!(app.world().resource::<Run>().ship, left);
                enter(&mut app, Screen::Playing);
                assert_eq!(count::<Player>(&mut app), 0);
                assert!(!app.world().resource::<Run>().can_equip());
            }
            for _ in 0..40 {
                if !matches!(app.world().resource::<Run>().ship, Ship::Waiting(_)) {
                    break;
                }
                assert_eq!(count::<Player>(&mut app), 0);
                app.update();
            }
            app.insert_resource(Controls { flight: Intent { dir: Vec2::X, fire: true, shield: true, ..default() }, ..default() });
            app.update();
            if lives == 1 {
                assert_eq!(count::<Player>(&mut app), 0);
                assert_eq!(*app.world().resource::<State<Screen>>().get(), Screen::GameOver);
            } else {
                let world = app.world_mut();
                let (p, t) = world.query::<(&Player, &Transform)>().single(world).unwrap();
                assert!(t.translation.x > 0.0 && p.invuln > 2.9);
                assert!(!world.resource::<Run>().shield.on, "the fresh shield can be switched off");
                assert!(count::<Shot>(&mut app) > 0);
            }
        }
    }

    #[test]
    fn boss_and_last_ship_fall_together() {
        for (level, end) in [(REGIONS - 1, Screen::Victory), (1, Screen::GameOver)] {
            let mut app = flight(level);
            app.world_mut().resource_mut::<Run>().lives = 1;
            app.world_mut().resource_mut::<Pending<HitPlayer>>().write(HitPlayer(CRUSHED, Vec2::ZERO));
            for _ in 0..2 {
                app.world_mut().resource_mut::<Pending<BossDown>>().write(BossDown { guardian: false, pos: Vec2::ZERO });
            }
            for _ in 0..130 {
                app.update();
            }
            assert!(app.world().resource::<Progress>().open(World::Living, level, false));
            let run = app.world().resource::<Run>();
            assert_eq!(run.score, 1000 * (level as u32 + 1));
            assert_eq!(run.lives, 0);
            assert!(run.completed(end == Screen::Victory).contains(&level));
            assert!(!run.can_equip());
            assert_eq!(count::<Player>(&mut app), 0);
            assert_eq!(*app.world().resource::<State<Screen>>().get(), end);
        }
    }

    #[test]
    fn a_shop_cannot_skip_a_region_or_replace_a_live_ship() {
        let mut run = Run::new(0);
        assert!(run.launch() && !run.launch());
        run.encounter = Encounter::Shop;
        assert!(!run.leave_shop() && run.flying());
        assert_eq!(run.level, 0);
        run.encounter = Encounter::Boss;
        run.lose_ship();
        run.lose_ship();
        assert!(run.beaten(false));
        assert!(!run.beaten(false));
        assert!(run.replace_ship(2.0));
        assert_eq!(run.lives, 2);
        assert!(!run.leave_shop());
        run.tick_outro(6.0);
        assert_eq!(run.destination(), Some(Destination::Gift));
        assert!(run.leave_shop());
        assert!(!run.leave_shop());
        assert_eq!(run.level, 1);
        assert!(run.launch() && !run.launch());
    }

    #[test]
    fn suspension_preserves_both_clocks_and_the_post_boss_slowdown() {
        let mut app = App::new();
        app.insert_resource(crate::Options { warp: 1.0, ..default() }).init_resource::<Settings>()
            .init_resource::<Time>().insert_resource(Clock { scale: 0.6, hush: 1.3, ..default() }).add_systems(Update, crate::tick);
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(40));
        for screen in [Screen::Paused, Screen::Settings, Screen::Shop, Screen::Paused, Screen::About] {
            app.insert_resource(State::new(screen)).insert_resource(crate::shop::Halted(screen == Screen::Shop));
            app.update();
            let c = app.world().resource::<Clock>();
            assert_eq!((c.dt, c.real, c.t, c.t_real, c.scale, c.hush), (0.0, 0.0, 0.0, 0.0, 0.6, 1.3));
        }
        app.insert_resource(State::new(Screen::Playing));
        app.update();
        let c = app.world().resource::<Clock>();
        assert!(c.hush < 1.3 && c.real > c.dt && c.dt > 0.0);
    }

    #[test]
    fn eligibility_only_changes_towards_fewer_privileges() {
        let mut settings = Settings::default();
        settings.speed = 175;
        let progress = Progress::default();
        let mut ordinary = Run::start(&crate::Options { touch: true, mute: true, ..default() }, &settings, &progress, None);
        assert!(ordinary.counts() && ordinary.earnest());
        assert_eq!(ordinary.speed_range(), (175, 175));
        ordinary.assisted();
        ordinary.assisted();
        assert!(!ordinary.counts() && !ordinary.earnest());
        assert_eq!(ordinary.no_score(), Some("FLOWN IN GOD MODE"));
        let later = Run::start(&default(), &settings, &progress, Some(1));
        assert!(later.earnest() && !later.counts());
        assert_eq!(later.no_score(), Some("BEGUN IN A LATER REGION"));
        let mut demo = Run::new(0);
        demo.demonstrate();
        demo.assisted();
        assert_eq!(demo.no_score(), Some("THE COMPUTER FLEW"));
        let artificial = Run::start(&crate::Options { over: Some(false), ..default() }, &settings, &progress, None);
        assert_eq!(artificial.no_score(), Some("TEST FLIGHT"));
    }

    #[test]
    fn daring_and_speed_multiply() {
        let mut run = Run { speeds: Speeds::new(150), ..Run::new(0) };
        run.nerve.worth = 3.0;
        run.earn(100);
        assert_eq!(run.score, 450);
    }

    #[test]
    fn what_is_not_lit_yet_hurts_nobody() {
        let mut world = bevy::ecs::world::World::new();
        world.insert_resource(Run::new(0));
        world.init_resource::<Clock>();
        world.init_resource::<Pending<HitPlayer>>();
        world.init_resource::<Messages<Boom>>();
        world.init_resource::<Messages<Sfx>>();
        world.spawn((Player::default(), Transform::default()));
        let shot = |foe| Shot { vel: Vec2::ZERO, damage: 12.0, radius: 0.22, foe, homing: false, splash: 0.0, life: 9.0 };
        let light = world.spawn((shot(true), Unlit, Transform::default())).id();
        let (hit, near) = (world.register_system(shots_vs_world), world.register_system(nerve::near_misses));
        let now = |world: &mut bevy::ecs::world::World| {
            world.run_system(near).unwrap();
            world.run_system(hit).unwrap();
            (world.resource_mut::<Pending<HitPlayer>>().drain().count(), world.resource::<Run>().dared.1)
        };
        assert_eq!(now(&mut world), (0, 0));
        // Brushing past it in the dark is not daring. Once it is lit, it is.
        let pass = |world: &mut bevy::ecs::world::World| {
            [4.0, 1.0, 4.0].map(|x| {
                world.get_mut::<Transform>(light).unwrap().translation.x = x;
                now(world)
            })[2]
        };
        assert_eq!(pass(&mut world), (0, 0));
        world.entity_mut(light).remove::<Unlit>();
        assert_eq!(pass(&mut world), (0, 1));
        world.get_mut::<Transform>(light).unwrap().translation.x = 0.0;
        assert_eq!(now(&mut world), (1, 1));
        assert!(world.get_entity(light).is_err(), "it is used up");
    }

    /// Every fight is counted anew, but the end of a flight tells about all of them.
    #[test]
    fn daring_adds_up_over_a_flight() {
        let mut run = Run { dared: (3.4, 30), ..Run::new(0) };
        run.settle();
        assert_eq!((run.dared, run.daring()), ((1.0, 0), (3.4, 30)));
        run.dared = (2.0, 7);
        run.settle();
        run.dared = (4.1, 5);
        assert_eq!(run.daring(), (4.1, 42));
    }

    #[test]
    fn only_a_flight_of_your_own_counts() {
        let opts = crate::Options::default();
        let (own, demo) = (Run::new(0), Run { eligibility: Eligibility::Demo, ..Run::new(0) });
        assert!(own.counts() && !own.watching(&opts));
        assert!(!demo.counts() && demo.watching(&opts));
        assert!(!Run { eligibility: Eligibility::GodMode, ..Run::new(0) }.counts());
    }

    #[test]
    fn test_flights_never_score_or_open_regions() {
        use crate::Options;
        let mut settings = Settings::default();
        let mut progress = Progress::default();
        for opts in [
            Options { over: Some(true), god: true, ..default() }, Options { over: Some(false), ..default() },
            Options { demo: true, ..default() }, Options { bold: true, ..default() }, Options { god: true, ..default() },
            Options { level: 1, ..default() }, Options { kit: 1, ..default() }, Options { nectar: 1, ..default() },
            Options { gifts: vec![Gift::Bark], ..default() }, Options { at: Some(Cue::Guardian), ..default() },
            Options { press: vec![(1.0, "accept".into())], ..default() }, Options { quit_after: Some(5.0), ..default() },
            Options { warp: 3.0, ..default() },
        ] {
            let run = Run::start(&opts, &settings, &progress, None);
            assert!(!run.counts() && !run.earnest());
        }
        let opts = Options { ship: Some(Seed::Burr), warp: 1.0, touch: true, ..default() };
        settings.ship = Seed::Burr;
        let forced = Run::start(&opts, &settings, &progress, Some(0));
        assert!(!forced.counts() && !forced.earnest());
        progress.finish(settings.world, Seed::Burr.needs() - 1);
        assert!(Run::start(&opts, &settings, &progress, None).counts());
        settings.god = true;
        assert!(!Run::start(&opts, &settings, &progress, None).earnest());
    }

    /// The first region can be chosen like any other, and is a flight like any other.
    #[test]
    fn a_later_start_has_better_grafts_and_no_place_in_the_scores() {
        let opts = crate::Options::default();
        for world in World::ALL {
            let mut settings = Settings::default();
            settings.world = world;
            let mut progress = Progress::default();
            let first = Run::start(&opts, &settings, &progress, Some(0));
            settings.ship = Seed::Burr;
            progress.finish(world, Seed::Burr.needs() - 1);
            assert!(first.counts() && first.chosen && first.loadout == Loadout::default());
            let kits: Vec<u32> = (0..world.regions()).map(|r| {
                let run = Run::start(&opts, &settings, &progress, Some(r));
                assert!(run.earnest());
                assert!(run.seed == Seed::Burr && run.nature == Seed::Burr.nature());
                assert!(run.level == r && run.world == world && run.counts() == (r == 0), "{world:?} {r}");
                assert_eq!(run.breath, run.breath_max(), "it begins with a full breath");
                let mut l = run.loadout;
                ITEMS.into_iter().filter_map(|i| l.slot(i).map(|s| *s as u32)).sum()
            }).collect();
            assert!(kits.is_sorted() && kits[1] > kits[0] && kits[world.regions() - 1] > kits[2], "{kits:?}");
        }
    }

    #[test]
    fn faster_flight_earns_more() {
        let earned = |pace| {
            let mut run = Run { speeds: Speeds::new(pace), ..Run::new(0) };
            run.earn(100);
            run.score
        };
        assert_eq!([75, 100, 150, 200].map(earned), [75, 100, 150, 200]);
    }
}
