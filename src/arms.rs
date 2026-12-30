//! Grafted equipment that is more than a stream of shots: the laser, bombs,
//! and drones.

use bevy::{light::NotShadowCaster, prelude::*};

use crate::{
    Clock,
    art::{Art, Glow},
    audio::Sfx,
    burst::{self, Weapon},
    controls::Controls,
    design::*,
    fx::{Boom, What},
    play::{Enemy, Flash, LevelThing, Player, Run, Scab, Shot, Solid, player_shot},
    scene::Shake,
};

// --- laser -------------------------------------------------------------------

#[derive(Component)]
pub(crate) struct Ray {
    /// Burning while positive.
    on: f32,
    rest: f32,
    spark: f32,
}

/// A beam from the ship's nose to the first wall. It burns everything on the way.
pub(crate) fn laser(
    mut commands: Commands,
    clock: Res<Clock>,
    input: Res<Controls>,
    run: Res<Run>,
    art: Res<Art>,
    player: Query<&Transform, (With<Player>, Without<Ray>)>,
    mut ray: Query<(&mut Transform, &mut Visibility, &mut Ray)>,
    mut enemies: Query<(Entity, &Transform, &mut Enemy), Without<Ray>>,
    mut solids: Query<(Entity, &Transform, &Solid, Option<&mut Scab>), Without<Ray>>,
    mut boom: MessageWriter<Boom>,
    mut sfx: MessageWriter<Sfx>,
) {
    let level = run.loadout.lance;
    let Ok((mut t, mut seen, mut r)) = ray.single_mut() else {
        if level > 0 {
            commands.spawn((
                LevelThing,
                NotShadowCaster,
                Ray { on: 0.0, rest: 0.0, spark: 0.0 },
                Mesh3d(art.ray.clone()),
                art.glow(Glow::Moon),
                Transform::default(),
                Visibility::Hidden,
            ));
        }
        return;
    };
    let dt = clock.real;
    r.rest -= dt * run.nature.rate;
    r.on -= dt;
    let ship = player.single().ok().map(|t| t.translation.truncate());
    if ship.is_some() && level > 0 && input.fire && r.rest <= 0.0 {
        r.on = LASER_BURN;
        r.rest = laser_cycle(level);
        sfx.write(Sfx("lance"));
    }
    let (Some(ship), true) = (ship, level > 0 && r.on > 0.0) else {
        seen.set_if_neq(Visibility::Hidden);
        return;
    };
    let nose = ship + Vec2::Y * 1.3;
    let width = 0.10 + 0.05 * level as f32;
    // The nearest thing solid enough to stop light.
    let wall = solids
        .iter()
        .filter(|(_, st, s, _)| s.active && (st.translation.x - nose.x).abs() < s.half.x && st.translation.y + s.half.y > nose.y)
        .map(|(e, st, s, _)| (e, st.translation.y - s.half.y, st.translation.truncate()))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let end = wall.map_or(HALF_H + 1.0, |w| w.1).clamp(nose.y, HALF_H + 1.0);
    let hurt = laser_dps(level) * run.nature.bite * dt;
    r.spark -= dt;
    let glint = r.spark <= 0.0;
    if glint {
        r.spark = 0.05;
    }
    for (e, et, mut en) in &mut enemies {
        let p = et.translation;
        // The beam stops at the edge of a block, but burns what grows on it.
        let feels_it = en.kind.rooted() && wall.is_some_and(|w| w.1 < HALF_H && w.2.distance_squared(p.truncate()) < 1.0);
        if en.hp <= 0.0 || (!feels_it && (p.y < nose.y || p.y - en.radius > end || (p.x - nose.x).abs() > en.radius + width)) {
            continue;
        }
        if !en.armored {
            en.hp -= hurt;
            commands.entity(e).insert_if_new(Flash(0.04));
        }
        if glint {
            let at = vec2(nose.x, p.y - en.radius * 0.6);
            boom.write(if en.armored { Boom::small(at, What::Glance(Vec2::Y)) } else { Boom::hit(at, Weapon::Lance, Vec2::Y, 0.5 * level as f32, Some(burst::of(en.kind, run.world(), run.level))) }.over(p.z));
        }
    }
    if let Some((e, y, _)) = wall
        && y <= HALF_H
    {
        let mut on = None;
        if let Ok((_, _, _, Some(mut scab))) = solids.get_mut(e) {
            on = Some(burst::plug(run.world()));
            scab.0 -= hurt;
            commands.entity(e).insert_if_new(Flash(0.04));
        }
        if glint {
            boom.write(Boom::hit(vec2(nose.x, y), Weapon::Lance, Vec2::Y, 0.5 * level as f32, on));
        }
    }
    // Swells on, thins out.
    let k = (r.on / LASER_BURN).clamp(0.0, 1.0);
    let w = width * ((1.0 - k) * 12.0).min(1.0) * (k * 5.0).min(1.0) * (1.0 + 0.18 * (clock.t_real * 70.0).sin());
    t.translation = vec3(nose.x, (nose.y + end) / 2.0, 0.05);
    t.scale = vec3(w, (end - nose.y).max(0.01), w);
    seen.set_if_neq(Visibility::Inherited);
}

// --- bombs -------------------------------------------------------------------

/// A pod on its way up, not burst yet.
#[derive(Component)]
pub(crate) struct Bomb(f32);

/// An expanding blast; remembers whom it has already hurt.
#[derive(Component)]
pub(crate) struct Blast {
    age: f32,
    hurt: Vec<Entity>,
}

pub(crate) fn throw_bomb(
    mut commands: Commands,
    clock: Res<Clock>,
    input: Res<Controls>,
    mut run: ResMut<Run>,
    art: Res<Art>,
    mut player: Query<(&Transform, &mut Player)>,
    mut flying: Query<(Entity, &mut Transform, &mut Bomb), Without<Player>>,
    mut boom: MessageWriter<Boom>,
    mut sfx: MessageWriter<Sfx>,
    mut shake: ResMut<Shake>,
) {
    if let Ok((t, mut p)) = player.single_mut()
        && input.bomb
    {
        if run.bombs == 0 {
            sfx.write(Sfx("deny"));
        } else if flying.is_empty() {
            run.bombs -= 1;
            // A breath of safety while it flies.
            p.invuln = p.invuln.max(0.9);
            commands.spawn((LevelThing, Bomb(0.34), art.model("pod"), Transform::from_translation(t.translation + Vec3::new(0.0, 1.2, 0.2))));
            sfx.write(Sfx("hornet"));
        }
    }
    for (e, mut t, mut b) in &mut flying {
        b.0 -= clock.real;
        t.translation.y = (t.translation.y + 17.0 * clock.real).min(HALF_H - 2.0);
        t.rotate_z(9.0 * clock.real);
        t.scale = Vec3::splat(1.0 + 0.5 * (0.34 - b.0));
        if b.0 <= 0.0 {
            let at = t.translation.truncate();
            commands.entity(e).despawn();
            commands.spawn((LevelThing, Blast { age: 0.0, hurt: vec![] }, Transform::from_translation(at.extend(0.0))));
            boom.write(Boom::large(at, 4.2, What::Bomb));
            sfx.write(Sfx("boom_boss"));
            shake.0 = 1.0;
        }
    }
}

pub(crate) fn blasts(
    mut commands: Commands,
    clock: Res<Clock>,
    mut blasts: Query<(Entity, &Transform, &mut Blast)>,
    shots: Query<(Entity, &Transform, &Shot)>,
    mut enemies: Query<(Entity, &Transform, &mut Enemy)>,
    mut scabs: Query<(&Transform, &mut Scab)>,
    run: Res<Run>,
    mut boom: MessageWriter<Boom>,
) {
    for (e, t, mut b) in &mut blasts {
        b.age += clock.real;
        let (at, r) = (t.translation.truncate(), BOMB_REACH * (b.age / 0.45).min(1.0));
        for (se, st, _) in shots.iter().filter(|(.., s)| s.foe) {
            let p = st.translation.truncate();
            if p.distance(at) < r {
                commands.entity(se).try_despawn();
                boom.write(Boom::spark(p, Glow::Amber));
            }
        }
        for (ee, et, mut en) in &mut enemies {
            if !en.armored && et.translation.truncate().distance(at) < r + en.radius && !b.hurt.contains(&ee) {
                b.hurt.push(ee);
                en.hp -= BOMB_DAMAGE;
                let p = et.translation;
                boom.write(Boom::hit(p.truncate(), Weapon::Bomb, p.truncate() - at, BOMB_DAMAGE, Some(burst::of(en.kind, run.world(), run.level))).over(p.z));
                commands.entity(ee).insert_if_new(Flash(0.12));
            }
        }
        for (st, mut s) in &mut scabs {
            if st.translation.truncate().distance(at) < r {
                s.0 = 0.0;
            }
        }
        if b.age > 0.6 {
            commands.entity(e).despawn();
        }
    }
}

// --- drones ------------------------------------------------------------------

#[derive(Component)]
pub(crate) struct Drone {
    index: u8,
    gun: f32,
}

/// Burrs circle the ship, stop shots, scratch what they touch and shoot along.
pub(crate) fn drones(
    mut commands: Commands,
    clock: Res<Clock>,
    input: Res<Controls>,
    run: Res<Run>,
    art: Res<Art>,
    player: Query<&Transform, (With<Player>, Without<Drone>)>,
    mut drones: Query<(Entity, &mut Transform, &mut Drone)>,
    shots: Query<(Entity, &Transform, &Shot), (Without<Drone>, Without<Player>)>,
    mut enemies: Query<(&Transform, &mut Enemy), (Without<Drone>, Without<Player>)>,
    mut boom: MessageWriter<Boom>,
) {
    let Ok(p) = player.single() else { return };
    let have = drones.iter().count() as u8;
    let want = run.loadout.drones();
    if have != want {
        drones.iter().for_each(|(e, ..)| commands.entity(e).despawn());
        for i in 0..want {
            commands.spawn((LevelThing, Drone { index: i, gun: 0.1 * i as f32 }, art.model("burr"), Transform::from_translation(p.translation)));
        }
        return;
    }
    for (_, mut t, mut d) in &mut drones {
        let a = clock.t_real * 2.6 + d.index as f32 / have as f32 * std::f32::consts::TAU;
        let at = p.translation.truncate() + Vec2::from_angle(a) * 2.35;
        t.translation = at.extend(0.1);
        d.gun -= clock.real * run.nature.rate;
        if input.fire && d.gun <= 0.0 {
            d.gun = 0.42;
            player_shot(&mut commands, &art, at + Vec2::Y * 0.5, 0.0, 27.0, 0.8, Weapon::Burr);
        }
        for (e, st, s) in &shots {
            if s.foe && st.translation.truncate().distance(at) < 0.5 + s.radius {
                commands.entity(e).try_despawn();
                boom.write(Boom::spark(st.translation.truncate(), Glow::Teal));
            }
        }
        for (et, mut en) in &mut enemies {
            if !en.armored && et.translation.truncate().distance(at) < 0.45 + en.radius {
                en.hp -= 9.0 * run.nature.bite * clock.real;
                // It scratches all the time, which shows a few times in a second.
                if fastrand::f32() < 9.0 * clock.real {
                    let way = et.translation.truncate() - at;
                    boom.write(Boom::hit(at + way.normalize_or_zero() * 0.45, Weapon::Burr, way, 0.8, Some(burst::of(en.kind, run.world(), run.level))).over(et.translation.z));
                }
            }
        }
    }
}
