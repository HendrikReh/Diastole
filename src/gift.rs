//! The gift: after its boss the healed land offers three mutations, each in a flower that opens. The ship takes one, or none, and lives with it.

use std::f32::consts::TAU;

use bevy::{light::NotShadowCaster, prelude::*, text::LetterSpacing, ui::UiGlobalTransform};

use crate::{
    Options, Screen,
    arms::{Drone, Ray},
    art::Art,
    audio::Sfx,
    burst::Tint,
    controls::Controls,
    design::{Gift, Nature, OFFER},
    play::{Pickup, Player, Run, Shot},
    scene::{Painter, Stage},
    touch::Fingers,
    ui::{DIM, GLASS, HONEY, IVORY, LINE, Mouse, ORCHID, Panel, RUBY, Row, TEAL, clear, text},
    voice::Say,
};

/// Seconds before a choice counts, so that whoever is still firing does not take one unseen.
const CALM: f32 = 0.8;
/// Seconds between the choice and the shop, and when in between the ship has the gift.
const SAVOUR: f32 = 2.4;
const DRINK: f32 = 1.35;
/// How far in front of the camera the flowers stand, and where: parts of half the picture's width and height.
const NEAR: f32 = 12.0;
const BESIDE: f32 = 0.60;
const ABOVE: f32 = 0.13;
/// What each flower shines with.
const LIGHTS: [Color; OFFER] = [HONEY, ORCHID, TEAL];
/// What the land lets fly for joy.
const JOY: [&str; 6] = ["sunpetal", "leaf", "petal", "samara", "bluepetal", "petal"];
const PETALS: usize = 84;

#[derive(Resource, Default)]
struct Altar {
    offer: Vec<Gift>,
    /// A gift, or one past the last for none.
    at: usize,
    age: f32,
    /// Seconds since the choice.
    taken: Option<f32>,
    dirty: bool,
    /// How far each flower is open.
    open: [f32; OFFER],
}

/// A flower on the stage, by number.
#[derive(Component)]
struct Cradle(usize);
/// The picture of the gift in it.
#[derive(Component)]
struct Kept(usize);
/// The light in it.
#[derive(Component)]
struct Shine(usize);
/// The ship, which comes for its gift.
#[derive(Component)]
struct Guest;
/// A petal in the air: where it began, in parts of the picture, how fast it rises, and its own turn.
#[derive(Component)]
struct Joy {
    from: Vec3,
    speed: f32,
    phase: f32,
}
/// A part of a flower that moves, with the flower it belongs to and its resting pose.
#[derive(Component)]
struct Frond(usize, Limb, Transform);
#[derive(Clone, Copy, PartialEq, Debug)]
enum Limb {
    /// A petal, by its ring.
    Fold(usize),
    Wick,
    Kernel,
}
/// The writing below a flower comes up after it, by number.
#[derive(Component)]
struct Rising(usize);
/// The headline spreads its letters.
#[derive(Component)]
struct Headline;

pub fn plugin(app: &mut App) {
    app.init_resource::<Altar>()
        .init_resource::<Pointed>()
        .add_systems(OnEnter(Screen::Paused), |mut at: ResMut<Pointed>| at.0 = None)
        .add_systems(Update, point_out.run_if(in_state(Screen::Paused)))
        .add_systems(OnEnter(Screen::Gift), open)
        .add_systems(OnExit(Screen::Gift), (clear::<Panel>, clear::<Stage>))
        .add_systems(Update, (choose, show, dress, grow, fly, liven).chain().run_if(in_state(Screen::Gift)));
}

fn open(mut paint: Painter, mut altar: ResMut<Altar>, run: Res<Run>, fired: Query<Entity, Or<(With<Shot>, With<Ray>, With<Drone>, With<Pickup>)>>, mut ship: Query<&mut Visibility, With<Player>>, mut say: MessageWriter<Say>, mut sfx: MessageWriter<Sfx>) {
    *altar = Altar { offer: Gift::offer(&run.gifts, |n| fastrand::usize(..n)), dirty: true, ..default() };
    altar.at = altar.offer.len() / 2;
    // Time stands still now. What hangs in the air would only be in the way, and the ship is gone with this region anyway.
    fired.iter().for_each(|e| paint.commands.entity(e).despawn());
    ship.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    say.write(Say("gift".into()));
    sfx.write(Sfx("power"));

    // The land stays in sight behind the flowers, out of focus.
    paint.shade(0.66, 17.0);
    let below = Transform::from_xyz(0.0, -40.0, -NEAR);
    for (i, gift) in altar.offer.iter().enumerate() {
        let model = paint.art.model(&format!("cradle_{i}"));
        let flower = paint.prop((Cradle(i), model, below, Visibility::default()));
        paint.commands.entity(flower).with_child((Shine(i), PointLight { color: LIGHTS[i], intensity: 0.0, range: 9.0, ..default() }, Transform::from_xyz(0.0, 0.2, 2.6)));
        let picture = paint.quad(gift.key(), LinearRgba::rgb(1.25, 1.25, 1.25), Vec2::ONE, below.translation);
        paint.commands.entity(picture).insert(Kept(i));
    }
    let hull = paint.art.model(run.seed().model(run.world()));
    let ship = paint.prop((Guest, hull, below, Visibility::default()));
    paint.commands.entity(ship).with_child((Shine(OFFER), PointLight { color: Color::srgb(1.0, 0.86, 0.60), intensity: 0.0, range: 16.0, ..default() }, Transform::from_xyz(0.0, 0.5, 2.8)));
    for (color, intensity, at) in [(Color::srgb(1.0, 0.84, 0.62), 420_000.0, vec3(-6.0, 5.0, -5.5)), (Color::srgb(0.45, 0.80, 1.0), 260_000.0, vec3(7.0, -1.0, -7.0))] {
        paint.prop((PointLight { color, intensity, range: 24.0, ..default() }, Transform::from_translation(at)));
    }
    for i in 0..PETALS {
        let (mesh, mat) = paint.art.bit(JOY[i % JOY.len()], Tint::Gold);
        // A few close to the lens, most of them between the flowers and the land.
        let z = if i % 8 == 0 { 6.5 + fastrand::f32() * 2.0 } else { 11.0 + 5.0 * fastrand::f32() };
        let joy = Joy { from: vec3(fastrand::f32() * 2.2 - 1.1, -1.15 - 1.6 * fastrand::f32(), z), speed: 0.10 + 0.13 * fastrand::f32(), phase: fastrand::f32() * TAU };
        paint.prop((joy, NotShadowCaster, Mesh3d(mesh), MeshMaterial3d(mat), below));
    }
}

/// What the name of a node in a flower says it does.
fn limb(name: &str) -> Option<Limb> {
    let mut parts = name.split('_');
    Some(match parts.next()? {
        "fold" => Limb::Fold(parts.next()?.parse().ok()?),
        "wick" => Limb::Wick,
        "kernel" => Limb::Kernel,
        _ => return None,
    })
}

/// Finds the parts that move as soon as a flower is there.
fn dress(mut commands: Commands, nodes: Query<(Entity, &Name, &Transform), (Without<Frond>, Without<Mesh3d>)>, above: Query<&ChildOf>, flowers: Query<&Cradle>) {
    for (e, name, rest) in &nodes {
        if let Some(limb) = limb(name)
            && let Some(flower) = above.iter_ancestors(e).find_map(|a| flowers.get(a).ok())
        {
            commands.entity(e).insert(Frond(flower.0, limb, *rest));
        }
    }
}

/// How far a petal of this ring stands up around the gift, in radians. Open is 1, and at 0 the tips meet.
pub fn fold(open: f32, ring: usize) -> f32 {
    (1.0 - open) * (1.72 - 0.16 * ring as f32)
}

/// From 0 to 1, a little too far, and back.
pub fn spring(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.2 * k.powi(3) + 1.2 * k.powi(2)
}

pub fn smooth(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Where a flower's middle is when it stands.
fn home(i: usize, n: usize, view: Vec2) -> Vec3 {
    vec3((i as f32 - (n as f32 - 1.0) / 2.0) * BESIDE * view.x, ABOVE * view.y, -NEAR)
}

/// The flowers shoot up, open for whoever looks at them, and close when their gift is not wanted.
fn grow(
    time: Res<Time>,
    paint: Painter,
    mut altar: ResMut<Altar>,
    mut flowers: Query<(&Cradle, &mut Transform), Without<Frond>>,
    mut fronds: Query<(&Frond, &mut Transform)>,
    mut shines: Query<(&Shine, &mut PointLight)>,
) {
    let (t, dt, view, n) = (time.elapsed_secs(), time.delta_secs(), paint.view(NEAR), altar.offer.len());
    let (at, age, taken) = (altar.at, altar.age, altar.taken);
    for (i, open) in altar.open.iter_mut().enumerate() {
        let want = match taken {
            None if age < 0.55 + 0.16 * i as f32 => 0.0,
            None => if i == at { 1.0 } else { 0.52 },
            // Wide open to let it go.
            Some(_) => if i == at { 1.10 } else { -0.05 },
        };
        *open += (want - *open) * (1.0 - (-5.0 * dt).exp());
    }
    for (Cradle(i), mut pose) in &mut flowers {
        let (up, phase) = (spring((age - 0.16 * *i as f32) / 1.0), *i as f32 * 2.1);
        let gone = taken.map_or(0.0, |s| if *i == at { 0.0 } else { (s / 1.3).min(1.0).powi(2) });
        pose.translation = home(*i, n, view) - Vec3::Y * 9.0 * (1.0 - up + gone);
        pose.scale = Vec3::splat(0.74 + 0.20 * altar.open[*i]);
        pose.rotation = Quat::from_euler(EulerRot::YXZ, 0.10 * (t * 0.6 + phase).sin(), -0.10 + 0.05 * (t * 0.8 + phase).sin(), 0.05 * (t * 0.5 + phase).sin());
    }
    for (Frond(i, limb, rest), mut pose) in &mut fronds {
        let (open, a) = (altar.open[*i], rest.translation.y.atan2(rest.translation.x));
        // Around the tangent, from flat towards the camera.
        let up = |by: f32| Quat::from_axis_angle(vec3(a.sin(), -a.cos(), 0.0), by) * rest.rotation;
        match limb {
            Limb::Fold(ring) => pose.rotation = up(fold(open, *ring) + 0.035 * (t * 1.7 + a * 3.0 + *ring as f32).sin()),
            Limb::Wick => {
                pose.rotation = up(fold(open, 1) * 0.7 + 0.09 * (t * 2.3 + a * 5.0).sin());
                pose.scale = rest.scale * (0.45 + 0.55 * open.max(0.0));
            }
            Limb::Kernel => pose.scale = rest.scale * (0.9 + 0.12 * open + 0.03 * (t * 3.0).sin()),
        }
    }
    let drunk = taken.map_or(0.0, |s| (1.0 - (s - DRINK).abs() / 0.4).max(0.0));
    for (Shine(i), mut lamp) in &mut shines {
        lamp.intensity = match altar.open.get(*i) {
            Some(open) => 330_000.0 * open.max(0.0).powi(3) * (1.0 + 0.10 * (t * 3.0).sin()),
            // The ship lights up when it has what it came for.
            None => if at < n { 40_000.0 + 1_800_000.0 * drunk * drunk } else { 0.0 },
        };
    }
}

/// The gifts hover in their flowers. The one that is taken goes to the ship, and so do the petals in the air.
fn fly(time: Res<Time>, paint: Painter, altar: Res<Altar>, mut gifts: Query<(&Kept, &mut Transform), (Without<Guest>, Without<Joy>)>, mut ship: Query<&mut Transform, (With<Guest>, Without<Joy>)>, mut joys: Query<(&Joy, &mut Transform)>) {
    let (t, view, n) = (time.elapsed_secs(), paint.view(NEAR), altar.offer.len());
    let taken = altar.taken.filter(|_| altar.at < n);
    let come = taken.map_or(0.0, |s| smooth(s / 0.9));
    let leave = taken.map_or(0.0, |s| ((s - DRINK - 0.45) / 0.55).clamp(0.0, 1.0));
    let berth = vec3(0.0, view.y * (-0.30 - 1.3 * (1.0 - come) + 2.6 * leave * leave), -NEAR + 3.0);
    for mut s in &mut ship {
        let twirl = taken.map_or(0.0, |s| smooth((s - DRINK) / 0.6) * TAU);
        *s = Transform::from_translation(berth).with_scale(Vec3::splat(0.70)).with_rotation(Quat::from_rotation_y(twirl + 0.2 * (t * 1.4).sin()));
    }
    for (Kept(i), mut pose) in &mut gifts {
        let open = altar.open[*i].max(0.0);
        let up = spring((altar.age - 0.16 * *i as f32) / 1.0);
        let rest = home(*i, n, view) + vec3(0.0, 0.06 * (t * 1.5 + *i as f32).sin() - 9.0 * (1.0 - up), 0.70 + 0.35 * open);
        let (mut at, mut size) = (rest, (0.56 + 0.62 * open) * (1.0 + 0.02 * (t * 2.4).sin()));
        if altar.taken.is_some() && *i != altar.at {
            size *= (1.0 - altar.taken.unwrap_or_default() / 0.4).max(0.0);
        } else if let Some(s) = taken {
            // Up out of the flower first, then down into the ship.
            let (lift, drop) = (smooth(s / 0.6), smooth((s - 0.65) / (DRINK - 0.65)));
            at = rest.lerp(vec3(rest.x * 0.55, view.y * 0.34, -NEAR + 2.4), lift).lerp(berth + Vec3::Z * 0.8, drop);
            size *= (1.0 + 0.35 * lift) * (1.0 - drop);
        }
        *pose = Transform::from_translation(at).with_scale(Vec3::splat(size.max(0.001))).with_rotation(Quat::from_rotation_z(0.05 * (t * 1.6 + *i as f32).sin()));
    }
    for (joy, mut pose) in &mut joys {
        // A gust at first, then they only sail.
        let height = joy.speed * (altar.age + 5.5 * (1.0 - (-1.3 * altar.age).exp()));
        let y = (joy.from.y + height + 1.2).rem_euclid(2.4) - 1.2;
        let risen = joy.from.y + height > -1.2;
        let view = paint.view(joy.from.z);
        let mut at = vec3((joy.from.x + 0.05 * (t * 0.7 + joy.phase).sin()) * view.x, if risen { y * view.y } else { -30.0 }, -joy.from.z);
        let mut size = 0.62;
        if let Some(s) = taken {
            // They whirl around the ship, closer and closer, until it has drunk. Then they fly out to all sides.
            let (near, out) = (smooth((s - 0.05 * joy.phase) / 0.95), (s - DRINK).max(0.0));
            let ring = (1.0 - smooth((s - 0.7) / (DRINK - 0.7))) * (1.1 + joy.speed * 5.0) + (7.0 + 30.0 * joy.speed) * (1.0 - (-1.5 * out).exp());
            let turn = joy.phase * 7.0 + 5.0 * s.min(DRINK) + 0.5 * out;
            at = at.lerp(berth + vec3(ring * turn.cos(), ring * 0.85 * turn.sin(), 0.5 * joy.phase.sin()), near);
            size = 0.62 - 0.22 * near + 0.30 * smooth(out / 0.3);
        }
        *pose = Transform::from_translation(at).with_scale(Vec3::splat(size.max(0.001))).with_rotation(Quat::from_euler(EulerRot::XYZ, t * 0.9 + joy.phase, t * 0.6 + joy.phase * 2.0, joy.phase));
    }
}

/// Left and right along the cards, down to the way out below them.
fn walk(at: usize, cards: usize, go: &Controls) -> usize {
    match at {
        _ if at >= cards => if go.up { cards / 2 } else { cards },
        _ if go.right => (at + 1) % cards,
        _ if go.left => (at + cards - 1) % cards,
        _ if go.down => cards,
        _ => at,
    }
}

fn choose(
    time: Res<Time>,
    input: Res<Controls>,
    opts: Res<Options>,
    mut altar: ResMut<Altar>,
    mut run: ResMut<Run>,
    mut mouse: Mouse,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
    mut say: MessageWriter<Say>,
) {
    altar.age += time.delta_secs();
    // Nothing to savour.
    let none = altar.at >= altar.offer.len();
    if let Some(t) = &mut altar.taken {
        let was = *t;
        *t += time.delta_secs();
        let now = *t;
        if was < DRINK && now >= DRINK && altar.at < altar.offer.len() {
            sfx.write(Sfx("power"));
        }
        if now > if none { 1.0 } else { SAVOUR } {
            next.set(Screen::Shop);
        }
        return;
    }
    let (was, cards) = (altar.at, altar.offer.len());
    let mut accept = input.accept;
    if let Some((at, click)) = mouse.card(altar.at, altar.offer.len() + 1) {
        altar.at = at;
        accept |= click;
    }
    altar.at = walk(altar.at, cards, &input);
    // Whoever watches the demo wants to read them.
    if run.watching(&opts) && altar.age > if run.demo() { 4.5 } else { 2.0 } {
        altar.at = fastrand::usize(..cards.max(1));
        accept = true;
    }
    if altar.at != was {
        altar.dirty = true;
        sfx.write(Sfx("move"));
    }
    if !accept || altar.age < CALM {
        return;
    }
    altar.dirty = true;
    match altar.offer.get(altar.at).copied() {
        Some(gift) => {
            run.take(gift);
            info!("gift after region {}: {}", run.level + 1, gift.name());
            altar.taken = Some(0.0);
            say.write(Say(gift.key().into()));
            sfx.write(Sfx("buy"));
        }
        None => {
            altar.taken = Some(0.0);
            sfx.write(Sfx("move"));
        }
    }
}

fn show(mut commands: Commands, art: Res<Art>, run: Res<Run>, mut altar: ResMut<Altar>, old: Query<Entity, With<Panel>>) {
    if !altar.dirty {
        return;
    }
    altar.dirty = false;
    old.iter().for_each(|e| commands.entity(e).despawn());
    let column = |gap: f32| Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(gap), ..default() };
    let shadow = TextShadow { offset: Vec2::splat(2.0), color: Color::BLACK.with_alpha(0.8) };
    let night = |a: f32| Color::BLACK.with_alpha(a);
    commands
        .spawn((
            Panel,
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), ..default() },
            // Dark only where there is something to read.
            BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(night(0.72), 0.0), ColorStop::percent(night(0.0), 24.0), ColorStop::percent(night(0.0), 58.0), ColorStop::percent(night(0.80), 80.0), ColorStop::percent(night(0.88), 100.0)])),
        ))
        .with_children(|root| {
            root.spawn(Node { position_type: PositionType::Absolute, top: percent(4.5), width: percent(100), ..column(7.0) }).with_children(|h| {
                h.spawn(Node { column_gap: px(18), align_items: AlignItems::Center, ..default() }).with_children(|r| {
                    let stroke = |r: &mut ChildSpawnerCommands, from: f32, to: f32| {
                        r.spawn((Node { width: px(130), height: px(1), ..default() }, BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(HONEY.with_alpha(from), 0.0), ColorStop::percent(HONEY.with_alpha(to), 100.0)]))));
                    };
                    stroke(r, 0.0, 0.8);
                    r.spawn((text(run.here().title.to_uppercase(), 16.0, HONEY, 6.0), shadow));
                    stroke(r, 0.8, 0.0);
                });
                h.spawn((Headline, text(run.world().words().grateful, 42.0, IVORY.with_alpha(0.0), 0.0), shadow));
            });
            let taken = altar.taken.is_some();
            for (i, gift) in altar.offer.iter().enumerate() {
                let (on, gone) = (i == altar.at, taken && i != altar.at);
                if gone {
                    continue;
                }
                let left = 50.0 + 50.0 * BESIDE * (i as f32 - (altar.offer.len() as f32 - 1.0) / 2.0) - 14.0;
                // The whole flower can be pointed at.
                root.spawn((
                    Row(i),
                    Rising(i),
                    UiTransform::from_translation(Val2::px(0.0, 2000.0)),
                    Node { position_type: PositionType::Absolute, left: percent(left), width: percent(28), top: percent(17), height: percent(64), justify_content: JustifyContent::FlexEnd, ..column(10.0) },
                ))
                .with_children(|c| {
                    let dark = RadialGradient::new(UiPosition::CENTER, RadialGradientShape::Ellipse(percent(50), percent(50)), vec![ColorStop::percent(night(0.80), 0.0), ColorStop::percent(night(0.58), 50.0), ColorStop::percent(night(0.0), 100.0)]);
                    c.spawn((Node { padding: UiRect::axes(px(20), px(22)), min_width: px(400), ..column(10.0) }, BackgroundGradient::from(dark))).with_children(|c| {
                        c.spawn((text(gift.name(), if on { 31.0 } else { 23.0 }, if on { HONEY } else { IVORY.with_alpha(0.78) }, 1.0), shadow));
                        c.spawn(chips(&art, *gift, if on { 28.0 } else { 23.0 }, if on { 1.0 } else { 0.72 }));
                    });
                });
            }
            if taken {
                return;
            }
            // In words, only for the one under the cursor.
            root.spawn(Node { position_type: PositionType::Absolute, bottom: percent(4.0), width: percent(100), ..column(18.0) }).with_children(|w| {
                w.spawn(Node { column_gap: px(26), align_items: AlignItems::Center, height: px(28), ..default() }).with_children(|w| match altar.offer.get(altar.at) {
                    Some(gift) => gift.terms().into_iter().zip([TEAL, RUBY]).for_each(|(line, color)| {
                        w.spawn((text(line, 19.0, color, 0.0), shadow));
                    }),
                    None => {
                        w.spawn((text("You stay as you are.", 19.0, IVORY, 0.0), shadow));
                    }
                });
                let on = altar.at == altar.offer.len();
                w.spawn((
                    Row(altar.offer.len()),
                    Node { padding: UiRect::axes(px(30), px(10)), border: UiRect::all(px(if on { 2 } else { 1 })), border_radius: BorderRadius::all(px(24)), ..default() },
                    BackgroundColor(GLASS.with_alpha(0.86)),
                    BorderColor::all(if on { HONEY } else { LINE }),
                    children![text("TAKE NOTHING", 15.0, if on { IVORY } else { DIM }, 4.0)],
                ));
            });
        });
}

fn liven(altar: Res<Altar>, mut writing: Query<(&Rising, &mut UiTransform)>, mut head: Query<(&mut LetterSpacing, &mut TextColor), With<Headline>>) {
    for (r, mut u) in &mut writing {
        u.translation = Val2::px(0.0, 500.0 * (1.0 - smooth((altar.age - 0.35 - 0.16 * r.0 as f32) / 0.6)));
    }
    let k = smooth(altar.age / 1.3);
    for (mut gap, mut color) in &mut head {
        *gap = LetterSpacing::Px(2.0 + 11.0 * k);
        color.0 = IVORY.with_alpha(k);
    }
}

/// What a gift changes, in signs: teal for the better, ruby for the worse.
fn chips(art: &Art, gift: Gift, size: f32, clear: f32) -> impl Bundle {
    let all: Vec<_> = Nature::of(&[gift]).changes().into_iter().map(|c| (art.picture(c.sign), c.amount, if c.good { TEAL } else { RUBY })).collect();
    (
        Node { flex_wrap: FlexWrap::Wrap, justify_content: JustifyContent::Center, column_gap: px(size * 0.35), row_gap: px(size * 0.3), ..default() },
        Children::spawn(SpawnIter(all.into_iter().map(move |(sign, amount, color)| {
            (
                Node { align_items: AlignItems::Center, column_gap: px(size * 0.3), padding: UiRect::axes(px(size * 0.42), px(size * 0.2)), border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, ..default() },
                BackgroundColor(color.with_alpha(0.13 * clear)),
                BorderColor::all(color.with_alpha(0.40 * clear)),
                children![(ImageNode::new(sign).with_color(color.with_alpha(clear)), Node { width: px(size), height: px(size), ..default() }), text(amount, size * 0.68, color.with_alpha(clear), 0.0)],
            )
        }))),
    )
}

/// One of the ship's gifts in the pause menu, by number.
#[derive(Component)]
struct Medallion(usize);
/// The round part of it, which lights up.
#[derive(Component)]
struct Round(usize);
/// What the gift that is pointed at gives, and what it takes.
#[derive(Component)]
struct Terms(usize);
/// The gift that is pointed at in the pause menu.
#[derive(Resource, Default, PartialEq)]
struct Pointed(Option<usize>);

/// What the ship lives with, for whoever has forgotten.
pub fn medallions(p: &mut ChildSpawnerCommands, art: &Art, run: &Run) {
    p.spawn((
        Node { margin: UiRect::top(px(26)), padding: UiRect::new(px(34), px(34), px(18), px(16)), min_width: px(620), max_width: percent(94), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(26)), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(16), ..default() },
        BackgroundColor(GLASS.with_alpha(0.84)),
        BorderColor::all(LINE.with_alpha(0.22)),
    ))
    .with_children(|c| {
        c.spawn(text("GIFTS OF THE LAND", 13.0, DIM, 4.0));
        c.spawn(Node { column_gap: px(12), ..default() }).with_children(|row| {
            for (i, g) in run.gifts.iter().enumerate() {
                row.spawn((Medallion(i), Node { width: px(166), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(9), ..default() })).with_children(|m| {
                    m.spawn((
                        Round(i),
                        Node { width: px(124), height: px(124), border: UiRect::all(px(2)), border_radius: BorderRadius::MAX, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
                        BackgroundColor(GLASS.with_alpha(1.0)),
                        BorderColor::all(LINE),
                        BackgroundGradient::from(RadialGradient::new(UiPosition::CENTER, RadialGradientShape::ClosestSide, vec![ColorStop::percent(ORCHID.with_alpha(0.30), 0.0), ColorStop::percent(ORCHID.with_alpha(0.03), 100.0)])),
                        BoxShadow::new(ORCHID.with_alpha(0.30), px(0), px(0), px(0), px(16)),
                        children![(ImageNode::new(art.picture(g.key())), Node { width: px(98), height: px(98), ..default() })],
                    ));
                    m.spawn(text(g.name(), 15.0, IVORY, 0.0));
                    m.spawn(chips(art, *g, 19.0, 1.0));
                });
            }
        });
        // Room for one line, so that nothing jumps when it appears.
        c.spawn((Node { height: px(20), column_gap: px(18), align_items: AlignItems::Center, ..default() }, children![(Terms(0), text("", 14.0, TEAL, 0.0)), (Terms(1), text("", 14.0, RUBY, 0.0))]));
    });
}

/// The mouse points at a gift, or left and right walk along them. Up and down belong to the menu above.
fn point_out(input: Res<Controls>, run: Option<Res<Run>>, window: Single<&Window>, fingers: Res<Fingers>, mut pointer: Local<Option<Vec2>>, mut at: ResMut<Pointed>, places: Query<(&Medallion, &ComputedNode, &UiGlobalTransform)>, mut round: Query<(&Round, &mut BorderColor, &mut BoxShadow)>, mut terms: Query<(&Terms, &mut Text)>, mut sfx: MessageWriter<Sfx>) {
    let Some(run) = run.filter(|r| !r.gifts.is_empty()) else { return };
    let (was, n) = (at.0, run.gifts.len());
    // A mouse at rest says nothing, so it does not fight the keys.
    let here = fingers.pointer(&window);
    if here != *pointer {
        *pointer = here;
        at.0 = here.and_then(|p| places.iter().find(|(_, n, t)| n.contains_point(**t, p)).map(|(m, ..)| m.0));
    }
    if input.right {
        at.0 = Some(at.0.map_or(0, |i| (i + 1) % n));
    } else if input.left {
        at.0 = Some(at.0.map_or(n - 1, |i| (i + n - 1) % n));
    }
    if at.0 == was {
        return;
    }
    if at.0.is_some() {
        sfx.write(Sfx("move"));
    }
    for (r, mut edge, mut glow) in &mut round {
        let on = at.0 == Some(r.0);
        *edge = BorderColor::all(if on { HONEY } else { LINE });
        *glow = BoxShadow::new(if on { HONEY.with_alpha(0.55) } else { ORCHID.with_alpha(0.30) }, px(0), px(0), px(0), px(if on { 30 } else { 16 }));
    }
    for (t, mut line) in &mut terms {
        line.0 = at.0.map_or("", |i| run.gifts[i].terms()[t.0]).into();
    }
}

/// The gifts the ship lives with, as small pictures.
pub fn worn(art: &Art, run: &Run, size: f32) -> impl Bundle {
    let pictures: Vec<_> = run.gifts.iter().map(|g| art.picture(g.key())).collect();
    (
        Node { column_gap: px(size * 0.2), ..default() },
        Children::spawn(SpawnIter(pictures.into_iter().map(move |p| (ImageNode::new(p), Node { width: px(size), height: px(size), ..default() })))),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::OFFER;

    #[test]
    fn every_gift_and_none_can_be_chosen() {
        let go = |up, down, left, right| Controls { up, down, left, right, ..default() };
        let (up, down, left, right) = (go(true, false, false, false), go(false, true, false, false), go(false, false, true, false), go(false, false, false, true));
        assert_eq!((walk(0, OFFER, &left), walk(OFFER - 1, OFFER, &right)), (OFFER - 1, 0), "round and round");
        assert_eq!((walk(0, OFFER, &right), walk(2, OFFER, &left)), (1, 1));
        assert!((0..OFFER).all(|i| walk(i, OFFER, &down) == OFFER && walk(i, OFFER, &up) == i), "none is below the cards");
        assert!(walk(OFFER, OFFER, &up) < OFFER);
        assert_eq!(walk(OFFER, OFFER, &left), OFFER);
    }

    #[test]
    fn flowers_open_flat_and_close_over_the_gift() {
        for ring in 0..3 {
            assert_eq!(fold(1.0, ring), 0.0, "open petals lie as they were made");
            assert!(fold(0.0, ring) > 1.2 && fold(0.5, ring) < fold(0.0, ring), "closed ones stand up");
        }
        assert_eq!([spring(0.0), spring(1.0), smooth(0.0), smooth(1.0)], [0.0, 1.0, 0.0, 1.0]);
    }

    /// The model has these names, and a typo would leave a petal stiff.
    #[test]
    fn the_parts_of_a_flower_are_known() {
        assert_eq!([limb("fold_2_11"), limb("wick_3"), limb("kernel"), limb("body")], [Some(Limb::Fold(2)), Some(Limb::Wick), Some(Limb::Kernel), None]);
    }
}
