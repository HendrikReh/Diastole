//! Guardians and bosses. Each is a set of independent damageable parts and
//! decorative props, posed every frame from the boss's age, so there is no
//! hidden hierarchy to keep in sync with collision.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use crate::{
    Clock, Screen,
    art::{Art, Glow},
    audio::Sfx,
    design::*,
    fx::{Boom, Toast},
    play::{Enemy, Killed, LevelThing, PlaySet, Player, Run, foe_shot, ring},
    scene::Shake,
    voice::Say,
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
    level: usize,
    age: f32,
    cd: f32,
    beat: i32,
    /// Time since every outer part was destroyed.
    bare: Option<f32>,
    /// How far along it is on its way from side to side, in radians.
    course: f32,
    pos: Vec2,
}

/// A damageable piece; the boss dies with its core.
#[derive(Component)]
pub struct Piece {
    index: usize,
    pub core: bool,
}

#[derive(Component)]
struct Prop(usize);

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
        .add_systems(Update, (spawn, direct, fall, wrecks).chain().after(PlaySet).run_if(in_state(Screen::Playing)));
}

fn spawn(mut commands: Commands, art: Res<Art>, mut msgs: MessageReader<SpawnBoss>, mut sfx: MessageWriter<Sfx>, mut toast: MessageWriter<Toast>, mut say: MessageWriter<Say>) {
    for m in msgs.read() {
        say.write(if m.guardian { Say::guardian(m.level) } else { Say::boss(m.level) });
        let (form, name) = match (m.guardian, m.level) {
            (true, l) => (
                Form::Matron,
                ["CANOPY MATRON", "BOG MATRON", "REEF MATRON", "DUNE MATRON", "RIDGE MATRON", "EMBER MATRON"][l.min(5)],
            ),
            (_, 0) => (Form::Wheel, "THE SUNMAW"),
            (_, 1) => (Form::Lidded, "THE PALE CAP"),
            (_, 2) => (Form::Wheel, "THE DROWNED LOTUS"),
            (_, 3) => (Form::Striker, "OLD BONES"),
            (_, 4) => (Form::Lidded, "THE FROST BLOOM"),
            _ => (Form::Striker, "THE OVERGROWN HEART"),
        };
        let (core, outer, count): (Kind, Kind, usize) = match form {
            Form::Matron => (Kind::Matron, Kind::Bud, buds(m.level)),
            Form::Wheel => (Kind::MawCore, Kind::Sac, 6),
            Form::Lidded => (Kind::CapCore, Kind::Puff, 4),
            Form::Striker => (Kind::HeartCore, Kind::Club, 2),
        };
        let props: &[&str] = match form {
            Form::Matron => &[],
            Form::Wheel => if m.level == 0 { &["sunmaw", "stinger"] } else { &["lotus", "stinger"] },
            Form::Lidded => if m.level == 1 { &["palecap", "lid", "lid"] } else { &["frostbloom", "lid", "lid"] },
            Form::Striker => if m.level == 3 { &["oldbones", "boneclaw", "boneclaw"] } else { &["heart", "club", "club"] },
        };
        let away = Transform::from_xyz(0.0, 40.0, 0.0);
        // Boss kinds differ in health, so each region evens out its own.
        let grit = m.grit * if m.guardian { 1.0 } else { BOSS_HP[m.level.min(5)] };
        let mut hp0 = 0.0;
        let mut piece = |kind: Kind, index: usize, is_core: bool, commands: &mut Commands| {
            let e = Enemy::new(kind, grit);
            hp0 += e.max;
            commands.spawn((LevelThing, e, Piece { index, core: is_core }, art.model(kind.stats().model), away));
        };
        piece(core, 0, true, &mut commands);
        for i in 0..count {
            piece(outer, i, false, &mut commands);
        }
        for (i, p) in props.iter().enumerate() {
            commands.spawn((LevelThing, Prop(i), art.model(p), away));
        }
        commands.spawn((LevelThing, Boss { form, name, hp0, level: m.level, age: 0.0, cd: 2.5, beat: 0, bare: None, course: 0.0, pos: vec2(0.0, 20.0) }));
        sfx.write(Sfx("warning"));
        toast.write(Toast::big(name));
    }
}

/// Evens out boss health from region to region on top of the general growth.
const BOSS_HP: [f32; 6] = [1.0, 0.72, 1.25, 0.85, 1.05, 0.95];

fn buds(level: usize) -> usize {
    3 + level / 2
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
) {
    let Ok(mut b) = bosses.single_mut() else { return };
    let dt = clock.dt;
    b.age += dt;
    b.cd -= dt;
    let outer = pieces.iter().filter(|(p, ..)| !p.core).count();
    if outer == 0 {
        if b.bare.is_none() {
            b.cd = 1.2;
            shake.0 = 1.0;
            sfx.write(Sfx("heart"));
        }
        b.bare = Some(b.bare.unwrap_or(0.0) + dt);
    }
    // Everything large uses the whole width, and hurries once its guard is down.
    let (reach, rate) = match b.form {
        Form::Matron => (15.0, 0.38),
        Form::Wheel => (14.0, if b.bare.is_some() { 0.6 } else { 0.34 }),
        Form::Lidded => (13.0, if b.bare.is_some() { 0.42 } else { 0.32 }),
        Form::Striker => (11.0, if b.bare.is_some() { 0.55 } else { 0.3 }),
    };
    if b.age > 2.6 {
        b.course += rate * dt;
    }
    let across = reach * b.course.sin();
    let (age, level) = (b.age, b.level as f32);
    let target = player.single().map_or(vec2(0.0, -8.0), |t| t.translation.truncate());
    let arrive = smooth(age / 2.6);
    let live = age > 2.6;
    let ready = live && b.cd <= 0.0;
    let v = 6.0 + 0.4 * level;
    let mut shoot = |at: Vec2, vel: Vec2, glow: Glow| foe_shot(&mut commands, &art, at, vel, glow);
    let aim = |from: Vec2| (target - from).normalize_or(Vec2::NEG_Y);

    match b.form {
        // Buds circle the matron on tethers that lengthen and shorten.
        Form::Matron => {
            let c = vec2(across, 18.0 - 11.5 * arrive + 1.2 * (age * 0.9).sin());
            b.pos = c;
            let reach = 3.2 + 1.5 * (age * 0.8).sin();
            let n = buds(b.level);
            for (p, mut e, mut t) in &mut pieces {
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
                    shoot(at, Vec2::from_angle(a) * v * 0.8, Glow::Violet);
                    shoot(at, Vec2::from_angle(a + 0.35) * v * 0.8, Glow::Violet);
                }
            }
            if ready {
                for i in -1..=1 {
                    shoot(c, Vec2::from_angle(i as f32 * 0.26).rotate(aim(c)) * v, Glow::Ruby);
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
            let c = vec2(across, 22.0 - 15.4 * arrive + dive);
            b.pos = c;
            let turn = (beat as f32 + snap) * TAU / 30.0 * 2.0;
            let rock = 0.13 * if beat % 2 == 0 { 2.0 * snap - 1.0 } else { 1.0 - 2.0 * snap };
            for (p, mut e, mut t) in &mut pieces {
                if p.core {
                    e.armored = b.bare.is_none();
                    t.translation = c.extend(0.6);
                    continue;
                }
                let a = turn + p.index as f32 / 6.0 * TAU;
                t.translation = (c + Vec2::from_angle(a) * 2.45).extend(0.7);
                e.armored = !live;
            }
            for (p, mut t) in &mut props {
                if p.0 == 0 {
                    t.translation = c.extend(0.0);
                    t.rotation = Quat::from_rotation_z(turn);
                } else {
                    t.translation = (c + vec2(0.0, 5.4)).extend(0.4);
                    t.rotation = Quat::from_rotation_z(rock);
                }
            }
            if live && beat != b.beat {
                b.beat = beat;
                sfx.write(Sfx("thud"));
                let side = if beat % 2 == 0 { -1.0 } else { 1.0 };
                let pallet = c + vec2(side * 4.1, 2.6);
                for i in 0..3 + b.level / 2 {
                    shoot(pallet, Vec2::from_angle((i as f32 - 1.0) * 0.22).rotate(aim(pallet)) * v, Glow::Ruby);
                }
                if beat % 4 == 0 {
                    // Seeds thrown off the rim, with gaps to thread.
                    for i in (0..15).filter(|i| i % 5 != 0) {
                        let a = turn + i as f32 / 15.0 * TAU;
                        shoot(c + Vec2::from_angle(a) * 4.4, Vec2::from_angle(a) * 4.6, Glow::Violet);
                    }
                }
            }
        }

        // The core can only be hurt while its lids are open.
        Form::Lidded => {
            let c = vec2(across, 22.0 - 15.5 * arrive);
            b.pos = c;
            let cycle = if b.bare.is_some() { 5.0 } else { 6.5 };
            let ph = (age / cycle).fract();
            let open = smooth(ph / 0.08) - smooth((ph - 0.55) / 0.08);
            for (p, mut e, mut t) in &mut pieces {
                if p.core {
                    e.armored = open < 0.5 || !live;
                    t.translation = c.extend(0.35);
                    t.rotation = Quat::from_rotation_z(age * 0.12);
                    continue;
                }
                let a = -age * 0.75 + p.index as f32 / 4.0 * TAU;
                let r = 5.6 + 0.9 * (age * 1.3).sin();
                let at = c + Vec2::from_angle(a) * vec2(r, r * 0.86);
                t.translation = at.extend(0.4);
                e.armored = !live;
                if ready && (b.beat as usize) % 4 == p.index {
                    for i in -1..=1 {
                        shoot(at, Vec2::from_angle(i as f32 * 0.2).rotate(aim(at)) * v, Glow::Ruby);
                    }
                }
            }
            for (p, mut t) in &mut props {
                if p.0 == 0 {
                    t.translation = c.extend(-0.4);
                    t.rotation = Quat::from_rotation_z(-age * 0.05);
                } else {
                    let side = if p.0 == 1 { -1.0 } else { 1.0 };
                    t.translation = (c + vec2(side * (2.4 * open - 1.45), 0.0)).extend(1.75 - 1.7 * open);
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
                        shoot(c + Vec2::from_angle(a) * 2.3, Vec2::from_angle(a) * 4.8, Glow::Violet);
                    }
                    b.cd = 0.24;
                } else {
                    for i in -2..=2 {
                        shoot(c, Vec2::from_angle(i as f32 * 0.24).rotate(aim(c)) * v, Glow::Ruby);
                    }
                    b.cd = 0.95;
                }
            }
        }

        // Two great limbs strike in turn; each blow rings out as a wave of shots.
        Form::Striker => {
            let rage = b.bare.is_some();
            let c = vec2(across, 23.0 - 16.2 * arrive);
            b.pos = c;
            let len = 2.3;
            let phase = age / len;
            let beat = phase.floor() as i32;
            let f = phase.fract();
            // Slow wind-up, violent release, small rebound.
            let swing = if f < 0.72 { smooth(f / 0.72) } else { 1.0 - smooth((f - 0.72) / 0.10) };
            let angle = |i: usize| {
                let side = if i == 0 { 1.0 } else { -1.0 };
                let active = (beat % 2 == 0) == (i == 0);
                side * (0.78 - if active { 1.35 * swing } else { 0.12 * (age * 2.0).sin() })
            };
            let pivot = |i: usize| c + vec2(if i == 0 { -6.9 } else { 6.9 }, 2.6);
            let head = |i: usize| pivot(i) + Vec2::from_angle(angle(i)).rotate(vec2(0.0, -3.7));
            let mut alive = [false; 2];
            for (p, mut e, mut t) in &mut pieces {
                if p.core {
                    e.armored = !rage;
                    t.translation = c.extend(1.1);
                } else {
                    alive[p.index] = true;
                    e.armored = !live;
                    t.translation = head(p.index).extend(0.9);
                }
            }
            for (p, mut t) in &mut props {
                if p.0 == 0 {
                    t.translation = c.extend(0.0);
                    t.rotation = Quat::from_rotation_x(0.05 * (age * 9.0).sin() * (1.0 - f));
                } else {
                    let i = p.0 - 1;
                    // A broken limb drops out of the frame.
                    let gone = if alive[i] { 0.0 } else { 30.0 };
                    t.translation = pivot(i).extend(0.2 - gone);
                    t.rotation = Quat::from_rotation_z(angle(i));
                }
            }
            if live && f > 0.81 && beat != b.beat {
                b.beat = beat;
                let i = if beat % 2 == 0 { 0 } else { 1 };
                if alive[i] || rage {
                    shake.0 = (shake.0 + 0.5).min(1.0);
                    sfx.write(Sfx("heart"));
                    let from = if rage { c } else { c + vec2(if i == 0 { -3.2 } else { 3.2 }, 0.0) };
                    boom.write(Boom::spark(from, Glow::Amber));
                    ring(&mut commands, &art, from, if rage { 26 } else { 20 }, 5.4, beat as f32 * 0.7, Glow::Violet);
                    b.cd = 0.5;
                    return;
                }
            }
            if ready {
                b.cd = if rage { 0.5 } else { 1.1 };
                let from = c - Vec2::Y * 1.0;
                let spread: &[f32] = if rage { &[-0.5, -0.25, 0.0, 0.25, 0.5] } else { &[-0.15, 0.15] };
                for a in spread {
                    shoot(from, Vec2::from_angle(*a).rotate(aim(from)) * v, Glow::Ruby);
                }
            }
        }
    }
}

fn fall(
    mut commands: Commands,
    mut killed: MessageReader<Killed>,
    bosses: Query<(Entity, &Boss)>,
    rest: Query<Entity, Or<(With<Piece>, With<Prop>)>>,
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
        rest.iter().filter(|r| *r != k.entity).for_each(|r| commands.entity(r).try_despawn());
        commands.spawn((LevelThing, Wreck { age: 0.0, next: 0.0, at: k.pos }));
        down.write(BossDown { guardian: b.form == Form::Matron, pos: k.pos });
        run.earn(1000 * (1 + b.level as u32));
        shake.0 = 1.0;
        sfx.write(Sfx("boom_boss"));
        toast.write(Toast::big(if b.form == Form::Matron { "THE PATH OPENS" } else { "REGION HEALED" }));
    }
}

fn wrecks(mut commands: Commands, clock: Res<Clock>, mut q: Query<(Entity, &mut Wreck)>, mut boom: MessageWriter<Boom>, mut shake: ResMut<Shake>) {
    for (e, mut w) in &mut q {
        w.age += clock.dt;
        if w.age > 1.9 {
            boom.write(Boom::new(w.at, 3.4));
            shake.0 = 1.0;
            commands.entity(e).despawn();
        } else if w.age > w.next {
            w.next += 0.11;
            let off = Vec2::from_angle(fastrand::f32() * TAU) * fastrand::f32().sqrt() * 4.2;
            boom.write(Boom::new(w.at + off, 0.9 + fastrand::f32()));
            shake.0 = shake.0.max(0.55);
        }
    }
}
