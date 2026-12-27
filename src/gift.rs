//! The gift: after its boss the healed land offers three mutations. The ship takes one, or none, and lives with it.

use bevy::{prelude::*, ui::UiGlobalTransform};

use crate::{
    Options, Screen,
    arms::{Drone, Ray},
    art::Art,
    audio::Sfx,
    controls::Controls,
    design::{Gift, Nature},
    play::{Player, Run, Shot},
    ui::{DIM, GLASS, HONEY, IVORY, LINE, Mouse, ORCHID, Panel, RUBY, Row, TEAL, clear, text},
    voice::Say,
};

/// Seconds before a choice counts, so that whoever is still firing does not take one unseen.
const CALM: f32 = 0.8;
/// Seconds between the choice and the shop.
const SAVOUR: f32 = 1.1;

#[derive(Resource, Default)]
struct Altar {
    offer: Vec<Gift>,
    /// A gift, or one past the last for none.
    at: usize,
    age: f32,
    /// Seconds since the choice.
    taken: Option<f32>,
    dirty: bool,
}

/// A card comes up out of the ground, one after the other.
#[derive(Component)]
struct Rising(usize);
/// The picture under the cursor breathes.
#[derive(Component)]
struct Chosen;

pub fn plugin(app: &mut App) {
    app.init_resource::<Altar>()
        .init_resource::<Pointed>()
        .add_systems(OnEnter(Screen::Paused), |mut at: ResMut<Pointed>| at.0 = None)
        .add_systems(Update, point_out.run_if(in_state(Screen::Paused)))
        .add_systems(OnEnter(Screen::Gift), open)
        .add_systems(OnExit(Screen::Gift), clear::<Panel>)
        .add_systems(Update, (choose, show, liven).chain().run_if(in_state(Screen::Gift)));
}

fn open(mut commands: Commands, mut altar: ResMut<Altar>, run: Res<Run>, fired: Query<Entity, Or<(With<Shot>, With<Ray>, With<Drone>)>>, mut ship: Query<&mut Visibility, With<Player>>, mut say: MessageWriter<Say>, mut sfx: MessageWriter<Sfx>) {
    *altar = Altar { offer: Gift::offer(&run.gifts, |n| fastrand::usize(..n)), dirty: true, ..default() };
    altar.at = altar.offer.len() / 2;
    // Time stands still now. What hangs in the air would only be in the way, and the ship is gone with this region anyway.
    fired.iter().for_each(|e| commands.entity(e).despawn());
    ship.iter_mut().for_each(|mut v| *v = Visibility::Hidden);
    say.write(Say("gift".into()));
    sfx.write(Sfx("power"));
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
    if let Some(t) = &mut altar.taken {
        *t += time.delta_secs();
        if *t > SAVOUR {
            next.set(Screen::Shop);
        }
        return;
    }
    let (was, cards) = (altar.at, altar.offer.len());
    let mut accept = input.accept;
    if let Some((at, click)) = mouse.row() {
        altar.at = at;
        accept |= click;
    }
    altar.at = walk(altar.at, cards, &input);
    // Whoever watches the demo wants to read them.
    if run.watching(&opts) && altar.age > if run.demo { 4.5 } else { 2.0 } {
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
            altar.taken = Some(SAVOUR * 0.7);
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
    let gone = |i: usize| altar.taken.is_some() && i != altar.at;
    commands
        .spawn((
            Panel,
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), justify_content: JustifyContent::Center, ..column(30.0) },
            // The land stays in sight behind it.
            BackgroundGradient::from(RadialGradient::new(UiPosition::CENTER, RadialGradientShape::FarthestCorner, vec![ColorStop::percent(Color::BLACK.with_alpha(0.70), 0.0), ColorStop::percent(Color::BLACK.with_alpha(0.52), 60.0), ColorStop::percent(Color::BLACK.with_alpha(0.30), 100.0)])),
        ))
        .with_children(|root| {
            root.spawn(column(8.0)).with_children(|h| {
                h.spawn((text(run.world.words().grateful, 32.0, IVORY, 9.0), shadow));
                h.spawn((text("Take one of its gifts. It changes you for the rest of this flight.", 16.0, IVORY.with_alpha(0.82), 0.0), shadow));
            });
            root.spawn(Node { width: percent(72), max_width: px(1240), column_gap: px(22), align_items: AlignItems::Stretch, ..default() }).with_children(|row| {
                for (i, gift) in altar.offer.iter().enumerate() {
                    let on = i == altar.at;
                    row.spawn(card(i, on, gone(i), altar.taken.is_some())).with_children(|c| {
                        let clear = if gone(i) { 0.25 } else { 1.0 };
                        let mut image = c.spawn((ImageNode::new(art.picture(gift.key())).with_color(Color::WHITE.with_alpha(clear)), Node { width: percent(78), aspect_ratio: Some(1.0), ..default() }));
                        if on {
                            image.insert(Chosen);
                        }
                        c.spawn((text(gift.name(), 25.0, if on { HONEY } else { IVORY.with_alpha(clear) }, 1.0), Node { margin: UiRect::vertical(px(6)), ..default() }));
                        c.spawn(chips(&art, *gift, 26.0, clear));
                    });
                }
            });
            // In words, only for the one under the cursor.
            root.spawn((
                Node { column_gap: px(22), align_items: AlignItems::Center, padding: UiRect::axes(px(24), px(10)), border_radius: BorderRadius::MAX, ..default() },
                BackgroundColor(GLASS.with_alpha(0.86)),
            ))
            .with_children(|w| match altar.offer.get(altar.at) {
                Some(gift) => gift.terms().into_iter().zip([TEAL, RUBY]).for_each(|(line, color)| {
                    w.spawn((text(line, 18.0, color, 0.0), shadow));
                }),
                None => {
                    w.spawn((text("You stay as you are.", 18.0, IVORY, 0.0), shadow));
                }
            });
            let on = altar.at == altar.offer.len();
            root.spawn((
                Row(altar.offer.len()),
                Node { padding: UiRect::axes(px(30), px(11)), border: UiRect::all(px(if on { 2 } else { 1 })), border_radius: BorderRadius::all(px(24)), ..default() },
                BackgroundColor(GLASS.with_alpha(0.86)),
                BorderColor::all(if on { HONEY } else { LINE }),
                children![text("TAKE NOTHING", 15.0, if on { IVORY } else { DIM }, 4.0)],
            ));
        });
}

fn card(i: usize, on: bool, gone: bool, taken: bool) -> impl Bundle {
    let light = if on { HONEY } else { ORCHID };
    (
        Row(i),
        Rising(i),
        UiTransform::from_translation(Val2::px(0.0, 2000.0)),
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(6),
            padding: UiRect::new(px(18), px(18), px(16), px(24)),
            border: UiRect::all(px(if on { 2 } else { 1 })),
            border_radius: BorderRadius::all(px(26)),
            ..default()
        },
        BackgroundColor(GLASS.with_alpha(if gone { 0.4 } else if on { 0.95 } else { 0.84 })),
        BackgroundGradient::from(RadialGradient::new(
            UiPosition::CENTER.at_percent(0.0, -16.0),
            RadialGradientShape::ClosestSide,
            vec![ColorStop::percent(light.with_alpha(if gone { 0.0 } else if on { 0.36 } else { 0.12 }), 0.0), ColorStop::percent(light.with_alpha(0.0), 100.0)],
        )),
        BorderColor::all(if on { HONEY } else { LINE.with_alpha(0.22) }),
        BoxShadow::new(if on { HONEY.with_alpha(if taken { 0.75 } else { 0.35 }) } else { Color::BLACK.with_alpha(0.35) }, px(0), px(0), px(0), px(if on && taken { 60 } else if on { 24 } else { 10 })),
    )
}

fn liven(time: Res<Time>, altar: Res<Altar>, mut cards: Query<(&Rising, &mut UiTransform), Without<Chosen>>, mut chosen: Query<&mut UiTransform, With<Chosen>>) {
    let t = time.elapsed_secs();
    for (r, mut u) in &mut cards {
        let k = ((altar.age - 0.12 * r.0 as f32) / 0.55).clamp(0.0, 1.0);
        u.translation = Val2::px(0.0, 900.0 * (1.0 - k).powi(3));
    }
    let joy = altar.taken.map_or(0.0, |t| (t / SAVOUR * std::f32::consts::PI).sin().max(0.0));
    for mut c in &mut chosen {
        c.scale = Vec2::splat(1.05 + 0.025 * (t * 2.4).sin() + 0.12 * joy);
        c.rotation = Rot2::radians(0.035 * (t * 1.6).sin());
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
fn point_out(input: Res<Controls>, run: Option<Res<Run>>, window: Single<&Window>, mut pointer: Local<Option<Vec2>>, mut at: ResMut<Pointed>, places: Query<(&Medallion, &ComputedNode, &UiGlobalTransform)>, mut round: Query<(&Round, &mut BorderColor, &mut BoxShadow)>, mut terms: Query<(&Terms, &mut Text)>, mut sfx: MessageWriter<Sfx>) {
    let Some(run) = run.filter(|r| !r.gifts.is_empty()) else { return };
    let (was, n) = (at.0, run.gifts.len());
    // A mouse at rest says nothing, so it does not fight the keys.
    let here = window.physical_cursor_position();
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
}
