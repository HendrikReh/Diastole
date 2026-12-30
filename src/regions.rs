//! The overview: every region of a world in a drop on one branch, the land and the boss of the chosen one behind it, and the way straight into it.

use std::f32::consts::TAU;

use bevy::{
    asset::RenderAssetUsages,
    ecs::system::SystemParam,
    light::NotShadowCaster,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::{
    simulation::Pending,
    Options, Screen,
    art::Art,
    audio::Sfx,
    bindings,
    boss::{self, SpawnBoss},
    burst,
    controls::Controls,
    design::{HALF_H, ITEMS, Loadout, REGIONS, TRENCH, head_start},
    fx::{Boom, What},
    play::{NUMERALS, Run},
    progress::Progress,
    scene::{Lead, Theme},
    settings::Settings,
    touch::Fingers,
    shop::picture,
    ui::{DIM, GLASS, HONEY, IVORY, LINE, Mouse, Panel, Row, TEAL, clear, text},
    voice::Say,
    world::World,
};

/// How high the branch lies, and half the height of a drop that nobody has chosen.
const BRANCH: f32 = -4.1;
const HALF: f32 = 2.35;
/// Width of a drop's picture for its height, and how far above its middle it hangs, in parts of its half height. Both follow from
/// the camera in `drop` in tools/make_pictures.py.
const SHAPE: f32 = 0.8;
const TIP: f32 = 0.95;
/// How much larger the chosen one is.
const GROWN: f32 = 0.40;
/// The cursor has to rest this long before the land behind it changes. Whoever runs along the branch does not wait for every land.
const REST: f32 = 0.20;
/// Seconds it takes to go dark, and to become light again.
const DUSK: f32 = 0.14;
const DAWN: f32 = 0.75;
/// Seconds from the choice until the flight begins.
const LEAVE: f32 = 1.05;
/// Quieter than the rest, but still easy to read above sand and coral.
const FAINT: Color = Color::srgba(0.94, 0.90, 0.80, 0.74);
/// Lines of the menu besides the drops, which count from 0.
const FLY: usize = 100;
const OTHER: usize = 101;
const BACK: usize = 102;
const DIGITS: [KeyCode; REGIONS] = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7];

/// What each region is like, in a sentence.
const LIVING: [&str; REGIONS] = [
    "Ferns and lianas above a floor nobody has seen.",
    "Black water, and round pads that are older than the trees.",
    "Coral as far as you can see. The world breathes here.",
    "Whatever lived here was large. Some of it still moves.",
    "Snow on the walls and clouds right below you.",
    "No daylight has ever come down here. Bring your own.",
    "The crust is thin. The heart is close.",
];
const BIONIC: [&str; 6] = [
    "Plates as far as you can see. The skin between them still feels.",
    "Pipes as wide as rivers, and all of them carry the same red.",
    "Rows of glass. Everything in them is asleep.",
    "What does not fit is melted down here, day and night.",
    "It thinks with everybody who came before you. Fly quietly.",
    "Every beat in this world is made here. You can end that.",
];

#[derive(Resource, Default)]
struct Chart {
    /// The chosen region. The next visit begins there.
    at: usize,
    titles: Vec<String>,
    /// Seconds since the screen opened and since the cursor moved.
    age: f32,
    rest: f32,
    /// How much the line that says how regions open still shines, because somebody knocked at a closed one.
    knock: f32,
    /// What the pointer was over last.
    under: Option<usize>,
    /// Seconds since the player chose to fly.
    go: Option<f32>,
    /// What lies behind the branch now, and how dark it is while that changes.
    shown: Option<Theme>,
    veil: f32,
    dirty: bool,
}

/// Everything here that is not writing.
#[derive(Component)]
struct Scenery;
/// A branch with the drops of one world, how old it is, and since when it sinks.
#[derive(Component)]
struct Branch {
    world: World,
    age: f32,
    gone: Option<f32>,
}
/// A node of a branch that has its drop.
#[derive(Component)]
struct Hung;
#[derive(Component)]
struct Drop {
    world: World,
    region: usize,
    /// From 0 to 1, how much it is the chosen one.
    look: f32,
    /// It swings when it is chosen: angle and speed.
    swing: Vec2,
    paint: [Handle<StandardMaterial>; 2],
    light: Handle<StandardMaterial>,
}
#[derive(Component)]
struct Halo;
/// The ship is the cursor. It flies from drop to drop.
#[derive(Component)]
struct Scout {
    world: World,
    vel: Vec2,
}
/// Where the boss shows itself.
#[derive(Component)]
struct Stand {
    age: f32,
    home: Vec3,
}
/// Makes the ground dark enough for the writing, and goes with it.
#[derive(Component)]
struct Shade;
/// Hides the land while it changes.
#[derive(Component)]
struct Veil;
/// The name below a drop, and the field around it that can be clicked.
#[derive(Component)]
struct Tag(usize);
#[derive(Component)]
struct Field(usize);
/// Slides in when another region is chosen, a little later for each line.
#[derive(Component)]
struct Slide(f32);
#[derive(Component)]
struct Note;

pub fn plugin(app: &mut App) {
    app.init_resource::<Chart>()
        .add_systems(OnEnter(Screen::Regions), open)
        .add_systems(OnExit(Screen::Regions), (clear::<Panel>, clear::<Scenery>))
        .add_systems(Update, (choose, behind, hang, sway, scout, stand, show, follow, slide).chain().run_if(in_state(Screen::Regions)));
}

/// Where a flight leads back to: whoever has chosen a region wants to try it again, or the next one.
pub fn home(run: &Run) -> Screen {
    if run.chosen() { Screen::Regions } else { Screen::Title }
}

pub fn about(world: World, region: usize) -> &'static str {
    match world {
        World::Living => LIVING[region],
        World::Bionic => BIONIC[region],
    }
}

/// From 0 to 1, a little too far, and back.
fn spring(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.2 * k.powi(3) + 1.2 * k.powi(2)
}

/// The next region in this direction where a flight can begin. The branch goes round at its ends, but nobody gets round one that
/// is closed: whoever wants to go on has to see why that does not work.
fn step(at: usize, regions: usize, left: bool, right: bool, open: impl Fn(usize) -> bool) -> usize {
    if left == right {
        return at;
    }
    let ahead = if right { at + 1..regions } else { 0..at };
    let end = ahead.is_empty();
    let mut way: Vec<usize> = if end { (0..regions).collect() } else { ahead.collect() };
    // At the end it starts over from the other one.
    if left {
        way.reverse();
    }
    way.into_iter().find(|i| open(*i)).unwrap_or(at)
}

/// The cursor cannot stay where nothing can begin, so it goes back to the last region before that.
fn settle(at: usize, regions: usize, open: impl Fn(usize) -> bool) -> usize {
    (0..=at.min(regions - 1)).rev().find(|i| open(*i)).unwrap_or(0)
}

/// Where a flight can begin.
#[derive(SystemParam)]
struct Gate<'w> {
    progress: Res<'w, Progress>,
    opts: Res<'w, Options>,
    settings: Res<'w, Settings>,
}
impl Gate<'_> {
    fn god(&self) -> bool {
        self.settings.god || self.opts.god
    }
    fn open(&self, world: World, region: usize) -> bool {
        self.progress.open(world, region, self.god())
    }
}

/// The number in the name of a node where a drop hangs.
fn hook(name: &str) -> Option<usize> {
    name.strip_prefix("hook_")?.parse().ok()
}

/// How far the branch has sunk at the start of a flight. It gets faster, as if the land had begun to move.
fn sunk(go: Option<f32>) -> f32 {
    go.map_or(0.0, |t| 24.0 * (t - 0.12).max(0.0).powi(2))
}

fn open(mut commands: Commands, art: Res<Art>, settings: Res<Settings>, gate: Gate, run: Option<Res<Run>>, mut chart: ResMut<Chart>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    let world = settings.world;
    // Back from a flight, it may have ended further on than it began.
    let at = settle(run.filter(|r| r.chosen()).map_or(chart.at, |r| r.level), world.regions(), |i| gate.open(world, i));
    *chart = Chart { at, titles: titles(world), rest: REST, dirty: true, ..default() };
    // The bosses ask it where they are.
    commands.insert_resource(Run::in_world(world, at));
    commands.spawn(branch(&art, world));
    commands.spawn((
        Scenery,
        Lead,
        Scout { world, vel: Vec2::ZERO },
        Transform::from_xyz(-30.0, 2.0, 2.2),
        Visibility::default(),
        children![
            (art.model(settings.flies(&gate.progress, &gate.opts).model(world)), Transform::from_scale(Vec3::splat(1.08))),
            (PointLight { color: Color::srgb(1.0, 0.72, 0.42), intensity: 260_000.0, range: 11.0, ..default() }, Transform::from_xyz(0.0, 0.4, 3.0)),
        ],
    ));
    let dark = |mats: &mut Assets<StandardMaterial>, alpha: f32| mats.add(StandardMaterial { base_color: Color::BLACK.with_alpha(alpha), unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Blend, ..default() });
    commands.spawn((Scenery, Shade, NotShadowCaster, Mesh3d(meshes.add(shade())), MeshMaterial3d(dark(&mut mats, 1.0)), Transform::from_xyz(0.0, 0.0, -2.4)));
    commands.spawn((Scenery, Veil, NotShadowCaster, Mesh3d(meshes.add(Rectangle::new(160.0, 90.0))), MeshMaterial3d(dark(&mut mats, 0.0)), Transform::from_xyz(0.0, 0.0, -2.6)));
}

/// Writing that lies on the bare land.
fn written(s: impl Into<String>, size: f32, color: Color, spacing: f32) -> impl Bundle {
    (text(s, size, color, spacing), TextShadow { offset: Vec2::splat(1.5), color: Color::BLACK.with_alpha(0.8) })
}

fn titles(world: World) -> Vec<String> {
    world.levels().into_iter().map(|l| l.title.to_uppercase()).collect()
}

fn branch(art: &Art, world: World) -> impl Bundle {
    let model = if world == World::Living { "bough" } else { "gantry" };
    (Scenery, Branch { world, age: 0.0, gone: None }, art.model(model), Transform::from_xyz(0.0, -40.0, 0.0))
}

/// How dark the shade is: on the left for the writing, and at the bottom for the names of the regions.
fn gloom(x: f32, y: f32) -> f32 {
    let smooth = |k: f32| {
        let k = k.clamp(0.0, 1.0);
        k * k * (3.0 - 2.0 * k)
    };
    let (left, low) = (0.80 * smooth((4.5 - x) / 15.0), 0.74 * smooth((-3.0 - y) / 8.5));
    1.0 - (1.0 - left) * (1.0 - low)
}

fn shade() -> Mesh {
    const N: usize = 48;
    let mut mesh = Plane3d::new(Vec3::Z, vec2(80.0, 45.0)).mesh().subdivisions(N as u32).build();
    let colors: Vec<[f32; 4]> = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .and_then(|p| p.as_float3())
        .map(|p| p.iter().map(|[x, y, _]| [1.0, 1.0, 1.0, gloom(*x, *y)]).collect())
        .unwrap_or_default();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh
}

/// Soft light in the shape of a disc.
fn glare() -> Image {
    const N: u32 = 96;
    let at = |i: u32| (i as f32 + 0.5) / N as f32 * 2.0 - 1.0;
    let data = (0..N * N)
        .flat_map(|i| {
            let k = (1.0 - vec2(at(i % N), at(i / N)).length()).clamp(0.0, 1.0);
            [255, 255, 255, (255.0 * k.powi(3)) as u8]
        })
        .collect();
    Image::new(Extent3d { width: N, height: N, depth_or_array_layers: 1 }, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

#[expect(clippy::too_many_arguments, reason = "a system asks for what it needs")]
fn choose(
    mut commands: Commands,
    time: Res<Time>,
    input: Res<Controls>,
    keys: Res<ButtonInput<KeyCode>>,
    opts: Res<Options>,
    progress: Res<Progress>,
    art: Res<Art>,
    mut settings: ResMut<Settings>,
    mut chart: ResMut<Chart>,
    mut mouse: Mouse,
    mut branches: Query<&mut Branch>,
    mut drops: Query<(&mut Drop, &GlobalTransform)>,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
    mut boom: MessageWriter<Boom>,
) {
    let dt = time.delta_secs();
    chart.age += dt;
    chart.rest += dt;
    let world = settings.world;
    if let Some(t) = &mut chart.go {
        *t += dt;
        if *t > LEAVE {
            let mut run = Run::start(&opts, &settings, &progress, Some(chart.at));
            run.introduced = chart.shown == Some(Theme(world, chart.at));
            commands.insert_resource(run);
            next.set(Screen::Playing);
        }
        return;
    }
    let was = chart.at;
    let god = settings.god || opts.god;
    let open = |world: World, i: usize| progress.open(world, i, god);
    // Somebody knocks where nothing opens yet.
    let mut shut = None;
    let mut ask = |i: usize| if open(world, i) { i } else { shut = Some(i); was };
    let (mut go, mut turn) = (input.accept, input.up || input.down);
    let mut at = step(was, world.regions(), input.left, input.right, |i| open(world, i));
    if (input.left || input.right) && at == was {
        ask(step(was, world.regions(), input.left, input.right, |_| true));
    }
    if let Some(i) = DIGITS.iter().take(world.regions()).position(|k| keys.just_pressed(*k)) {
        at = ask(i);
    }
    // Pointing chooses nothing here, or the way to the button would lead over other regions.
    let row = mouse.row();
    // It only gives a drop a push.
    if let Some((i, _)) = row.filter(|(i, _)| *i < REGIONS && chart.under != Some(*i)) {
        drops.iter_mut().filter(|(d, _)| d.region == i).for_each(|(mut d, _)| d.swing.y += 1.1);
    }
    if row.is_some() {
        chart.under = row.map(|r| r.0);
    }
    match row.filter(|(_, click)| *click) {
        Some((FLY, _)) => go = true,
        Some((OTHER, _)) => turn = true,
        Some((BACK, _)) => next.set(Screen::Title),
        Some((i, _)) if i == was => go = true,
        Some((i, _)) => at = ask(i.min(world.regions() - 1)),
        None => {}
    }
    chart.at = at;
    chart.knock = (chart.knock - dt / 1.6).max(0.0);
    if let Some(i) = shut {
        chart.knock = 1.0;
        drops.iter_mut().filter(|(d, _)| d.region == i).for_each(|(mut d, _)| d.swing.y += 2.6);
        sfx.write(Sfx("deny"));
    }
    if input.pause || input.back {
        next.set(Screen::Title);
    } else if turn {
        let other = world.other();
        settings.world = other;
        settings.save();
        (chart.at, chart.titles, chart.rest, chart.dirty) = (settle(chart.at, other.regions(), |i| open(other, i)), titles(other), 0.0, true);
        branches.iter_mut().for_each(|mut b| b.gone = b.gone.or(Some(0.0)));
        commands.spawn(branch(&art, other));
        sfx.write(Sfx("turn"));
    } else if chart.at != was {
        (chart.rest, chart.dirty) = (0.0, true);
        // The ship comes from this side, and the drop gives way.
        let side = if chart.at > was { 1.0 } else { -1.0 };
        drops.iter_mut().filter(|(d, _)| d.region == chart.at).for_each(|(mut d, _)| d.swing.y += 1.5 * side);
        sfx.write(Sfx("move"));
    } else if go && chart.age > 0.35 {
        (chart.go, chart.dirty) = (Some(0.0), true);
        info!("a flight from region {} of the {} world", chart.at + 1, world.key());
        if let Some((_, t)) = drops.iter().find(|(d, _)| d.region == chart.at && d.world == world) {
            let made = burst::land(world, chart.at);
            for (size, out) in [(2.6, Vec2::ZERO), (1.2, vec2(-1.6, 0.9)), (1.2, vec2(1.7, -0.7))] {
                boom.write(Boom::large(t.translation().truncate() + out, size, What::Made(made)).over(2.0));
            }
        }
        sfx.write(Sfx("power"));
        sfx.write(Sfx(burst::sounds(world)[1]));
    }
}

/// The land behind the branch, its light, its music and its boss follow the cursor once it rests.
fn behind(
    mut commands: Commands,
    time: Res<Time>,
    settings: Res<Settings>,
    mut chart: ResMut<Chart>,
    mut theme: ResMut<Theme>,
    mut run: ResMut<Run>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    veil: Single<&MeshMaterial3d<StandardMaterial>, With<Veil>>,
    shade: Single<&MeshMaterial3d<StandardMaterial>, (With<Shade>, Without<Veil>)>,
    old: Query<Entity, With<Stand>>,
    mut boss: ResMut<Pending<SpawnBoss>>,
    mut say: MessageWriter<Say>,
) {
    let want = Theme(settings.world, chart.at);
    let was = chart.veil;
    if chart.shown != Some(want) && chart.rest >= REST && chart.go.is_none() {
        chart.veil = (was + time.delta_secs() / DUSK).min(1.0);
        // One more picture in the dark, so that nobody sees the change.
        if was >= 1.0 {
            theme.set_if_neq(want);
            chart.shown = Some(want);
            *run = Run::in_world(want.0, want.1);
            old.iter().for_each(|e| commands.entity(e).despawn());
            // The Long Chain swims a figure of eight, and all others stay where they are.
            let size = if want == Theme(World::Living, TRENCH) { 0.58 } else { 0.84 };
            let home = vec3(10.4, 4.2, -5.4) - Vec3::Y * 6.4 * size;
            let stand = commands.spawn((Scenery, Stand { age: 0.0, home }, Transform::from_translation(home).with_scale(Vec3::splat(size)), Visibility::default())).id();
            boss.write(SpawnBoss { guardian: false, level: want.1, grit: 1.0, show: Some(stand) });
            say.write(Say::region(want.1));
        }
    } else {
        chart.veil = (was - time.delta_secs() / DAWN).max(0.0);
    }
    if let Some(t) = chart.go
        && let Some(mut m) = mats.get_mut(&shade.0)
    {
        m.base_color.set_alpha((1.0 - t / (0.8 * LEAVE)).max(0.0));
    }
    if chart.veil != was
        && let Some(mut m) = mats.get_mut(&veil.0)
    {
        m.base_color.set_alpha(chart.veil * chart.veil * (3.0 - 2.0 * chart.veil));
    }
}

/// Every branch gets its drops as soon as its model is there.
fn hang(mut commands: Commands, art: Res<Art>, nodes: Query<(Entity, &Name), (Without<Hung>, Without<Mesh3d>)>, above: Query<&ChildOf>, branches: Query<&Branch>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut images: ResMut<Assets<Image>>) {
    let mut soft = None;
    for (e, name) in &nodes {
        let Some(region) = hook(name) else { continue };
        let Some(world) = above.iter_ancestors(e).find_map(|a| branches.get(a).ok()).map(|b| b.world) else { continue };
        let soft = soft.get_or_insert_with(|| (images.add(glare()), meshes.add(Rectangle::new(2.0, 2.0)), meshes.add(Rectangle::new(2.0 * HALF * SHAPE, 2.0 * HALF)))).clone();
        let hue = boss::lamp_color(world, region);
        let picture = Some(art.picture(&format!("drop_{}", world.land(region))));
        let plain = StandardMaterial { unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Blend, ..default() };
        // The same picture twice: a hard one that the lens can focus on, and a soft one for its edge.
        let paint = [AlphaMode::Mask(0.9), AlphaMode::Blend].map(|alpha_mode| mats.add(StandardMaterial { base_color_texture: picture.clone(), alpha_mode, ..plain.clone() }));
        let light = mats.add(StandardMaterial { base_color: hue.with_alpha(0.0), base_color_texture: Some(soft.0), alpha_mode: AlphaMode::Add, ..plain });
        let middle = Transform::from_xyz(0.0, -TIP * HALF, 0.0);
        commands.entity(e).insert(Hung).with_children(|h| {
            h.spawn((Drop { world, region, look: 0.0, swing: Vec2::ZERO, paint: paint.clone(), light: light.clone() }, Transform::from_xyz(0.0, 0.0, 0.5), Visibility::default())).with_children(|d| {
                d.spawn((Halo, NotShadowCaster, Mesh3d(soft.1), MeshMaterial3d(light), middle.with_translation(vec3(0.0, -TIP * HALF - 0.2, -0.4))));
                for (k, mat) in paint.into_iter().enumerate() {
                    d.spawn((NotShadowCaster, Mesh3d(soft.2.clone()), MeshMaterial3d(mat), middle.with_translation(vec3(0.0, -TIP * HALF, 0.02 * k as f32))));
                }
                d.spawn((PointLight { color: hue, intensity: 0.0, range: 13.0, ..default() }, Transform::from_xyz(0.0, 0.6, 2.2)));
            });
        });
    }
}

/// The branch rises and sinks. The chosen drop is larger, brighter and beats.
fn sway(
    mut commands: Commands,
    time: Res<Time>,
    gate: Gate,
    chart: Res<Chart>,
    mut branches: Query<(Entity, &mut Branch, &mut Transform)>,
    mut drops: Query<(&mut Drop, &mut Transform, &Children), Without<Branch>>,
    mut halos: Query<&mut Transform, (With<Halo>, Without<Drop>, Without<Branch>)>,
    mut lamps: Query<&mut PointLight>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    let mut ages = [0.0; 2];
    for (e, mut b, mut pose) in &mut branches {
        b.age += dt;
        let mut y = BRANCH - 10.0 * (1.0 - spring((b.age - 0.10) / 0.8)) - sunk(chart.go);
        if let Some(gone) = &mut b.gone {
            *gone += dt;
            y -= 60.0 * *gone * *gone;
            if *gone > 0.6 {
                commands.entity(e).despawn();
            }
        } else {
            ages[b.world as usize] = b.age;
        }
        pose.translation = vec3(0.0, y + 0.06 * (t * 0.7).sin(), 0.0);
    }
    let beat = (t * TAU / 1.15).sin().max(0.0).powi(3);
    for (mut d, mut pose, kids) in &mut drops {
        let on = d.world == gate.settings.world && d.region == chart.at;
        d.look += (on as u8 as f32 - d.look) * (1.0 - (-9.0 * dt).exp());
        // A pendulum that comes to rest.
        let s = d.swing;
        let phase = d.region as f32 * 1.7;
        d.swing += vec2(s.y, -26.0 * s.x - 2.4 * s.y) * dt;
        pose.rotation = Quat::from_rotation_z(d.swing.x * 0.35 + 0.022 * (t * 0.9 + phase).sin());
        let ripe = if chart.age < 0.1 { 0.0 } else { spring((ages[d.world as usize] - 0.35 - 0.06 * d.region as f32) / 0.55) };
        // The one that is chosen swells and bursts.
        let burst = chart.go.filter(|_| on).map_or(1.0, |t| if t < 0.12 { 1.0 + 1.6 * t } else { 0.0 });
        let ripe = if ages[d.world as usize] == 0.0 { 1.0 } else { ripe };
        pose.scale = Vec3::splat((ripe * burst * (1.0 + GROWN * d.look + 0.012 * beat * d.look)).max(0.001));
        // One that has not opened yet is asleep: small, cold and nearly dark.
        let asleep = !gate.open(d.world, d.region);
        if asleep {
            pose.scale *= 0.80;
        }
        let tint = if asleep { Color::linear_rgb(0.050, 0.062, 0.085) } else { Color::LinearRgba(LinearRgba::WHITE * (0.62 + 0.86 * d.look)).with_alpha(1.0) };
        for paint in &d.paint {
            if mats.get(paint).is_some_and(|m| m.base_color != tint)
                && let Some(mut m) = mats.get_mut(paint)
            {
                m.base_color = tint;
            }
        }
        let glow = d.look * (0.75 + 0.25 * beat);
        if let Some(mut m) = mats.get_mut(&d.light) {
            m.base_color.set_alpha(glow);
        }
        for kid in kids {
            if let Ok(mut h) = halos.get_mut(*kid) {
                h.scale = Vec3::splat(HALF * (1.10 + 0.50 * d.look + 0.05 * beat));
            }
            if let Ok(mut lamp) = lamps.get_mut(*kid) {
                lamp.intensity = 520_000.0 * glow;
            }
        }
    }
}

/// The ship flies to the chosen drop and waits above it. When it is time, it goes ahead.
fn scout(mut commands: Commands, time: Res<Time>, art: Res<Art>, settings: Res<Settings>, gate: Gate, chart: Res<Chart>, drops: Query<(&Drop, &GlobalTransform)>, ship: Single<(Entity, &mut Scout, &mut Transform, &Children)>, models: Query<(), With<WorldAssetRoot>>) {
    let (e, mut s, mut pose, kids) = ship.into_inner();
    let (t, dt) = (time.elapsed_secs(), time.delta_secs().min(0.03));
    if s.world != settings.world {
        // In the other world it is another ship.
        s.world = settings.world;
        kids.iter().filter(|k| models.contains(*k)).for_each(|k| commands.entity(k).despawn());
        commands.entity(e).with_child((art.model(settings.flies(&gate.progress, &gate.opts).model(s.world)), Transform::from_scale(Vec3::splat(1.08))));
    }
    let here = pose.translation.truncate();
    if chart.go.is_some_and(|t| t > 0.10) {
        s.vel.x *= 1.0 - 5.0 * dt;
        s.vel.y += 62.0 * dt;
    } else {
        let x = drops.iter().find(|(d, _)| d.world == s.world && d.region == chart.at).map_or(0.0, |(_, g)| g.translation().x);
        let to = vec2(x, BRANCH + 2.45 + 0.16 * (t * 1.7).sin()) - here;
        let vel = s.vel;
        s.vel += (to * 46.0 - vel * 10.5) * dt;
    }
    pose.translation += (s.vel * dt).extend(0.0);
    let bank = Quat::from_euler(EulerRot::XYZ, -0.12 - (s.vel.y * 0.014).clamp(-0.4, 0.4), (s.vel.x * 0.040).clamp(-1.0, 1.0), -(s.vel.x * 0.010).clamp(-0.3, 0.3));
    pose.rotation = pose.rotation.slerp(bank, 1.0 - (-12.0 * dt).exp());
}

/// The boss grows out of the land, and is left behind with it.
fn stand(time: Res<Time>, chart: Res<Chart>, mut stands: Query<(&mut Stand, &mut Transform)>) {
    for (mut s, mut pose) in &mut stands {
        s.age += time.delta_secs();
        let t = time.elapsed_secs();
        pose.translation = s.home + vec3(0.25 * (t * 0.5).sin(), 0.18 * (t * 0.8).sin() - 0.8 * sunk(chart.go), -0.4 * sunk(chart.go));
    }
}

fn show(mut commands: Commands, art: Res<Art>, gate: Gate, pads: Query<&Gamepad>, fingers: Res<Fingers>, mut chart: ResMut<Chart>, old: Query<Entity, With<Panel>>) {
    if !std::mem::take(&mut chart.dirty) {
        return;
    }
    old.iter().for_each(|e| commands.entity(e).despawn());
    if chart.go.is_some() || gate.opts.bare {
        return;
    }
    let (world, at) = (gate.settings.world, chart.at);
    let (guardian, boss, _) = boss::cast(world)[at];
    let named = |key: &'static str, button| if fingers.on && pads.is_empty() { "" } else if pads.is_empty() { key } else { bindings::button_name(button, bindings::sony(pads.iter())) };

    commands.spawn((Panel, Node { position_type: PositionType::Absolute, left: percent(4.2), top: percent(7.0), width: percent(46), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexStart, ..default() })).with_children(|p| {
        p.spawn((written(format!("{}   REGION {} OF {}", world.words().name, at + 1, world.regions()), 14.0, HONEY, 4.0), Slide(0.0), UiTransform::IDENTITY));
        p.spawn((text(chart.titles[at].clone(), 54.0, IVORY, 5.0), TextShadow { offset: Vec2::splat(3.0), color: Color::BLACK.with_alpha(0.6) }, Slide(0.03), UiTransform::IDENTITY));
        p.spawn((written(about(world, at), 18.0, IVORY, 0.0), Slide(0.06), UiTransform::IDENTITY));
        p.spawn((Node { width: px(430), height: px(1), margin: UiRect::vertical(px(17)), ..default() }, BackgroundColor(LINE)));
        for (i, (label, name)) in [("HALFWAY", guardian), ("AT THE END", boss)].into_iter().enumerate() {
            p.spawn((Node { align_items: AlignItems::Baseline, margin: UiRect::bottom(px(7)), ..default() }, Slide(0.09 + 0.03 * i as f32), UiTransform::IDENTITY)).with_children(|r| {
                r.spawn((written(label, 12.0, FAINT, 3.0), Node { width: px(134), ..default() }));
                r.spawn(written(name, 18.0, IVORY, 2.5));
            });
        }
        p.spawn((Node { align_items: AlignItems::Center, margin: UiRect::top(px(5)), ..default() }, Slide(0.15), UiTransform::IDENTITY)).with_children(|r| {
            r.spawn((written("YOU BRING", 12.0, FAINT, 3.0), Node { width: px(134), ..default() }));
            let mut kit = Loadout::at_level(head_start(at).max(gate.opts.kit));
            for item in ITEMS {
                let Some(level) = kit.slot(item).map(|l| *l).filter(|l| *l > 0) else { continue };
                r.spawn(Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(3), margin: UiRect::right(px(5)), ..default() }).with_children(|c| {
                    c.spawn((ImageNode::new(art.picture(picture(item))), Node { width: px(42), height: px(42), ..default() }));
                    c.spawn(Node { column_gap: px(3), height: px(5), ..default() }).with_children(|dots| {
                        for _ in 0..level {
                            dots.spawn((Node { width: px(5), height: px(5), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(HONEY)));
                        }
                    });
                });
            }
        });
        let all = (0..world.regions()).all(|i| gate.open(world, i));
        let notes = [
            (gate.god(), "God mode is on: every region is open, and nothing enters the high scores."),
            (!gate.god() && !all, "Finish a region once and it opens here."),
            (!gate.god() && at > 0, "Only flights from the first region enter the high scores."),
        ];
        let note = notes.into_iter().filter(|n| n.0).map(|n| n.1).collect::<Vec<_>>().join("\n");
        if !note.is_empty() {
            p.spawn((Note, written(note, 13.0, FAINT, 0.0), Node { margin: UiRect::top(px(11)), ..default() }, Slide(0.18), UiTransform::IDENTITY));
        }
        p.spawn((Node { column_gap: px(14), margin: UiRect::top(px(17)), align_items: AlignItems::Center, ..default() }, Slide(0.21), UiTransform::IDENTITY)).with_children(|r| {
            for (row, label, key, strong) in [(FLY, "FLY FROM HERE", named("ENTER", GamepadButton::South), true), (BACK, "BACK", named("ESC", GamepadButton::East), false)] {
                r.spawn((
                    Row(row),
                    Node { padding: UiRect::axes(px(if strong { 26 } else { 18 }), px(11)), border: UiRect::all(px(if strong { 2 } else { 1 })), border_radius: BorderRadius::all(px(if world == World::Living { 22 } else { 4 })), column_gap: px(12), align_items: AlignItems::Center, ..default() },
                    BackgroundColor(if strong { Color::srgba(0.98, 0.74, 0.34, 0.22) } else { GLASS.with_alpha(0.55) }),
                    BorderColor::all(if strong { HONEY } else { LINE }),
                ))
                .with_children(|b| {
                    b.spawn(text(label, if strong { 19.0 } else { 14.0 }, if strong { IVORY } else { DIM }, 4.0));
                    if !key.is_empty() {
                        b.spawn(text(key, 11.0, if strong { HONEY } else { DIM }, 2.0));
                    }
                });
            }
        });
    });

    // The other world, a key away.
    let other = world.other();
    commands
        .spawn((
            Panel,
            Row(OTHER),
            Node {
                position_type: PositionType::Absolute, right: percent(2.6), top: percent(4.4), width: px(206), padding: UiRect::all(px(7)), border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(if other == World::Living { 18 } else { 4 })), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(4), ..default()
            },
            BackgroundColor(GLASS.with_alpha(0.72)),
            BorderColor::all(LINE),
        ))
        .with_children(|c| {
            c.spawn((ImageNode::new(art.picture(if other == World::Living { "world_living" } else { "world_bionic" })), Node { width: percent(100), aspect_ratio: Some(2.0), border_radius: BorderRadius::all(px(if other == World::Living { 12 } else { 2 })), ..default() }));
            c.spawn(text(other.words().name, 12.0, IVORY, 2.0));
            c.spawn(text(if fingers.on { "TAP TO GO THERE" } else { "UP OR DOWN" }, 10.0, TEAL, 2.5));
        });

    for (i, title) in chart.titles.iter().enumerate() {
        let (on, open) = (i == at, gate.open(world, i));
        commands.spawn((Panel, Field(i), Row(i), Node { position_type: PositionType::Absolute, left: px(-900), ..default() }));
        commands.spawn((
            Panel,
            Tag(i),
            Node { position_type: PositionType::Absolute, left: px(-900), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, width: px(212), ..default() },
            children![
                (written(format!("{}  {title}", NUMERALS[i]), if on { 13.0 } else { 11.5 }, if on { HONEY } else if open { IVORY.with_alpha(0.72) } else { FAINT }, 1.6), TextLayout::justify(Justify::Center)),
            ],
        ));
    }
}

/// Names and fields stay with their drops, whatever shape the window has.
fn follow(settings: Res<Settings>, scale: Res<UiScale>, cam: Single<(&Camera, &GlobalTransform), With<Camera3d>>, drops: Query<(&Drop, &GlobalTransform)>, mut tags: Query<(&Tag, &mut Node), Without<Field>>, mut fields: Query<(&Field, &mut Node)>) {
    let (cam, eye) = *cam;
    let place = |at: Vec3| cam.world_to_viewport(eye, at).ok().map(|p| p / scale.0);
    let rect = |region: usize| {
        let (_, t) = drops.iter().find(|(d, _)| d.world == settings.world && d.region == region)?;
        let (at, k) = (t.translation(), t.scale().x);
        let (up, low) = (place(at)?, place(at - Vec3::Y * (1.0 + TIP) * HALF * k)?);
        Some((up, low))
    };
    for (Tag(i), mut n) in &mut tags {
        let Some((_, low)) = rect(*i) else { continue };
        // The largest one would push its name out of the picture.
        let floor = place(Vec3::Y * (0.70 - HALF_H)).map_or(low.y, |p| p.y);
        (n.left, n.top) = (px(low.x - 106.0), px((low.y + 5.0).min(floor)));
    }
    for (Field(i), mut n) in &mut fields {
        let Some((up, low)) = rect(*i) else { continue };
        let h = low.y - up.y;
        (n.left, n.top, n.width, n.height) = (px(up.x - h * SHAPE / 2.0), px(up.y), px(h * SHAPE), px(h + 26.0));
    }
}

fn slide(chart: Res<Chart>, mut lines: Query<(&Slide, &mut UiTransform)>, mut note: Query<&mut TextColor, With<Note>>) {
    let shine = TextColor(FAINT.mix(&HONEY, (chart.knock * 2.0).min(1.0)));
    note.iter_mut().for_each(|mut c| _ = c.set_if_neq(shine));
    for (Slide(late), mut t) in &mut lines {
        let k = 1.0 - ((chart.rest - late) / 0.30).clamp(0.0, 1.0);
        t.translation = Val2::px(-46.0 * k * k * k, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_branch_goes_round() {
        for world in World::ALL {
            let n = world.regions();
            let to = |at, left, right| step(at, n, left, right, |_| true);
            assert_eq!((to(0, true, false), to(n - 1, false, true)), (n - 1, 0));
            assert_eq!((to(2, false, true), to(2, true, false), to(2, true, true), to(2, false, false)), (3, 1, 2, 2));
            assert!(n <= DIGITS.len(), "every region has a digit");
        }
    }

    /// A region that came in later can lie closed between two that are open.
    #[test]
    fn closed_regions_are_passed_over() {
        let open = |i: usize| [0, 1, 4].contains(&i);
        assert_eq!((step(1, 7, false, true, open), step(4, 7, true, false, open), step(0, 7, true, false, open)), (4, 1, 4));
        assert_eq!(step(4, 7, false, true, open), 4, "the last open one is not the end of the branch");
        assert_eq!([step(0, 7, false, true, |i| i == 0), step(0, 7, true, false, |i| i == 0)], [0, 0], "a new player stays at the beginning");
        assert_eq!([0, 1, 3, 4, 6, 99].map(|at| settle(at, 7, open)), [0, 1, 1, 4, 4, 4]);
    }

    #[test]
    fn whoever_chose_a_region_comes_back_to_it() {
        let opts = Options::default();
        assert_eq!(home(&Run::start(&opts, &Settings::default(), &Progress::default(), Some(3))), Screen::Regions);
        assert_eq!(home(&Run::start(&opts, &Settings::default(), &Progress::default(), None)), Screen::Title);
    }

    /// The branches are made in Blender. If one has too few places, a region cannot be seen.
    #[test]
    fn every_region_has_a_place_to_hang() {
        for (world, model) in [(World::Living, "bough"), (World::Bionic, "gantry")] {
            let file = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/models/{model}.glb"))).unwrap();
            let has = |i: usize| file.windows(7).any(|w| w == format!("\"hook_{i}").as_bytes());
            assert!((0..world.regions()).all(has) && !has(world.regions()), "{model}");
            assert!((0..world.regions()).all(|i| !about(world, i).is_empty() && !boss::cast(world)[i].1.is_empty()));
        }
        assert_eq!((hook("hook_3"), hook("hook_x"), hook("body")), (Some(3), None, None));
    }

    /// Writing needs a dark ground, and the boss on the other side a clear one.
    #[test]
    fn shade_lies_where_the_writing_is() {
        assert!(gloom(-18.0, 8.0) > 0.6 && gloom(0.0, -12.5) > 0.6);
        assert!(gloom(10.0, 5.0) < 0.01);
    }
}
