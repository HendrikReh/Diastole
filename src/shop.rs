//! The Grafter's Hollow: a picture of every graft, your own ship on the bench to try them on, and whoever minds the bench today.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::{
    Options, Screen,
    art::Art,
    audio::Sfx,
    bindings,
    controls::Controls,
    design::*,
    play::{Flash, HULL, LevelThing, Run, economy::{Offer, Refusal, Visit}, fitted},
    scene::{Painter, Stage},
    settings::Settings,
    shield,
    touch::Fingers,
    ui::{DIM, GLASS, HONEY, IVORY, LINE, Mouse, Panel, RUBY, Row, TEAL, clear, group, text},
    voice::Say,
};

const COLUMNS: usize = 4;
/// Size of a graft's picture on its card.
const PICTURE: f32 = 148.0;
/// Letters a keeper speaks in a second.
const TALK: f32 = 55.0;

/// Who minds the bench. They look like the end of you and are all good at their work.
struct Keeper {
    name: &'static str,
    picture: &'static str,
    hello: &'static str,
    /// Follows the nectar that is missing, the graft just bought, or stands alone.
    short: &'static str,
    taken: &'static str,
    full: &'static str,
}

const KEEPERS: [Keeper; 4] = [
    Keeper {
        name: "THE GRAFTER",
        picture: "hollow_grafter",
        hello: "Sit still, the sap is running. What shall we graft?",
        short: "I have roots to feed too.",
        taken: "has taken. Feel that pulse.",
        full: "That has grown as far as it will.",
    },
    Keeper {
        name: "THE WIDOW",
        picture: "hollow_widow",
        hello: "Come closer. I only bite to finish a seam.",
        short: "I can wait. I am very good at waiting.",
        taken: "is sewn on. Eight legs, no loose ends.",
        full: "One more stitch and it would tear.",
    },
    Keeper {
        name: "THE BONE SETTER",
        picture: "hollow_bonesetter",
        hello: "Nothing broken? A pity. Then let us add something.",
        short: "Even the dead have to eat.",
        taken: "is set. It will hurt the others more than you.",
        full: "That is down to the bone already.",
    },
    Keeper {
        name: "THE LEECH",
        picture: "hollow_leech",
        hello: "Do not mind the teeth. I have already eaten.",
        short: "I also take blood. No? As you like.",
        taken: "is on. You will hardly feel the mark.",
        full: "That one is full. I know the feeling.",
    },
];

/// They take turns: one halfway through a region, the next one at its end.
fn keeper(run: &Run) -> &'static Keeper {
    &KEEPERS[(run.level * 2 + (run.next_row >= run.here().rows.len()) as usize) % KEEPERS.len()]
}

/// Whether the player came here from the pause menu. The flight then stands still behind the shop, and waits in the pause menu.
#[derive(Resource, Default)]
pub struct Halted(pub bool);

#[derive(Resource, Default)]
struct Bench {
    /// A graft, or one past the last for the way out.
    at: usize,
    note: String,
    /// Seconds since the keeper began this sentence.
    told: f32,
    /// Runs down while the ship twirls over a new graft.
    joy: f32,
    dirty: bool,
    /// The initial highlight is not a tap. Even the first card needs a second tap to buy.
    inspected: Option<usize>,
    wait: f32,
}

#[derive(Component)]
struct GiveBack(Item);

impl Bench {
    fn point(&mut self, input: &mut Controls, touch: bool, at: usize, click: bool) {
        if click {
            input.accept |= !touch || at == ITEMS.len() || (at == self.at && self.inspected == Some(at));
            self.dirty |= self.inspected != Some(at);
            self.inspected = Some(at);
        }
        self.at = at;
    }

    fn say(&mut self, note: impl Into<String>) {
        self.note = note.into();
        self.told = 0.0;
        self.dirty = true;
    }
}

#[derive(Component)]
struct OnBench;
/// A graft on the ship on the bench. Burrs circle it, by number.
#[derive(Component)]
struct Try(Item, u8);
#[derive(Component)]
struct Speech;
/// The picture under the cursor sways a little.
#[derive(Component)]
struct Chosen;

pub fn plugin(app: &mut App) {
    app.init_resource::<Bench>()
        .init_resource::<Halted>()
        .add_systems(OnEnter(Screen::Shop), open)
        .add_systems(OnExit(Screen::Shop), (clear::<Panel>, clear::<Stage>, |mut halted: ResMut<Halted>| halted.0 = false))
        .add_systems(Update, (trade, show, try_on, liven).chain().run_if(in_state(Screen::Shop)));
}

/// The name of its picture.
pub fn picture(item: Item) -> &'static str {
    item.key()
}

/// Where the cursor goes: over the cards, and down to the way out below them.
fn walk(at: usize, go: &Controls) -> usize {
    let out = ITEMS.len();
    let (row, col) = (at / COLUMNS, at % COLUMNS);
    match at {
        _ if at >= out => if go.up { out - 1 } else if go.down { COLUMNS - 1 } else { out },
        _ if go.right => row * COLUMNS + (col + 1) % COLUMNS,
        _ if go.left => row * COLUMNS + (col + COLUMNS - 1) % COLUMNS,
        _ if go.down => (at + COLUMNS).min(out),
        _ if go.up => at.checked_sub(COLUMNS).unwrap_or(out),
        _ => at,
    }
}

fn open(mut paint: Painter, mut bench: ResMut<Bench>, halted: Res<Halted>, settings: Res<Settings>, run: Res<Run>) {
    *bench = Bench::default();
    bench.say(match () {
        _ if settings.god => "For you, everything is free today. Do not tell the others.",
        _ if halted.0 => "In the middle of a fight? Take your time. They will wait, I asked them.",
        _ => keeper(&run).hello,
    });

    const NEAR: f32 = 10.0;
    let half = paint.backdrop(keeper(&run).picture, LinearRgba::rgb(1.5, 1.5, 1.5), NEAR);
    // Above the bench, which the picture has at the left.
    let ship = paint.prop((OnBench, Transform::from_xyz(-0.652 * half.x, -0.21 * half.y, -NEAR).with_scale(Vec3::splat(0.78)), Visibility::default()));
    let art = &paint.art;
    let [hull, spines, tail, hornets, lance] = [run.seed().model(run.world()), "mount_spines", "mount_tail", "mount_hornets", "mount_lance"].map(|m| art.model(m));
    let (burr, veil) = (art.model("burr"), shield::veil(art));
    paint.commands.entity(ship).with_children(|s| {
        s.spawn((hull, Transform::default()));
        for (item, model) in [(Item::Spines, spines), (Item::Backthorn, tail), (Item::Hornets, hornets), (Item::Lance, lance)] {
            s.spawn((Try(item, 0), model, fitted(run.seed(), item), Visibility::Hidden));
        }
        for i in 0..Item::Burrs.max() * 2 {
            s.spawn((Try(Item::Burrs, i), burr.clone(), Transform::default(), Visibility::Hidden));
        }
        s.spawn((Try(Item::Husk, 0), veil));
        s.spawn((PointLight { color: Color::srgb(1.0, 0.78, 0.5), intensity: 90_000.0, range: 12.0, ..default() }, Transform::from_xyz(-1.0, 2.0, 3.5)));
    });
}

fn trade(
    mut commands: Commands,
    time: Res<Time>,
    input: Res<Controls>,
    opts: Res<Options>,
    settings: Res<Settings>,
    halted: Res<Halted>,
    mut bench: ResMut<Bench>,
    mut run: ResMut<Run>,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
    left: Query<Entity, With<LevelThing>>,
    ship: Query<Entity, With<OnBench>>,
    mut mouse: Mouse,
    refund: Option<Single<(&GiveBack, &ComputedNode, &bevy::ui::UiGlobalTransform)>>,
    mut say: MessageWriter<Say>,
) {
    let mut act = *input;
    let was = bench.at;
    if let Some(button) = refund
        && mouse.tapped(button.1, button.2)
    {
        // A simultaneous key or stick movement must not trade a different graft.
        let (GiveBack(item), ..) = *button;
        if ITEMS.get(was) != Some(item) {
            return;
        }
        act = Controls { sell: true, ..default() };
    } else {
        if let Some((at, click)) = mouse.row() {
            bench.point(&mut act, mouse.touch(), at, click);
        }
        bench.at = walk(bench.at, &act);
    }
    if run.watching(&opts) {
        // The autopilot buys the cheapest graft it can afford, then leaves. Whoever watches wants to see what it buys.
        bench.wait += time.delta_secs();
        if bench.wait > if run.demo() { 1.3 } else { 0.5 } {
            bench.wait = 0.0;
            match run.next_purchase() {
                Some(i) => {
                    bench.at = i;
                    act.accept = true;
                }
                None => act.back = true,
            }
        }
    }
    if bench.at != was {
        bench.dirty = true;
        sfx.write(Sfx("move"));
    }
    let item = ITEMS.get(bench.at).copied();
    if halted.0 && (act.back || act.pause || (act.accept && item.is_none())) {
        sfx.write(Sfx("power"));
        next.set(Screen::Paused);
        return;
    }
    if act.back || (act.accept && item.is_none()) {
        sfx.write(Sfx("power"));
        crate::play::depart(&mut run, &mut commands, &left, &mut next);
        return;
    }
    let Some(item) = item else { return };
    let visit = if halted.0 { Visit::Equip } else { Visit::Stop };
    let result = if act.accept {
        run.buy(item, visit, settings.god).map(|()| None)
    } else if act.sell {
        run.sell(item, visit, settings.god).map(Some)
    } else {
        return;
    };
    match result {
        Ok(None) => {
            bench.say(format!("{} {}", item.name(), keeper(&run).taken));
            bench.joy = 1.0;
            ship.iter().for_each(|e| {
                commands.entity(e).insert(Flash(0.10));
            });
            say.write(Say::upgrade(item, run.loadout));
            sfx.write(Sfx("buy"));
        }
        Ok(Some(back)) => {
            bench.say(if back == 0 { "I can plant that elsewhere.".into() } else { format!("I can plant that elsewhere. {back} nectar.") });
            sfx.write(Sfx("nectar"));
        }
        Err(reason) => {
            bench.say(match reason {
                Refusal::Full if item == Item::Repair => "You are in one piece. Nothing to mend.".into(),
                Refusal::Full => keeper(&run).full.to_string(),
                Refusal::Short(missing) => format!("You are {missing} nectar short. {}", keeper(&run).short),
                Refusal::Missing => "You cannot give back what you do not have.".into(),
                Refusal::Permanent => "That one is part of you.".into(),
                Refusal::Unavailable => "Come back with a ship.".into(),
            });
            sfx.write(Sfx("deny"));
        }
    }
}

fn round(radius: f32) -> BorderRadius {
    BorderRadius::all(px(radius))
}

/// An amount of nectar with its flower.
fn nectar(art: &Art, amount: String, size: f32, color: Color) -> impl Bundle {
    (
        Node { align_items: AlignItems::Center, column_gap: px(size * 0.35), ..default() },
        children![(ImageNode::new(art.picture("nectar")), Node { width: px(size * 1.35), height: px(size * 1.35), ..default() }), text(amount, size, color, 0.5)],
    )
}

fn show(mut commands: Commands, art: Res<Art>, settings: Res<Settings>, halted: Res<Halted>, run: Res<Run>, mut bench: ResMut<Bench>, pads: Query<&Gamepad>, fingers: Res<Fingers>, old: Query<Entity, With<Panel>>) {
    if !bench.dirty {
        return;
    }
    bench.dirty = false;
    old.iter().for_each(|e| commands.entity(e).despawn());

    // What is coming, so purchases can be a plan rather than a guess.
    let (kinds, rear) = if run.next_row >= run.here().rows.len() {
        run.levels.get(run.level + 1).map_or((vec![], false), |l| forecast(&l.rows))
    } else {
        forecast(&run.here().rows[run.next_row..])
    };
    let mut ahead = kinds.iter().map(|k| run.world().label(*k)).collect::<Vec<_>>().join(", ");
    if rear {
        ahead += ". Some come from behind";
    }
    let [graft, back, leave] = if fingers.on && pads.is_empty() {
        [if bench.inspected == Some(bench.at) { "TAP AGAIN" } else { "TAP TWICE" }, "", ""]
    } else if pads.is_empty() {
        ["ENTER", "BACKSPACE", "TAB"]
    } else {
        [GamepadButton::South, GamepadButton::West, GamepadButton::East].map(|b| bindings::button_name(b, bindings::sony(pads.iter())))
    };
    let column = |gap: f32| Node { flex_direction: FlexDirection::Column, row_gap: px(gap), ..default() };

    // The keeper speaks from below the bench.
    commands
        .spawn((
            Panel,
            Node { position_type: PositionType::Absolute, left: percent(2.4), bottom: px(28), width: percent(30), min_height: px(92), padding: UiRect::axes(px(20), px(14)), border: UiRect::all(px(1)), border_radius: round(16.0), ..column(5.0) },
            BackgroundColor(GLASS.with_alpha(0.80)),
            BorderColor::all(LINE),
        ))
        .with_children(|c| {
            c.spawn(text(keeper(&run).name, 11.0, HONEY, 4.0));
            c.spawn((Speech, text("", 17.0, IVORY, 0.0)));
        });

    commands
        .spawn((
            Panel,
            Node { position_type: PositionType::Absolute, left: percent(35), right: px(30), top: px(26), bottom: px(28), justify_content: JustifyContent::SpaceBetween, ..column(12.0) },
        ))
        .with_children(|root| {
            root.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, padding: UiRect::horizontal(px(6)), ..default() }).with_children(|h| {
                h.spawn((text("THE GRAFTER'S HOLLOW", 27.0, IVORY, 5.0), TextShadow { offset: Vec2::splat(2.0), color: Color::BLACK.with_alpha(0.8) }));
                h.spawn(nectar(&art, if settings.god { "FREE".into() } else { group(run.cash()) }, 27.0, HONEY));
            });
            root.spawn(Node { flex_grow: 1.0, min_height: px(0), ..column(10.0) }).with_children(|grid| {
                for (r, row) in ITEMS.chunks(COLUMNS).enumerate() {
                    grid.spawn(Node { flex_grow: 1.0, flex_basis: px(0), min_height: px(0), column_gap: px(10), ..default() }).with_children(|line| {
                        for (c, item) in row.iter().enumerate() {
                            let i = r * COLUMNS + c;
                            line.spawn(card(&run, *item, i, i == bench.at)).with_children(|k| face(k, &art, &run, *item, i == bench.at, settings.god));
                        }
                    });
                }
            });
            // What the graft under the cursor does.
            root.spawn((
                Node { padding: UiRect::axes(px(20), px(13)), border: UiRect::all(px(1)), border_radius: round(16.0), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(20), min_height: px(92), ..default() },
                BackgroundColor(GLASS.with_alpha(0.86)),
                BorderColor::all(LINE),
            ))
            .with_children(|d| match ITEMS.get(bench.at) {
                Some(item) => {
                    let Offer { full, price, refund, .. } = run.offer(*item, settings.god);
                    d.spawn(Node { flex_shrink: 1.0, ..column(5.0) }).with_children(|w| {
                        w.spawn(text(item.name(), 21.0, HONEY, 1.0));
                        w.spawn(text(item.blurb(), 15.0, IVORY, 0.0));
                    });
                    d.spawn(Node { align_items: AlignItems::FlexEnd, flex_shrink: 0.0, ..column(5.0) }).with_children(|w| {
                        let (line, color) = if full {
                            ("FULLY GROWN".into(), DIM)
                        } else if price > run.cash() {
                            (format!("{} NECTAR SHORT", price - run.cash()), RUBY)
                        } else {
                            (format!("{graft}  GRAFT"), TEAL)
                        };
                        w.spawn(text(line, 15.0, color, 1.5));
                        if let Some(worth) = refund.filter(|_| !fingers.on && !back.is_empty()) {
                            w.spawn(text(if worth == 0 { format!("{back}  GIVE BACK") } else { format!("{back}  GIVE BACK FOR {worth}") }, 12.0, DIM, 1.0));
                        }
                    });
                    if fingers.on && let Some(worth) = refund {
                        d.spawn((
                            GiveBack(*item),
                            Node { flex_direction: FlexDirection::Column, flex_shrink: 0.0, min_width: px(168), min_height: px(106), justify_content: JustifyContent::Center, align_items: AlignItems::Center, row_gap: px(6), border: UiRect::all(px(2)), border_radius: round(18.0), ..default() },
                            BackgroundColor(Color::srgba(0.20, 0.12, 0.04, 0.98)), BorderColor::all(HONEY),
                            children![text("GIVE BACK", 18.0, IVORY, 1.5), text(format!("+{worth} NECTAR"), 16.0, HONEY, 1.0)],
                        ));
                    }
                }
                None => {
                    d.spawn(column(5.0)).with_children(|w| {
                        w.spawn(text(if halted.0 { "Back to the pause menu" } else { "Back into the air" }, 21.0, HONEY, 1.0));
                        w.spawn(text(format!("Ahead: {ahead}."), 15.0, IVORY, 0.0));
                    });
                }
            });
            root.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(24), ..default() }).with_children(|f| {
                f.spawn((text(format!("Ahead: {ahead}."), 13.0, IVORY.with_alpha(0.8), 0.0), TextShadow { offset: Vec2::splat(2.0), color: Color::BLACK.with_alpha(0.8) }, Node { padding: UiRect::left(px(8)), flex_shrink: 1.0, ..default() }));
                let on = bench.at == ITEMS.len();
                f.spawn((
                    Row(ITEMS.len()),
                    Node { padding: UiRect::axes(px(30), px(11)), border: UiRect::all(px(if on { 2 } else { 1 })), border_radius: round(24.0), column_gap: px(14), align_items: AlignItems::Center, flex_shrink: 0.0, ..default() },
                    BackgroundColor(if on { Color::srgba(0.10, 0.42, 0.36, 0.95) } else { GLASS.with_alpha(0.86) }),
                    BorderColor::all(if on { TEAL } else { LINE }),
                    children![text(if halted.0 { "BACK" } else { "FLY ON" }, 17.0, if on { IVORY } else { TEAL }, 5.0), text(leave, 11.0, DIM, 1.0)],
                ));
            });
        });
}

fn card(run: &Run, item: Item, i: usize, on: bool) -> impl Bundle {
    let owned = run.stock(item) > 0 && !matches!(item, Item::Bomb | Item::Life);
    let lit = if on { 0.34 } else if owned { 0.13 } else { 0.05 };
    (
        Row(i),
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            padding: UiRect::new(px(12), px(12), px(4), px(9)),
            border: UiRect::all(px(if on { 2 } else { 1 })),
            border_radius: round(18.0),
            ..default()
        },
        BackgroundColor(GLASS.with_alpha(if on { 0.94 } else { 0.86 })),
        // A soft light behind each graft, warmer once it is yours.
        BackgroundGradient::from(RadialGradient::new(
            UiPosition::CENTER.at_percent(0.0, -8.0),
            RadialGradientShape::ClosestSide,
            vec![ColorStop::percent(if on || owned { HONEY.with_alpha(lit) } else { TEAL.with_alpha(lit) }, 0.0), ColorStop::percent(HONEY.with_alpha(0.0), 100.0)],
        )),
        BorderColor::all(if on { HONEY } else { LINE.with_alpha(0.22) }),
        BoxShadow::new(if on { HONEY.with_alpha(0.35) } else { Color::BLACK.with_alpha(0.35) }, px(0), px(0), px(0), px(if on { 22 } else { 10 })),
    )
}

fn face(k: &mut ChildSpawnerCommands, art: &Art, run: &Run, item: Item, on: bool, free: bool) {
    let Offer { have, full, price, .. } = run.offer(item, free);
    let poor = !full && price > run.cash();
    let mut image = k.spawn((
        ImageNode::new(art.picture(picture(item))).with_color(Color::WHITE.with_alpha(if poor && !on { 0.55 } else { 1.0 })),
        // At the minimum touch scale the card gets shorter. Leave room for the name, price and level marks.
        Node { height: percent(71), max_height: px(PICTURE), aspect_ratio: Some(1.0), min_height: px(0), flex_shrink: 0.0, ..default() },
    ));
    if on {
        image.insert(Chosen);
    }
    k.spawn(Node { width: percent(100), justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::FlexEnd, ..default() }).with_children(|foot| {
        foot.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), ..default() }).with_children(|w| {
            w.spawn(text(item.role(), 14.0, if on { IVORY } else { IVORY.with_alpha(0.82) }, 1.5));
            w.spawn(Node { column_gap: px(4), height: px(9), align_items: AlignItems::Center, ..default() }).with_children(|p| {
                if item == Item::Repair {
                    p.spawn((Node { width: px(64), height: px(7), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(Color::BLACK.with_alpha(0.6)))).with_child((
                        Node { width: percent(run.hull / HULL * 100.0), height: percent(100), border_radius: BorderRadius::MAX, ..default() },
                        BackgroundColor(if run.hull < HULL * 0.35 { RUBY } else { HONEY }),
                    ));
                    return;
                }
                for n in 0..item.max() {
                    p.spawn((
                        Node { width: px(9), height: px(9), border_radius: BorderRadius::MAX, border: UiRect::all(px(1)), ..default() },
                        BorderColor::all(HONEY.with_alpha(0.55)),
                        BackgroundColor(if n < have { HONEY } else { Color::NONE }),
                    ));
                }
            });
        });
        match (full, free) {
            (true, _) => foot.spawn(text("FULL", 13.0, DIM, 1.0)),
            (_, true) => foot.spawn(text("FREE", 14.0, TEAL, 1.0)),
            _ => foot.spawn(nectar(art, price.to_string(), 16.0, if poor { RUBY } else { HONEY })),
        };
    });
}

/// The ship turns on the bench with all it has, and shows what the graft under the cursor would look like.
fn try_on(time: Res<Time>, run: Res<Run>, mut bench: ResMut<Bench>, mut ship: Query<&mut Transform, (With<OnBench>, Without<Try>)>, mut parts: Query<(&Try, &mut Transform, &mut Visibility)>) {
    let t = time.elapsed_secs();
    bench.joy = (bench.joy - time.delta_secs() * 1.1).max(0.0);
    for mut s in &mut ship {
        let twirl = TAU * bench.joy * bench.joy * (3.0 - 2.0 * bench.joy);
        s.rotation = Quat::from_euler(EulerRot::XYZ, -0.45 + 0.08 * (t * 0.7).sin(), 0.6 * (t * 0.6).sin() + twirl, 0.10 * (t * 0.45).sin());
    }
    let wish = ITEMS.get(bench.at).copied();
    for (part, mut at, mut seen) in &mut parts {
        let Try(item, n) = *part;
        let have = run.stock(item);
        let trying = have == 0 && wish == Some(item);
        // Not yours yet: it comes and goes like a thought.
        let size = if trying { 0.90 + 0.10 * (t * 4.0).sin() } else { 1.0 };
        let shown = match item {
            Item::Burrs => n < 2 * have.max(trying as u8),
            // It would hide the rest of the ship.
            Item::Husk => wish == Some(item),
            _ => have > 0 || trying && (t * 1.6).fract() < 0.75,
        };
        seen.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
        *at = match item {
            Item::Burrs => {
                let a = t * 1.5 + n as f32 / (2 * have.max(1)) as f32 * TAU;
                Transform::from_xyz(a.cos() * 2.15, a.sin() * 1.5, a.sin() * 0.9).with_scale(Vec3::splat(size))
            }
            Item::Husk => Transform::from_scale(shield::MESH),
            _ => {
                let mut mount = fitted(run.seed(), item);
                mount.scale *= size;
                mount
            }
        };
    }
}

/// The keeper speaks at the speed of thought, and the chosen picture sways.
fn liven(time: Res<Time>, mut bench: ResMut<Bench>, mut speech: Query<&mut Text, With<Speech>>, mut chosen: Query<&mut UiTransform, With<Chosen>>) {
    let t = time.elapsed_secs();
    bench.told += time.delta_secs();
    let said: String = bench.note.chars().take((bench.told * TALK) as usize).collect();
    for mut s in &mut speech {
        if s.0 != said {
            s.0.clone_from(&said);
        }
    }
    for mut c in &mut chosen {
        c.scale = Vec2::splat(1.12 + 0.03 * (t * 2.6).sin());
        c.rotation = Rot2::radians(0.05 * (t * 1.7).sin());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_inspects_even_the_highlighted_graft_and_leaves_in_one_tap() {
        let mut bench = Bench::default();
        for (at, click, accept) in [(0, true, false), (0, true, true), (1, false, false), (1, true, false), (1, true, true), (0, true, false), (ITEMS.len(), true, true)] {
            let mut input = Controls::default();
            bench.point(&mut input, true, at, click);
            assert_eq!(input.accept, accept);
            assert!(!input.sell);
        }
        let mut input = Controls::default();
        bench.point(&mut input, false, 1, true);
        assert!(input.accept);
    }

    #[test]
    fn every_card_can_be_reached_and_left() {
        let go = |up, down, left, right| Controls { up, down, left, right, ..default() };
        let ways = [go(true, false, false, false), go(false, true, false, false), go(false, false, true, false), go(false, false, false, true)];
        let mut seen = vec![0];
        let mut i = 0;
        while i < seen.len() {
            for w in &ways {
                let to = walk(seen[i], w);
                assert!(to <= ITEMS.len(), "{} leads to {to}", seen[i]);
                if !seen.contains(&to) {
                    seen.push(to);
                }
            }
            i += 1;
        }
        assert_eq!(seen.len(), ITEMS.len() + 1, "not reached from the first card: only {seen:?}");
        assert_eq!(walk(5, &Controls::default()), 5);
        assert_eq!((walk(3, &ways[3]), walk(4, &ways[2])), (0, 7), "left and right stay in the row");
    }

    #[test]
    fn keepers_take_turns() {
        let mut run = Run::new(0);
        let mut met = vec![];
        for level in 0..run.levels.len() {
            run.level = level;
            for row in [0, run.here().rows.len()] {
                run.next_row = row;
                met.push(keeper(&run).name);
            }
        }
        assert!(met.windows(2).all(|w| w[0] != w[1]), "the same one twice in a row: {met:?}");
        assert!(KEEPERS.iter().all(|k| met.iter().filter(|m| **m == k.name).count() >= met.len() / KEEPERS.len()), "{met:?}");
    }

    #[test]
    fn god_mode_between_pauses_stays_with_the_flight() {
        use crate::play::tests::{enter, flight};
        let mut app = flight(0);
        let at = ITEMS.iter().position(|i| *i == Item::Spines).unwrap();
        app.insert_resource(Halted(true)).insert_resource(Bench { at, ..default() })
            .init_resource::<ButtonInput<MouseButton>>().init_resource::<Fingers>()
            .add_message::<bevy::window::CursorMoved>().add_systems(Update, trade.run_if(in_state(Screen::Shop)));
        app.world_mut().spawn(Window::default());
        enter(&mut app, Screen::Paused);
        app.world_mut().resource_mut::<Settings>().god = true;
        enter(&mut app, Screen::Settings);
        enter(&mut app, Screen::Paused);
        app.world_mut().resource_mut::<Controls>().accept = true;
        enter(&mut app, Screen::Shop);
        let run = app.world().resource::<Run>();
        assert_eq!((run.cash(), run.loadout.spines), (0, 1));
        app.world_mut().resource_mut::<Controls>().accept = false;
        enter(&mut app, Screen::Paused);
        app.world_mut().resource_mut::<Settings>().god = false;
        enter(&mut app, Screen::Settings);
        enter(&mut app, Screen::Paused);
        enter(&mut app, Screen::Playing);
        let run = app.world().resource::<Run>();
        assert!(!run.god && !run.counts() && !run.earnest());
    }

    #[test]
    fn equip_preview_matches_the_same_ship_after_resuming() {
        use crate::{play::{Player, tests::{aboard, enter, mount}}, seed::Seed};
        let mut app = aboard(0, false, Seed::Coconut);
        let at = ITEMS.iter().position(|i| *i == Item::Spines).unwrap();
        app.insert_resource(Halted(true)).insert_resource(Bench { at, ..default() })
            .init_resource::<ButtonInput<MouseButton>>().init_resource::<Fingers>()
            .add_message::<bevy::window::CursorMoved>().add_systems(Update, (trade, try_on).chain().run_if(in_state(Screen::Shop)));
        let world = app.world_mut();
        world.spawn(Window::default());
        let preview = world.spawn((Try(Item::Spines, 0), Transform::default(), Visibility::Hidden)).id();
        let ship = world.query_filtered::<Entity, With<Player>>().single(world).unwrap();
        let immunity = world.get::<Player>(ship).unwrap().invuln;
        enter(&mut app, Screen::Paused);
        app.world_mut().resource_mut::<Settings>().god = true;
        app.world_mut().resource_mut::<Controls>().accept = true;
        enter(&mut app, Screen::Shop);
        assert_eq!(*app.world().get::<Visibility>(preview).unwrap(), Visibility::Inherited);
        let shown = *app.world().get::<Transform>(preview).unwrap();
        app.world_mut().resource_mut::<Controls>().accept = false;
        app.world_mut().resource_mut::<Controls>().back = true;
        app.update();
        app.update();
        assert_eq!(*app.world().resource::<State<Screen>>().get(), Screen::Paused);
        assert_eq!(app.world().get::<Player>(ship).unwrap().invuln, immunity);
        app.world_mut().resource_mut::<Controls>().back = false;
        enter(&mut app, Screen::Playing);
        assert_eq!(app.world().resource::<Run>().stock(Item::Spines), 1);
        assert_eq!(mount(&mut app, Item::Spines), (shown, Visibility::Inherited));
        assert!(app.world().get::<Player>(ship).unwrap().invuln < immunity);
        assert!(!app.world().resource::<Run>().earnest());
    }

    #[test]
    fn god_mode_pays_nothing() {
        let run = Run::new(0);
        for item in ITEMS {
            assert_eq!(run.offer(item, true).price, 0);
            assert!(run.offer(item, false).price > 0);
        }
    }
}
