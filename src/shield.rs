//! The shield in flight: its switch, its heat, and the glowing skin that shows both.

use bevy::{
    asset::embedded_asset,
    light::NotShadowCaster,
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError},
    shader::ShaderRef,
};

use crate::{
    Clock, Screen,
    art::Art,
    audio::Sfx,
    controls::Controls,
    design::{Item, SHIELD_TINTS, dark, shield_tint},
    fx::Toast,
    play::Run,
    voice::Say,
};

/// Half its width, height and depth around the ship.
const SIZE: Vec3 = vec3(1.75, 1.95, 1.5);
/// How much larger the mesh is, to have room for the glow. The same as in `shield.wesl`.
const HALO: f32 = 1.5;
pub const MESH: Vec3 = vec3(SIZE.x * HALO, SIZE.y * HALO, SIZE.z * HALO);
/// Seconds of grace after a hit that the shield took. Short, so that a burst of shots heats it with every one.
pub const JOLT: f32 = 0.28;
/// An age at which nothing is left of a hit.
const LONG_AGO: f32 = 99.0;

/// What `shield.wesl` draws.
#[derive(Asset, TypePath, AsBindGroup, Clone)]
pub struct Membrane {
    #[uniform(0)]
    skin: Skin,
}

/// The same as in `shield.wesl`.
#[derive(ShaderType, Clone)]
struct Skin {
    tints: [Vec4; SHIELD_TINTS.len()],
    hits: [Vec4; 4],
    heat: f32,
    grown: f32,
    time: f32,
    /// Heartbeats so far. They come faster when it is hot.
    beat: f32,
    torn: f32,
    /// How closely the cells sit. A stronger skin has more of them.
    weave: f32,
}

impl Default for Membrane {
    fn default() -> Self {
        Self { skin: Skin { tints: SHIELD_TINTS.map(|t| t.extend(1.0)), hits: [Vec4::W * LONG_AGO; 4], heat: 0.0, grown: 1.0, time: 0.0, beat: 0.0, torn: 0.0, weave: weave(0) } }
    }
}

impl Material for Membrane {
    fn fragment_shader() -> ShaderRef {
        "embedded://diastole/shield.wesl".into()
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

    /// The near and the far side are drawn, with the ship in between. That is what makes it round.
    fn specialize(_: &MaterialPipeline, pipeline: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        pipeline.primitive.cull_mode = None;
        Ok(())
    }
}

/// The skin around a ship.
#[derive(Component)]
pub struct Veil {
    /// From 0 to 1, how much of the ship it covers.
    grown: f32,
    /// Where it was struck, and how many seconds ago.
    hits: [Vec4; 4],
    next: usize,
    beat: f32,
}

impl Veil {
    /// `from` points from the ship to what struck it. The wave starts a little towards the camera, to be seen.
    pub fn strike(&mut self, from: Vec2) {
        let i = self.next;
        self.hits[i] = (from.extend(0.0) / SIZE).normalize_or_zero().with_z(0.6).normalize().extend(0.0);
        self.next = (i + 1) % self.hits.len();
    }
}

/// The light it throws on the ship and on whatever is near.
#[derive(Component)]
pub struct Shine;

pub fn veil(art: &Art) -> impl Bundle {
    let veil = Veil { grown: 0.0, hits: [Vec4::W * LONG_AGO; 4], next: 0, beat: 0.0 };
    (veil, NotShadowCaster, Mesh3d(art.sphere.clone()), MeshMaterial3d(art.membrane.clone()), Transform::from_scale(MESH), Visibility::Hidden)
}

pub fn shine() -> impl Bundle {
    (Shine, PointLight { intensity: 0.0, range: 8.0, ..default() }, Transform::from_xyz(0.0, 0.2, 2.6))
}

pub fn plugin(app: &mut App) {
    embedded_asset!(app, "shield.wesl");
    app.add_plugins(MaterialPlugin::<Membrane>::default()).add_systems(Update, on_the_bench.run_if(in_state(Screen::Shop)));
}

/// The player's switch. The shield cools for as long as it is off.
pub(crate) fn switch(clock: Res<Clock>, input: Res<Controls>, mut run: ResMut<Run>, mut toast: MessageWriter<Toast>, mut say: MessageWriter<Say>, mut sfx: MessageWriter<Sfx>) {
    if run.respawn.is_some() {
        return;
    }
    if input.shield {
        if run.shield.toggle() {
            sfx.write(Sfx(if run.shield.on { "shield_on" } else { "shield_off" }));
        } else {
            sfx.write(Sfx("deny"));
            toast.write(Toast::small("SHIELD TOO HOT"));
        }
    }
    // By the ship's own time: whoever holds their breath gains some.
    let level = run.loadout.husk;
    let cooling = run.nature.cooling;
    if run.shield.cool(clock.real * cooling, level) {
        toast.write(Toast::small("SHIELD READY"));
        say.write(Say("shield".into()));
        sfx.write(Sfx("power"));
    }
}

/// Closes and opens the skin, colours it by its heat and lets hits run through it.
pub(crate) fn glow(
    run: Res<Run>,
    clock: Res<Clock>,
    art: Res<Art>,
    mut veil: Query<(&mut Veil, &mut Transform, &mut Visibility)>,
    mut shine: Query<&mut PointLight, With<Shine>>,
    mut skins: ResMut<Assets<Membrane>>,
) {
    let Ok((mut v, mut t, mut seen)) = veil.single_mut() else { return };
    let (s, time) = (run.shield, clock.t_real);
    v.grown = (v.grown + clock.real * if s.on { 3.0 } else { -3.0 }).clamp(0.0, 1.0);
    v.beat += clock.real * pulse(s.heat);
    v.hits.iter_mut().for_each(|h| h.w += clock.real);
    let fresh = v.hits.iter().map(|h| 1.0 - h.w / JOLT).fold(0.0, f32::max);
    // It breathes, shudders under a hit, and flies apart when it bursts.
    t.scale = MESH * (0.985 + 0.015 * (time * 3.0).sin() + 0.07 * fresh + if s.burst { 0.7 * (1.0 - v.grown) } else { 0.0 });
    seen.set_if_neq(if v.grown > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(mut m) = skins.get_mut(&art.membrane) {
        m.skin = Skin { hits: v.hits, heat: s.heat, grown: v.grown, time, beat: v.beat, torn: s.burst as u8 as f32, weave: weave(run.loadout.husk), ..m.skin.clone() };
    }
    // What is still hot glimmers on the hull while it cools.
    let warmth = v.grown * (0.5 + 0.8 * s.heat + 1.2 * fresh) + (1.0 - v.grown) * 0.35 * s.heat;
    for mut l in &mut shine {
        let c = shield_tint(s.heat);
        l.color = Color::linear_rgb(c.x, c.y, c.z);
        // Where there is no other light, it is the ship's second lantern.
        let (power, range) = if dark(run.level) { (2_400_000.0, 24.0) } else { (260_000.0, 8.0) };
        (l.intensity, l.range) = (power * warmth, range);
    }
}

fn weave(level: u8) -> f32 {
    2.2 + 0.45 * level as f32
}

/// Heartbeats in a second.
fn pulse(heat: f32) -> f32 {
    0.8 + 1.8 * heat
}

/// The Grafter shows how the next one heats up and cools down.
fn on_the_bench(time: Res<Time>, run: Res<Run>, art: Res<Art>, mut skins: ResMut<Assets<Membrane>>, mut beat: Local<f32>) {
    let t = time.elapsed_secs();
    let heat = 0.45 - 0.45 * (t * 0.9).cos();
    *beat += time.delta_secs() * pulse(heat);
    if let Some(mut m) = skins.get_mut(&art.membrane) {
        m.skin = Skin { heat, time: t, beat: *beat, weave: weave((run.loadout.husk + 1).min(Item::Husk.max())), ..Membrane::default().skin };
    }
}
