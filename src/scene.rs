//! Camera, lighting, atmosphere and the living landscapes below the action.

use std::sync::{Arc, atomic::{AtomicU32, Ordering}};

use bevy::{
    anti_alias::smaa::Smaa,
    app::{HierarchyPropagatePlugin, Propagate},
    camera::Hdr,
    core_pipeline::{prepass::{DepthPrepass, NormalPrepass}, tonemapping::Tonemapping},
    light::{
        CascadeShadowConfigBuilder, DirectionalLightShadowMap, EnvironmentMapLight, FogVolume, GeneratedEnvironmentMapLight,
        NotShadowCaster, NotShadowReceiver, ShadowFilteringMethod, VolumetricFog, VolumetricLight,
    },
    pbr::{
        BinUnpackingBindGroups, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel, UniformAllocationBindGroups,
        generate::{GeneratorBindGroups, GeneratorPipelines, RenderEnvironmentMap},
    },
    post_process::{
        bloom::Bloom,
        dof::{DepthOfField, DepthOfFieldMode},
        effect_stack::{ChromaticAberration, Vignette},
    },
    ecs::system::SystemParam,
    math::Affine2,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems, batching::gpu_preprocessing::SceneUnpackingBuffers, render_resource::PipelineCache,
        view::{ColorGrading, ColorGradingGlobal},
    },
};

use crate::{
    Clock, Screen,
    art::{Art, Flap, Glow, Pulse, Spin, Sway},
    catalogue::RegionId,
    design::{HALF_H, HALF_W},
    play::{Player, Run},
    sea::Sea,
    serum::Serum,
    heat::{Policy, Quality, toggle_quality},
    world::World,
};

/// Camera height above the play plane, and the field of view that makes the
/// playfield exactly fill the window height.
pub const CAM_Z: f32 = 40.0;
/// How much the land below softens.
const FIELD_STOP: f32 = 0.11;

pub use crate::simulation::Shake;

/// Which world and which of its regions the backdrop shows.
#[derive(Resource, Default, PartialEq, Clone, Copy)]
pub struct Theme(pub World, pub usize);

/// Liquid lying in the valleys of a landscape.
#[derive(Clone, Copy, PartialEq)]
enum Liquid {
    None,
    Water,
    Reef,
    Bog,
    Magma,
    /// Whatever the machine pumps through this region of the bionic world.
    Serum,
}

/// Everything that makes one region look like itself.
struct Look {
    fog: Color,
    haze: Color,
    haze_density: f32,
    sun: Color,
    lux: f32,
    sky: f32,
    land: &'static str,
    /// Whether the land casts shadows, on itself and on what stands there. Off where nobody can see them.
    relief: bool,
    liquid: Liquid,
    /// Model, how many, depth, and scale range.
    props: &'static [(&'static str, usize, f32, (f32, f32))],
    clouds: usize,
    mist: Color,
    motes: Glow,
}

/// Depth of the ground below the play plane.
const GROUND: f32 = -17.0;

fn look(theme: Theme) -> Look {
    look_for(theme.0.region(theme.1).id)
}

#[cfg(test)]
pub(crate) fn models(id: RegionId) -> impl Iterator<Item = &'static str> {
    let look = look_for(id);
    std::iter::once(look.land).chain(look.props.iter().map(|p| p.0))
}

fn look_for(id: RegionId) -> Look {
    let mist = |r, g, b, a| Color::srgba(r, g, b, a);
    match id {
        RegionId::Canopy => Look {
            fog: Color::srgb(0.045, 0.085, 0.045),
            haze: Color::srgb(0.86, 1.0, 0.62),
            haze_density: 0.020,
            sun: Color::srgb(1.0, 0.94, 0.76),
            lux: 13500.0,
            sky: 1000.0,
            land: "land_jungle",
            relief: false,
            liquid: Liquid::Water,
            props: &[("bg_palm", 7, -8.5, (0.8, 1.15)), ("bg_fern", 9, -13.0, (0.55, 0.95)), ("bg_root", 5, -15.0, (0.8, 1.1)), ("bg_vine", 4, -7.0, (0.8, 1.0))],
            clouds: 3,
            mist: Color::srgba(0.62, 0.80, 0.52, 0.10),
            motes: Glow::Amber,
        },
        RegionId::Wood => Look {
            fog: Color::srgb(0.050, 0.062, 0.034),
            haze: Color::srgb(0.70, 0.88, 0.55),
            haze_density: 0.036,
            sun: Color::srgb(0.88, 0.95, 0.70),
            lux: 8000.0,
            sky: 1000.0,
            land: "land_swamp",
            relief: false,
            liquid: Liquid::Bog,
            props: &[("bg_lily", 11, -16.2, (0.6, 1.0)), ("bg_caps", 7, -12.0, (0.6, 1.0)), ("bg_root", 7, -14.0, (0.8, 1.2)), ("bg_vine", 4, -7.0, (0.8, 1.0))],
            clouds: 9,
            mist: Color::srgba(0.42, 0.52, 0.34, 0.34),
            motes: Glow::Teal,
        },
        RegionId::Reef => Look {
            fog: Color::srgb(0.010, 0.170, 0.240),
            haze: Color::srgb(0.50, 0.95, 1.0),
            haze_density: 0.012,
            sun: Color::srgb(1.0, 0.98, 0.90),
            lux: 13500.0,
            sky: 1000.0,
            land: "land_water",
            relief: false,
            liquid: Liquid::Reef,
            props: &[("bg_coral", 9, -17.5, (0.8, 1.3)), ("bg_weed", 8, -17.5, (0.7, 1.1)), ("bg_lily", 4, -13.6, (0.6, 0.9))],
            clouds: 3,
            mist: Color::srgba(0.45, 0.95, 1.0, 0.10),
            motes: Glow::Moon,
        },
        RegionId::Desert => Look {
            fog: Color::srgb(0.330, 0.200, 0.120),
            haze: Color::srgb(1.0, 0.76, 0.46),
            haze_density: 0.014,
            sun: Color::srgb(1.0, 0.84, 0.60),
            lux: 14500.0,
            sky: 1000.0,
            land: "land_desert",
            relief: false,
            liquid: Liquid::None,
            props: &[
                ("bones_hunter", 1, -13.2, (1.0, 1.1)), ("bones_flyer", 1, -14.2, (0.95, 1.05)), ("bones_longneck", 1, -13.4, (0.95, 1.05)),
                ("bones_plated", 1, -14.0, (1.05, 1.2)), ("bones_swimmer", 1, -13.6, (0.95, 1.05)), ("bones_horned", 1, -13.2, (1.1, 1.2)),
                ("bg_cactus", 6, -15.6, (0.6, 1.0)), ("bg_skull", 1, -14.6, (0.7, 1.0)), ("bg_frill", 1, -14.6, (0.8, 1.1)),
                ("bg_ribs", 2, -14.6, (0.7, 1.0)), ("bg_nest", 2, -15.2, (0.6, 0.9)), ("bg_shell", 2, -15.0, (0.7, 1.1)),
            ],
            clouds: 4,
            mist: Color::srgba(1.0, 0.70, 0.40, 0.16),
            motes: Glow::Amber,
        },
        RegionId::Ridge => Look {
            fog: Color::srgb(0.190, 0.300, 0.460),
            haze: Color::srgb(0.86, 0.93, 1.0),
            haze_density: 0.022,
            sun: Color::srgb(1.0, 0.88, 0.70),
            lux: 15500.0,
            sky: 1000.0,
            land: "land_mountain",
            relief: true,
            liquid: Liquid::None,
            props: &[("bg_pines", 11, -14.5, (0.6, 1.05))],
            clouds: 12,
            mist: Color::srgba(0.90, 0.95, 1.0, 0.42),
            motes: Glow::Moon,
        },
        // Hardly any light comes down here. What can be seen glows, or is close to something that does.
        RegionId::Trench => Look {
            fog: Color::srgb(0.004, 0.014, 0.026),
            haze: Color::srgb(0.10, 0.40, 0.60),
            haze_density: 0.016,
            sun: Color::srgb(0.30, 0.58, 1.0),
            lux: 160.0,
            sky: 30.0,
            land: "land_trench",
            relief: false,
            liquid: Liquid::None,
            props: &[("bg_smoker", 7, -16.4, (0.7, 1.15)), ("bg_worms", 9, -15.6, (0.6, 1.0)), ("bg_sunken", 1, -14.6, (0.95, 1.05)), ("bg_weed", 4, -17.0, (0.6, 0.9))],
            clouds: 4,
            mist: Color::srgba(0.02, 0.10, 0.16, 0.30),
            motes: Glow::Moon,
        },
        RegionId::Lava => Look {
            fog: Color::srgb(0.100, 0.020, 0.010),
            haze: Color::srgb(1.0, 0.36, 0.14),
            haze_density: 0.024,
            sun: Color::srgb(1.0, 0.72, 0.54),
            lux: 9500.0,
            sky: 1000.0,
            land: "land_lava",
            relief: false,
            liquid: Liquid::Magma,
            props: &[("bg_vent", 7, -16.0, (0.7, 1.2)), ("bg_lobe", 6, -13.5, (0.7, 1.1)), ("bg_skull", 1, -14.0, (0.8, 1.0))],
            clouds: 9,
            mist: Color::srgba(0.10, 0.055, 0.05, 0.55),
            motes: Glow::Ruby,
        },
        RegionId::Skin => Look {
            fog: Color::srgb(0.018, 0.034, 0.022),
            haze: Color::srgb(0.60, 1.0, 0.66),
            haze_density: 0.020,
            sun: Color::srgb(0.86, 0.96, 0.90),
            lux: 9500.0,
            sky: 1000.0,
            land: "land_skin",
            relief: true,
            liquid: Liquid::None,
            props: &[("bg_graft", 5, -15.0, (0.85, 1.15)), ("bg_vents", 8, -15.6, (0.7, 1.1)), ("bg_trunk", 4, -14.6, (0.8, 1.1))],
            clouds: 5,
            mist: mist(0.30, 0.52, 0.36, 0.16),
            motes: Glow::Signal,
        },
        RegionId::Mains => Look {
            fog: Color::srgb(0.050, 0.010, 0.012),
            haze: Color::srgb(1.0, 0.42, 0.36),
            haze_density: 0.024,
            sun: Color::srgb(1.0, 0.86, 0.80),
            lux: 9000.0,
            sky: 1000.0,
            land: "land_mains",
            relief: true,
            liquid: Liquid::Serum,
            props: &[("bg_pipes", 8, -14.0, (0.8, 1.15)), ("bg_sluice", 5, -14.8, (0.7, 1.0)), ("bg_trunk", 3, -14.6, (0.8, 1.1))],
            clouds: 5,
            mist: mist(0.55, 0.16, 0.14, 0.16),
            motes: Glow::Signal,
        },
        RegionId::Cradles => Look {
            fog: Color::srgb(0.010, 0.046, 0.052),
            haze: Color::srgb(0.46, 0.96, 0.96),
            haze_density: 0.022,
            sun: Color::srgb(0.90, 0.98, 1.0),
            lux: 8500.0,
            sky: 1000.0,
            land: "land_cradle",
            relief: false,
            liquid: Liquid::Serum,
            props: &[("bg_vat", 9, -14.8, (0.7, 1.05)), ("bg_racks", 6, -15.0, (0.8, 1.1)), ("bg_graft", 2, -14.8, (0.8, 1.0))],
            clouds: 6,
            mist: mist(0.30, 0.60, 0.62, 0.18),
            motes: Glow::Signal,
        },
        RegionId::Works => Look {
            fog: Color::srgb(0.066, 0.030, 0.014),
            haze: Color::srgb(1.0, 0.60, 0.30),
            haze_density: 0.026,
            sun: Color::srgb(1.0, 0.80, 0.62),
            lux: 10500.0,
            sky: 1000.0,
            land: "land_works",
            relief: false,
            liquid: Liquid::Magma,
            props: &[("bg_crucible", 7, -14.8, (0.75, 1.1)), ("bg_press", 5, -14.4, (0.8, 1.1)), ("bones_hunter", 1, -13.4, (0.9, 1.0)), ("bones_horned", 1, -13.4, (0.9, 1.0))],
            clouds: 8,
            mist: mist(0.20, 0.12, 0.09, 0.40),
            motes: Glow::Signal,
        },
        RegionId::Mind => Look {
            fog: Color::srgb(0.020, 0.016, 0.062),
            haze: Color::srgb(0.66, 0.60, 1.0),
            haze_density: 0.022,
            sun: Color::srgb(0.84, 0.86, 1.0),
            lux: 5600.0,
            sky: 1000.0,
            land: "land_mind",
            relief: true,
            liquid: Liquid::None,
            props: &[("bg_ganglion", 9, -14.8, (0.7, 1.1)), ("bg_spire", 6, -14.4, (0.8, 1.15))],
            clouds: 7,
            mist: mist(0.34, 0.30, 0.66, 0.18),
            motes: Glow::Signal,
        },
        RegionId::Engine => Look {
            fog: Color::srgb(0.034, 0.040, 0.050),
            haze: Color::srgb(0.82, 0.92, 1.0),
            haze_density: 0.020,
            sun: Color::srgb(1.0, 0.97, 0.92),
            lux: 11500.0,
            sky: 1000.0,
            land: "land_engine",
            relief: false,
            liquid: Liquid::None,
            props: &[("bg_gears", 9, -15.0, (0.7, 1.2)), ("bg_pistons", 7, -14.8, (0.8, 1.1)), ("bg_lobe", 3, -13.8, (0.7, 1.0))],
            clouds: 5,
            mist: mist(0.60, 0.66, 0.74, 0.16),
            motes: Glow::Signal,
        },
    }
}

/// How often the sky has been filtered into light so far. The renderer counts.
#[derive(Resource, Clone, Default)]
struct Skies(Arc<AtomicU32>);

pub fn plugin(app: &mut App) {
    let skies = Skies::default();
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(skies.clone()).add_systems(
            Render,
            (count_skies.in_set(RenderSystems::Cleanup), forget_old_work.in_set(RenderSystems::PrepareResources)),
        );
    }
    app.insert_resource(skies);
    app.insert_resource(DirectionalLightShadowMap { size: 4096 })
        .insert_resource(GlobalAmbientLight::NONE)
        .insert_resource(ClearColor(Color::BLACK))
        .init_resource::<Shake>()
        .init_resource::<Theme>()
        .add_plugins(HierarchyPropagatePlugin::<NotShadowCaster>::new(PostUpdate))
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (toggle_quality.before(apply_quality), apply_quality, (retheme, keep_sky).chain(), daylight, turn_parts, breathe, drift, flow, motes, focus).run_if(not(in_state(Screen::Loading))),
        )
        .add_systems(PostUpdate, aim_camera.before(TransformSystems::Propagate));
}

/// Bevy 0.20.1 keeps the last work of a pass that the camera has lost, as ours does on the way to fast graphics, and has the chip repeat it
/// in every frame, with numbers that belong to other work by then. So the chip wrote past the end of its lists, into whatever lay there. Once
/// that was the count of the lamps, and the game ended because it asked for 8 GB. This can go with the release that has Bevy's change 26095.
fn forget_old_work(
    unpacking: Option<ResMut<SceneUnpackingBuffers>>,
    bins: Option<ResMut<BinUnpackingBindGroups>>,
    uniforms: Option<ResMut<UniformAllocationBindGroups>>,
) {
    let (Some(mut unpacking), Some(mut bins), Some(mut uniforms)) = (unpacking, bins, uniforms) else { return };
    for work in unpacking.view_phase_buffers.values_mut() {
        work.indexed_unpacking_jobs.clear();
        work.non_indexed_unpacking_jobs.clear();
    }
    bins.clear();
    uniforms.clear();
}

#[derive(Component)]
struct KeyLight;

fn setup(mut commands: Commands, art: Res<Art>, policy: Res<Policy>) {
    let mut cam = commands.spawn((
        Camera3d::default(),
        Hdr,
        Msaa::Off,
        Transform::from_xyz(0.0, 0.0, CAM_Z),
        Projection::from(PerspectiveProjection { near: 1.0, far: 140.0, ..default() }),
        Tonemapping::TonyMcMapface,
        ColorGrading { global: ColorGradingGlobal { post_saturation: 1.18, ..default() }, ..default() },
        GeneratedEnvironmentMapLight { environment_map: art.studio.clone(), intensity: 1000.0, ..default() },
        DistanceFog { falloff: FogFalloff::Linear { start: CAM_Z + 3.0, end: CAM_Z + 50.0 }, ..default() },
        Bloom { intensity: 0.20, ..Bloom::NATURAL },
        Smaa::default(),
        Vignette { intensity: 0.45, ..default() },
        ChromaticAberration { intensity: 0.0, ..default() },
    ));
    // On a phone one shadow map of a quarter of the size covers all, from the ship down to the land.
    let mut near = 46.0;
    if policy.compact {
        cam.insert(ShadowFilteringMethod::Hardware2x2);
        commands.insert_resource(DirectionalLightShadowMap { size: 2048 });
        near = 80.0;
    }
    commands.spawn((
        KeyLight,
        DirectionalLight { shadow_maps_enabled: true, ..default() },
        Transform::from_xyz(-9.0, 13.0, 17.0).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder { num_cascades: if policy.compact { 1 } else { 2 }, first_cascade_far_bound: near, maximum_distance: 80.0, minimum_distance: 20.0, ..default() }.build(),
    ));
}

fn apply_quality(
    mut commands: Commands,
    q: Res<Quality>,
    theme: Res<Theme>,
    cam: Single<Entity, With<Camera3d>>,
    sun: Single<Entity, With<KeyLight>>,
    volumes: Query<Entity, With<FogVolume>>,
) {
    if !(q.is_changed() || theme.is_changed()) {
        return;
    }
    let mut cam = commands.entity(*cam);
    for v in &volumes {
        cam.commands().entity(v).despawn();
    }
    if *q == Quality::Fast {
        // The contact shadows bring two passes of their own, which do not go with them.
        cam.remove::<(ScreenSpaceAmbientOcclusion, DepthPrepass, NormalPrepass, DepthOfField, VolumetricFog)>();
        commands.entity(*sun).remove::<VolumetricLight>();
        return;
    }
    cam.insert((
        ScreenSpaceAmbientOcclusion { quality_level: ScreenSpaceAmbientOcclusionQualityLevel::Medium, ..default() },
        // Macro-photography depth: the play plane is sharp, the land below softens.
        DepthOfField {
            mode: DepthOfFieldMode::Bokeh,
            focal_distance: CAM_Z,
            aperture_f_stops: FIELD_STOP,
            max_circle_of_confusion_diameter: 14.0,
            ..default()
        },
        VolumetricFog { step_count: 24, ambient_intensity: 0.03, ..default() },
    ));
    commands.entity(*sun).insert(VolumetricLight);
    commands.spawn((
        FogVolume {
            fog_color: look(*theme).haze,
            density_factor: look(*theme).haze_density * 0.45,
            absorption: 0.12,
            scattering: 0.42,
            scattering_asymmetry: 0.35,
            ..default()
        },
        Transform::from_xyz(0.0, 0.0, -14.0).with_scale(Vec3::new(90.0, 60.0, 20.0)),
    ));
}

/// A backdrop piece: scrolls at `rate` of the world and wraps after `span`.
#[derive(Component)]
struct Drift {
    rate: f32,
    span: f32,
    /// Lands somewhere new, facing a new way, each time it wraps.
    scatter: bool,
}

#[derive(Component)]
struct Backdrop;

/// The ground: strips that join seamlessly, all moving at one speed with
/// everything that stands on them.
const STRIPS: usize = 3;

fn strip(commands: &mut Commands, look: &Look, model: WorldAssetRoot, i: usize) -> Entity {
    const LENGTH: f32 = 32.0;
    let mut strip = commands.spawn((
        Backdrop,
        model,
        Transform::from_xyz(0.0, (i as f32 - 1.0) * LENGTH, GROUND),
        Drift { rate: 1.0, span: LENGTH * STRIPS as f32, scatter: false },
    ));
    if !look.relief {
        // Bevy asks the meshes for this and not the model they belong to, so it has to be passed on.
        strip.insert(Propagate(NotShadowCaster));
    }
    strip.id()
}

fn build_backdrop(commands: &mut Commands, art: &Art, meshes: &mut Assets<Mesh>, theme: Theme) {
    let look = look(theme);
    let mut rng = fastrand::Rng::with_seed(40 + theme.0.region(theme.1).slot as u64 + if theme.0 == World::Bionic { 50 } else { 0 });
    for i in 0..STRIPS {
        strip(commands, &look, art.model(look.land), i);
    }
    let level = match look.liquid {
        Liquid::None => None,
        Liquid::Water => Some(-0.35),
        Liquid::Reef => Some(3.2),
        Liquid::Bog => Some(0.15),
        Liquid::Magma | Liquid::Serum => Some(0.0),
    };
    if let Some(level) = level {
        let plane = Plane3d::new(Vec3::Z, vec2(48.0, 40.0)).mesh().build().with_generated_tangents();
        match plane {
            Ok(mesh) => {
                // Shadows belong on the bed, not on the surface.
                let mut sheet = commands.spawn((Backdrop, NotShadowCaster, NotShadowReceiver, Mesh3d(meshes.add(mesh)), Transform::from_xyz(0.0, 0.0, GROUND + level)));
                match (look.liquid, &art.sea) {
                    (Liquid::None, _) => &mut sheet,
                    (Liquid::Water, _) => sheet.insert(MeshMaterial3d(art.water.clone())),
                    (Liquid::Reef, Some(sea)) => sheet.insert(MeshMaterial3d(sea.clone())),
                    (Liquid::Reef, None) => sheet.insert(MeshMaterial3d(art.reef.clone())),
                    (Liquid::Bog, _) => sheet.insert(MeshMaterial3d(art.bog.clone())),
                    (Liquid::Magma, _) => sheet.insert(MeshMaterial3d(art.magma.clone())),
                    (Liquid::Serum, _) => sheet.insert(MeshMaterial3d(art.serum.clone())),
                };
            }
            Err(e) => warn!("no tangents for the water plane: {e}"),
        }
    }
    // Great skeletons follow one another, left and right in turn, so that each comes by before the first returns.
    let fossils = look.props.iter().filter(|p| p.0.starts_with("bones_")).count();
    let mut found = 0;
    for &(model, count, depth, (lo, hi)) in look.props {
        let fossil = model.starts_with("bones_");
        let span = if fossil { 25.0 * fossils as f32 } else { 78.0 };
        // The second half stands further out to the sides.
        for i in 0..count * 2 {
            let flank = i >= count && !fossil && model != "bg_vine";
            if i >= count && !flank {
                break;
            }
            let i = i % count;
            let side = if i % 2 == 0 { -1.0 } else { 1.0 };
            let y = (i as f32 + rng.f32() * 0.6) / count as f32 * span - span / 2.0;
            let mut t = Transform::from_xyz(side * (2.0 + rng.f32() * 13.0), y, depth + rng.f32() * 0.8)
                .with_rotation(Quat::from_rotation_z(rng.f32() * std::f32::consts::TAU))
                .with_scale(Vec3::splat(lo + (hi - lo) * rng.f32()));
            if fossil {
                let side = if found % 2 == 0 { -1.0 } else { 1.0 };
                t.translation.x = side * (9.0 + 2.0 * rng.f32());
                t.translation.y = (found as f32 + 0.25 * rng.f32()) * 25.0 - span / 2.0;
                t.rotation = Quat::from_rotation_z((rng.f32() - 0.5) * 1.1 + if rng.bool() { std::f32::consts::PI } else { 0.0 });
                found += 1;
            } else if model == "bg_vine" {
                t.translation.x = side * (21.0 + rng.f32() * 3.0);
                t.rotation = Quat::from_rotation_z((rng.f32() - 0.5) * 0.7);
            }
            if flank {
                t.translation.x += side * 14.0;
            }
            commands.spawn((Backdrop, art.model(model), t, Drift { rate: if depth > -10.0 { 1.12 } else { 1.0 }, span, scatter: !flank && !fossil && model != "bg_vine" }));
        }
    }
    let puff = (look.clouds > 0).then(|| meshes.add(Rectangle::new(1.0, 1.0)));
    for (i, puff) in (0..look.clouds).zip(std::iter::repeat(puff).flatten()) {
        let y = i as f32 / look.clouds as f32 * 70.0 - 35.0;
        commands
            .spawn((Backdrop, Transform::from_xyz((rng.f32() - 0.5) * 28.0, y, -7.5 + rng.f32() * 2.5), Visibility::default(), Drift { rate: 1.3, span: 70.0, scatter: true }))
            .with_children(|c| {
                for k in 0..4 {
                    let size = vec3(11.0 + rng.f32() * 9.0, 8.0 + rng.f32() * 6.0, 1.0);
                    c.spawn((
                        NotShadowCaster,
                        Mesh3d(puff.clone()),
                        MeshMaterial3d(art.cloud.clone()),
                        Transform::from_xyz((k as f32 - 1.5) * 3.6, (rng.f32() - 0.5) * 5.0, k as f32 * 0.4)
                            .with_rotation(Quat::from_rotation_z(rng.f32() * std::f32::consts::TAU))
                            .with_scale(size),
                    ));
                }
            });
    }
}

fn retheme(
    mut commands: Commands,
    theme: Res<Theme>,
    art: Res<Art>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<Backdrop>>,
    cam: Single<(Entity, &mut DistanceFog), With<Camera3d>>,
    mut clear: ResMut<ClearColor>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut serums: ResMut<Assets<Serum>>,
    mut worn: Local<Option<Theme>>,
) {
    if *worn == Some(*theme) {
        return;
    }
    let look = look(*theme);
    let (cam, mut fog) = cam.into_inner();
    fog.color = look.fog;
    let machine = theme.0 == World::Bionic;
    if worn.is_none_or(|w| w.0 != theme.0) {
        commands.entity(cam).insert(GeneratedEnvironmentMapLight { environment_map: if machine { art.hall.clone() } else { art.studio.clone() }, intensity: 1000.0, ..default() });
    }
    if machine {
        art.tune(&mut mats, &mut serums, theme.0.region(theme.1).slot);
    }
    clear.0 = look.fog;
    if let Some(mut m) = mats.get_mut(&art.cloud) {
        m.base_color = look.mist;
    }
    old.iter().for_each(|e| commands.entity(e).despawn());
    build_backdrop(&mut commands, &art, &mut meshes, *theme);
    *worn = Some(*theme);
}

/// Bevy filters the sky into light anew with every frame, though it only changes with the world. That is a ninth of all a phone's
/// graphics chip has to do. So there it stops as soon as the light is done, which stays where it is.
fn keep_sky(mut commands: Commands, policy: Res<Policy>, skies: Res<Skies>, sky: Query<(Entity, Ref<GeneratedEnvironmentMapLight>)>, mut from: Local<u32>) {
    let count = skies.0.load(Ordering::Relaxed);
    for (e, s) in &sky {
        if s.is_changed() {
            *from = count;
        // The renderer is a frame or two behind, and the first ones may still have shown the sky before.
        } else if policy.compact && count >= *from + 5 {
            commands.entity(e).remove::<GeneratedEnvironmentMapLight>();
            info!("sky filtered, and kept");
        }
    }
}

/// Counts under the conditions under which Bevy really filters: everything is loaded, and its shaders are compiled.
fn count_skies(skies: Res<Skies>, all: Query<(), (With<GeneratorBindGroups>, With<RenderEnvironmentMap>)>, cache: Res<PipelineCache>, pipes: Option<Res<GeneratorPipelines>>) {
    let done = pipes.is_some_and(|p| [p.downsample_first, p.downsample_second, p.copy, p.radiance, p.irradiance].into_iter().all(|p| cache.get_compute_pipeline(p).is_some()));
    if done && !all.is_empty() {
        skies.0.fetch_add(1, Ordering::Relaxed);
    }
}

/// Sun and sky of the region. A stage in front of it brings its own daylight along, or nobody would see the ship on the bench.
fn daylight(theme: Res<Theme>, stage: Query<(), With<Stage>>, mut sky: Query<&mut EnvironmentMapLight>, mut sun: Single<&mut DirectionalLight, With<KeyLight>>) {
    let look = look(*theme);
    let (color, lux, bright) = if stage.is_empty() || look.lux > 5000.0 { (look.sun, look.lux, look.sky) } else { (Color::srgb(1.0, 0.94, 0.84), 9000.0, 1000.0) };
    if sun.illuminance != lux || sun.color != color {
        (sun.color, sun.illuminance) = (color, lux);
    }
    // Bevy reads the brightness of the generated light only once. From then on, this is the one that counts.
    for mut s in &mut sky {
        if s.intensity != bright {
            s.intensity = bright;
        }
    }
}

fn drift(clock: Res<Clock>, run: Option<Res<Run>>, mut q: Query<(&mut Transform, &Drift)>) {
    // The land keeps passing while a boss holds the map.
    let speed = run.map_or(1.6, |r| r.scroll_speed.max(1.4));
    for (mut t, d) in &mut q {
        t.translation.y -= speed * d.rate * clock.dt;
        if t.translation.y < -d.span / 2.0 {
            t.translation.y += d.span;
            if d.scatter {
                t.translation.x = t.translation.x.signum() * (2.0 + fastrand::f32() * 13.0);
                t.rotate_z(fastrand::f32() * std::f32::consts::TAU);
            }
        }
    }
}

/// Slides the liquids' ripples along with the land, plus a current of their own.
fn flow(clock: Res<Clock>, run: Option<Res<Run>>, art: Res<Art>, theme: Res<Theme>, mut mats: ResMut<Assets<StandardMaterial>>, mut serums: ResMut<Assets<Serum>>, mut seas: ResMut<Assets<Sea>>, mut at: Local<f32>) {
    let liquid = look(*theme).liquid;
    let scale = match liquid {
        Liquid::None => return,
        Liquid::Magma => 6.0,
        _ => 3.0,
    };
    // The plane is 80 units across and its texture repeats `scale` times.
    *at = (*at + run.map_or(1.6, |r| r.scroll_speed.max(1.4)) * clock.dt * scale / 80.0).fract();
    let sway = 0.05 * (clock.t * 0.4).sin();
    let shift = vec2(sway, -*at);
    let slide = Affine2::from_scale_angle_translation(Vec2::splat(scale), 0.0, shift);
    let mat = match (liquid, &art.sea) {
        (Liquid::None, _) => return,
        (Liquid::Serum, _) => {
            if let Some(mut m) = serums.get_mut(&art.serum) {
                m.base.uv_transform = slide;
            }
            return;
        }
        (Liquid::Reef, Some(sea)) => {
            if let Some(mut s) = seas.get_mut(sea) {
                s.swell.shift = shift;
            }
            return;
        }
        (Liquid::Reef, None) => &art.reef,
        (Liquid::Water, _) => &art.water,
        (Liquid::Bog, _) => &art.bog,
        (Liquid::Magma, _) => &art.magma,
    };
    if let Some(mut m) = mats.get_mut(mat) {
        m.uv_transform = slide;
    }
}

/// Everything soft: petals rock, glands and lungs swell.
fn breathe(clock: Res<Clock>, mut sways: Query<(&mut Transform, &Sway), Without<Pulse>>, mut pulses: Query<(&mut Transform, &Pulse)>) {
    for (mut t, s) in &mut sways {
        let a = clock.t * s.rate + s.phase;
        t.rotation = Quat::from_rotation_z(0.075 * a.sin()) * s.rest * Quat::from_rotation_x(0.10 * (a * 0.83 + 1.0).sin());
    }
    for (mut t, p) in &mut pulses {
        // A quick swell and a slower release, like a heartbeat.
        let b = (clock.t * p.rate + p.phase).sin().max(0.0).powi(3);
        t.scale = Vec3::splat(1.0 + 0.075 * b);
    }
}

fn turn_parts(
    clock: Res<Clock>,
    mut spins: Query<(&mut Transform, &Spin), Without<Flap>>,
    mut flaps: Query<(&mut Transform, &Flap)>,
) {
    for (mut t, s) in &mut spins {
        t.rotate_local_z(s.0 * clock.dt);
    }
    for (mut t, f) in &mut flaps {
        t.rotation = Quat::from_rotation_y(f.0.signum() * (0.25 - 0.75 * (f.0.abs() * clock.t).sin()));
    }
}

/// Pollen, fireflies, spray or embers hanging in the light.
#[derive(Component)]
struct Mote(Vec3);

fn motes(
    mut commands: Commands,
    clock: Res<Clock>,
    theme: Res<Theme>,
    art: Res<Art>,
    mut q: Query<(Entity, &mut Transform, &Mote)>,
) {
    if theme.is_changed() {
        q.iter().for_each(|(e, ..)| commands.entity(e).despawn());
        for _ in 0..50 {
            let z = -16.0 + fastrand::f32() * 20.0;
            commands.spawn((
                Mote(Vec3::new(fastrand::f32() - 0.5, -0.8 - fastrand::f32() * 1.6, 0.0)),
                NotShadowCaster,
                Mesh3d(art.orb.clone()),
                art.glow(look(*theme).motes),
                Transform::from_xyz((fastrand::f32() - 0.5) * 34.0, (fastrand::f32() - 0.5) * 34.0, z)
                    .with_scale(Vec3::splat(0.06 + fastrand::f32() * 0.09)),
            ));
        }
        return;
    }
    for (_, mut t, e) in &mut q {
        let sway = (clock.t * 0.9 + t.translation.z * 3.0).sin() * 0.4;
        t.translation += (e.0 + Vec3::X * sway) * clock.dt;
        if t.translation.y < -18.0 {
            t.translation.y += 36.0;
        }
    }
}

/// A painted room right in front of the camera. It hides the world while the player is in the
/// Grafter's Hollow or looks at the high scores, and whatever stands in it is a child as well.
#[derive(Component)]
pub struct Stage;

#[derive(SystemParam)]
pub struct Painter<'w, 's> {
    pub commands: Commands<'w, 's>,
    pub art: Res<'w, Art>,
    window: Single<'w, 's, &'static Window>,
    cam: Single<'w, 's, Entity, With<Camera3d>>,
    meshes: ResMut<'w, Assets<Mesh>>,
    mats: ResMut<'w, Assets<StandardMaterial>>,
}

/// Half of what the camera sees at this distance, in a window that is `aspect` times as wide as it is high.
pub fn view(aspect: f32, distance: f32) -> Vec2 {
    let half = HALF_H.max(HALF_W / aspect) / CAM_Z * distance;
    vec2(half * aspect, half)
}

impl Painter<'_, '_> {
    /// The same for the window as it is now.
    pub fn view(&self, distance: f32) -> Vec2 {
        view(self.window.width() / self.window.height().max(1.0), distance)
    }

    /// Paints the backdrop so that it covers the window, and returns half its size as seen at `distance`.
    pub fn backdrop(&mut self, picture: &str, tint: LinearRgba, distance: f32) -> Vec2 {
        const FAR: f32 = 15.0;
        let view = self.view(FAR) * 1.01;
        let half = Vec2::new(16.0 / 9.0, 1.0) * view.y.max(view.x * 9.0 / 16.0);
        self.quad(picture, tint, half, vec3(0.0, 0.0, -FAR));
        half / FAR * distance
    }

    /// One unlit picture, `at` relative to the camera.
    pub fn quad(&mut self, picture: &str, tint: LinearRgba, half: Vec2, at: Vec3) -> Entity {
        let mat = self.mats.add(StandardMaterial {
            base_color: tint.into(),
            base_color_texture: Some(self.art.picture(picture)),
            unlit: true,
            fog_enabled: false,
            alpha_mode: if picture.starts_with("hollow") { AlphaMode::Opaque } else { AlphaMode::Blend },
            ..default()
        });
        let mesh = self.meshes.add(Rectangle::from_size(half * 2.0));
        self.commands.spawn((Stage, NotShadowCaster, Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(at), ChildOf(*self.cam))).id()
    }

    /// Shade over the world, for a stage that leaves it in sight.
    pub fn shade(&mut self, dark: f32, distance: f32) {
        let mat = self.mats.add(StandardMaterial { base_color: Color::BLACK.with_alpha(dark), unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Blend, ..default() });
        let size = self.view(distance) * 2.4;
        let mesh = self.meshes.add(Rectangle::from_size(size));
        self.commands.spawn((Stage, NotShadowCaster, Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_xyz(0.0, 0.0, -distance), ChildOf(*self.cam)));
    }

    /// Something that stands in the room.
    pub fn prop(&mut self, bundle: impl Bundle) -> Entity {
        self.commands.spawn((Stage, bundle, ChildOf(*self.cam))).id()
    }
}

/// The lens focuses on the play plane, or on the stage while there is one.
fn focus(stage: Query<(), With<Stage>>, mut lens: Query<&mut DepthOfField>) {
    let (distance, stop) = if stage.is_empty() { (CAM_Z, FIELD_STOP) } else { (12.0, 16.0) };
    for mut l in &mut lens {
        if l.focal_distance != distance {
            (l.focal_distance, l.aperture_f_stops) = (distance, stop);
        }
    }
}

/// The eye follows this where there is no ship to fly.
#[derive(Component)]
pub struct Lead;

/// Frames the playfield at any window shape, follows the ship slightly for
/// parallax, and applies screen shake.
fn aim_camera(
    time: Res<Time>,
    clock: Res<Clock>,
    mut shake: ResMut<Shake>,
    player: Query<&Transform, (Or<(With<Player>, With<Lead>)>, Without<Camera>)>,
    cam: Single<(&mut Transform, &mut Projection, &Camera, &mut ChromaticAberration, &mut Vignette)>,
    theme: Res<Theme>,
    mut lean: Local<Vec2>,
) {
    let (mut t, mut proj, camera, mut fringe, mut rim) = cam.into_inner();
    let aspect = camera.logical_viewport_size().map_or(1.0, |s| s.x / s.y.max(1.0));
    let half = view(aspect, CAM_Z).y;
    if let Projection::Perspective(p) = &mut *proj {
        let fov = 2.0 * (half / CAM_Z).atan();
        if (p.fov - fov).abs() > 1e-4 {
            p.fov = fov;
        }
    }
    let dt = time.delta_secs();
    let target = player.single().map_or(Vec2::ZERO, |p| p.translation.truncate() * vec2(0.08, 0.06));
    let l = *lean;
    *lean = l + (target - l) * (1.0 - (-4.0 * dt).exp());
    shake.0 = (shake.0 - 1.7 * dt).max(0.0);
    let s = shake.0 * shake.0;
    let e = time.elapsed_secs() * 31.0;
    let jolt = vec3((e * 1.1).sin(), (e * 1.7 + 1.0).sin(), 0.0) * s * 0.7;
    // The eye moves and keeps looking at the centre of the play plane, so the
    // layers slide against each other without the field itself shifting.
    t.translation = lean.extend(CAM_Z) + jolt;
    t.look_at(jolt * 0.6, Vec3::Y);
    // Slowed time splits the light at the edges of the lens and lets them glow like the breath bar.
    let held = if clock.want_slow { 1.0 } else { 0.0 };
    let want = 0.012 * held + s * 0.01;
    let ease = 1.0 - (-9.0 * dt).exp();
    fringe.intensity += (want - fringe.intensity) * ease;
    // In the dark a trace of it is enough, and more would hide what lurks at the sides.
    let (none, teal) = (Vec3::ZERO, vec3(0.005, 0.20, 0.17) * if theme.0.dark(theme.1) { 0.03 } else { 1.0 });
    rim.intensity += (0.45 + 0.15 * held - rim.intensity) * ease;
    // Low is a narrow rim: the shots to dodge stay as clear as before.
    rim.smoothness += (5.0 - 4.5 * held - rim.smoothness) * ease;
    // The colour waits for the rim to be narrow, or it would flood the picture for a moment.
    rim.color = LinearRgba::from_vec3(none.lerp(teal, ((1.6 - rim.smoothness) / 1.0).clamp(0.0, 1.0))).into();
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn the_whole_play_field_fits_each_landscape_window() {
        for (w, h) in [(1920, 1080), (1440, 900), (2520, 1080), (1136, 640), (1748, 804)] {
            let half = view(w as f32 / h as f32, CAM_Z);
            assert!(half.x >= HALF_W - 0.001 && half.y >= HALF_H - 0.001);
            assert!((half.x - HALF_W).abs().min((half.y - HALF_H).abs()) < 0.001);
        }
    }

    /// Bevy adds drawing passes to the camera for some effects and leaves them there when the effect goes.
    #[test]
    fn fast_graphics_leave_nothing_of_the_high_ones_on_the_camera() {
        let mut world = bevy::ecs::world::World::new();
        world.init_resource::<Theme>();
        let cam = world.spawn(Camera3d::default()).id();
        let sun = world.spawn((KeyLight, DirectionalLight::default())).id();
        let parts = |world: &bevy::ecs::world::World| [cam, sun].map(|e| world.entity(e).archetype().id());
        world.insert_resource(Quality::Fast);
        world.run_system_once(apply_quality).unwrap();
        let fast = parts(&world);
        world.insert_resource(Quality::High);
        world.run_system_once(apply_quality).unwrap();
        assert_ne!(parts(&world), fast);
        world.insert_resource(Quality::Fast);
        world.run_system_once(apply_quality).unwrap();
        assert_eq!(parts(&world), fast);
    }

    /// The mark against shadows once sat on the model alone, where it did nothing.
    #[test]
    fn only_land_with_relief_casts_shadows() {
        let mut app = App::new();
        app.init_resource::<Clock>().init_resource::<Time>().add_plugins(plugin);
        for theme in [World::Living, World::Bionic].into_iter().flat_map(|w| (0..w.regions()).map(move |r| Theme(w, r))) {
            let look = look(theme);
            let strip = strip(&mut app.world_mut().commands(), &look, WorldAssetRoot::default(), 0);
            app.world_mut().flush();
            let root = app.world_mut().spawn(ChildOf(strip)).id();
            let mesh = app.world_mut().spawn((Mesh3d::default(), ChildOf(root))).id();
            app.world_mut().run_schedule(PostUpdate);
            assert_eq!(app.world().entity(mesh).contains::<NotShadowCaster>(), !look.relief, "{}", look.land);
        }
    }
}
