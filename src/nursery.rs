//! The choice of a ship: four seeds in one pod. The one under the cursor rises out of its bed, and those that have not grown yet are only shadows.

use std::f32::consts::TAU;

use bevy::{light::NotShadowCaster, prelude::*};

use crate::{
    Options, Screen,
    art::Art,
    audio::Sfx,
    burst::Tint,
    chance,
    controls::Controls,
    gift::{smooth, spring},
    play::NUMERALS,
    progress::Progress,
    scene::{Painter, Stage},
    seed::{MARKS, SEEDS, Seed},
    settings::Settings,
    touch::Fingers,
    ui::{DIM, HONEY, IVORY, LINE, Mouse, Panel, RUBY, Row, TEAL, clear, text},
    voice::Say,
    world::World,
};

/// How far in front of the camera the pod lies, how high in the picture, how far apart its beds are in the model, and how large it is.
const NEAR: f32 = 12.0;
const LOW: f32 = -0.655;
const BEDS: f32 = 2.45;
const POD: f32 = 0.90;
/// Size of a ship in its bed and of the one that has risen, and how high that one floats.
const ASLEEP: f32 = 0.50;
const RISEN: f32 = 1.24;
const HIGH: f32 = 0.19;
/// Seconds before a choice counts, and seconds from the choice until the ship is out of the picture.
const CALM: f32 = 0.35;
const LEAVE: f32 = 0.95;
/// What floats through the picture.
const DOWN: usize = 34;

#[derive(Resource, Default)]
struct Pod {
    at: usize,
    age: f32,
    /// Seconds since the choice.
    gone: Option<f32>,
    /// How far each ship is out of its bed, and seconds since somebody tried to take one that has not grown.
    out: [f32; SEEDS.len()],
    refused: f32,
    dirty: bool,
}

/// The pod itself.
#[derive(Component)]
struct Husk;
/// A ship, by its bed.
#[derive(Component)]
struct Berth(usize);
/// The light on the one that has risen.
#[derive(Component)]
struct Halo;
/// Where something can be pointed at: its middle and half its width, on the plane in which the pod lies.
#[derive(Component)]
struct Patch(f32, f32);
/// Something light in the air: where it began in parts of the picture, how far away it is, and its own turn.
#[derive(Component)]
struct Fluff(Vec3, f32);

pub fn plugin(app: &mut App) {
    app.init_resource::<Pod>()
        .add_systems(OnEnter(Screen::Ships), open)
        .add_systems(OnExit(Screen::Ships), (clear::<Panel>, clear::<Stage>))
        .add_systems(Update, (choose, show, fit, darken, rise).chain().run_if(in_state(Screen::Ships)));
}

fn open(mut paint: Painter, mut pod: ResMut<Pod>, settings: Res<Settings>, progress: Res<Progress>, opts: Res<Options>) {
    let flies = settings.flies(&progress, &opts);
    *pod = Pod { at: SEEDS.iter().position(|s| *s == flies).unwrap_or_default(), dirty: true, refused: 9.0, ..default() };
    paint.shade(0.62, 17.0);
    let below = Transform::from_xyz(0.0, -40.0, -NEAR);
    let husk = paint.art.model("nursery");
    paint.prop((Husk, husk, below, Visibility::default()));
    for (i, seed) in SEEDS.into_iter().enumerate() {
        let hull = paint.art.model(seed.model(settings.world));
        paint.prop((Berth(i), hull, below, Visibility::default()));
    }
    paint.prop((Halo, PointLight { color: Color::srgb(1.0, 0.88, 0.66), intensity: 0.0, range: 14.0, ..default() }, below));
    for (color, intensity, at) in [(Color::srgb(1.0, 0.84, 0.62), 460_000.0, vec3(-6.0, 5.0, -6.0)), (Color::srgb(0.45, 0.80, 1.0), 300_000.0, vec3(7.0, 1.5, -8.0)), (Color::srgb(1.0, 0.72, 0.50), 170_000.0, vec3(0.0, -4.5, -8.0))] {
        paint.prop((PointLight { color, intensity, range: 26.0, ..default() }, Transform::from_translation(at)));
    }
    let fluff = if settings.world == World::Living { ["tuft", "tuft", "samara"] } else { ["tuft", "vane", "samara"] };
    for i in 0..DOWN {
        let (mesh, mat) = paint.art.bit(fluff[i % fluff.len()], Tint::Cream);
        let from = vec3(chance::f32() * 2.4 - 1.2, chance::f32() * 2.4 - 1.2, 13.0 + 3.5 * chance::f32());
        paint.prop((Fluff(from, chance::f32() * TAU), NotShadowCaster, Mesh3d(mesh), MeshMaterial3d(mat), below));
    }
}

fn choose(
    time: Res<Time>,
    input: Res<Controls>,
    progress: Res<Progress>,
    opts: Res<Options>,
    mut pod: ResMut<Pod>,
    mut settings: ResMut<Settings>,
    mut mouse: Mouse,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
    mut say: MessageWriter<Say>,
) {
    let dt = time.delta_secs();
    pod.age += dt;
    pod.refused += dt;
    if let Some(t) = &mut pod.gone {
        *t += dt;
        if *t > LEAVE {
            next.set(Screen::Title);
        }
        return;
    }
    if input.back || input.pause {
        next.set(Screen::Title);
        return;
    }
    let (was, n) = (pod.at, SEEDS.len());
    let mut accept = input.accept;
    if let Some((at, click)) = mouse.card(pod.at, SEEDS.len()) {
        pod.at = at;
        accept |= click;
    }
    if input.right {
        pod.at = (pod.at + 1) % n;
    } else if input.left {
        pod.at = (pod.at + n - 1) % n;
    }
    if pod.at != was {
        pod.dirty = true;
        sfx.write(Sfx("move"));
    }
    if !accept || pod.age < CALM {
        return;
    }
    let seed = SEEDS[pod.at];
    if !settings.grown(seed, &progress, &opts) {
        pod.refused = 0.0;
        sfx.write(Sfx("deny"));
        return;
    }
    settings.ship = seed;
    settings.save();
    pod.gone = Some(0.0);
    pod.dirty = true;
    sfx.write(Sfx("buy"));
    say.write(Say(seed.key().into()));
}

/// What has not grown has no colours yet.
fn darken(mut mats: ResMut<Assets<StandardMaterial>>, mut shadow: Local<Option<Handle<StandardMaterial>>>, settings: Res<Settings>, progress: Res<Progress>, opts: Res<Options>, berths: Query<(Entity, &Berth)>, below: Query<&Children>, mut skins: Query<&mut MeshMaterial3d<StandardMaterial>>) {
    // Black, with a little gloss that shows its shape.
    let shadow = shadow.get_or_insert_with(|| mats.add(StandardMaterial { base_color: Color::linear_rgb(0.004, 0.005, 0.005), perceptual_roughness: 0.62, reflectance: 0.22, ..default() }));
    for (e, _) in berths.iter().filter(|(_, b)| !settings.grown(SEEDS[b.0], &progress, &opts)) {
        for part in below.iter_descendants(e) {
            if let Ok(mut skin) = skins.get_mut(part)
                && skin.0 != *shadow
            {
                skin.0 = shadow.clone();
            }
        }
    }
}

fn rise(
    time: Res<Time>,
    paint: Painter,
    settings: Res<Settings>,
    progress: Res<Progress>,
    opts: Res<Options>,
    mut pod: ResMut<Pod>,
    mut husk: Query<&mut Transform, (With<Husk>, Without<Berth>)>,
    mut ships: Query<(&Berth, &mut Transform), Without<Fluff>>,
    mut halo: Query<(&mut PointLight, &mut Transform), (With<Halo>, Without<Berth>, Without<Husk>, Without<Fluff>)>,
    mut air: Query<(&Fluff, &mut Transform), Without<Husk>>,
) {
    let (t, dt, view) = (time.elapsed_secs(), time.delta_secs(), paint.view(NEAR));
    let (at, gone) = (pod.at, pod.gone.unwrap_or(0.0));
    let up = spring(pod.age / 0.9);
    let floor = vec3(0.0, LOW * view.y - 7.0 * (1.0 - up) - 6.0 * smooth(gone / LEAVE), -NEAR);
    // It rocks as if it hung on a branch.
    let rock = Quat::from_euler(EulerRot::XYZ, -0.42, 0.03 * (t * 0.5).sin(), 0.012 * (t * 0.8).sin());
    for mut h in &mut husk {
        *h = Transform::from_translation(floor).with_rotation(rock).with_scale(Vec3::splat(POD));
    }
    for (i, out) in pod.out.iter_mut().enumerate() {
        *out += (if i == at { 1.0 } else { 0.0 } - *out) * (1.0 - (-if i == at { 6.5 } else { 9.0 } * dt).exp());
    }
    // A shake of the head.
    let no = 0.16 * (pod.refused * 34.0).sin() * (1.0 - pod.refused / 0.45).max(0.0);
    for (Berth(i), mut pose) in &mut ships {
        let (k, phase) = (pod.out[*i], *i as f32 * 1.9);
        let x = aside(*i);
        let bed = floor + rock * vec3(x, 0.34 * ((x / 5.3).powi(2) - 0.4), 0.28) * POD;
        let high = vec3(no, HIGH * view.y + 0.10 * (t * 1.1).sin(), -NEAR + 1.0);
        // Up first and then to the middle, so that it does not cut through its neighbours.
        let mid = vec3(bed.x * 0.8, high.y - 0.6, high.z);
        let mut to = bed.lerp(mid, smooth(k * 1.6)).lerp(high, smooth(k));
        if *i == at {
            to.y += 2.2 * view.y * smooth(gone / LEAVE).powi(2);
        }
        let still = Quat::from_euler(EulerRot::XYZ, -0.42, 0.06 * (t * 0.7 + phase).sin(), 0.10 * (t * 0.4 + phase).sin());
        let turning = Quat::from_euler(EulerRot::XYZ, -0.36 + 0.08 * (t * 0.7).sin(), 0.60 * (t * 0.62).sin() + TAU * smooth(gone / 0.8), 0.05 * (t * 0.9).sin());
        *pose = Transform::from_translation(to).with_rotation(still.slerp(turning, k)).with_scale(Vec3::splat((ASLEEP + (RISEN - ASLEEP) * smooth(k)) * up.max(0.01)));
    }
    let lit = settings.grown(SEEDS[at], &progress, &opts);
    for (mut lamp, mut place) in &mut halo {
        // A ship that has not grown is only seen against the light behind it.
        *place = Transform::from_xyz(0.0, HIGH * view.y + 0.4, if lit { -NEAR + 5.0 } else { -NEAR - 2.4 });
        lamp.intensity = pod.out[at].powi(2) * if lit { 330_000.0 + 1_500_000.0 * (gone / LEAVE) } else { 900_000.0 };
    }
    for (Fluff(from, phase), mut pose) in &mut air {
        let view = paint.view(from.z);
        let drift = (from.x + 0.030 * pod.age + 1.2).rem_euclid(2.4) - 1.2;
        let climb = (from.y + 0.055 * pod.age + 1.2).rem_euclid(2.4) - 1.2;
        *pose = Transform::from_xyz((drift + 0.03 * (t * 0.8 + phase).sin()) * view.x, climb * view.y, -from.z)
            .with_scale(Vec3::splat(0.55))
            .with_rotation(Quat::from_euler(EulerRot::XYZ, 0.4 * (t * 0.7 + phase).sin(), t * 0.4 + phase, *phase));
    }
}

/// How far a bed is from the middle of the pod.
fn aside(i: usize) -> f32 {
    (i as f32 - (SEEDS.len() as f32 - 1.0) / 2.0) * BEDS
}

fn patch(i: usize) -> Patch {
    Patch(aside(i) * POD, 0.5 * BEDS * POD)
}

/// The left edge and the width of such a place, in percent of a window that shows this much to each side of its middle.
fn share(Patch(x, half): &Patch, view: f32) -> (f32, f32) {
    (50.0 + 50.0 * (x - half) / view, 100.0 * half / view)
}

/// A wide window shows more beside the pod, but no larger pod. So what can be pointed at follows the camera.
fn fit(paint: Painter, mut patches: Query<(&Patch, &mut Node)>) {
    let view = paint.view(NEAR).x;
    for (p, mut n) in &mut patches {
        let (left, width) = share(p, view);
        let to = Node { left: percent(left), width: percent(width), ..n.clone() };
        n.set_if_neq(to);
    }
}

/// Which region has to be freed for it, in a sentence.
fn awaits(seed: Seed, world: World) -> String {
    format!("Grows when the boss\nof region {} falls.", NUMERALS[seed.needs(world).max(1) - 1])
}

fn show(mut commands: Commands, art: Res<Art>, settings: Res<Settings>, progress: Res<Progress>, opts: Res<Options>, fingers: Res<Fingers>, mut pod: ResMut<Pod>, old: Query<Entity, With<Panel>>) {
    if !pod.dirty {
        return;
    }
    pod.dirty = false;
    old.iter().for_each(|e| commands.entity(e).despawn());
    if opts.bare {
        return;
    }
    let seed = SEEDS[pod.at];
    let grown = settings.grown(seed, &progress, &opts);
    let column = |gap: f32| Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(gap), ..default() };
    let shadow = TextShadow { offset: Vec2::splat(2.0), color: Color::BLACK.with_alpha(0.8) };
    let night = |a: f32| Color::BLACK.with_alpha(a);
    commands
        .spawn((
            Panel,
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
            BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(night(0.70), 0.0), ColorStop::percent(night(0.0), 26.0)])),
        ))
        .with_children(|root| {
            root.spawn(Node { position_type: PositionType::Absolute, top: percent(5.0), width: percent(100), ..column(6.0) }).with_children(|h| {
                h.spawn((text("YOUR SHIP", 14.0, HONEY, 6.0), shadow));
                h.spawn((text(seed.name().to_uppercase(), 40.0, if grown { IVORY } else { DIM }, 12.0), shadow));
            });
            if pod.gone.is_some() {
                return;
            }
            // Every bed can be pointed at, and so can the ship that has risen.
            for i in 0..SEEDS.len() {
                root.spawn((Row(i), patch(i), Node { position_type: PositionType::Absolute, top: percent(71), height: percent(25), ..default() }));
            }
            root.spawn((Row(pod.at), Patch(0.0, 2.08), Node { position_type: PositionType::Absolute, top: percent(18), height: percent(50), ..default() }));
            // On the left what it can do, in seeds, and on the right what that means.
            root.spawn(Node { position_type: PositionType::Absolute, left: percent(3), width: percent(27), top: percent(28), align_items: AlignItems::FlexEnd, ..column(20.0) }).with_children(|m| {
                for (sign, what, n) in seed.marks() {
                    let color = if !grown { DIM } else if n > 3 { TEAL } else if n < 3 { RUBY } else { HONEY };
                    m.spawn(Node { column_gap: px(14), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                        r.spawn((text(what, 14.0, IVORY.with_alpha(if grown { 0.8 } else { 0.4 }), 3.0), shadow));
                        r.spawn((ImageNode::new(art.picture(sign)).with_color(color), Node { width: px(34), height: px(34), ..default() }));
                        r.spawn(Node { column_gap: px(6), ..default() }).with_children(|s| {
                            for k in 0..MARKS {
                                let full = k < n;
                                s.spawn((
                                    Node { width: px(15), height: px(25), border: UiRect::all(px(1)), border_radius: BorderRadius::new(px(9), px(9), px(6), px(6)), ..default() },
                                    BackgroundColor(if full { color } else { Color::BLACK.with_alpha(0.45) }),
                                    BorderColor::all(if full { color } else { LINE.with_alpha(0.25) }),
                                    BoxShadow::new(color.with_alpha(if full && grown { 0.45 } else { 0.0 }), px(0), px(0), px(0), px(9)),
                                ));
                            }
                        });
                    });
                }
            });
            root.spawn(Node { position_type: PositionType::Absolute, left: percent(69), width: percent(29), top: percent(31), align_items: AlignItems::FlexStart, ..column(16.0) }).with_children(|w| {
                if grown {
                    for (line, color) in seed.terms().into_iter().zip([TEAL, RUBY]) {
                        w.spawn((text(line, 19.0, color, 0.0), shadow));
                    }
                } else {
                    w.spawn((text(awaits(seed, settings.world), 21.0, HONEY, 0.0), shadow));
                }
                w.spawn((text(if !grown { "NOT GROWN YET" } else if fingers.on { "TAP IT AGAIN" } else { "ENTER, CLICK OR CROSS" }, 12.0, IVORY.with_alpha(0.6), 3.0), shadow, Node { margin: UiRect::top(px(14)), ..default() }));
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::view;

    /// The height of the window decides how large the pod is, so a place is as wide in every wide window, measured in heights.
    #[test]
    fn beds_can_be_pointed_at_in_every_window() {
        for aspect in [16.0 / 10.0, 16.0 / 9.0, 64.0 / 27.0] {
            let view = view(aspect, NEAR);
            let places: Vec<_> = (0..SEEDS.len()).map(|i| share(&patch(i), view.x)).collect();
            assert!(places.windows(2).all(|p| (p[0].0 + p[0].1 - p[1].0).abs() < 1e-3), "no gap and no overlap: {places:?}");
            assert!(places[0].0 > 0.0 && places[3].0 + places[3].1 < 100.0, "all of it is in the picture: {places:?}");
            for (left, width) in places {
                assert!((width / 100.0 * aspect - BEDS * POD / (2.0 * view.y)).abs() < 1e-4, "{left} {width} at {aspect}");
            }
        }
    }

    #[test]
    fn whoever_waits_for_a_ship_reads_what_for() {
        assert_eq!(SEEDS[1..].iter().map(|s| awaits(*s, World::Living)).collect::<Vec<_>>(), ["I", "III", "V"].map(|n| format!("Grows when the boss\nof region {n} falls.")));
    }
}
