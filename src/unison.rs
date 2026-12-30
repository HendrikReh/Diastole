//! Waves of the bionic world fly in unison: glowing threads tie them to the one that keeps the time, and all shoot on its
//! beat. Whoever shoots that one down silences the rest.

use std::collections::HashMap;

use bevy::{light::NotShadowCaster, prelude::*};

use crate::{
    simulation::{Pending, Phase},
    Clock, Screen,
    art::{Art, Glow},
    audio::Sfx,
    burst,
    design::{HALF_H, HALF_W},
    fx::{Boom, Toast, What},
    play::{Enemy, Flash, LevelThing, Run},
    world,
};

/// A member of a tied wave.
#[derive(Component)]
pub struct Tied {
    pub wave: u32,
    /// The others listen to this one.
    pub keeper: bool,
    /// Seconds since it lost its keeper. It tumbles, and does not shoot any more.
    pub adrift: Option<f32>,
}

/// The one that kept the time for this wave has been shot down, there.
pub struct Cut(pub u32, pub Vec2);

/// The thread between one member and its keeper.
#[derive(Component)]
struct Thread(Entity);

/// The light around a keeper.
#[derive(Component)]
struct Halo;

/// Points for a cut, before daring and speed.
const CUT: u32 = 200;
/// What is left of the others afterwards.
const SHOCK: f32 = 0.5;

pub fn plugin(app: &mut App) {
    app.add_systems(Update, cut.in_set(Phase::Encounters).before(crate::boss::BossStep).run_if(in_state(Screen::Playing)));
}

pub fn presentation(app: &mut App) {
    app.add_systems(PostUpdate, (tie, threads).chain().in_set(Phase::Feedback).run_if(in_state(Screen::Playing)));
}

/// How far this wave is on its way to the next shot, 0 to 1. Each wave counts for itself, or the whole field would shoot at once.
pub fn count(t: f32, wave: u32, region: usize) -> f32 {
    (t / world::beat(region) + wave as f32 * 0.37).fract()
}

/// Whether the beat falls into the last `dt` seconds.
pub fn strikes(t: f32, dt: f32, wave: u32, region: usize) -> bool {
    dt > 0.0 && count(t, wave, region) < count(t - dt, wave, region)
}

fn tie(mut commands: Commands, art: Res<Art>, new: Query<(Entity, &Tied), Added<Tied>>) {
    for (e, tied) in &new {
        if tied.keeper {
            commands.entity(e).with_child((Halo, NotShadowCaster, Mesh3d(art.ring.clone()), art.glow(Glow::Signal), Transform::from_scale(Vec3::ZERO)));
        } else {
            commands.spawn((LevelThing, NotShadowCaster, Thread(e), Mesh3d(art.ray.clone()), art.glow(Glow::Signal), Transform::from_scale(Vec3::ZERO)));
        }
    }
}

fn cut(
    mut commands: Commands,
    clock: Res<Clock>,
    mut run: ResMut<Run>,
    mut cuts: ResMut<Pending<Cut>>,
    mut q: Query<(Entity, &Transform, &mut Tied, &mut Enemy)>,
    mut boom: MessageWriter<Boom>,
    mut sfx: MessageWriter<Sfx>,
    mut toast: MessageWriter<Toast>,
) {
    for Cut(wave, at) in cuts.drain() {
        let mut lost = 0;
        for (e, t, _, mut en) in q.iter_mut().filter(|(.., tied, _)| tied.wave == wave) {
            lost += 1;
            en.hp *= SHOCK;
            commands.entity(e).insert_if_new(Flash(0.12));
            if t.translation.y.abs() < HALF_H + 1.0 {
                boom.write(Boom::spark(t.translation.truncate(), Glow::Signal));
            }
        }
        if lost > 0 {
            run.earn(CUT);
            boom.write(Boom::large(at, 1.5, What::Made(burst::beat(run.level))));
            sfx.write(Sfx("cut"));
            toast.write(Toast::small("OUT OF STEP"));
        }
    }
    let kept: Vec<u32> = q.iter().filter(|(.., tied, _)| tied.keeper).map(|(.., tied, _)| tied.wave).collect();
    for (.., mut tied, _) in &mut q {
        if !tied.keeper && !kept.contains(&tied.wave) {
            tied.adrift = Some(tied.adrift.unwrap_or(0.0) + clock.dt);
        }
    }
}

/// Draws the threads and the halos. Both swell towards the next shot, which is the warning.
fn threads(
    mut commands: Commands,
    clock: Res<Clock>,
    run: Res<Run>,
    members: Query<(&Transform, &Tied), Without<Thread>>,
    mut halos: Query<(Entity, &mut Transform, &ChildOf), (With<Halo>, Without<Thread>, Without<Tied>)>,
    mut q: Query<(Entity, &Thread, &mut Transform), Without<Tied>>,
) {
    let keepers: HashMap<u32, Vec3> = members.iter().filter(|(_, tied)| tied.keeper).map(|(t, tied)| (tied.wave, t.translation)).collect();
    let swell = |wave: u32| count(clock.t, wave, run.level).powi(5);
    for (e, thread, mut t) in &mut q {
        let ends = members.get(thread.0).ok().and_then(|(m, tied)| Some((m.translation, *keepers.get(&tied.wave)?, tied.wave)));
        let Some((from, to, wave)) = ends else {
            commands.entity(e).despawn();
            continue;
        };
        // Whoever has not come in yet waits far above.
        let seen = |p: Vec3| p.y.abs() < HALF_H + 3.0 && p.x.abs() < HALF_W + 4.0;
        let way = to - from;
        if !seen(from) || !seen(to) || way.length() < 0.1 {
            t.scale = Vec3::ZERO;
            continue;
        }
        let thick = 0.022 + 0.055 * swell(wave) + 0.006 * (clock.t * 40.0 + from.x).sin();
        t.translation = (from + to) / 2.0 - Vec3::Z * 0.3;
        t.rotation = Quat::from_rotation_arc(Vec3::Y, way.normalize());
        t.scale = vec3(thick, way.length(), thick);
    }
    for (e, mut t, of) in &mut halos {
        // Its keeper may be shot down, and only fall.
        let Ok((_, tied)) = members.get(of.parent()) else {
            commands.entity(e).despawn();
            continue;
        };
        let beat = swell(tied.wave);
        t.scale = Vec3::new(1.0, 1.0, 1.0) * (1.75 - 0.45 * beat);
        t.rotation = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_y(clock.t * 2.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wave_shoots_once_per_beat() {
        for region in 0..world::World::Bionic.regions() {
            let (dt, secs) = (1.0 / 60.0, 60.0);
            let n = (1..(secs / dt) as u32).filter(|i| strikes(*i as f32 * dt, dt, 3, region)).count() as f32;
            assert!((n - secs / world::beat(region)).abs() <= 1.0, "region {region}: {n} shots in a minute");
        }
        assert!(!strikes(1.0, 0.0, 1, 0), "nothing happens while the world stands still");
    }

    #[test]
    fn two_waves_do_not_shoot_together() {
        for wave in 1..40 {
            let gap = (count(0.0, wave, 0) - count(0.0, wave + 1, 0)).abs();
            assert!(gap.min(1.0 - gap) > 0.15, "waves {wave} and {}", wave + 1);
        }
    }
}
