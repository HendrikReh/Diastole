//! After a flight: a clod of earth on which something grows as far as the flight got, out of the ship that fell. In the bionic world
//! the Unison hoists the ship up its counting frame instead. Beside it the score, and the ring it leaves in the oldest tree.

use std::f32::consts::TAU;

use bevy::{light::NotShadowCaster, prelude::*, text::LetterSpacing};

use crate::{
    Options, Screen,
    arms::{Drone, Ray},
    art::{Art, Flap, Pulse, Spin, Sway},
    audio::Sfx,
    boss::Piece,
    burst::Tint,
    controls::Controls,
    gift::{self, smooth, spring},
    play::{Enemy, NUMERALS, Pickup, Player, Run, Shot},
    regions,
    scene::{Painter, Stage},
    scores::{self, Scores},
    touch::Fingers,
    ui::{Blink, DIM, HONEY, IVORY, ORCHID, Panel, RUBY, TEAL, clear, group, text},
    world::World,
};

/// How far in front of the camera all of it stands, where in the picture, and how large.
const NEAR: f32 = 12.0;
const PLACE: Vec2 = vec2(-0.44, -0.66);
const SIZE: f32 = 0.80;
/// When it begins to grow, how long it takes for every region, and for the flower at the end.
const REST: f32 = 0.7;
const KNOT: f32 = 0.34;
const BLOOM: f32 = 1.5;
/// Where the plant begins on the clod, and the lowest floor of the frame and the way to the next one. The models have the same numbers.
const FLOOR: f32 = 0.95;
const STOREY: f32 = 0.80;
const DRIFT: usize = 64;
/// In percent of the window: where the name of the region begins, the column with the points, and its distance from the right edge.
/// The name ends where that column begins, and takes a second line if it has to.
const NAME: f32 = 50.0 + 50.0 * PLACE.x + 8.5;
const COLUMN: f32 = 46.0;
const EDGE: f32 = 3.0;
/// The line in front of the name with the gap behind it, and the sizes and spacings of the name and the points.
const DASH: (f32, f32) = (34.0, 12.0);
const NAMED: (f32, f32) = (16.0, 3.0);
const COUNTED: (f32, f32) = (104.0, 2.0);

/// How a flight went, as this screen tells it.
#[derive(Resource, Default)]
struct Epilogue {
    age: f32,
    won: bool,
    /// The region it ended in, counted from 1, and those whose boss it has beaten, from the first to before the last. Not every
    /// flight begins at the beginning.
    reached: usize,
    beaten: std::ops::Range<usize>,
    /// How far everything has grown, in regions, and how many knots have made their sound.
    grown: f32,
    heard: usize,
    score: u32,
    place: Option<usize>,
}

impl Epilogue {
    /// Seconds until everything has grown and has been counted.
    fn done(&self) -> f32 {
        REST + KNOT * self.reached as f32 + if self.won { BLOOM } else { 0.5 }
    }

    /// How far the flower at the end is open.
    fn bloom(&self) -> f32 {
        if self.won { ((self.age - REST - KNOT * self.reached as f32) / BLOOM).max(0.0) } else { 0.0 }
    }
}

/// The plant.
#[derive(Component)]
struct Plant;
/// The frame of the machine.
#[derive(Component)]
struct Mast;
/// The ship of this flight.
#[derive(Component)]
struct Wreck;
/// Light at the end of what grows.
#[derive(Component)]
struct Spark;
/// Something light in the air: where it began in parts of the picture, how far away it is, and its own turn.
#[derive(Component)]
struct Drift(Vec3, f32);
/// A part that grows or moves, with its resting pose.
#[derive(Component)]
struct Shoot(Limb, Transform);
#[derive(Clone, Copy, PartialEq, Debug)]
enum Limb {
    Stem(usize),
    Leaf(usize, usize),
    Berry(usize),
    Tip,
    Cup,
    Fold(usize),
    Kernel,
    Cog(usize),
    Lamp(usize),
    Clamp,
}
/// The points, counting up.
#[derive(Component)]
struct Points;
#[derive(Component)]
struct Head;
/// Writing that appears after so many seconds.
#[derive(Component)]
struct After(f32);
/// The slice of the tree.
#[derive(Component)]
struct Medal;

pub fn plugin(app: &mut App) {
    app.init_resource::<Epilogue>();
    for screen in [Screen::GameOver, Screen::Victory] {
        app.add_systems(OnEnter(screen), open).add_systems(OnExit(screen), (clear::<Panel>, clear::<Stage>));
    }
    app.add_systems(Update, (go_on, dress, still, grow, float, count).chain().run_if(in_state(Screen::GameOver).or_else(in_state(Screen::Victory))));
}

fn open(mut paint: Painter, mut end: ResMut<Epilogue>, run: Res<Run>, screen: Res<State<Screen>>, scores: Res<Scores>, opts: Res<Options>, fingers: Res<Fingers>, small: Query<Entity, Or<(With<Shot>, With<Ray>, With<Drone>, With<Pickup>, (With<Enemy>, Without<Piece>))>>, mut ship: Query<&mut Visibility, With<Player>>) {
    // The land stays in sight, and so does a boss that has won. The rest would only flicker behind the writing.
    small.iter().for_each(|e| paint.commands.entity(e).despawn());
    ship.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    let won = *screen.get() == Screen::Victory;
    *end = Epilogue {
        won,
        reached: run.level + 1,
        beaten: run.began..run.level + won as usize,
        score: run.score,
        place: scores.place(run.score).filter(|_| run.counts()),
        ..default()
    };
    paint.shade(if won { 0.60 } else { 0.80 }, 17.0);
    let below = Transform::from_xyz(0.0, -40.0, -NEAR);
    // The heart of the machine is broken by something that grows, so there the plant comes with the victory only.
    if run.world == World::Living {
        let clod = paint.art.model("clod");
        paint.prop((Mast, clod, below, Visibility::default()));
    } else {
        let mast = paint.art.model("mast");
        paint.prop((Mast, mast, below, Visibility::default()));
    }
    if won || run.world == World::Living {
        let plant = paint.art.model("regrowth");
        paint.prop((Plant, plant, below, Visibility::default()));
    }
    let hull = paint.art.model(run.seed.model(run.world));
    paint.prop((Wreck, hull, below, Visibility::default()));
    paint.prop((Spark, PointLight { color: if won { Color::srgb(1.0, 0.72, 0.42) } else { Color::srgb(0.55, 1.0, 0.80) }, intensity: 0.0, range: 9.0, ..default() }, below));
    let warm = if won { 1.5 } else { 1.0 };
    for (color, intensity, at) in [(Color::srgb(1.0, 0.82, 0.58), 480_000.0 * warm, vec3(-9.0, 5.5, -6.0)), (Color::srgb(0.42, 0.72, 1.0), 380_000.0, vec3(2.5, 3.0, -8.0)), (Color::srgb(1.0, 0.45, 0.35), 120_000.0, vec3(-3.0, -4.0, -8.5))] {
        paint.prop((PointLight { color, intensity, range: 26.0, ..default() }, Transform::from_translation(at)));
    }
    let bits: [&str; 6] = match (won, run.world) {
        (true, _) => ["sunpetal", "petal", "leaf", "petal", "bluepetal", "sunpetal"],
        (false, World::Living) => ["tuft", "leaf", "samara", "tuft", "leaf", "tuft"],
        (false, World::Bionic) => ["tuft", "chip", "vane", "washer", "chip", "samara"],
    };
    for i in 0..if won { DRIFT } else { DRIFT / 2 } {
        let (mesh, mat) = paint.art.bit(bits[i % bits.len()], Tint::Gold);
        let from = vec3(fastrand::f32() * 2.4 - 1.2, fastrand::f32() * 2.4 - 1.2, if i % 7 == 0 { 8.0 + 2.0 * fastrand::f32() } else { 12.5 + 3.5 * fastrand::f32() });
        paint.prop((Drift(from, fastrand::f32() * TAU), NotShadowCaster, Mesh3d(mesh), MeshMaterial3d(mat), below));
    }
    if !opts.bare {
        let view = paint.view(NEAR);
        write(&mut paint.commands, &paint.art, &run, &end, view, fingers.on);
    }
}

/// The beat of this screen, and the way out of it.
fn go_on(time: Res<Time>, input: Res<Controls>, clicks: Res<ButtonInput<MouseButton>>, opts: Res<Options>, run: Res<Run>, mut end: ResMut<Epilogue>, mut scores: ResMut<Scores>, mut next: ResMut<NextState<Screen>>, mut sfx: MessageWriter<Sfx>) {
    end.age += time.delta_secs();
    end.grown = ((end.age - REST) / KNOT).clamp(0.0, end.reached as f32);
    let knots = end.grown as usize;
    if knots > end.heard {
        end.heard = knots;
        sfx.write(Sfx(if knots == end.reached { if end.won { "power" } else { "heart" } } else { "nectar" }));
    }
    // Whoever is still firing sees it grow all the same. The first press only hurries it.
    if (input.accept || clicks.just_pressed(MouseButton::Left)) && end.age > 0.8 && end.age < end.done() {
        end.age = end.done();
    } else if (input.accept || clicks.just_pressed(MouseButton::Left)) && end.age > end.done() + 0.25 || run.watching(&opts) && end.age > end.done() + 4.0 {
        let flight = scores::flight(&run, end.won);
        next.set(if run.counts() && scores.enter(flight) { Screen::Scores } else { regions::home(&run) });
    }
}

/// What the name of a node says it is.
fn limb(name: &str) -> Option<Limb> {
    let mut parts = name.split('_');
    let word = parts.next()?;
    let mut number = || parts.next()?.parse::<usize>().ok();
    Some(match word {
        "stem" => Limb::Stem(number()?),
        "leaf" => Limb::Leaf(number()?, number()?),
        "berry" => Limb::Berry(number()?),
        "fold" => Limb::Fold(number()?),
        "cog" => Limb::Cog(number()?),
        "lamp" => Limb::Lamp(number()?),
        "tip" => Limb::Tip,
        "cup" => Limb::Cup,
        "kernel" => Limb::Kernel,
        "clamp" => Limb::Clamp,
        _ => return None,
    })
}

fn dress(mut commands: Commands, nodes: Query<(Entity, &Name, &Transform), (Without<Shoot>, Without<Mesh3d>)>, above: Query<&ChildOf>, stage: Query<(), Or<(With<Plant>, With<Mast>)>>) {
    for (e, name, rest) in &nodes {
        if let Some(limb) = limb(name)
            && above.iter_ancestors(e).any(|a| stage.contains(a))
        {
            commands.entity(e).insert(Shoot(limb, *rest));
        }
    }
}

/// A ship that has fallen does not beat its wings any more.
fn still(mut commands: Commands, end: Res<Epilogue>, moving: Query<Entity, Or<(With<Flap>, With<Spin>, With<Pulse>, With<Sway>)>>, above: Query<&ChildOf>, wreck: Query<(), With<Wreck>>) {
    if end.won {
        return;
    }
    for e in &moving {
        if above.iter_ancestors(e).any(|a| wreck.contains(a)) {
            commands.entity(e).remove::<(Flap, Spin, Pulse, Sway)>();
        }
    }
}

/// How far knot `i` is out, from 0 to 1.
fn out(grown: f32, i: usize) -> f32 {
    (grown - i as f32).clamp(0.0, 1.0)
}

fn grow(
    time: Res<Time>,
    paint: Painter,
    run: Res<Run>,
    end: Res<Epilogue>,
    mut shoots: Query<(&Shoot, &mut Transform), (Without<Plant>, Without<Mast>, Without<Wreck>, Without<Spark>)>,
    mut stands: Query<(&mut Transform, Has<Plant>), (Or<(With<Plant>, With<Mast>)>, Without<Wreck>, Without<Spark>)>,
    mut ship: Query<&mut Transform, (With<Wreck>, Without<Spark>)>,
    mut spark: Query<(&mut PointLight, &mut Transform), With<Spark>>,
) {
    let (t, view) = (time.elapsed_secs(), paint.view(NEAR));
    let (living, bloom) = (run.world == World::Living, end.bloom());
    // The plant is made with a knot for each of seven regions.
    let knots = shoots.iter().filter(|(s, _)| matches!(s.0, Limb::Stem(_))).count();
    let grown = if end.won { end.grown / end.reached as f32 * knots as f32 } else { end.grown };
    let up = 1.0 - spring(end.age / 0.9);
    let ground = vec3(PLACE.x * view.x, PLACE.y * view.y - 6.0 * up, -NEAR);
    let sway = Quat::from_euler(EulerRot::XYZ, 0.10, 0.10 * (t * 0.35).sin(), 0.012 * (t * 0.7).sin());
    let world = |at: Vec3| ground + sway * (at * SIZE);
    for (mut pose, plant) in &mut stands {
        // What it has counted falls over a little once something grows through it.
        let lean = if !plant && !living { -0.13 * smooth(bloom) } else { 0.0 };
        *pose = Transform::from_translation(ground).with_rotation(sway * Quat::from_rotation_z(lean)).with_scale(Vec3::splat(SIZE));
    }
    // Where the plant ends right now: along the stem that is growing.
    let mut joints: Vec<_> = shoots.iter().filter_map(|(s, _)| if let Limb::Stem(i) = s.0 { Some((i, s.1.translation)) } else { None }).collect();
    joints.extend(shoots.iter().find_map(|(s, _)| (s.0 == Limb::Cup).then_some((knots, s.1.translation))));
    joints.sort_by_key(|j| j.0);
    let at = (grown as usize).min(knots.saturating_sub(1));
    let tip = match (joints.get(at), joints.get(at + 1)) {
        (Some(a), Some(b)) => a.1.lerp(b.1, grown - at as f32),
        _ => Vec3::Y * 0.42,
    };
    let hoist = vec3(0.0, FLOOR + STOREY * (grown - 1.0).max(0.0) - 0.5 * (1.0 - grown.min(1.0)), 0.0);
    for (Shoot(limb, rest), mut pose) in &mut shoots {
        let phase = rest.translation.y * 2.0 + rest.translation.x * 5.0;
        let breeze = 0.045 * (t * 1.3 + phase).sin();
        match *limb {
            Limb::Stem(i) => pose.scale = Vec3::splat(out(grown, i).max(0.001)),
            Limb::Leaf(i, side) => {
                let k = spring((grown - i as f32 - 0.75 - 0.25 * side as f32) / 1.1);
                pose.scale = Vec3::splat(k.max(0.001));
                pose.rotation = rest.rotation * Quat::from_euler(EulerRot::XYZ, 0.9 * (1.0 - k) + breeze, 0.0, breeze);
            }
            // Fruit where a boss has fallen.
            Limb::Berry(i) => pose.scale = Vec3::splat(if i >= end.beaten.start && (i < end.beaten.end || end.won) { spring((grown - i as f32 - 1.0) / 0.9) * (1.0 + 0.06 * (t * 2.6 + phase).sin()) } else { 0.0 }.max(0.001)),
            Limb::Tip => {
                pose.translation = tip;
                pose.rotation = Quat::from_rotation_z(0.10 * (t * 1.1).sin() + 0.5 * breeze);
                pose.scale = Vec3::splat((spring(end.age - REST + 0.35) * (1.0 - smooth(bloom * 3.0))).max(0.001));
            }
            Limb::Cup => pose.scale = Vec3::splat(smooth(bloom * 3.0).max(0.001)),
            Limb::Fold(ring) => {
                let a = (rest.translation.y - cup(&joints)).atan2(rest.translation.x - joints.last().map_or(0.0, |j| j.1.x));
                let open = spring((bloom - 0.12 - 0.10 * (2 - ring.min(2)) as f32) / 0.85);
                pose.rotation = Quat::from_axis_angle(vec3(a.sin(), -a.cos(), 0.0), gift::fold(open, ring) + 0.03 * (t * 1.6 + a * 3.0).sin()) * rest.rotation;
                pose.scale = Vec3::splat((0.25 + 0.75 * open) * smooth(bloom * 4.0)).max(Vec3::splat(0.001));
            }
            // It beats: twice, and a rest.
            Limb::Kernel => {
                let p = (t / 1.05).fract();
                let beat = (-(p * 9.0)).exp() + if p > 0.24 { 0.6 * (-((p - 0.24) * 11.0)).exp() } else { 0.0 };
                pose.scale = Vec3::splat(((1.0 + 0.16 * beat) * smooth((bloom - 0.35) * 2.5)).max(0.001));
            }
            Limb::Cog(i) => {
                let turning = out(end.grown, i) * (1.0 - smooth(bloom * 1.5));
                pose.rotate_local_z(if i % 2 == 0 { 1.6 } else { -1.6 } * turning * time.delta_secs());
            }
            // One light for every region it has counted. They go out when nobody counts any more.
            Limb::Lamp(i) => pose.scale = Vec3::splat((out(end.grown, i) * (1.0 - smooth(bloom * 2.0 - 0.25 * i as f32)) * (1.0 + 0.10 * (t * 6.0).sin())).max(0.001)),
            Limb::Clamp => pose.translation = if end.won { vec3(0.0, FLOOR - 0.3, 0.0) } else { hoist },
        }
    }
    for mut s in &mut ship {
        *s = if end.won {
            // Round and round the stalk, and then it rests beside the flower.
            let k = smooth(end.grown / end.reached as f32);
            let round = k * TAU * 1.5 - 0.5;
            let climb = world(vec3(1.75 * round.sin(), 0.8 + 4.4 * k, 0.6 + 1.5 * round.cos()));
            let berth = world(vec3(2.05, 4.55 + 0.12 * (t * 1.2).sin(), 1.6));
            Transform::from_translation(climb.lerp(berth, smooth(bloom))).with_rotation(Quat::from_euler(EulerRot::XYZ, -0.3, 0.55 * (round.cos() * (1.0 - bloom.min(1.0))) + 0.25 * (t * 0.8).sin(), 0.5 * round.cos() * (1.0 - bloom.min(1.0)) + 0.20))
        } else if living {
            // On its side, half in the moss.
            Transform::from_translation(world(vec3(-0.28, 0.34, 0.55))).with_rotation(sway * Quat::from_euler(EulerRot::ZYX, 1.22, 0.55, -0.35))
        } else {
            Transform::from_translation(world(hoist + vec3(0.0, 0.05, 0.86))).with_rotation(sway * Quat::from_rotation_y(0.05 * (t * 0.9).sin()))
        }
        .with_scale(Vec3::splat(0.60));
    }
    for (mut lamp, mut place) in &mut spark {
        *place = Transform::from_translation(world(if knots == 0 { hoist + Vec3::Z * 1.9 } else { tip + vec3(0.2, 0.2 + 0.4 * bloom.min(1.0), 1.5) }));
        lamp.intensity = if knots == 0 { 38_000.0 } else { 90_000.0 } * smooth(end.age - REST + 0.4) + 130_000.0 * smooth(bloom);
    }
}

/// How high the middle of the flower is.
fn cup(joints: &[(usize, Vec3)]) -> f32 {
    joints.last().map_or(0.0, |j| j.1.y) + 0.42
}

/// Petals rise with the flower, and what is left of a ship settles.
fn float(time: Res<Time>, paint: Painter, end: Res<Epilogue>, mut air: Query<(&Drift, &mut Transform)>) {
    let t = time.elapsed_secs();
    let fall = if end.won { 0.085 } else { -0.050 };
    let gust = 0.5 * (1.0 - (-1.2 * end.bloom()).exp());
    for (Drift(from, phase), mut pose) in &mut air {
        let view = paint.view(from.z);
        let speed = 0.6 + 0.5 * (phase * 3.0).sin().abs();
        let climb = (from.y + fall * speed * end.age + gust * speed + 1.2).rem_euclid(2.4) - 1.2;
        *pose = Transform::from_xyz((from.x + 0.06 * (t * 0.6 + phase).sin()) * view.x, climb * view.y, -from.z)
            .with_scale(Vec3::splat(0.60))
            .with_rotation(Quat::from_euler(EulerRot::XYZ, t * 0.7 + phase, t * 0.5 + phase * 2.0, *phase));
    }
}

fn ordinal(n: usize) -> &'static str {
    ["ST", "ND", "RD"].get(n - 1).copied().unwrap_or("TH")
}

fn write(commands: &mut Commands, art: &Art, run: &Run, end: &Epilogue, view: Vec2, touch: bool) {
    let words = run.world.words();
    let (head, line) = if end.won { words.won } else { words.lost };
    let column = |gap: f32| Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(gap), ..default() };
    let shadow = |by: f32| TextShadow { offset: Vec2::splat(by), color: Color::BLACK.with_alpha(0.8) };
    let night = |a: f32| Color::BLACK.with_alpha(a);
    let counted = REST + KNOT * end.reached as f32;
    commands
        .spawn((
            Panel,
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
            BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(night(0.0), 38.0), ColorStop::percent(night(0.62), 62.0), ColorStop::percent(night(0.74), 100.0)])),
        ))
        .with_children(|root| {
            // Beside the end of the plant: how far that was.
            if !end.won {
                let high = if run.world == World::Living { 0.42 + 0.735 * end.reached as f32 } else { FLOOR + STOREY * (end.reached as f32 - 1.0) };
                let y = PLACE.y * view.y + SIZE * high;
                root.spawn((
                    After(counted + 0.1),
                    Visibility::Hidden,
                    // Without a height of its own, so that its middle stays there however many lines it has.
                    Node { position_type: PositionType::Absolute, left: percent(NAME), right: percent(EDGE + COLUMN), bottom: percent(50.0 + 50.0 * y / view.y - 0.9), height: px(0), align_items: AlignItems::Center, column_gap: px(DASH.1), ..default() },
                    children![
                        (Node { width: px(DASH.0), height: px(2), flex_shrink: 0.0, ..default() }, BackgroundColor(HONEY.with_alpha(0.7))),
                        (Node { flex_direction: FlexDirection::Column, row_gap: px(2), ..default() }, children![
                            (text(NUMERALS[run.level], 26.0, HONEY, 3.0), shadow(2.0)),
                            (text(run.here().title.to_uppercase(), NAMED.0, HONEY, NAMED.1), shadow(2.0)),
                        ]),
                    ],
                ));
            }
            root.spawn(Node { position_type: PositionType::Absolute, right: percent(EDGE), width: percent(COLUMN), height: percent(100), justify_content: JustifyContent::Center, ..column(0.0) }).with_children(|c| {
                c.spawn((Head, text(head, 40.0, if end.won { TEAL } else { RUBY }.with_alpha(0.0), 0.0), shadow(3.0)));
                c.spawn((text(line, 15.0, IVORY.with_alpha(0.72), 0.0), TextLayout::justify(Justify::Center), shadow(1.0), Node { margin: UiRect::top(px(10)), max_width: px(620), ..default() }));
                c.spawn((Points, text("0", COUNTED.0, HONEY, COUNTED.1), shadow(4.0), Node { margin: UiRect::top(px(26)), ..default() }));
                // What the flight was like, in signs.
                c.spawn(Node { column_gap: px(38), margin: UiRect::top(px(4)), ..default() }).with_children(|r| {
                    let (daring, misses) = run.daring();
                    for (i, (sign, fact, color)) in [("sign_spike", run.kills.to_string(), IVORY), ("sign_comet", misses.to_string(), ORCHID), ("sign_flame", format!("x{daring:.1}"), ORCHID)].into_iter().enumerate() {
                        r.spawn((
                            After(counted + 0.12 * i as f32),
                            Visibility::Hidden,
                            Node { align_items: AlignItems::Center, column_gap: px(11), ..default() },
                            children![(ImageNode::new(art.picture(sign)).with_color(color), Node { width: px(34), height: px(34), ..default() }), (text(fact, 27.0, color, 0.0), shadow(2.0))],
                        ));
                    }
                });
                if !run.gifts.is_empty() {
                    c.spawn((After(counted + 0.4), Visibility::Hidden, Node { margin: UiRect::top(px(18)), ..default() }, children![gift::worn(art, run, 58.0)]));
                }
                match (run.no_score(), end.place) {
                    (Some(why), _) => {
                        c.spawn((After(counted + 0.5), Visibility::Hidden, text(format!("{why}, SO NO HIGH SCORE"), 14.0, DIM, 2.0), Node { margin: UiRect::top(px(34)), ..default() }));
                    }
                    (None, Some(i)) => {
                        // The ring in the oldest tree.
                        c.spawn((
                            Medal,
                            UiTransform::from_scale(Vec2::ZERO),
                            Node { width: px(212), height: px(212), margin: UiRect::top(px(22)), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
                            BoxShadow::new(HONEY.with_alpha(0.35), px(0), px(0), px(-26), px(46)),
                        ))
                        .with_children(|m| {
                            m.spawn((ImageNode::new(art.picture("rings")).with_color(Color::srgb(0.86, 0.80, 0.72)), Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() }));
                            m.spawn((text((i + 1).to_string(), 92.0, IVORY, 0.0), TextShadow { offset: Vec2::splat(4.0), color: Color::srgb(0.10, 0.04, 0.01) }));
                            m.spawn((text(ordinal(i + 1), 24.0, HONEY, 1.0), TextShadow { offset: Vec2::splat(2.0), color: Color::srgb(0.10, 0.04, 0.01) }, Node { align_self: AlignSelf::FlexStart, margin: UiRect::new(px(4), px(0), px(66), px(0)), ..default() }));
                        });
                    }
                    (None, None) => {}
                }
                if let Some(new) = run.sprouted {
                    c.spawn((After(counted + 0.7), Visibility::Hidden, text(format!("NEW SHIP: {}", new.name().to_uppercase()), 18.0, TEAL, 4.0), shadow(2.0), Node { margin: UiRect::top(px(16)), ..default() }));
                }
            });
            root.spawn((
                After(end.done() + 0.4),
                Visibility::Hidden,
                Node { position_type: PositionType::Absolute, right: percent(EDGE), width: percent(COLUMN), bottom: percent(4), justify_content: JustifyContent::Center, ..default() },
                children![(Blink, text(if touch { "TAP TO GO ON" } else { "ENTER, CLICK OR CROSS TO GO ON" }, 13.0, IVORY, 3.0))],
            ));
        });
}

/// The points count up with what grows, and the rest follows.
fn count(
    end: Res<Epilogue>,
    mut points: Query<(&mut Text, &mut UiTransform), (With<Points>, Without<Medal>)>,
    mut head: Query<(&mut LetterSpacing, &mut TextColor), With<Head>>,
    mut later: Query<(&After, &mut Visibility)>,
    mut medal: Query<&mut UiTransform, With<Medal>>,
) {
    let k = smooth((end.age - REST + 0.2) / (KNOT * end.reached as f32 + 0.3));
    for (mut t, mut u) in &mut points {
        t.set_if_neq(Text(group((end.score as f64 * k as f64).round() as u32)));
        let since = end.age - REST - KNOT * end.reached as f32 - 0.1;
        u.scale = Vec2::splat(1.0 + if since > 0.0 { 0.10 * (-5.0 * since).exp() } else { 0.0 });
    }
    let k = smooth(end.age / 1.2);
    for (mut gap, mut color) in &mut head {
        *gap = LetterSpacing::Px(1.0 + 8.0 * k);
        color.0.set_alpha(k);
    }
    for (a, mut v) in &mut later {
        v.set_if_neq(if end.age > a.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
    for mut u in &mut medal {
        let k = ((end.age - REST - KNOT * end.reached as f32 - 0.25) / 0.55).clamp(0.0, 1.0);
        u.scale = Vec2::splat(spring(k));
        u.rotation = Rot2::radians(-0.9 * (1.0 - smooth(k)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The models have these names, and a typo would leave a part where it is.
    #[test]
    fn the_parts_of_what_grows_are_known() {
        assert_eq!(["stem_3", "leaf_2_1", "berry_0", "fold_1_4", "cog_5", "lamp_2", "tip", "cup", "kernel", "clamp", "body"].map(limb), [
            Some(Limb::Stem(3)), Some(Limb::Leaf(2, 1)), Some(Limb::Berry(0)), Some(Limb::Fold(1)), Some(Limb::Cog(5)), Some(Limb::Lamp(2)), Some(Limb::Tip), Some(Limb::Cup), Some(Limb::Kernel), Some(Limb::Clamp), None,
        ]);
    }

    #[test]
    fn it_grows_as_far_as_the_flight_got() {
        let end = |reached, won| Epilogue { reached, won, ..default() };
        assert!((1..7).all(|n| end(n, false).done() < end(n + 1, false).done()) && end(7, true).done() < 5.0, "nobody waits long");
        assert_eq!((0..4).map(|i| out(2.5, i)).collect::<Vec<_>>(), [1.0, 1.0, 0.5, 0.0]);
        assert_eq!(end(7, false).bloom(), 0.0, "only a freed heart flowers");
    }

    /// The interface is always 900 points high, and every letter of its font takes 0.6 of its size.
    #[test]
    fn names_and_points_stay_apart() {
        let long = |letters: usize, (size, gap): (f32, f32)| letters as f32 * (0.6 * size + gap);
        for wide in [1440.0, 1600.0] {
            let room = wide * (100.0 - EDGE - COLUMN - NAME) / 100.0 - DASH.0 - DASH.1;
            for title in World::ALL.iter().flat_map(|w| w.levels()).map(|l| l.title) {
                assert!(title.split(' ').all(|word| long(word.len(), NAMED) < room), "{title} is too long for {room}");
            }
            // They jump to 1.1 of their size when all of them have been counted.
            assert!(1.1 * long(group(9_999_999).len(), COUNTED) < wide * COLUMN / 100.0, "seven digits");
        }
    }

    #[test]
    fn places_are_read_aloud_correctly() {
        assert_eq!([1, 2, 3, 4, 10].map(ordinal), ["ST", "ND", "RD", "TH", "TH"]);
    }
}
