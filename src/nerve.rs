//! Daring in flight: shots that brush past the ship, and the corona that shows what they are worth.

use bevy::{asset::embedded_asset, light::NotShadowCaster, prelude::*, render::render_resource::{AsBindGroup, ShaderType}, shader::ShaderRef};

use crate::{
    Clock,
    art::{Art, Glow},
    audio::Sfx,
    design::Pass,
    fx::Boom,
    play::{Player, Run, Shot, Unlit},
};

/// Half the width of the corona's square. The same as in `nerve.wesl`.
const REACH: f32 = 4.4;
/// Seconds a near miss lights it up.
const FLARE: f32 = 0.35;

/// What `nerve.wesl` draws.
#[derive(Asset, TypePath, AsBindGroup, Clone, Default)]
pub struct Corona {
    #[uniform(0)]
    light: Light,
}

/// The same as in `nerve.wesl`.
#[derive(ShaderType, Clone, Default)]
struct Light {
    /// From 0 to 1, how bold.
    glow: f32,
    /// From 1 to 0 after a near miss.
    kick: f32,
    time: f32,
}

impl Material for Corona {
    fn fragment_shader() -> ShaderRef {
        "embedded://diastole/nerve.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// The light around a daring ship.
#[derive(Component, Default)]
pub struct Halo {
    /// Follows the multiplier, so that it grows and dies down softly.
    glow: f32,
}

/// It lies below every shot, so that it never hides one, and leaves the middle open.
pub fn halo(art: &Art) -> impl Bundle {
    (Halo::default(), NotShadowCaster, Mesh3d(art.square.clone()), MeshMaterial3d(art.corona.clone()), Transform::from_xyz(0.0, 0.0, -0.1).with_scale(Vec3::splat(REACH)), Visibility::Hidden)
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "nerve.wesl");
    app.add_plugins(MaterialPlugin::<Corona>::default());
}

/// Every shot that brushes past makes all points worth more. Nobody is bold while nothing can hurt them.
pub(crate) fn near_misses(clock: Res<Clock>, mut run: ResMut<Run>, player: Query<(&Transform, &Player)>, mut shots: Query<(&Transform, &Shot, &mut Pass), Without<Unlit>>, mut boom: MessageWriter<Boom>, mut sfx: MessageWriter<Sfx>) {
    let Ok((pt, p)) = player.single() else { return };
    run.nerve.fade(clock.real);
    let here = pt.translation.truncate();
    for (t, s, mut pass) in &mut shots {
        let at = t.translation.truncate();
        if s.foe && pass.missed(at.distance(here) - run.heart() - s.radius) && p.invuln <= 0.0 && run.outro.is_none() {
            run.dare();
            boom.write(Boom::spark(here.lerp(at, 0.7), Glow::Violet));
            sfx.write(Sfx("dare"));
        }
    }
}

pub(crate) fn shine(run: Res<Run>, clock: Res<Clock>, art: Res<Art>, mut halo: Query<(&mut Halo, &mut Visibility)>, mut lights: ResMut<Assets<Corona>>) {
    let Ok((mut h, mut seen)) = halo.single_mut() else { return };
    h.glow += (run.nerve.glow() - h.glow) * (1.0 - (-6.0 * clock.real).exp());
    seen.set_if_neq(if h.glow > 0.01 { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(mut m) = lights.get_mut(&art.corona) {
        m.light = Light { glow: h.glow, kick: kick(&run), time: clock.t_real };
    }
}

/// From 1 to 0 after a near miss.
pub fn kick(run: &Run) -> f32 {
    if run.nerve.worth > 1.0 { (1.0 - run.nerve.calm / FLARE).max(0.0) } else { 0.0 }
}
