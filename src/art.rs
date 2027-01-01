//! Loading and shared rendering resources: models, PBR materials, meshes.
//!
//! Blender models carry material *names* only. Every "petal" surface in the
//! game therefore shares one GPU material, which keeps draw calls batched and
//! makes hit flashes a simple handle swap.

use std::collections::HashMap;

use bevy::{
    asset::{DependencyLoadState, LoadState, RecursiveDependencyLoadState, RenderAssetUsages, UntypedAssetLoadFailedEvent},
    gltf::{GltfLoaderSettings, GltfMaterialName},
    math::Affine2,
    mesh::VertexAttributeValues,
    image::{ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
};
use half::f16;

use crate::{Screen, burst::Tint, chance, design::Ammo, fx::Paint, nerve::Corona, scene::Theme, sea::{Sea, Swell}, serum::Serum, shield::Membrane, heat::Policy, world::{self, World}};

const MODELS: [&str; 141] = [
    "samara", "seed_dandelion", "seed_burr", "seed_coconut", "seed_hook", "nursery", "clod", "regrowth", "mount_spines", "mount_tail", "mount_hornets", "mount_lance", "burr", "spore", "moth", "dangler", "dart",
    "puffball", "gourd", "bloom", "gun_jungle", "gun_swamp", "gun_water", "gun_desert", "gun_mountain", "gun_trench", "gun_lava", "matron_jungle",
    "matron_swamp", "matron_water", "matron_desert", "matron_mountain", "matron_trench", "lantern", "matron_lava", "limb_vine", "limb_trap", "limb_thread",
    "frostcore", "lid_frost", "lotuscore", "limb_cap", "limb_tentacle", "limb_ribs", "limb_tail", "limb_frost", "limb_stem", "limb_vessel", "bud", "sunmaw", "mawcore", "sac", "stinger", "palecap", "capcore", "lid",
    "puff", "heart", "heartcore", "club", "lotus", "oldbones", "bonecore", "bonecrown", "bonewrist", "bonearm", "boneclaw", "frostbloom", "chainhead", "chainlight", "bell",
    "lure", "lurejaw_left", "lurejaw_right", "nectar", "bignectar",
    "capsule", "pod", "salve", "scab", "valve", "wall_jungle_0", "wall_jungle_1", "wall_swamp_0", "wall_swamp_1",
    "wall_water_0", "wall_water_1", "wall_desert_0", "wall_desert_1", "wall_desert_2", "wall_desert_3", "wall_mountain_0", "wall_mountain_1",
    "wall_trench_0", "wall_trench_1", "edge_trench_0", "edge_trench_1", "edge_trench_2", "wall_lava_0", "wall_lava_1", "land_jungle", "land_swamp", "land_water", "land_desert", "land_mountain", "land_trench",
    "land_lava", "bones_hunter", "bones_longneck", "bones_horned", "bones_plated", "bones_flyer", "bones_swimmer",
    "bg_frill", "bg_ribs", "bg_nest", "bg_shell", "bg_root", "bg_fern", "bg_palm", "bg_vine", "bg_lily", "bg_caps", "bg_coral", "bg_weed",
    "bg_cactus", "bg_skull", "bg_pines", "bg_smoker", "bg_worms", "bg_sunken", "bg_lobe", "bg_vent", "logo",
    // The settings: the heart, the controller and what plays the music.
    "chambers", "handful", "trumpet", "bough",
    // What the healed land holds its gifts in.
    "cradle_0", "cradle_1", "cradle_2",
];
/// The bionic world, from `tools/make_bionic.py`.
const MACHINES: [&str; 73] = [
    "splinter", "half_dandelion", "half_burr", "half_coconut", "half_hook", "mast", "logo_bionic", "gantry", "emitter", "satellite", "plug", "shutter",
    "gun_skin", "gun_mains", "gun_cradle", "gun_works", "gun_mind", "gun_engine",
    "warden_skin", "warden_mains", "warden_cradle", "warden_works", "warden_mind", "warden_engine",
    "unblinking", "lid_iris", "eyecore", "relay", "siphon", "needle", "siphoncore", "canister", "midwife", "forceps", "wombcore", "knuckle",
    "millwheel", "hammer", "millcore", "ingot", "choir", "lid_mask", "choircore", "mouthpiece", "metronome", "pendulum", "enginecore", "bob",
    "limb_cable", "limb_lens", "limb_hose", "limb_strut", "limb_hook", "limb_tooth", "limb_nerve", "limb_plug", "limb_piston",
    "wall_skin_0", "wall_skin_1", "wall_mains_0", "wall_mains_1", "wall_cradle_0", "wall_cradle_1", "wall_works_0", "wall_works_1",
    "wall_mind_0", "wall_mind_1", "wall_engine_0", "wall_engine_1",
    "land_skin", "land_mains", "land_cradle", "land_works",
];
/// The rest of its lands and what stands on them.
const MACHINE_LANDS: [&str; 15] = [
    "land_mind", "land_engine", "bg_trunk", "bg_vents", "bg_graft", "bg_pipes", "bg_sluice", "bg_vat", "bg_racks", "bg_crucible",
    "bg_press", "bg_ganglion", "bg_spire", "bg_gears", "bg_pistons",
];
/// What flies off when something is struck or bursts, `bit_` models, and the surface each of them has. Without one it is
/// a drop, filled with the colour of the burst.
pub const BITS: [(&str, &str); 46] = [
    ("petal", "petal"), ("sunpetal", "petal"), ("bluepetal", "petal"), ("leaf", "petal"), ("ember", "petal"), ("frost", "petal"), ("gill", "petal"), ("wing", "petal"),
    ("samara", "petal"), ("spine", "petal"), ("pip", "petal"), ("tuft", "petal"), ("rind", "chitin"), ("splinter", "bark"), ("twig", "bark"), ("cap", "petal"),
    ("crumb", "pith"), ("drop", ""), ("feeler", "petal"), ("coral", "pith"), ("bone", "bone"), ("sliver", "bone"), ("tooth", "bone"), ("ice", "snow"),
    ("amber", "resin"), ("flint", "rock"), ("snow", "snow"), ("clod", "sand"), ("coal", "lava"), ("gob", "flesh"), ("vessel", "flesh"),
    // Of the machines, from `tools/make_bionic.py`.
    ("plating", "near_plate"), ("scrap", "near_plate"), ("rivet", "near_alloy"), ("cog", "near_alloy"), ("washer", "near_alloy"), ("spring", "near_alloy"),
    ("blade", "near_alloy"), ("needle", "near_alloy"), ("strut", "near_alloy"), ("vane", "near_alloy"), ("wire", "near_cable"), ("chip", "near_lumen"),
    ("lamp", "near_glow_signal"), ("skin", "near_hide"), ("glass", ""),
];
/// Painted by `tools/make_pictures.py`: the gifts, the upgrades, the old tree's rings, the hollow with each of its keepers, and the settings.
const PICTURES: [&str; 58] = [
    "sign_heart", "sign_hurt", "sign_wing", "sign_thorn", "sign_volley", "sign_lungs", "sign_again", "sign_frost", "sign_flame", "sign_comet", "sign_flower", "sign_drop", "sign_seed", "sign_spike", "sign_star",
    "sign_eye", "sign_fern", "sign_beat", "sign_note", "sign_call", "sign_record", "sign_shell", "sign_mouse", "sign_finger", "sign_keys", "sign_pad", "sign_go",
    "bark", "bitter", "lungs", "blood", "nerves", "tooth", "bones", "snail", "spores",
    "thorns", "spines", "backthorn", "hornets", "lance", "burrs", "bomb", "husk", "sap", "breath", "repair", "life", "nectar", "rings",
    "hollow_grafter", "hollow_widow", "hollow_bonesetter", "hollow_leech",
    "hollow_roots", "cap", "bead", "way",
];

pub(crate) fn models() -> impl Iterator<Item = &'static str> {
    MODELS.iter().chain(&MACHINES).chain(&MACHINE_LANDS).copied().chain(crate::design::FLIERS.iter().map(|f| f.machine))
}

fn pictures() -> impl Iterator<Item = &'static str> {
    PICTURES.into_iter().chain(WORLDS).chain(World::ALL.into_iter().flat_map(World::route).flat_map(|r| [r.drop, r.covers[0], r.covers[1]]))
}

/// One for each world, on the title screen.
const WORLDS: [&str; 2] = ["world_living", "world_bionic"];
/// Surface name, wetness and how much light bleeds through from behind.
const SURFACES: [(&str, f32, f32); 13] = [
    ("bark", 0.0, 0.0), ("moss", 0.0, 0.0), ("flesh", 0.6, 0.0), ("petal", 0.10, 0.12), ("chitin", 0.6, 0.0),
    ("pith", 0.1, 0.05), ("resin", 0.7, 0.0), ("sand", 0.0, 0.0), ("rock", 0.0, 0.0), ("snow", 0.0, 0.0),
    ("bone", 0.0, 0.0), ("water", 0.0, 0.0), ("lava", 0.0, 0.0),
];
/// The same for the bionic world: hull plates, raw metal, pale skin with metal under it, ribbed cable, and plates with light running through them.
const MACHINED: [(&str, f32, f32); 5] = [("plate", 0.25, 0.0), ("alloy", 0.35, 0.0), ("hide", 0.45, 0.10), ("cable", 0.30, 0.0), ("lumen", 0.30, 0.0)];
/// Each of them twice more: for what flies, and for the land.
const DEPTHS: [(&str, &str, &str); 5] =
    [("plate", "near_plate", "deep_plate"), ("alloy", "near_alloy", "deep_alloy"), ("hide", "near_hide", "deep_hide"), ("cable", "near_cable", "deep_cable"), ("lumen", "near_lumen", "deep_lumen")];

const GLANDS: [(&str, Glow); 8] = [("glow_amber", Glow::Amber), ("glow_teal", Glow::Teal), ("glow_ruby", Glow::Ruby), ("glow_moon", Glow::Moon), ("glow_violet", Glow::Violet), ("glow_signal", Glow::Signal), ("near_glow_signal", Glow::Signal), ("deep_glow_signal", Glow::Signal)];

/// The light of each region of the bionic world on what flies there and is to be dodged. It is paler than `accent`, to be seen on its own ground.
const SPARKS: [[f32; 3]; crate::catalogue::BIONIC.len()] = [[0.55, 1.0, 0.10], [1.0, 0.52, 0.46], [0.52, 1.0, 0.92], [1.0, 0.76, 0.32], [0.90, 0.72, 1.0], [0.78, 0.92, 1.0]];

/// The sea above the reef, and the net of light on it.
const SEA: Color = Color::srgba(0.0, 0.50, 0.66, 0.60);
const GLINT: f32 = 2.6;

/// Emissive palette. Amber is yours, ruby and violet are theirs. Signal belongs to the bionic world and changes with its regions.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Glow {
    Amber,
    Teal,
    Ruby,
    Moon,
    Violet,
    Signal,
}

impl Glow {
    pub const ALL: [Glow; 6] = [Glow::Amber, Glow::Teal, Glow::Ruby, Glow::Moon, Glow::Violet, Glow::Signal];

    pub fn rgb(self) -> LinearRgba {
        match self {
            Glow::Amber => LinearRgba::rgb(1.0, 0.42, 0.07),
            Glow::Teal => LinearRgba::rgb(0.06, 0.85, 0.72),
            Glow::Ruby => LinearRgba::rgb(1.0, 0.05, 0.07),
            Glow::Moon => LinearRgba::rgb(0.45, 0.66, 1.0),
            Glow::Violet => LinearRgba::rgb(0.72, 0.12, 1.0),
            Glow::Signal => world::accent(0),
        }
    }
}

#[derive(Resource)]
#[cfg_attr(test, derive(Default))]
pub struct Art {
    models: HashMap<&'static str, Handle<WorldAsset>>,
    pictures: HashMap<&'static str, Handle<Image>>,
    materials: HashMap<&'static str, Handle<StandardMaterial>>,
    textures: Vec<Handle<Image>>,
    glows: HashMap<Glow, Handle<StandardMaterial>>,
    pub flash: Handle<StandardMaterial>,
    /// A body on its way down.
    pub dead: Handle<StandardMaterial>,
    /// What flies off, and for each [`Tint`] what fills a drop and what glowing dust is made of.
    bits: HashMap<&'static str, Handle<Mesh>>,
    juices: Vec<Handle<StandardMaterial>>,
    motes: Vec<Handle<StandardMaterial>>,
    /// What bursts are drawn with, on [`Art::square`].
    pub paint: Handle<Paint>,
    /// Scrolling liquids: clear water, bog water and molten rock.
    pub water: Handle<StandardMaterial>,
    pub reef: Handle<StandardMaterial>,
    /// The same sea in a cheaper way, on a phone.
    pub sea: Option<Handle<Sea>>,
    pub bog: Handle<StandardMaterial>,
    pub magma: Handle<StandardMaterial>,
    /// What runs in the channels of the bionic world, in the colour of the region.
    pub serum: Handle<Serum>,
    pub cloud: Handle<StandardMaterial>,
    pub bolt: Handle<Mesh>,
    /// Unit beam along Y; the laser scales it.
    pub ray: Handle<Mesh>,
    pub orb: Handle<Mesh>,
    /// What enemies throw, as it was modelled, what the machines throw in the light of the region, and what all of it is made of.
    foes: HashMap<&'static str, Handle<Mesh>>,
    lit: HashMap<&'static str, Handle<Mesh>>,
    ember: Handle<StandardMaterial>,
    /// Around whoever keeps the time for a wave.
    pub ring: Handle<Mesh>,
    pub sphere: Handle<Mesh>,
    /// The shield's skin.
    pub membrane: Handle<Membrane>,
    /// The light around a daring ship, and the square it is drawn on.
    pub corona: Handle<Corona>,
    pub square: Handle<Mesh>,
    pub studio: Handle<Image>,
    /// What the bionic world reflects: a dark hall with long cold lamps.
    pub hall: Handle<Image>,
}

impl Art {
    /// Let the flight systems use the real model names without opening a window.
    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self {
            models: models().map(|name| (name, Handle::default())).collect(),
            foes: Ammo::MODELS.iter().chain(&Ammo::MACHINES).map(|&name| (name, Handle::default())).collect(),
            glows: Glow::ALL.map(|g| (g, Handle::default())).into(),
            ..default()
        }
    }

    pub fn model(&self, name: &str) -> WorldAssetRoot {
        WorldAssetRoot(self.models.get(name).unwrap_or_else(|| panic!("unknown model {name}")).clone())
    }

    pub fn picture(&self, name: &str) -> Handle<Image> {
        self.pictures.get(name).unwrap_or_else(|| panic!("unknown picture {name}")).clone()
    }

    /// The body of an enemy's shot.
    pub fn foe(&self, a: Ammo) -> (Mesh3d, MeshMaterial3d<StandardMaterial>) {
        let mesh = self.lit.get(a.model()).unwrap_or_else(|| &self.foes[a.model()]);
        (Mesh3d(mesh.clone()), MeshMaterial3d(self.ember.clone()))
    }

    /// A piece of something, by its name in [`BITS`].
    pub fn bit(&self, name: &str, tint: Tint) -> (Handle<Mesh>, Handle<StandardMaterial>) {
        let surface = BITS.iter().find(|b| b.0 == name).map_or("", |b| b.1);
        let mesh = self.bits.get(name).unwrap_or_else(|| panic!("unknown piece {name}")).clone();
        (mesh, self.materials.get(surface).unwrap_or(&self.juices[tint.row()]).clone())
    }

    pub fn mote(&self, tint: Tint) -> Handle<StandardMaterial> {
        self.motes[tint.row()].clone()
    }

    /// Gives everything that glows in the bionic world the colour of a region.
    pub fn tune(&self, mats: &mut Assets<StandardMaterial>, serums: &mut Assets<Serum>, region: usize) {
        let c = world::accent(region);
        for (name, light) in [("lumen", 4.0), ("near_lumen", 6.0), ("deep_lumen", 0.7)] {
            if let Some(mut m) = mats.get_mut(&self.materials[name]) {
                m.emissive = c * light;
            }
        }
        for (name, body, light) in [("glow_signal", 1.0, 1.6), ("near_glow_signal", 1.0, 3.2), ("deep_glow_signal", 0.35, 0.16)] {
            if let Some(mut m) = mats.get_mut(&self.materials[name]) {
                (m.base_color, m.emissive) = (Color::linear_rgb(c.red * body, c.green * body, c.blue * body), c * light);
            }
        }
        if let Some(mut m) = mats.get_mut(&self.glows[&Glow::Signal]) {
            m.emissive = c * 11.0;
        }
        if let Some(mut m) = serums.get_mut(&self.serum) {
            m.base.base_color = Color::linear_rgba(c.red * 0.16, c.green * 0.16, c.blue * 0.16, 0.82);
            m.base.emissive = c * 0.10;
        }
    }

    pub fn glow(&self, g: Glow) -> MeshMaterial3d<StandardMaterial> {
        MeshMaterial3d(self.glows[&g].clone())
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(PreStartup, load)
        .add_systems(Update, (finish_loading.run_if(in_state(Screen::Loading)), relight.run_if(not(in_state(Screen::Loading)))))
        // Scenes are instantiated after Update; dress them before they are drawn.
        .add_systems(PostUpdate, (share_materials, find_moving_parts));
}

fn load(
    mut commands: Commands,
    server: Res<AssetServer>,
    policy: Res<Policy>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut skins: ResMut<Assets<Membrane>>,
    mut lights: ResMut<Assets<Corona>>,
    mut paints: ResMut<Assets<Paint>>,
    mut seas: ResMut<Assets<Sea>>,
    mut serums: ResMut<Assets<Serum>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut textures = vec![];
    let mut texture = |path: String, srgb: bool| {
        let h: Handle<Image> = server
            .load_builder()
            .with_settings(move |s: &mut ImageLoaderSettings| {
                s.is_srgb = srgb;
                s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::Repeat,
                    address_mode_v: ImageAddressMode::Repeat,
                    mag_filter: ImageFilterMode::Linear,
                    min_filter: ImageFilterMode::Linear,
                    mipmap_filter: ImageFilterMode::Linear,
                    anisotropy_clamp: 8,
                    ..default()
                });
            })
            .load(path);
        textures.push(h.clone());
        h
    };

    let mut materials = HashMap::new();
    for (name, wet, sheer) in SURFACES.into_iter().chain(MACHINED) {
        let orm = texture(format!("textures/{name}_orm.png"), false);
        let lit = matches!(name, "lava" | "lumen");
        materials.insert(
            name,
            mats.add(StandardMaterial {
                base_color_texture: Some(texture(format!("textures/{name}_c.png"), true)),
                normal_map_texture: Some(texture(format!("textures/{name}_n.png"), false)),
                occlusion_texture: Some(orm.clone()),
                metallic_roughness_texture: Some(orm),
                metallic: 1.0,
                // Wet skin is a smoother surface, not a varnish on top of it.
                perceptual_roughness: 1.0 - 0.45 * wet,
                // Light from behind is worked out for every pixel, however little shines through. That took a phone a twelfth of each frame.
                diffuse_transmission: if policy.compact { 0.0 } else { sheer },
                emissive: if lit { LinearRgba::rgb(3.6, 3.6, 3.6) } else { LinearRgba::BLACK },
                emissive_texture: lit.then(|| texture(format!("textures/{name}_e.png"), true)),
                ..default()
            }),
        );
    }
    // The machine is one grey. Its land stays dark and nearly unlit, so that what flies over it stands out.
    for (name, near, deep) in DEPTHS {
        for (to, shade) in [(near, 1.75), (deep, if name == "hide" { 0.26 } else { 0.42 })] {
            let mut m = mats.get(&materials[name]).cloned().unwrap_or_default();
            m.base_color = Color::linear_rgb(shade, shade, shade);
            if to == near {
                m.metallic = 0.55;
            }
            materials.insert(to, mats.add(m));
        }
    }
    let molten = mats.get(&materials["lava"]).cloned().unwrap_or_default();
    let ripples = mats.get(&materials["water"]).cloned().unwrap_or_default();
    let liquid = |tint: Color| StandardMaterial {
        base_color: tint,
        metallic: 0.0,
        reflectance: 0.55,
        alpha_mode: AlphaMode::Blend,
        uv_transform: Affine2::from_scale(vec2(3.0, 3.0)),
        ..ripples.clone()
    };
    let caustic = texture("textures/caustic.png".into(), true);
    let mist = texture("textures/mist.png".into(), true);
    let pictures = pictures().map(|p| (p, texture(format!("pictures/{p}.png"), true))).collect();
    let mut glows = HashMap::new();
    for g in Glow::ALL {
        let strength = if g == Glow::Ruby || g == Glow::Violet { 13.0 } else { 9.0 };
        glows.insert(g, mats.add(StandardMaterial { base_color: Color::BLACK, emissive: g.rgb() * strength, perceptual_roughness: 0.4, ..default() }));
    }
    for (name, g) in GLANDS {
        // Glands keep their form: lit and glossy, with an inner light rather than a flat glare.
        let c = g.rgb();
        let gland = StandardMaterial {
            base_color: Color::linear_rgb(c.red, c.green, c.blue),
            emissive: c * 1.5,
            perceptual_roughness: 0.22,
            ..default()
        };
        materials.insert(name, mats.add(gland));
    }
    let mut tinted = |body: f32, light: f32| -> Vec<_> {
        Tint::all()
            .map(|t| {
                let c = LinearRgba::from_vec3(t.rgb()[1]);
                mats.add(StandardMaterial { base_color: (c * body).into(), emissive: c * light, perceptual_roughness: 0.18, ..default() })
            })
            .into()
    };
    let (juices, motes) = (tinted(1.0, 0.7), tinted(0.0, 7.0));

    commands.insert_resource(Art {
        models: models().map(|m| (m, model_asset(&server, m, GltfAssetLabel::Scene(0))))
            .collect(),
        pictures,
        water: mats.add(liquid(Color::srgba(0.05, 0.42, 0.44, 0.55))),
        sea: policy.compact.then(|| seas.add(Sea { swell: Swell { tint: SEA.into(), shift: Vec2::ZERO, scale: 3.0, glint: GLINT }, net: caustic.clone() })),
        reef: {
            let sea = mats.add(liquid(SEA));
            if let Some(mut m) = mats.get_mut(&sea) {
                // Sun glare on the ripples would drown the colour; the light net carries it instead.
                m.normal_map_texture = None;
                m.base_color_texture = None;
                m.reflectance = 0.1;
                m.emissive = LinearRgba::rgb(GLINT, GLINT, GLINT);
                m.emissive_texture = Some(caustic);
            }
            sea
        },
        bog: mats.add(liquid(Color::srgba(0.10, 0.115, 0.045, 0.90))),
        serum: serums.add(Serum { base: liquid(Color::srgba(0.05, 0.30, 0.05, 0.82)), extension: default() }),
        magma: mats.add(StandardMaterial { uv_transform: Affine2::from_scale(vec2(6.0, 6.0)), emissive: LinearRgba::rgb(2.4, 1.7, 1.4), ..molten }),
        cloud: mats.add(StandardMaterial {
            base_color_texture: Some(mist),
            unlit: true,
            fog_enabled: false,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        materials,
        textures,
        glows,
        juices,
        motes,
        bits: BITS.iter().map(|b| (b.0, only_mesh(&server, &format!("bit_{}", b.0)))).collect(),
        paint: paints.add(Paint::default()),
        flash: mats.add(StandardMaterial { base_color: Color::WHITE, emissive: LinearRgba::rgb(1.2, 1.0, 0.8), ..default() }),
        dead: mats.add(StandardMaterial { base_color: Color::linear_rgb(0.05, 0.036, 0.03), perceptual_roughness: 1.0, reflectance: 0.1, ..default() }),
        bolt: meshes.add(Capsule3d::new(0.095, 0.62)),
        ray: meshes.add(Cylinder::new(1.0, 1.0)),
        orb: meshes.add(Sphere::new(0.24).mesh().ico(3).expect("valid subdivision")),
        // Only their meshes: a scene for every shot would cost far more than the shot.
        foes: Ammo::MODELS.into_iter().chain(Ammo::MACHINES).map(|name| (name, only_mesh(&server, &format!("shot_{name}")))).collect(),
        lit: Ammo::MACHINES.into_iter().map(|name| (name, meshes.reserve_handle())).collect(),
        ember: mats.add(StandardMaterial { base_color: LinearRgba::rgb(3.4, 3.4, 3.4).into(), unlit: true, fog_enabled: false, ..default() }),
        ring: meshes.add(Torus::new(0.94, 1.0)),
        sphere: meshes.add(Sphere::new(1.0).mesh().ico(5).expect("valid subdivision")),
        membrane: skins.add(Membrane::default()),
        corona: lights.add(Corona::default()),
        square: meshes.add(Rectangle::new(2.0, 2.0)),
        studio: images.add(cubemap(128, Vec3::new(0.16, 0.17, 0.14), Vec3::new(0.52, 0.62, 0.70), [
            (Vec3::new(0.35, 0.75, 0.55), 0.80, 0.93, [5.2, 4.4, 3.4]),  // warm key
            (Vec3::new(-0.85, 0.10, 0.50), 0.86, 0.96, [0.9, 2.6, 3.4]), // teal strip
            (Vec3::new(0.80, -0.45, 0.35), 0.88, 0.97, [3.2, 1.5, 0.5]), // amber kicker
            (Vec3::new(-0.15, -0.80, 0.55), 0.90, 0.98, [0.8, 0.9, 1.9]),
            (Vec3::new(0.05, 0.12, 1.00), 0.93, 0.995, [1.5, 1.5, 1.7]), // what flat faces see
            (Vec3::new(-0.40, 0.55, 0.75), 0.965, 0.985, [3.6, 3.4, 3.2]),
        ])),
        hall: images.add(cubemap(128, Vec3::new(0.10, 0.11, 0.12), Vec3::new(0.40, 0.46, 0.50), [
            (Vec3::new(0.35, 0.75, 0.55), 0.90, 0.95, [5.6, 6.0, 6.2]),  // cold key, with a hard edge
            (Vec3::new(-0.80, 0.30, 0.52), 0.93, 0.96, [3.0, 3.9, 4.4]), // two lamps side by side
            (Vec3::new(-0.62, 0.52, 0.58), 0.96, 0.98, [3.0, 3.9, 4.4]),
            (Vec3::new(0.80, -0.45, 0.35), 0.90, 0.96, [2.2, 1.5, 1.1]), // the last warm corner
            (Vec3::new(0.05, 0.12, 1.00), 0.92, 0.995, [1.3, 1.4, 1.5]),
            (Vec3::new(-0.20, -0.80, 0.55), 0.92, 0.97, [0.9, 1.2, 1.5]),
        ])),
    });
}

/// For what flies by the hundred: a scene for every shot would cost far more than the shot.
fn only_mesh(server: &AssetServer, name: &str) -> Handle<Mesh> {
    model_asset(server, name, GltfAssetLabel::Primitive { mesh: 0, primitive: 0 })
}

fn mesh_usage(name: &str) -> RenderAssetUsages {
    // Relighting needs the original vertex colours again on every change of region.
    if name.starts_with("shot_") { RenderAssetUsages::default() } else { RenderAssetUsages::RENDER_WORLD }
}

fn model_asset<A: Asset>(server: &AssetServer, name: &str, label: GltfAssetLabel) -> Handle<A> {
    let usage = mesh_usage(name);
    server.load_builder().with_settings(move |s: &mut GltfLoaderSettings| s.load_meshes = usage)
        .load(label.from_asset(format!("models/{name}.glb")))
}

/// Whatever is grey glows in the light of the region, and is almost white where it is brightest. Skin, meat and iron keep their colours.
fn spark(c: [f32; 4], light: [f32; 3]) -> [f32; 4] {
    let most = c[0].max(c[1]).max(c[2]);
    if most - c[0].min(c[1]).min(c[2]) > 0.02 * most {
        return c;
    }
    let hot = ((most - 0.94) / 0.06).clamp(0.0, 1.0) * 0.35;
    let [r, g, b] = light.map(|l| most * (l + (1.0 - l) * hot));
    [r, g, b, c[3]]
}

/// Gives the shots of the machines the light of the region they are in.
fn relight(art: Res<Art>, theme: Res<Theme>, mut meshes: ResMut<Assets<Mesh>>, mut done: Local<Option<usize>>) {
    let region = theme.0.region(theme.1).slot;
    if theme.0 == World::Living || *done == Some(region) {
        return;
    }
    for (name, lit) in &art.lit {
        let Some(mut mesh) = meshes.get(&art.foes[name]).cloned() else { continue };
        if let Some(VertexAttributeValues::Float32x4(colours)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
            colours.iter_mut().for_each(|c| *c = spark(*c, SPARKS[region]));
        }
        if let Err(e) = meshes.insert(lit, mesh) {
            error!("{name} stays dark: {e}");
        }
    }
    *done = Some(region);
}

fn ready(states: Option<(LoadState, DependencyLoadState, RecursiveDependencyLoadState)>) -> Result<bool, std::sync::Arc<bevy::asset::AssetLoadError>> {
    match states {
        Some((LoadState::Loaded, DependencyLoadState::Loaded, RecursiveDependencyLoadState::Loaded)) => Ok(true),
        Some((LoadState::Failed(e), _, _) | (_, DependencyLoadState::Failed(e), _) | (_, _, RecursiveDependencyLoadState::Failed(e))) => Err(e),
        _ => Ok(false),
    }
}

fn finish_loading(
    art: Res<Art>,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut next: ResMut<NextState<Screen>>,
    opts: Res<crate::Options>,
    mut errors: MessageReader<UntypedAssetLoadFailedEvent>,
    mut failed: Local<bool>,
    mut label: Query<&mut Text, With<crate::ui::LoadingLabel>>,
    mut exit: MessageWriter<AppExit>,
) {
    if *failed {
        return;
    }
    let models = art.models.values().map(|h| h.id().untyped());
    let textures = art.textures.iter().map(|h| h.id().untyped());
    let meshes = art.foes.values().chain(art.bits.values()).map(|h| h.id().untyped());
    // A missing file may fail before the loader has made the requested scene or primitive label.
    let mut failure = errors.read().find(|e| e.path.path().starts_with("models")).map(|e| format!("{}: {}", e.path, e.error));
    let mut loaded = true;
    for id in models.chain(textures).chain(meshes) {
        match ready(server.get_load_states(id)) {
            Ok(done) => loaded &= done,
            Err(e) => {
                let key = server.get_path(id).map(|p| p.to_string()).unwrap_or_else(|| format!("{id:?}"));
                failure = Some(format!("{key}: {e}"));
                break;
            }
        }
    }
    if let Some(reason) = failure {
        *failed = true;
        error!("Cannot load {reason}");
        if let Ok(mut label) = label.single_mut() {
            **label = "Some artwork could not load.\nRestore the game files and reopen Diastole.".into();
        }
        if opts.unattended() {
            exit.write(AppExit::from_code(1));
        }
    } else if loaded {
        for h in &art.textures {
            if let Some(mut img) = images.get_mut(h) {
                finish_texture(&mut img);
            }
        }
        // A material whose pictures were there early still holds them without the smaller sizes, and would sparkle.
        // Walking over them this way has all of them made anew.
        mats.iter_mut().for_each(|_| {});
        next.set(Screen::Title);
    }
}

fn finish_texture(img: &mut Image) {
    add_mips(img);
    // Only the renderer needs the pixels once the chain is complete.
    img.asset_usage = RenderAssetUsages::RENDER_WORLD;
}

/// PNGs carry no mip chain, so distant ground would shimmer. Box-filter one here.
fn add_mips(img: &mut Image) {
    let (mut w, mut h) = (img.width() as usize, img.height() as usize);
    let Some(data) = img.data.as_mut() else { return };
    if data.len() != w * h * 4 || img.texture_descriptor.mip_level_count > 1 {
        return;
    }
    let (mut start, mut levels) = (0, 1);
    while w > 1 && h > 1 {
        let (nw, nh) = (w / 2, h / 2);
        let mut out = Vec::with_capacity(nw * nh * 4);
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let at = |dx: usize, dy: usize| data[start + ((y * 2 + dy) * w + x * 2 + dx) * 4 + c] as u32;
                    out.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
                }
            }
        }
        start += w * h * 4;
        data.extend(out);
        (w, h, levels) = (nw, nh, levels + 1);
    }
    img.texture_descriptor.mip_level_count = levels;
}

/// A sky as a cubemap, from below to above, with lamps in it: direction, where each begins and is full, and its light.
/// It lights the scene and is what wet and metal surfaces reflect.
fn cubemap(size: u32, below: Vec3, above: Vec3, boxes: [(Vec3, f32, f32, [f32; 3]); 6]) -> Image {
    let mut data = Vec::with_capacity((size * size * 6 * 8) as usize);
    for face in 0..6 {
        for y in 0..size {
            for x in 0..size {
                let u = (x as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let v = (y as f32 + 0.5) / size as f32 * 2.0 - 1.0;
                let d = match face {
                    0 => Vec3::new(1.0, -v, -u),
                    1 => Vec3::new(-1.0, -v, u),
                    2 => Vec3::new(u, 1.0, v),
                    3 => Vec3::new(u, -1.0, -v),
                    4 => Vec3::new(u, -v, 1.0),
                    _ => Vec3::new(-u, -v, -1.0),
                }
                .normalize();
                let up = d.y * 0.5 + 0.5;
                let mut c = below.lerp(above, up);
                for (dir, lo, hi, rgb) in boxes {
                    let t = ((d.dot(dir.normalize()) - lo) / (hi - lo)).clamp(0.0, 1.0);
                    c += Vec3::from(rgb) * (t * t * (3.0 - 2.0 * t));
                }
                for ch in [c.x, c.y, c.z, 1.0] {
                    data.extend(f16::from_f32(ch).to_le_bytes());
                }
            }
        }
    }
    let mut img = Image::new(
        Extent3d { width: size, height: size, depth_or_array_layers: 6 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    img
}

fn share_materials(
    art: Res<Art>,
    mut q: Query<(&GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>), Added<GltfMaterialName>>,
) {
    for (name, mut mat) in &mut q {
        match art.materials.get(name.0.as_str()) {
            Some(shared) => mat.0 = shared.clone(),
            None => warn!("model uses unknown material {:?}", name.0),
        }
    }
}

/// Continuous rotation about local Z, in radians per second.
#[derive(Component)]
pub struct Spin(pub f32);

/// Beating about local Y: signed rate in radians per second.
#[derive(Component)]
pub struct Flap(pub f32);

/// Slow rocking about local Z from a resting pose, each at its own phase.
#[derive(Component)]
pub struct Sway {
    pub rate: f32,
    pub phase: f32,
    pub rest: Quat,
}

/// Breathing in scale.
#[derive(Component)]
pub struct Pulse {
    pub rate: f32,
    pub phase: f32,
}

/// Reads the `spin_`, `flap_`, `sway_` and `pulse_<rate>_*` node names set in Blender.
fn find_moving_parts(mut commands: Commands, q: Query<(Entity, &Name, &Transform), (Added<Name>, Without<Mesh3d>)>) {
    for (e, name, t) in &q {
        let mut parts = name.split('_');
        let (Some(verb), Some(Ok(rate))) = (parts.next(), parts.next().map(str::parse::<f32>)) else { continue };
        match verb {
            "spin" => commands.entity(e).insert(Spin(rate * std::f32::consts::TAU)),
            "flap" => commands.entity(e).insert(Flap(rate * std::f32::consts::TAU)),
            // Position gives every petal of a flower a different phase.
            "sway" => commands.entity(e).insert(Sway { rate: rate * std::f32::consts::TAU, phase: t.translation.x * 1.7 + t.translation.y * 2.3, rest: t.rotation }),
            "pulse" => commands.entity(e).insert(Pulse { rate: rate * std::f32::consts::TAU, phase: chance::f32() * 6.0 }),
            _ => continue,
        };
    }
}

#[cfg(test)]
mod generated;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_grey_takes_the_light_of_the_region() {
        let light = SPARKS[1];
        assert_eq!(spark([0.44, 0.35, 0.28, 1.0], light), [0.44, 0.35, 0.28, 1.0], "skin");
        assert_eq!(spark([0.050, 0.058, 0.074, 1.0], light), [0.050, 0.058, 0.074, 1.0], "iron");
        assert_eq!(spark([0.5, 0.5, 0.5, 1.0], light), [0.5, 0.26, 0.23, 1.0]);
        assert!(spark([1.0; 4], light)[1] > light[1], "the brightest is almost white");
        assert_eq!(spark([0.0, 0.0, 0.0, 1.0], light), [0.0, 0.0, 0.0, 1.0], "a pupil");
    }

    #[test]
    fn only_shot_sources_keep_their_mesh_data_and_textures_get_mips_before_upload() {
        for model in models().chain(["bit_shell"]) {
            assert_eq!(mesh_usage(model), RenderAssetUsages::RENDER_WORLD);
        }
        for name in Ammo::MACHINES {
            assert!(mesh_usage(&format!("shot_{name}")).contains(RenderAssetUsages::MAIN_WORLD));
        }
        let mut image = Image::new_fill(Extent3d { width: 4, height: 4, ..default() }, TextureDimension::D2, &[17; 4], TextureFormat::Rgba8UnormSrgb, default());
        finish_texture(&mut image);
        assert_eq!(image.texture_descriptor.mip_level_count, 3);
        assert_eq!(image.data.unwrap(), vec![17; (16 + 4 + 1) * 4]);
        assert_eq!(image.asset_usage, RenderAssetUsages::RENDER_WORLD);
    }

    #[test]
    fn a_slow_dependency_can_finish_but_a_failed_one_never_waits() {
        use bevy::asset::{AssetLoadError, DependencyLoadState as Direct, LoadState as Root, RecursiveDependencyLoadState as Tree};
        let error = std::sync::Arc::new(AssetLoadError::EmptyPath("missing".into()));
        assert!(!ready(None).unwrap());
        assert!(!ready(Some((Root::Loaded, Direct::Loaded, Tree::Loading))).unwrap());
        assert!(ready(Some((Root::Loaded, Direct::Loaded, Tree::Loaded))).unwrap());
        for states in [
            (Root::Failed(error.clone()), Direct::NotLoaded, Tree::NotLoaded),
            (Root::Loaded, Direct::Failed(error.clone()), Tree::Loading),
            (Root::Loaded, Direct::Loaded, Tree::Failed(error.clone())),
        ] {
            assert!(std::sync::Arc::ptr_eq(&ready(Some(states)).unwrap_err(), &error));
        }
    }

    #[test]
    fn every_file_is_there() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let models = models().map(|m| format!("models/{m}.glb"));
        let small = BITS.iter().map(|b| format!("models/bit_{}.glb", b.0)).chain(Ammo::MODELS.iter().chain(&Ammo::MACHINES).map(|m| format!("models/shot_{m}.glb")));
        for file in models.chain(small).chain(pictures().map(|p| format!("pictures/{p}.png"))) {
            assert!(assets.join(&file).exists(), "{file} is missing. The scripts in tools make it.");
        }
    }
}
