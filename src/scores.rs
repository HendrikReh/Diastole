//! The high score table: ten rings of the oldest tree, and how a name gets into one.

use std::f32::consts::TAU;

use bevy::{
    input::keyboard::{Key, KeyboardInput},
    prelude::*,
};

use crate::{
    Options, Screen,
    audio::Sfx,
    bindings::{self, Bind},
    controls::Controls,
    design::REGIONS,
    play::Run,
    progress::finished_by,
    scene::{Painter, Stage},
    seed::{SEEDS, Seed},
    settings::Settings,
    storage::{self, Save},
    touch::Fingers,
    ui::{Blink, DIM, HONEY, IVORY, ORCHID, Panel, TEAL, clear, group, text},
    world::World,
};

const BEST: Save = Save::new("best.txt", |s| storage::quality([s.trim().parse::<u32>().is_ok()]));
const PLACES: usize = 10;
const LONGEST: usize = 10;
/// What a controller can choose from, a step up or down at a time.
const WHEEL: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-. ";
/// How the file calls the regions, in the order they are flown. The numbers are those from when there were six of them:
/// one that was added later gets the next free number, so that old flights stay where they ended.
const PLACE: [u8; REGIONS] = [1, 2, 3, 4, 5, 8, 6];
/// The same for the bionic world.
const MACHINE_PLACE: [u8; 6] = [1, 2, 3, 4, 5, 6];
/// The same for a flight that freed the heart.
pub const FREED: u8 = 7;
pub fn numbers(world: World) -> &'static [u8] {
    if world == World::Living { &PLACE } else { &MACHINE_PLACE }
}

/// Each world keeps its own table.
fn file(world: World) -> Save {
    let name = if world == World::Living { "scores.txt" } else { "scores_bionic.txt" };
    Save::new(name, |text| storage::quality(text.lines().map(|row| parse(row).is_some())))
}
/// What stands behind the name: today's rules, and what was flown. Versions that do not know a sign leave it out of the name,
/// so none of them may be on the [`WHEEL`].
const TODAY: char = '+';
fn sign(ship: Seed) -> &'static str {
    match ship {
        Seed::Samara => "",
        Seed::Dandelion => "*",
        Seed::Burr => "~",
        Seed::Coconut => "^",
    }
}

/// The world has been keeping score for longer than you have.
const ELDERS: [(&str, u32, u8); PLACES] = [
    ("THE HEART", 420_000, 6),
    ("FROSTBLOOM", 300_000, 5),
    ("OLD BONES", 230_000, 4),
    ("THE LOTUS", 160_000, 3),
    ("PALECAP", 100_000, 2),
    ("SUNMAW", 55_000, 1),
    ("MATRON", 35_000, 1),
    ("GOURD", 20_000, 1),
    ("MOTH", 10_000, 1),
    ("SPORE", 4_000, 1),
];
/// The Unison counts everything, and has been at it for a while.
const MACHINES: [(&str, u32, u8); PLACES] = [
    ("THE UNISON", 420_000, 6),
    ("THE CHOIR", 300_000, 5),
    ("MILLWHEEL", 230_000, 4),
    ("MIDWIFE", 160_000, 3),
    ("SIPHON", 100_000, 2),
    ("UNBLINKING", 55_000, 1),
    ("WARDEN", 35_000, 1),
    ("HAULER", 20_000, 1),
    ("WIRE MOTH", 10_000, 1),
    ("MITE", 4_000, 1),
];
/// What they had up to 0.2, when daring was worth nothing. In a table from then they move up.
const ONCE: [u32; PLACES] = [200_000, 150_000, 110_000, 80_000, 55_000, 38_000, 25_000, 15_000, 8_000, 3_000];

#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    pub name: String,
    pub score: u32,
    /// How far the flight went, as in [`PLACE`].
    region: u8,
    /// Game speed in percent. Zero is outside the selectable range and denotes a mixed flight.
    speed: u8,
    ship: Seed,
    /// Flown before daring multiplied points, up to 0.2, when they were harder to come by.
    old: bool,
}

#[derive(Resource)]
pub struct Scores {
    world: World,
    pub table: Vec<Entry>,
    /// The line that is being named.
    naming: Option<usize>,
    /// The line of the last flight.
    fresh: Option<usize>,
    /// Offered again to the same player.
    last: String,
    /// The autopilot plays along, but nothing it does is kept.
    keep: bool,
    age: f32,
    dirty: bool,
}

impl Scores {
    pub fn load(demo: bool, world: World) -> Self {
        let read = |file: Save| if demo { None } else { file.read() };
        let mut s = Scores { world, table: read(file(world)).and_then(|t| parse(&t)).unwrap_or_default(), naming: None, fresh: None, last: String::new(), keep: !demo, age: 0.0, dirty: false };
        if s.table.is_empty() {
            s.table = if world == World::Living { ELDERS } else { MACHINES }.map(|(name, score, region)| Entry { name: name.into(), score, region, speed: 100, ship: Seed::default(), old: false }).into();
            // Before there was a table, only the best score was kept.
            if let Some(best) = read(BEST).filter(|_| world == World::Living).and_then(|t| t.trim().parse().ok()) {
                if s.enter((best, 1, 100, Seed::default())) {
                    s.fresh.into_iter().for_each(|i| s.table[i].old = true);
                }
                s.finish("YOU");
                s.fresh = None;
            }
        }
        s
    }

    /// Opens the table of a world. Whoever is flying keeps their name.
    pub fn turn_to(&mut self, world: World) {
        if self.world != world {
            *self = Scores { last: std::mem::take(&mut self.last), age: self.age, dirty: true, ..Scores::load(!self.keep, world) };
        }
    }

    /// How many regions the best flight of a player has finished. The elders do not fly.
    pub fn furthest(&self) -> usize {
        let elder = |e: &&Entry| ELDERS.iter().chain(&MACHINES).any(|(name, ..)| *name == e.name);
        self.table.iter().filter(|e| !elder(e)).map(|e| finished_by(self.world, e.region)).max().unwrap_or(0)
    }

    /// While a name is typed, letters are letters and not commands.
    pub fn typing(&self) -> bool {
        self.naming.is_some()
    }

    /// The line this score would take. An equal score stays behind the one that was there first.
    fn place(&self, score: u32) -> Option<usize> {
        let ahead = self.table.iter().take_while(|e| e.score >= score).count();
        (score > 0 && ahead < PLACES).then_some(ahead)
    }

    pub fn qualify(&self, run: &Run) -> Option<usize> {
        self.place(run.score).filter(|_| run.counts() && self.world == run.world())
    }

    pub fn record(&mut self, run: &Run, won: bool) -> bool {
        self.qualify(run).is_some() && self.enter(flight(run, won))
    }

    /// Puts a flight into the table and waits for its name.
    fn enter(&mut self, (score, region, speed, ship): Flight) -> bool {
        let Some(i) = self.place(score) else { return false };
        self.table.insert(i, Entry { name: self.last.clone(), score, region, speed, ship, old: false });
        self.table.truncate(PLACES);
        (self.naming, self.fresh) = (Some(i), Some(i));
        self.save();
        true
    }

    fn finish(&mut self, name: &str) {
        let Some(i) = self.naming.take() else { return };
        self.last = name.trim().into();
        self.table[i].name.clone_from(&self.last);
        self.save();
    }

    fn save(&self) {
        if self.keep {
            file(self.world).write(&self.table.iter().map(line).collect::<String>());
        }
    }
}

fn line(e: &Entry) -> String {
    let rules = if e.old { String::new() } else { TODAY.to_string() };
    format!("{}\t{}\t{}\t{}\t{rules}{}\n", e.score, e.region, e.speed, e.name, sign(e.ship))
}

/// Lines it does not understand are left out.
fn parse(text: &str) -> Option<Vec<Entry>> {
    let line = |l: &str| {
        let mut f = l.splitn(4, '\t');
        let (score, region, speed) = (f.next()?.parse().ok()?, f.next()?.parse().ok()?, f.next()?.parse().ok()?);
        let (typed, signs) = f.next().map(|r| r.split_once('\t').unwrap_or((r, "")))?;
        let mut name = String::new();
        typed.chars().for_each(|c| write(&mut name, c));
        // The elders do not fly, so no rule is too old for them.
        let elder = ELDERS.iter().zip(ONCE).find(|(e, once)| e.0 == name && (score == e.1 || score == *once)).map(|(e, _)| e.1);
        let old = !signs.contains(TODAY) && elder.is_none();
        let ship = SEEDS[1..].iter().find(|s| signs.contains(sign(**s))).copied().unwrap_or_default();
        Some(Entry { name, score: elder.unwrap_or(score), region: if PLACE.contains(&region) { region } else { region.clamp(1, FREED) }, speed, ship, old })
    };
    let mut table: Vec<Entry> = text.lines().filter_map(line).collect();
    table.sort_by_key(|e| std::cmp::Reverse(e.score));
    table.truncate(PLACES);
    (!table.is_empty()).then_some(table)
}

/// Adds one typed character, as far as the table can show it.
fn write(name: &mut String, c: char) {
    let plain = match c.to_uppercase().next().unwrap_or(c) {
        'Ä' | 'Æ' => "AE",
        'Ö' | 'Ø' | 'Œ' => "OE",
        'Ü' => "UE",
        'ẞ' => "SS",
        'À' | 'Á' | 'Â' | 'Ã' | 'Å' => "A",
        'È' | 'É' | 'Ê' | 'Ë' => "E",
        'Ì' | 'Í' | 'Î' | 'Ï' => "I",
        'Ò' | 'Ó' | 'Ô' | 'Õ' => "O",
        'Ù' | 'Ú' | 'Û' => "U",
        'Ç' => "C",
        'Ñ' => "N",
        // The capital of ß is two letters, of which this is the first.
        'S' if c == 'ß' => "SS",
        c => WHEEL.find(c).map_or("", |i| &WHEEL[i..=i]),
    };
    if name.len() + plain.len() <= LONGEST && (plain != " " || !name.is_empty()) {
        *name += plain;
    }
}

/// Turns the last letter of the name into the next or the previous one.
fn turn(name: &mut String, by: i32) {
    let Some(c) = name.pop() else {
        name.push('A');
        return;
    };
    let n = WHEEL.len() as i32;
    let i = (WHEEL.find(c).unwrap_or(0) as i32 + by).rem_euclid(n) as usize;
    name.push_str(&WHEEL[i..=i]);
}

pub fn plugin(app: &mut App) {
    let demo = app.world().get_resource::<Options>().is_some_and(|o| o.demo);
    let world = app.world().get_resource::<Settings>().map_or(World::default(), |s| s.world);
    app.insert_resource(Scores::load(demo, world))
        // Regions can change worlds without passing through the title screen.
        .add_systems(OnEnter(Screen::Playing), |run: Res<Run>, mut scores: ResMut<Scores>| scores.turn_to(run.world()))
        .add_systems(OnEnter(Screen::Scores), open)
        .add_systems(OnExit(Screen::Scores), (clear::<Panel>, clear::<Stage>))
        .add_systems(Update, (type_name, show, move_in).chain().run_if(in_state(Screen::Scores)));
}

/// The slice of the tree, at this distance from the camera. `HUB` and `RIM` are where it lies on a
/// picture 900 points high: the centre from the left and the top, and the radius.
const SLICE: f32 = 13.0;
const HUB: Vec2 = Vec2::new(60.0, 478.0);
const RIM: f32 = 545.0;
/// Middle of the first line, and from line to line.
const FIRST: f32 = 216.0;
const STEP: f32 = 59.0;

#[derive(Component)]
struct Slice;
/// A line of the table and how far from the left it rests, on the rim of the slice.
#[derive(Component)]
struct Ring(usize, f32);
/// Where a line grows out of the rim.
#[derive(Component)]
struct Knot(usize);

fn open(mut paint: Painter, mut scores: ResMut<Scores>) {
    (scores.age, scores.dirty) = (0.0, true);
    paint.backdrop("hollow_grafter", LinearRgba::rgb(0.05, 0.07, 0.065), 1.0);
    let view = paint.view(SLICE);
    let point = view.y / 450.0;
    // The picture leaves a little air round the bark.
    let half = Vec2::splat(RIM * point * 1.06);
    let slice = paint.quad("rings", LinearRgba::rgb(1.25, 1.2, 1.15), half, vec3(HUB.x * point - view.x, (450.0 - HUB.y) * point, -SLICE));
    paint.commands.entity(slice).insert(Slice);
}

fn type_name(
    time: Res<Time>,
    input: Res<Controls>,
    opts: Res<Options>,
    clicks: Res<ButtonInput<MouseButton>>,
    fingers: Res<Fingers>,
    mut typed: MessageReader<KeyboardInput>,
    mut scores: ResMut<Scores>,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
    mut struck: Local<f32>,
) {
    scores.age += time.delta_secs();
    let keys: Vec<_> = typed.read().filter(|k| k.state.is_pressed()).cloned().collect();
    // The key that led here is still among them.
    if scores.age < 0.4 {
        return;
    }
    let late = opts.demo && scores.age > 7.0;
    let Some(i) = scores.naming else {
        if input.accept || input.pause || input.back || clicks.just_pressed(MouseButton::Left) || late {
            scores.fresh = None;
            next.set(Screen::Title);
        } else if input.left || input.right {
            let other = scores.world.other();
            scores.fresh = None;
            scores.turn_to(other);
            sfx.write(Sfx("move"));
        }
        return;
    };
    let mut name = scores.table[i].name.clone();
    let mut done = false;
    if !keys.is_empty() {
        *struck = time.elapsed_secs();
    } else if time.elapsed_secs() > *struck + 0.1 {
        // No key, so this is a controller.
        if input.up || input.down {
            turn(&mut name, input.up as i32 - input.down as i32);
        }
        if input.right {
            write(&mut name, 'A');
        }
        if input.left {
            name.pop();
        }
        done = input.accept || input.pause || fingers.on && clicks.just_pressed(MouseButton::Left);
    }
    for k in &keys {
        match &k.logical_key {
            Key::Enter | Key::Escape => done = true,
            // So does the keyboard on the screen of a phone.
            Key::Character(c) if c == "\n" => done = true,
            Key::Backspace | Key::ArrowLeft => {
                name.pop();
            }
            Key::ArrowUp => turn(&mut name, 1),
            Key::ArrowDown => turn(&mut name, -1),
            Key::Space => write(&mut name, ' '),
            Key::Character(c) => c.chars().for_each(|c| write(&mut name, c)),
            // Test runs press keys without a letter on them.
            Key::Dead(None) => Bind::new(k.key_code).name().chars().for_each(|c| write(&mut name, c)),
            _ => {}
        }
    }
    if late && name.is_empty() {
        name = "AUTOPILOT".into();
    }
    if done || late {
        scores.finish(&name);
        sfx.write(Sfx("buy"));
        (scores.age, scores.dirty) = (scores.age.min(3.0), true);
    } else if name != scores.table[i].name {
        scores.table[i].name = name;
        scores.dirty = true;
        sfx.write(Sfx("move"));
    }
}

fn show(mut commands: Commands, mut scores: ResMut<Scores>, pads: Query<&Gamepad>, fingers: Res<Fingers>, old: Query<Entity, With<Panel>>) {
    if !scores.dirty {
        return;
    }
    scores.dirty = false;
    old.iter().for_each(|e| commands.entity(e).despawn());
    let shade = |size: f32| TextShadow { offset: Vec2::splat(size), color: Color::BLACK.with_alpha(0.8) };

    commands.spawn((
        Panel,
        Node { position_type: PositionType::Absolute, right: px(52), top: px(34), flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, row_gap: px(4), ..default() },
        children![
            (text("HIGH SCORES", 54.0, IVORY, 13.0), shade(3.0)),
            // A tap leads back to the title, where the other world is chosen.
            (text(if fingers.on { scores.world.words().name.into() } else { format!("<  {}  >", scores.world.words().name) }, 17.0, TEAL, 4.0), shade(1.0)),
            (text(scores.world.words().scores, 15.0, HONEY, 0.0), shade(1.0)),
        ],
    ));
    let titles: Vec<String> = scores.world.levels().into_iter().map(|l| l.title.to_uppercase()).collect();
    for (i, e) in scores.table.iter().enumerate() {
        let y = FIRST + STEP * i as f32;
        let x = HUB.x + (RIM * RIM - (y - HUB.y).powi(2)).max(0.0).sqrt();
        let mine = scores.fresh == Some(i);
        let naming = scores.naming == Some(i);
        let ink = if mine { TEAL } else if i == 0 { HONEY } else { IVORY };
        let size = if i == 0 { 31.0 } else { 25.0 };
        commands.spawn((
            Panel,
            Knot(i),
            Node { position_type: PositionType::Absolute, left: px(x - 9.0), top: px(y - 9.0), width: px(18), height: px(18), border: UiRect::all(px(3)), border_radius: BorderRadius::MAX, ..default() },
            BackgroundColor(ink),
            BorderColor::all(Color::srgb(0.16, 0.08, 0.03)),
            BoxShadow::new(ink.with_alpha(0.8), px(0), px(0), px(2), px(14)),
        ));
        commands
            .spawn((
                Panel,
                Ring(i, x + 24.0),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(x + 24.0),
                    right: px(52),
                    top: px(y - 26.0),
                    height: px(52),
                    padding: UiRect::axes(px(18), px(0)),
                    border: UiRect::left(px(3)),
                    border_radius: BorderRadius::all(px(12)),
                    align_items: AlignItems::Center,
                    column_gap: px(20),
                    ..default()
                },
                BorderColor::all(ink.with_alpha(0.8)),
                BackgroundGradient::from(LinearGradient::to_right(vec![
                    ColorStop::percent(ink.with_alpha(if mine { 0.34 } else if i == 0 { 0.26 } else { 0.10 }), 0.0),
                    ColorStop::percent(ink.with_alpha(if mine { 0.10 } else { 0.0 }), 100.0),
                ])),
                Visibility::Hidden,
            ))
            .with_children(|r| {
                r.spawn((text(format!("{:>2}", i + 1), size, ink.with_alpha(0.6), 0.0), Node { width: px(44), flex_shrink: 0.0, ..default() }));
                r.spawn(Node { width: px(300), flex_shrink: 0.0, ..default() }).with_children(|n| {
                    n.spawn((text(if e.name.is_empty() && !naming { "NAMELESS" } else { &e.name }, size, ink, 4.0), shade(2.0)));
                    if naming && e.name.len() < LONGEST {
                        n.spawn((Blink, text("_", size, TEAL, 0.0)));
                    }
                });
                let far = numbers(scores.world).iter().position(|p| *p == e.region).and_then(|i| titles.get(i)).map_or(scores.world.words().freed, |t| t);
                r.spawn((text(far, 13.0, if e.region == FREED { TEAL } else { DIM }, 2.0), Node { flex_grow: 1.0, flex_basis: px(0), ..default() }));
                if e.old {
                    r.spawn(text("OLD RULES", 12.0, DIM, 1.0));
                }
                if e.ship != Seed::default() {
                    r.spawn(text(e.ship.name().to_uppercase(), 12.0, ORCHID, 1.0));
                }
                if e.speed == 0 {
                    r.spawn(text("MIXED SPEED", 12.0, DIM, 1.0));
                } else if e.speed != 100 {
                    r.spawn(text(format!("SPEED x{}", e.speed as f32 / 100.0), 12.0, DIM, 1.0));
                }
                r.spawn((text(group(e.score), size + 2.0, if mine { TEAL } else { HONEY }, 1.0), shade(2.0)));
            });
    }
    let hint = if fingers.on && pads.is_empty() {
        if scores.typing() { "TYPE YOUR NAME    TAP when done" } else { "TAP TO GO ON" }.to_string()
    } else if scores.typing() {
        if pads.is_empty() { "TYPE YOUR NAME    ENTER done".to_string() } else { format!("UP AND DOWN letter    RIGHT next    LEFT back    {} done", bindings::button_name(GamepadButton::South, bindings::sony(pads.iter()))) }
    } else {
        "LEFT AND RIGHT the other world    ENTER, CLICK OR CROSS TO GO ON".into()
    };
    commands.spawn((Panel, Node { position_type: PositionType::Absolute, right: px(52), bottom: px(34), ..default() }, children![(text(hint, 14.0, if scores.typing() { TEAL } else { DIM }, 2.0), shade(1.0))]));
}

/// The lines grow out of the rim one after the other, and the whole tree beats.
fn move_in(time: Res<Time>, scores: Res<Scores>, mut rings: Query<(&Ring, &mut Node, &mut Visibility)>, mut knots: Query<(&Knot, &mut UiTransform)>, mut slice: Query<&mut Transform, With<Slice>>) {
    let out = |i: usize| ((scores.age - 0.25 - 0.07 * i as f32) / 0.45).clamp(0.0, 1.0);
    for (r, mut n, mut v) in &mut rings {
        let k = out(r.0);
        let left = px(r.1 + 170.0 * (1.0 - k).powi(3));
        if n.left != left {
            n.left = left;
        }
        v.set_if_neq(if k > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
    // Two beats and a rest.
    let beat = |t: f32| {
        let p = (t / 1.15).fract();
        (-(p * 9.0)).exp() + 0.6 * (-((p - 0.24).max(0.0) * 11.0)).exp() * (p > 0.24) as u8 as f32
    };
    let t = time.elapsed_secs();
    for (k, mut u) in &mut knots {
        let glow = if scores.fresh == Some(k.0) { 0.5 } else { 0.25 };
        u.scale = Vec2::splat(out(k.0) * (0.85 + glow * beat(t - 0.03 * k.0 as f32)));
    }
    for mut s in &mut slice {
        s.rotation = Quat::from_rotation_z(-t * TAU / 160.0);
        s.scale = Vec3::splat(1.0 + 0.006 * beat(t));
    }
}

/// How a flight goes into the table: its points, how far it went, at what speed and in which ship.
type Flight = (u32, u8, u8, Seed);

fn flight(run: &Run, won: bool) -> Flight {
    let (low, high) = run.speed_range();
    (run.score, if won { FREED } else { numbers(run.world())[run.level] }, if low == high { low } else { 0 }, run.seed())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(scores: &[u32]) -> Scores {
        let table = scores.iter().map(|s| Entry { name: format!("N{s}"), score: *s, region: 1, speed: 100, ship: Seed::default(), old: false }).collect();
        Scores { world: World::Living, table, naming: None, fresh: None, last: String::new(), keep: false, age: 0.0, dirty: false }
    }

    #[test]
    fn regions_uses_the_flight_table_for_giving_up_and_winning() {
        for world in World::ALL {
            for won in [false, true] {
                storage::scratch_profile(|dir| {
                    let mut settings = Settings::default();
                    settings.world = world;
                    let mut run = Run::start(&Options::default(), &settings, &crate::progress::Progress::default(), Some(0));
                    run.score = 5000;
                    assert!(run.counts());
                    let result = flight(&run, won);
                    let mut previous = table(&[10_000; PLACES]);
                    previous.world = world.other();
                    previous.last = "JAY".into();
                    previous.keep = true;
                    previous.save();
                    let other = dir.join(if world == World::Living { "scores_bionic.txt" } else { "scores.txt" });
                    let before = std::fs::read(&other).unwrap();
                    assert_eq!(previous.place(run.score), None);

                    let mut app = App::new();
                    app.add_plugins(bevy::state::app::StatesPlugin).init_state::<Screen>().add_plugins(plugin)
                        .insert_resource(previous).insert_resource(run);
                    app.edit_schedule(OnEnter(Screen::Playing), |schedule| {
                        schedule.set_executor(bevy::ecs::schedule::SingleThreadedExecutor::new());
                    });
                    app.world_mut().resource_mut::<NextState<Screen>>().set(Screen::Playing);
                    app.update();
                    let app_run = app.world_mut().remove_resource::<Run>().unwrap();
                    let mut scores = app.world_mut().resource_mut::<Scores>();
                    assert_eq!(scores.world, world);
                    assert_eq!(scores.place(result.0), Some(9));
                    assert!(scores.record(&app_run, won));
                    assert_eq!(scores.table[9].name, "JAY");
                    scores.finish("BEE");

                    let reloaded = Scores::load(false, world);
                    assert_eq!(reloaded.table[9].name, "BEE");
                    assert_eq!(reloaded.furthest(), if won { world.regions() } else { 0 });
                    assert_eq!(std::fs::read(other).unwrap(), before);
                    let mut restart = App::new();
                    restart.add_plugins(crate::progress::plugin);
                    let progress = restart.world().resource::<crate::progress::Progress>();
                    assert_eq!(progress.open(world, 1, false), won);
                    assert!(!progress.open(world.other(), 1, false));
                });
            }
        }
    }

    #[test]
    fn a_flight_finds_its_place() {
        let mut s = table(&[900, 500, 500, 100]);
        assert_eq!([1000, 900, 500, 101, 100, 1].map(|n| s.place(n)), [0, 1, 3, 3, 4, 4].map(Some));
        assert_eq!(s.place(0), None, "nothing is not a score");
        assert!(s.enter((600, 2, 150, Seed::Burr)) && s.typing());
        s.finish("SEED ");
        assert_eq!(s.table[1], Entry { name: "SEED".into(), score: 600, region: 2, speed: 150, ship: Seed::Burr, old: false });
        assert!(!s.typing());
    }

    #[test]
    fn the_table_stays_ten_long() {
        let mut s = table(&[10, 9, 8, 7, 6, 5, 4, 3, 2, 1]);
        assert_eq!(s.place(1), None);
        assert!(!s.enter((1, 1, 100, Seed::Samara)) && s.enter((5, 1, 100, Seed::Samara)));
        assert_eq!((s.table.len(), s.table[9].score), (PLACES, 2));
    }

    #[test]
    fn the_world_starts_in_order() {
        assert!(ELDERS.windows(2).all(|w| w[0].1 > w[1].1) && ELDERS.iter().zip(ONCE).all(|(e, once)| e.1 > once));
        assert!(MACHINES.windows(2).all(|w| w[0].1 > w[1].1));
        assert!(ELDERS.iter().chain(&MACHINES).all(|(n, ..)| n.len() <= LONGEST && n.chars().all(|c| WHEEL.contains(c))));
    }

    #[test]
    fn only_players_have_been_anywhere() {
        let elders = ELDERS.map(|(name, score, region)| Entry { name: name.into(), score, region, speed: 100, ship: Seed::default(), old: false });
        let mut s = Scores { table: elders.into(), ..table(&[]) };
        assert_eq!(s.furthest(), 0);
        s.enter((20_500, 4, 100, Seed::Samara));
        s.finish("ME");
        assert_eq!(s.furthest(), 3, "the fourth is where it ended");
    }

    #[test]
    fn a_damaged_file_loses_only_the_damaged_lines() {
        let t = parse("5\t1\t100\tLOW\nnonsense\n70\t9\t150\tHigh One\n6\t1\t100\n").unwrap();
        assert_eq!(t.iter().map(|e| (e.name.as_str(), e.score, e.region)).collect::<Vec<_>>(), [("HIGH ONE", 70, FREED), ("LOW", 5, 1)]);
        assert_eq!(parse("rubbish"), None);
    }

    #[test]
    fn only_a_qualifying_flight_can_be_recorded_and_mixed_speed_survives_reload() {
        let mut app = crate::play::tests::flight(0);
        let mut scores = table(&[]);
        for speed in [75, 200, 100] {
            app.world_mut().resource_mut::<Settings>().speed = speed;
            app.update();
            app.world_mut().resource_mut::<Run>().earn(100);
        }
        let mut run = app.world_mut().remove_resource::<Run>().unwrap();
        assert_eq!((run.score, run.speed_range()), (375, (75, 200)));
        assert_eq!(scores.qualify(&run), Some(0));
        assert!(scores.record(&run, false));
        assert_eq!(parse(&line(&scores.table[0])).unwrap()[0].speed, 0);
        assert_eq!(parse("20\t1\t125\tSEED").unwrap()[0].speed, 125);
        scores.world = World::Bionic;
        assert!(!scores.record(&run, true));
        scores.world = World::Living;
        run.demonstrate();
        assert!(!scores.record(&run, true));
        assert_eq!(scores.table.len(), 1);
    }

    /// A region that comes in between must not move the flights that are in the table already.
    #[test]
    fn old_flights_stay_in_their_region() {
        let titles = World::Living.levels();
        let title = |place: u8| PLACE.iter().position(|p| *p == place).map(|i| titles[i].title.as_str());
        assert_eq!([1, 5, 6, FREED].map(title), [Some("The Canopy"), Some("The High Ridge"), Some("The Lava Field"), None]);
        assert!(PLACE.iter().enumerate().all(|(i, p)| *p != FREED && !PLACE[..i].contains(p)), "two regions with one number");
        let mut run = Run::new(crate::design::TRENCH);
        run.score = 9;
        for ship in SEEDS {
            let mut settings = Settings::default();
            settings.ship = ship;
            let run = Run::start(&Options { ship: Some(ship), level: run.level, ..default() }, &settings, &default(), None);
            let (score, region, speed, ship) = flight(&run, false);
            let e = Entry { name: "DEEP".into(), score, region, speed, ship, old: false };
            assert_eq!(parse(&line(&e)).unwrap(), [e]);
        }
        let region = flight(&run, false).1;
        assert!(SEEDS.iter().all(|s| !WHEEL.contains(sign(*s)) || sign(*s).is_empty()) && !WHEEL.contains(TODAY), "older versions would read it as a part of the name");
        assert_eq!((title(region), flight(&run, true).1), (Some("The Midnight Trench"), FREED));
        for world in World::ALL {
            let n = numbers(world);
            assert!(n.len() == world.regions() && !n.contains(&FREED), "{world:?}");
            assert_eq!(flight(&Run::in_world(world, 5), false).1, n[5]);
        }
    }

    #[test]
    fn flights_under_old_rules_stay_marked() {
        // As 0.2 wrote it: a flight, and an elder that nobody has beaten yet. That one goes with the times.
        let t = parse("90000\t4\t100\tSEED\n80000\t3\t100\tTHE LOTUS\n").unwrap();
        assert_eq!(t.iter().map(|e| e.old).collect::<Vec<_>>(), [false, true]);
        assert_eq!((t[0].score, t[1].score), (160_000, 90_000));
        let mut s = Scores { table: t, ..table(&[]) };
        s.enter((85_000, 3, 100, Seed::Coconut));
        s.finish("NEW");
        let again = parse(&s.table.iter().map(line).collect::<String>()).unwrap();
        assert_eq!(again, s.table);
        assert_eq!(again.iter().map(|e| (e.name.as_str(), e.old)).collect::<Vec<_>>(), [("THE LOTUS", false), ("SEED", true), ("NEW", false)]);
    }

    #[test]
    fn names_are_typed_and_turned() {
        let mut n = String::new();
        " jürgen ß!".chars().for_each(|c| write(&mut n, c));
        assert_eq!(n, "JUERGEN SS");
        write(&mut n, 'x');
        assert_eq!(n.len(), LONGEST, "full is full");
        let mut n = String::new();
        turn(&mut n, 1);
        turn(&mut n, 1);
        assert_eq!(n, "B");
        (0..2).for_each(|_| turn(&mut n, -1));
        assert_eq!(n, " ");
        (0..WHEEL.len()).for_each(|_| turn(&mut n, 1));
        assert_eq!(n, " ", "a full turn");
    }
}
