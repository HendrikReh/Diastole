//! Explosions, sparks, shockwaves, exhaust and on-screen callouts.

use bevy::{light::NotShadowCaster, prelude::*};

use crate::{
    Clock, Screen,
    art::{Art, Glow, RING_STEPS},
    audio::Sfx,
    play::{LevelThing, Player},
};

#[derive(Message, Clone, Copy)]
pub struct Boom {
    pub at: Vec2,
    /// Zero for a mere spark.
    pub size: f32,
    pub glow: Glow,
}

impl Boom {
    pub fn new(at: Vec2, size: f32) -> Self {
        Boom { at, size, glow: Glow::Amber }
    }
    pub fn spark(at: Vec2, glow: Glow) -> Self {
        Boom { at, size: 0.0, glow }
    }
}

#[derive(Message, Clone)]
pub struct Toast {
    pub text: String,
    pub big: bool,
}

impl Toast {
    pub fn big(text: impl Into<String>) -> Self {
        Toast { text: text.into(), big: true }
    }
    pub fn small(text: impl Into<String>) -> Self {
        Toast { text: text.into(), big: false }
    }
}

#[derive(Component)]
struct Bit {
    vel: Vec3,
    spin: Vec3,
    age: f32,
    life: f32,
    size: f32,
    drag: f32,
}

#[derive(Component)]
struct Wave {
    age: f32,
    life: f32,
    size: f32,
}

#[derive(Component)]
struct Glare {
    age: f32,
    life: f32,
    peak: f32,
}

/// Keeps frame times flat however many things explode at once.
const MAX_BITS: usize = 700;

pub fn plugin(app: &mut App) {
    app.add_message::<Boom>().add_message::<Toast>().add_systems(
        Update,
        (exhaust.run_if(in_state(Screen::Playing)), explode, bits, waves, glares).chain().run_if(not(in_state(Screen::Loading).or_else(in_state(Screen::Paused)).or_else(in_state(Screen::Settings)).or_else(in_state(Screen::About)))),
    );
}

fn dir3() -> Vec3 {
    let a = fastrand::f32() * std::f32::consts::TAU;
    let z = fastrand::f32() * 1.4 - 0.4;
    Vec3::new(a.cos(), a.sin(), z)
}

fn explode(mut commands: Commands, art: Res<Art>, mut booms: MessageReader<Boom>, bits: Query<(), With<Bit>>, mut sfx: MessageWriter<Sfx>) {
    let mut room = MAX_BITS.saturating_sub(bits.iter().count());
    for b in booms.read() {
        let at = b.at.extend(0.2);
        let mut bit = |mesh: &Handle<Mesh>, mat: MeshMaterial3d<StandardMaterial>, speed: f32, life: f32, size: f32, drag: f32| {
            if room == 0 {
                return;
            }
            room -= 1;
            commands.spawn((
                LevelThing,
                NotShadowCaster,
                Mesh3d(mesh.clone()),
                mat,
                Bit { vel: dir3() * speed * (0.35 + 0.65 * fastrand::f32()), spin: dir3() * 9.0, age: 0.0, life: life * (0.6 + 0.4 * fastrand::f32()), size, drag },
                Transform::from_translation(at).with_scale(Vec3::splat(size)),
            ));
        };
        if b.size <= 0.0 {
            for _ in 0..4 {
                bit(&art.shard, art.glow(b.glow), 9.0, 0.22, 0.55, 4.0);
            }
            continue;
        }
        let n = (b.size * 9.0) as usize;
        for i in 0..n {
            bit(&art.shard, art.glow(if i % 4 == 0 { Glow::Moon } else { Glow::Amber }), 13.0 * b.size.sqrt(), 0.55, 1.0, 3.2);
            bit(&art.shard, MeshMaterial3d(art.husk.clone()), 8.0 * b.size.sqrt(), 1.1, 1.7, 1.2);
        }
        for _ in 0..n / 2 {
            bit(&art.orb, art.glow(Glow::Amber), 3.4 * b.size, 0.34, 1.9 * b.size.sqrt(), 5.0);
        }
        commands.spawn((
            LevelThing,
            NotShadowCaster,
            Mesh3d(art.ring.clone()),
            MeshMaterial3d(art.rings[0].clone()),
            Wave { age: 0.0, life: 0.34 + 0.12 * b.size, size: 2.3 * b.size + 0.6 },
            Transform::from_translation(at).with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::splat(0.1)),
        ));
        commands.spawn((
            LevelThing,
            PointLight { color: Color::srgb(1.0, 0.62, 0.28), intensity: 0.0, range: 9.0 + 6.0 * b.size, ..default() },
            Glare { age: 0.0, life: 0.32 + 0.16 * b.size, peak: 1_100_000.0 * b.size },
            Transform::from_translation(b.at.extend(2.6)),
        ));
        sfx.write(Sfx(if b.size > 2.4 { "boom_big" } else { "boom_small" }));
    }
}

fn bits(mut commands: Commands, clock: Res<Clock>, mut q: Query<(Entity, &mut Transform, &mut Bit)>) {
    for (e, mut t, mut b) in &mut q {
        b.age += clock.dt;
        if b.age >= b.life {
            commands.entity(e).despawn();
            continue;
        }
        let damp = (-b.drag * clock.dt).exp();
        b.vel *= damp;
        t.translation += b.vel * clock.dt;
        t.rotate_local(Quat::from_scaled_axis(b.spin * clock.dt));
        t.scale = Vec3::splat(b.size * (1.0 - (b.age / b.life).powi(2)));
    }
}

fn waves(mut commands: Commands, clock: Res<Clock>, art: Res<Art>, mut q: Query<(Entity, &mut Transform, &mut Wave, &mut MeshMaterial3d<StandardMaterial>)>) {
    for (e, mut t, mut w, mut m) in &mut q {
        w.age += clock.dt;
        let k = w.age / w.life;
        if k >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        let r = w.size * (1.0 - (1.0 - k).powi(3));
        t.scale = Vec3::new(r, 1.2, r);
        m.0 = art.rings[(k * RING_STEPS as f32) as usize % RING_STEPS].clone();
    }
}

fn glares(mut commands: Commands, clock: Res<Clock>, mut q: Query<(Entity, &mut PointLight, &mut Glare)>) {
    for (e, mut l, mut g) in &mut q {
        g.age += clock.dt;
        let k = g.age / g.life;
        if k >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        l.intensity = g.peak * (1.0 - k).powi(2);
    }
}

fn exhaust(mut commands: Commands, clock: Res<Clock>, art: Res<Art>, player: Query<(&Transform, &Player)>, mut due: Local<f32>) {
    let Ok((t, p)) = player.single() else { return };
    *due -= clock.real;
    if *due > 0.0 {
        return;
    }
    *due = 0.022;
    let push = 1.0 + (p.vel.y / 11.0).max(-0.6) * 0.6;
    for s in [-1.0, 1.0] {
        let life = 0.13 + 0.10 * push * fastrand::f32();
        commands.spawn((
            LevelThing,
            NotShadowCaster,
            Mesh3d(art.orb.clone()),
            art.glow(if fastrand::u8(..5) == 0 { Glow::Moon } else { Glow::Amber }),
            Bit { vel: Vec3::new((fastrand::f32() - 0.5) * 1.6, -10.0 * push, 0.0), spin: Vec3::ZERO, age: 0.0, life, size: 0.62, drag: 2.0 },
            Transform::from_translation(t.translation + Vec3::new(s * 0.40, -1.12, -0.05)).with_scale(Vec3::splat(0.62)),
        ));
    }
}
