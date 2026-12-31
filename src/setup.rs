//! The settings screen: a heart whose four chambers are the four groups of settings, a keyboard of resin, a grown controller, and a flower that plays all the music.

use std::{collections::HashMap, f32::consts::TAU};

use bevy::{
    input::keyboard::{Key, KeyboardInput},
    prelude::*,
    ui::{UiGlobalTransform, widget::NodeImageMode},
    window::PrimaryWindow,
};

use crate::{
    Screen,
    art::Art,
    audio::{self, BANDS, Heard, Listening, Sfx},
    bindings::{self, ACTIONS, BOMB, BREATH, Bind, DOWN, FIRE, LEFT, RIGHT, SHIELD, UP},
    controls::Controls,
    design::REGIONS,
    play::Run,
    scene::{Painter, Stage},
    settings::{Dial, LOUDEST, Settings},
    touch::Fingers,
    ui::{DIM, GLASS, HONEY, IVORY, LINE, Mouse, ORCHID, Panel, RUBY, Row, TEAL, clear, text},
};

const LEAF: Color = Color::srgb(0.62, 0.86, 0.36);
const FROST: Color = Color::srgb(0.46, 0.70, 1.0);
/// Writing on resin.
const INK: Color = Color::srgb(0.05, 0.04, 0.02);
/// The groups of settings with their colours, in the order of the heart's chambers.
const GROUPS: [(&str, Color); 4] = [("DISPLAY", TEAL), ("SOUND", ORCHID), ("DIFFICULTY", RUBY), ("CONTROLS", HONEY)];
/// Signs of the lines, in the order of `Settings::rows`.
const SIGNS: [&str; 9] = ["sign_eye", "sign_fern", "sign_beat", "sign_note", "sign_star", "sign_call", "sign_comet", "sign_shell", "sign_mouse"];
/// Actions in a line of the keyboard page.
const COLUMNS: usize = 4;
/// Most pieces of music in a line: one from each region of a world, and their fights below them.
const TUNES: usize = REGIONS;
/// Lines on the music page, with the colours of their frames: regions and fights of each world, and the rest.
const SHELVES: [Color; 5] = [LEAF, RUBY, FROST, RUBY, HONEY];
/// The size of the names below them, and how wide each of their letters is with the gap behind it.
const PRINT: f32 = 12.5;
const LETTER: f32 = PRINT * 0.6 + 0.2;
/// Smaller than this their pictures would say nothing.
const SMALLEST: f32 = 34.0;
/// How much of the page's width the pieces get beside the flower.
const SHELF: f32 = 0.63;
/// How far in front of the camera things stand, and how many points of the interface half the picture's height is.
const NEAR: f32 = 12.0;
const HALF: f32 = 450.0;
/// Widest that a page gets.
const WIDEST: f32 = 1520.0;
/// The gaps get smaller where the page is less tall than this.
const TIGHT: f32 = 860.0;
/// Narrowest that a leaf with settings gets.
const CARD: f32 = 452.0;
/// Seconds from beat to beat at the usual game speed.
const BEAT: f32 = 1.15;
const STEMS: usize = BANDS * 2;

#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Page {
    #[default]
    All,
    Keys,
    Pad,
    Music,
}

/// What the settings screen shows, and whether it waits for a key to assign.
#[derive(Resource, Default)]
struct Desk {
    page: Page,
    /// The player has a screen to touch, and `lines` leaves out what a phone has not.
    touch: bool,
    /// Where the cursor is, see `walk`. The last place always leads back.
    at: usize,
    waiting: bool,
    /// The page has to be drawn again.
    dirty: bool,
    /// What stands on the stage has to change as well.
    turned: bool,
    /// Seconds since this page opened, and since something was set.
    age: f32,
    stir: f32,
    /// The heart's own clock, in beats.
    pulse: f32,
    /// How brightly each chamber shines.
    lit: [f32; 4],
    /// How fast the record turns.
    spin: f32,
    /// Whether there is a controller, and whether its buttons have the names of the PS5's.
    pad: (bool, bool),
}

impl Desk {
    fn turn_to(&mut self, page: Page, at: usize) {
        (self.page, self.at, self.age) = (page, at, 0.0);
        (self.dirty, self.turned) = (true, true);
    }
}

enum Does {
    /// Changes a setting, by its place in `Settings::rows`.
    Set(usize, Dial, usize),
    Open(Page),
}

/// A line of the first page.
struct Line {
    section: &'static str,
    label: &'static str,
    sign: &'static str,
    value: String,
    hint: String,
    does: Does,
}

/// On the stage and gone when the page turns, with its resting pose.
#[derive(Component)]
struct Piece(Transform);
/// The stems that dance to the music, by number.
#[derive(Component)]
struct Stem(usize);
/// A step of a scale, a name or a switch that the mouse can point at: the place it belongs to, and where it leads.
#[derive(Component)]
struct Spot(usize, usize);
/// A drop on a scale: its place on the page, and which one it is.
#[derive(Component)]
struct Drop(usize, usize);
/// Comes in from this far away, as the so-and-so-many-th.
#[derive(Component)]
struct Grow(usize, Vec2);
/// The picture under the cursor sways.
#[derive(Component)]
struct Chosen;
/// The picture of the piece that plays turns like a record.
#[derive(Component)]
struct Turning;
/// A free key while the game waits for one, with its colour at rest.
#[derive(Component)]
struct Free(Color);

/// What a node of a model on the stage does.
#[derive(Component, Clone, Debug, PartialEq)]
enum Limb {
    Chamber(usize),
    Veins(usize),
    /// A light that runs along the vessel of a chamber.
    Runner(usize, usize),
    Button(GamepadButton),
    /// The mushroom on a stick: left is -1.
    Stick(f32),
    Bud,
    Disc,
    Arm,
    Horn,
}
/// Where a limb rests, and the light in it.
#[derive(Component)]
struct Rest(Transform, Option<Handle<StandardMaterial>>);

pub fn plugin(app: &mut App) {
    app.init_resource::<Desk>()
        .add_systems(OnEnter(Screen::Settings), open)
        .add_systems(OnExit(Screen::Settings), (clear::<Panel>, clear::<Stage>, clear::<Stem>))
        .add_systems(Update, (work, furnish, show, dress, (live, play_along, liven)).chain().run_if(in_state(Screen::Settings)));
}

fn open(mut desk: ResMut<Desk>, fingers: Res<Fingers>) {
    *desk = Desk { touch: fingers.on, ..default() };
    desk.turn_to(Page::All, 0);
}

/// A phone has no window and no mouse, and neither keys nor controllers reach the game there: winit and gilrs do not know them on iOS.
fn lines(s: &Settings, touch: bool) -> Vec<Line> {
    let door = |section, label, sign, value: &str, hint: &str, to| Line { section, label, sign, value: value.into(), hint: hint.into(), does: Does::Open(to) };
    let mut all: Vec<_> = s.rows().into_iter().enumerate().map(|(i, (section, label, value, hint))| Line { section, label, sign: SIGNS[i], value, hint, does: { let (dial, at) = s.dial(i); Does::Set(i, dial, at) } }).collect();
    let sound = all.iter().rposition(|l| l.section == "SOUND").map_or(0, |i| i + 1);
    all.insert(sound, door("SOUND", "ALL THE MUSIC", "sign_record", "LISTEN", "Every piece in the game, whenever you like.", Page::Music));
    all.push(door("CONTROLS", "KEYBOARD", "sign_keys", "CHANGE", "Choose your own keys.", Page::Keys));
    all.push(door("CONTROLS", "CONTROLLER", "sign_pad", s.layout().0, "Choose a layout, or your own buttons. Made for the PS5 controller.", Page::Pad));
    if touch {
        all.retain(|l| !["SCREEN", "KEYBOARD", "CONTROLLER"].contains(&l.label));
        for l in &mut all {
            match (l.label, &mut l.does) {
                ("MUSIC", _) => l.hint = "Every region has its own.".into(),
                // A finger cannot be switched off, so this scale begins at 1.
                ("MOUSE SENSITIVITY", Does::Set(_, dial, at)) => {
                    (*dial, *at) = (Dial::Scale { steps: LOUDEST as usize, none: false }, (*at).max(1));
                    (l.label, l.sign, l.value, l.hint) = ("TOUCH SENSITIVITY", "sign_finger", at.to_string(), "How far the ship flies when your finger moves.".into());
                }
                _ => {}
            }
        }
    }
    all
}

fn group_of(line: &Line) -> usize {
    GROUPS.iter().position(|g| g.0 == line.section).unwrap_or(0)
}

/// How many places the cursor can be in.
fn places(page: Page, s: &Settings, touch: bool) -> usize {
    1 + match page {
        Page::All => lines(s, touch).len(),
        Page::Keys => ACTIONS.len() + 1,
        Page::Pad => 1 + bindings::PAD_ACTIONS,
        Page::Music => audio::rows().iter().sum(),
    }
}

/// Through `n` cards in rows of `columns`, with `below` buttons under them.
fn grid(at: usize, n: usize, columns: usize, below: usize, go: &Controls) -> usize {
    let all = n + below;
    if at >= n {
        return match at - n {
            i if go.right => n + (i + 1) % below,
            i if go.left => n + (i + below - 1) % below,
            _ if go.up => n - 1 - (n - 1) % columns,
            _ if go.down => 0,
            _ => at,
        };
    }
    let (row, col) = (at / columns, at % columns);
    let wide = columns.min(n - row * columns);
    match at {
        _ if go.right => row * columns + (col + 1) % wide,
        _ if go.left => row * columns + (col + wide - 1) % wide,
        _ if go.down && at + columns < n => at + columns,
        // The last row may be shorter.
        _ if go.down && (row + 1) * columns < n => n - 1,
        _ if go.down => n + (col * below / columns).min(below - 1),
        _ if go.up => at.checked_sub(columns).unwrap_or(all - 1),
        _ => at,
    }
}

/// Through the lines of the music page, which are not equally long, with one button under them.
fn shelves(at: usize, rows: &[usize], go: &Controls) -> usize {
    let n: usize = rows.iter().sum();
    let start = |r: usize| rows[..r].iter().sum::<usize>();
    if at >= n {
        return if go.up { start(rows.len() - 1) } else if go.down { 0 } else { at };
    }
    let r = (0..rows.len()).rfind(|r| start(*r) <= at).unwrap_or(0);
    let (col, wide) = (at - start(r), rows[r]);
    match at {
        _ if go.right => start(r) + (col + 1) % wide,
        _ if go.left => start(r) + (col + wide - 1) % wide,
        _ if go.down && r + 1 < rows.len() => start(r + 1) + col.min(rows[r + 1] - 1),
        _ if go.down => n,
        _ if go.up && r > 0 => start(r - 1) + col.min(rows[r - 1] - 1),
        _ if go.up => n,
        _ => at,
    }
}

/// Where the cursor goes. Left and right belong to the values on the first page, and to the layout on the controller's.
fn walk(page: Page, at: usize, places: usize, go: &Controls) -> usize {
    let line = || (at + if go.down { 1 } else if go.up { places - 1 } else { 0 }) % places;
    match page {
        Page::All => line(),
        Page::Keys => grid(at, ACTIONS.len(), COLUMNS, 2, go),
        Page::Pad if at == 0 || at == 1 + bindings::PAD_ACTIONS => line(),
        Page::Pad if go.up => 0,
        Page::Pad => 1 + grid(at - 1, bindings::PAD_ACTIONS, bindings::PAD_ACTIONS, 1, go),
        Page::Music => shelves(at, &audio::rows(), go),
    }
}

fn work(
    time: Res<Time>,
    input: Res<Controls>,
    mut typed: MessageReader<KeyboardInput>,
    pads: Query<&Gamepad>,
    run: Option<Res<Run>>,
    window: Single<&Window, With<PrimaryWindow>>,
    fingers: Res<Fingers>,
    clicks: Res<ButtonInput<MouseButton>>,
    spots: Query<(&Spot, &ComputedNode, &UiGlobalTransform)>,
    mut held: Local<Option<usize>>,
    mut desk: ResMut<Desk>,
    mut settings: ResMut<Settings>,
    mut listening: ResMut<Listening>,
    mut mouse: Mouse,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let dt = time.delta_secs();
    desk.age += dt;
    desk.stir += dt;
    desk.pulse += dt * settings.pace() / BEAT;
    let sony = bindings::sony(pads.iter());
    let presses: Vec<_> = typed.read().filter(|k| k.state.is_pressed() && !k.repeat).cloned().collect();
    let point = mouse.row();
    // Whatever opened this page must not choose something on it.
    let fresh = desk.dirty;
    // A jingle may have come to its end, or a cable have been pulled.
    let pad = (!pads.is_empty(), sony);
    desk.dirty |= listening.is_changed() || pad != desk.pad;
    desk.pad = pad;
    if fresh {
        return;
    }
    if desk.waiting {
        // A click is a change of mind.
        let mut done = input.pause || clicks.just_pressed(MouseButton::Left);
        if desk.page == Page::Keys {
            if let Some(k) = presses.iter().find(|k| bindings::assignable(k.key_code)) {
                // What is printed on the key, which depends on the country.
                let mark = if let Key::Character(c) = &k.logical_key { c.chars().next().filter(|c| c.is_alphanumeric()) } else { None };
                bindings::assign(&mut settings.keys, desk.at, Bind { code: k.key_code, mark }, |a, b| a.code == b.code);
                done = true;
            }
        } else if let Some(b) = pads.iter().flat_map(|p| p.get_just_pressed()).find(|b| bindings::button_name(**b, sony) != "?") {
            // The layout is on the line above the buttons.
            settings.set_button(desk.at - 1, *b);
            done = true;
        }
        if done {
            settings.save();
            sfx.write(Sfx("buy"));
            desk.waiting = false;
            (desk.dirty, desk.stir) = (true, 0.0);
        }
        return;
    }

    let last = places(desk.page, &settings, desk.touch) - 1;
    let was = desk.at;
    desk.at = walk(desk.page, desk.at, last + 1, &input);
    if let Some((at, _)) = point {
        desk.at = at;
    }
    let pointer = fingers.pointer(&window);
    let mut grip = pointer.and_then(|p| spots.iter().find(|(_, n, t)| n.contains_point(**t, p))).map(|(s, ..)| (s.0, s.1));
    // The mouse takes hold of a scale and pulls it along, even where it slips off the line.
    if !clicks.pressed(MouseButton::Left) {
        *held = None;
    } else if clicks.just_pressed(MouseButton::Left) {
        *held = grip.map(|g| g.0).filter(|at| desk.page == Page::All && matches!(lines(&settings, desk.touch)[*at].does, Does::Set(_, Dial::Scale { .. }, _)));
    }
    if let Some(at) = *held {
        desk.at = at;
        let far = |t: &UiGlobalTransform| pointer.map_or(0.0, |p| (t.translation.x - p.x).abs());
        grip = pointer.and_then(|_| spots.iter().filter(|(s, ..)| s.0 == at).min_by(|a, b| far(a.2).total_cmp(&far(b.2)))).map(|(s, ..)| (s.0, s.1));
    }
    let click = point.is_some_and(|(_, click)| click);
    if desk.at != was {
        desk.dirty = true;
        sfx.write(Sfx("move"));
    }

    if input.pause || input.back || (input.accept || click) && desk.at == last {
        match desk.page {
            Page::All => next.set(if run.is_some() { Screen::Paused } else { Screen::Title }),
            left => {
                let at = lines(&settings, desk.touch).iter().position(|l| matches!(l.does, Does::Open(p) if p == left)).unwrap_or(0);
                desk.turn_to(Page::All, at);
                listening.0 = None;
            }
        }
        return;
    }
    if desk.at == last {
        return;
    }
    let (at, before) = (desk.at, *settings);
    let by = input.right as i32 - input.left as i32 + input.accept as i32;
    match desk.page {
        Page::All => match &lines(&settings, desk.touch)[at].does {
            Does::Open(to) => {
                if input.accept || click {
                    desk.turn_to(*to, 0);
                    sfx.write(Sfx("power"));
                    return;
                }
            }
            Does::Set(row, dial, _) => match grip.filter(|g| g.0 == at) {
                // A name or a switch is chosen once, a scale follows the pointer.
                Some((_, to)) if click || *held == Some(at) => settings.set(*row, to),
                _ if by != 0 => settings.step(*row, by.signum()),
                None if click && !matches!(dial, Dial::Scale { .. }) => settings.step(*row, 1),
                _ => {}
            },
        },
        Page::Pad if at == 0 => match grip.filter(|g| g.0 == 0) {
            Some((_, to)) if click => {
                let by = to as i32 - settings.layouts().1 as i32;
                settings.step_layout(by);
            }
            _ if by != 0 || click => settings.step_layout(if by < 0 { -1 } else { 1 }),
            _ => {}
        },
        Page::Music => {
            if input.accept || click {
                let name = audio::pieces()[at].2;
                listening.0 = (listening.0 != Some(name)).then_some(name);
                (desk.dirty, desk.stir) = (true, 0.0);
            }
        }
        Page::Keys | Page::Pad => {
            if input.accept || click {
                if desk.page == Page::Pad || at < ACTIONS.len() {
                    desk.waiting = true;
                } else {
                    settings.keys = bindings::default_keys();
                }
                (desk.dirty, desk.stir) = (true, 0.0);
                sfx.write(Sfx("nectar"));
            }
        }
    }
    if desk.touch && settings.mouse == 0 {
        settings.mouse = 1;
    }
    if *settings != before {
        settings.save();
        sfx.write(Sfx("nectar"));
        (desk.dirty, desk.stir) = (true, 0.0);
    }
}

// --- the stage ----------------------------------------------------------------

/// Paints the room and puts into it what belongs to the page. A change of the window's shape, which is a setting too, does it again.
fn furnish(mut paint: Painter, mut desk: ResMut<Desk>, window: Single<&Window, With<PrimaryWindow>>, stage: Query<(Entity, Has<Piece>), With<Stage>>, stems: Query<Entity, With<Stem>>, mut size: Local<Vec2>) {
    let reshaped = window.size() != *size || stage.is_empty();
    if !reshaped && !desk.turned {
        return;
    }
    *size = window.size();
    (desk.dirty, desk.turned) = (true, false);
    stage.iter().filter(|(_, piece)| *piece || reshaped).for_each(|(e, _)| paint.commands.entity(e).despawn());
    stems.iter().for_each(|e| paint.commands.entity(e).despawn());
    if reshaped {
        paint.backdrop("hollow_roots", LinearRgba::rgb(1.25, 1.25, 1.25), 1.0);
    }
    let view = paint.view(NEAR);
    let point = view.y / HALF;
    let page = (view.x * 2.0 / point * 0.94).min(WIDEST);
    let (model, pose) = match desk.page {
        // Smaller where the leaves leave less room between them.
        Page::All => ("chambers", Transform::from_xyz(0.0, 0.10, -NEAR).with_scale(Vec3::splat(0.90 * ((page - 2.0 * (0.32 * page).max(CARD)) / 400.0).clamp(0.75, 1.0)))),
        Page::Pad => ("handful", Transform::from_xyz(0.0, 0.50, -NEAR).with_scale(Vec3::splat(0.76)).with_rotation(Quat::from_rotation_x(0.20))),
        // In the middle of what the pictures leave free.
        Page::Music => ("trumpet", Transform::from_xyz(-0.315 * page * point, -0.25, -NEAR).with_scale(Vec3::splat(0.86)).with_rotation(Quat::from_rotation_x(0.42))),
        Page::Keys => return,
    };
    let model = paint.art.model(model);
    let piece = paint.prop((Piece(pose), model, pose.with_scale(Vec3::splat(0.001)), Visibility::default()));
    paint.commands.entity(piece).with_children(|p| {
        p.spawn((PointLight { color: Color::srgb(1.0, 0.80, 0.58), intensity: 160_000.0, range: 16.0, ..default() }, Transform::from_xyz(-2.6, 3.0, 4.5)));
        p.spawn((PointLight { color: Color::srgb(0.40, 0.95, 0.85), intensity: 120_000.0, range: 14.0, ..default() }, Transform::from_xyz(3.4, 0.5, -2.6)));
    });
    if desk.page == Page::Music {
        meadow(&mut paint.commands, &paint.art);
    }
}

/// Stems along the lower edge, the low notes in the middle.
fn meadow(commands: &mut Commands, art: &Art) {
    for i in 0..STEMS {
        let k = (i as f32 + 0.5) / STEMS as f32;
        let hue = ORCHID.mix(&TEAL, (k * 2.0 - 1.0).abs());
        commands.spawn((
            Stem(i),
            GlobalZIndex(-1),
            UiTransform::from_translation(Val2::px(0.0, 400.0)),
            Node { position_type: PositionType::Absolute, bottom: px(-20), left: percent(k * 100.0), margin: UiRect::left(px(-9)), width: px(18), height: px(330), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() },
            children![
                (ImageNode::new(art.picture("bead")).with_color(hue), Node { width: px(15), height: px(15), border_radius: BorderRadius::MAX, ..default() }, BoxShadow::new(hue.with_alpha(0.55), px(0), px(0), px(0), px(12))),
                (
                    Node { width: px(4), flex_grow: 1.0, border_radius: BorderRadius::all(px(2)), ..default() },
                    BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(hue.with_alpha(0.85), 0.0), ColorStop::percent(LEAF.with_alpha(0.25), 70.0), ColorStop::percent(LEAF.with_alpha(0.10), 100.0)])),
                ),
            ],
        ));
    }
}

/// What the name of a node in a model says it does.
fn limb(name: &str) -> Option<Limb> {
    let mut parts = name.split('_');
    let kind = parts.next()?;
    let mut number = || parts.next().and_then(|n| n.parse::<usize>().ok());
    Some(match kind {
        "chamber" => Limb::Chamber(number()?),
        "light" => Limb::Veins(number()?),
        "vein" => Limb::Runner(number()?, number()?),
        "key" => match name.trim_start_matches("key_") {
            "heart" => Limb::Bud,
            "l3" => Limb::Stick(-1.0),
            "r3" => Limb::Stick(1.0),
            key => Limb::Button(bindings::read_button(key.trim_end_matches("_ring"))?),
        },
        "disc" => Limb::Disc,
        "arm" => Limb::Arm,
        "horn" => Limb::Horn,
        _ => return None,
    })
}

/// Finds the parts that move or shine as soon as a model is there. All lights of one kind share a material of their own.
fn dress(mut commands: Commands, mut mats: ResMut<Assets<StandardMaterial>>, nodes: Query<(Entity, &Name, &Transform, &Children), (Without<Rest>, Without<Mesh3d>)>, faces: Query<(), With<MeshMaterial3d<StandardMaterial>>>) {
    let mut lamps: HashMap<String, Handle<StandardMaterial>> = HashMap::new();
    for (e, name, at, kids) in &nodes {
        let Some(limb) = limb(name) else { continue };
        let lamp = match &limb {
            Limb::Veins(i) => Some(format!("veins {i}")),
            Limb::Runner(i, _) => Some(format!("runner {i}")),
            Limb::Button(b) => Some(format!("{b:?}")),
            Limb::Bud => Some("bud".into()),
            _ => None,
        };
        let lamp = lamp.map(|l| lamps.entry(l).or_insert_with(|| mats.add(StandardMaterial { perceptual_roughness: 0.22, ..default() })).clone());
        if let Some(lamp) = &lamp {
            kids.iter().filter(|k| faces.contains(*k)).for_each(|k| {
                commands.entity(k).insert(MeshMaterial3d(lamp.clone()));
            });
        }
        commands.entity(e).insert((limb, Rest(*at, lamp)));
    }
}

/// One contraction, `p` beats after it began.
fn squeeze(p: f32) -> f32 {
    let p = p.rem_euclid(1.0);
    (p / 0.07).min(1.0) * (-(p - 0.07).max(0.0) * 7.0).exp()
}

fn hue_of(action: usize) -> Color {
    match action {
        FIRE => HONEY,
        BOMB => RUBY,
        BREATH => TEAL,
        SHIELD => FROST,
        _ => LEAF,
    }
}

fn live(time: Res<Time>, settings: Res<Settings>, pads: Query<&Gamepad>, listening: Res<Listening>, heard: Res<Heard>, mut desk: ResMut<Desk>, mut mats: ResMut<Assets<StandardMaterial>>, mut pieces: Query<(&Piece, &mut Transform), Without<Rest>>, mut limbs: Query<(&Limb, &Rest, &mut Transform)>) {
    let (t, dt) = (time.elapsed_secs(), time.delta_secs());
    let ease = 1.0 - (-8.0 * dt).exp();
    let here = if desk.page == Page::All { lines(&settings, desk.touch).get(desk.at).map(group_of) } else { None };
    for (i, lit) in desk.lit.iter_mut().enumerate() {
        *lit += ((here == Some(i)) as u8 as f32 - *lit) * ease;
    }
    let plays = listening.0.is_some();
    desk.spin += (if plays { 2.6 } else { 0.0 } - desk.spin) * (1.0 - (-2.5 * dt).exp());

    // Out of nothing, a little too large, and then as it should be.
    let k = (desk.age / 0.7).clamp(0.0, 1.0);
    let grown = 1.0 + 2.4 * (k - 1.0).powi(3) + 1.4 * (k - 1.0).powi(2);
    let stick = |left: bool| pads.iter().map(|p| if left { p.left_stick() } else { p.right_stick() }).find(|s| s.length() > 0.08).unwrap_or_default();
    let lean = (stick(true) + stick(false)).clamp_length_max(1.0);
    for (Piece(pose), mut at) in &mut pieces {
        *at = pose.with_scale(pose.scale * grown.max(0.001));
        at.rotation = match desk.page {
            Page::Pad => Quat::from_euler(EulerRot::YXZ, 0.16 * (t * 0.5).sin() + 0.18 * lean.x, 0.05 * (t * 0.7).sin() - 0.14 * lean.y, 0.0) * pose.rotation,
            Page::Music => Quat::from_rotation_y(0.05 * (t * 0.4).sin()) * pose.rotation,
            _ => Quat::from_euler(EulerRot::YXZ, 0.11 * (t * 0.45).sin(), 0.05 * (t * 0.6).sin(), 0.02 * (t * 0.37).sin()),
        };
    }

    let mut shine = |lamp: &Option<Handle<StandardMaterial>>, hue: Color, light: f32| {
        if let Some(mut m) = lamp.as_ref().and_then(|l| mats.get_mut(l)) {
            let c = LinearRgba::from(hue);
            m.base_color = (c * (0.35 + 0.35 * light.min(1.0))).with_alpha(1.0).into();
            m.emissive = c * light;
        }
    };
    let beat = desk.pulse;
    // The upper chambers squeeze first and fill the lower ones.
    let upper = |i: usize| i.is_multiple_of(2);
    let part = |i: usize| squeeze(beat - if upper(i) { 0.0 } else { 0.17 });
    let full = |i: usize| 1.0 + 0.045 * desk.lit[i] + if upper(i) { 0.0 } else { 0.035 * squeeze(beat) };
    for (limb, Rest(rest, lamp), mut at) in &mut limbs {
        match *limb {
            Limb::Chamber(i) => at.scale = rest.scale * (full(i) - vec3(0.10, 0.065, 0.02) * part(i)),
            Limb::Veins(i) => {
                at.scale = rest.scale * (full(i) - vec3(0.10, 0.065, 0.0) * part(i));
                shine(lamp, GROUPS[i].1, 0.35 + 1.1 * part(i) + desk.lit[i] * (3.0 + 4.0 * part(i)));
            }
            Limb::Runner(i, n) => {
                let wave = squeeze(beat - if upper(i) { 0.05 } else { 0.22 } - 0.032 * n as f32);
                at.scale = rest.scale * (0.55 + 0.35 * desk.lit[i] + (0.35 + 0.75 * desk.lit[i]) * wave);
                shine(lamp, GROUPS[i].1, 0.9 + 6.0 * desk.lit[i]);
            }
            Limb::Button(b) => {
                let down = pads.iter().any(|p| p.pressed(b));
                let mine = settings.pad.iter().position(|p| *p == b);
                let chosen = mine.is_some() && mine.map(|m| m + 1) == Some(desk.at);
                at.translation = rest.translation - Vec3::Z * if down { 0.09 } else { 0.0 };
                let swell = if chosen { 0.5 + 0.5 * (t * if desk.waiting { 11.0 } else { 4.0 }).sin() } else { 0.0 };
                at.scale = rest.scale * (1.0 + 0.08 * swell);
                let hue = mine.map_or(Color::srgb(0.46, 0.33, 0.22), |m| hue_of(FIRE + m));
                shine(lamp, hue, if down { 9.0 } else if chosen { 1.0 + 3.0 * swell } else if mine.is_some() { 0.6 } else if desk.waiting { 0.25 + 0.25 * (t * 5.0).sin() } else { 0.05 });
            }
            Limb::Stick(side) => {
                let s = stick(side < 0.0);
                let click = pads.iter().any(|p| p.pressed(if side < 0.0 { GamepadButton::LeftThumb } else { GamepadButton::RightThumb }));
                at.rotation = Quat::from_euler(EulerRot::XYZ, -0.42 * s.y, 0.42 * s.x, 0.0) * rest.rotation;
                at.translation = rest.translation + vec3(0.10 * s.x, 0.10 * s.y, if click { -0.10 } else { 0.0 });
            }
            Limb::Bud => {
                at.scale = rest.scale * (1.0 + 0.16 * squeeze(beat));
                shine(lamp, LEAF, 0.8 + 2.6 * squeeze(beat));
            }
            Limb::Disc => at.rotate_local_y(-desk.spin * dt),
            // It lies on the record while a piece is chosen, and moves inwards with it.
            Limb::Arm => {
                let to = Quat::from_rotation_y(if plays { 0.10 + 0.34 * heard.way } else { -0.62 }) * rest.rotation;
                at.rotation = at.rotation.slerp(to, 1.0 - (-4.0 * dt).exp());
            }
            Limb::Horn => {
                let loud = heard.loudness();
                at.scale = rest.scale * (1.0 + vec3(0.13, 0.13, 0.07) * loud * loud.sqrt());
                at.rotation = Quat::from_rotation_z(0.03 * (t * 1.1).sin()) * rest.rotation;
            }
        }
    }
}

fn play_along(time: Res<Time>, desk: Res<Desk>, heard: Res<Heard>, mut stems: Query<(&Stem, &mut UiTransform)>) {
    let t = time.elapsed_secs();
    let up = ((desk.age - 0.2) / 0.8).clamp(0.0, 1.0);
    for (Stem(i), mut u) in &mut stems {
        let out = (*i as f32 + 0.5 - BANDS as f32).abs() as usize;
        let tall = up * (52.0 + 14.0 * (*i as f32 * 1.9).sin() + 7.0 * (t * 1.3 + *i as f32 * 0.55).sin() + 190.0 * heard.bands[out.min(BANDS - 1)]);
        u.translation = Val2::px(4.0 * (t * 0.9 + *i as f32 * 0.4).sin(), 330.0 - tall);
    }
}

// --- the pages ------------------------------------------------------------------

/// Where every key lies, in units of one key: left, top, width and height. The last ones can never be assigned.
fn keyboard() -> (Vec<(KeyCode, Rect)>, Vec<Rect>) {
    use KeyCode::*;
    /// Not to be assigned.
    const NO: KeyCode = Unidentified;
    #[allow(non_upper_case_globals)]
    const Unidentified: KeyCode = KeyCode::Escape;
    let rows: [&[(KeyCode, f32)]; 5] = [
        &[(Backquote, 1.0), (Digit1, 1.0), (Digit2, 1.0), (Digit3, 1.0), (Digit4, 1.0), (Digit5, 1.0), (Digit6, 1.0), (Digit7, 1.0), (Digit8, 1.0), (Digit9, 1.0), (Digit0, 1.0), (Minus, 1.0), (Equal, 1.0), (NO, 2.0)],
        &[(NO, 1.5), (KeyQ, 1.0), (KeyW, 1.0), (KeyE, 1.0), (KeyR, 1.0), (KeyT, 1.0), (KeyY, 1.0), (KeyU, 1.0), (KeyI, 1.0), (KeyO, 1.0), (KeyP, 1.0), (BracketLeft, 1.0), (BracketRight, 1.0), (Backslash, 1.5)],
        &[(NO, 1.75), (KeyA, 1.0), (KeyS, 1.0), (KeyD, 1.0), (KeyF, 1.0), (KeyG, 1.0), (KeyH, 1.0), (KeyJ, 1.0), (KeyK, 1.0), (KeyL, 1.0), (Semicolon, 1.0), (Quote, 1.0), (NO, 2.25)],
        &[(ShiftLeft, 1.25), (IntlBackslash, 1.0), (KeyZ, 1.0), (KeyX, 1.0), (KeyC, 1.0), (KeyV, 1.0), (KeyB, 1.0), (KeyN, 1.0), (NO, 1.0), (Comma, 1.0), (Period, 1.0), (Slash, 1.0), (ShiftRight, 2.75)],
        &[(ControlLeft, 1.5), (AltLeft, 1.25), (NO, 1.5), (Space, 6.5), (NO, 1.5), (AltRight, 1.25), (ControlRight, 1.5)],
    ];
    let (mut keys, mut fixed) = (vec![], vec![]);
    for (y, row) in rows.into_iter().enumerate() {
        let mut x = 0.0;
        for (code, w) in row {
            let r = Rect::new(x, y as f32, x + w, y as f32 + 1.0);
            if *code == NO { fixed.push(r) } else { keys.push((*code, r)) }
            x += w;
        }
    }
    let one = |x: f32, y: f32| Rect::new(x, y, x + 1.0, y + 1.0);
    let block = 19.0;
    for (i, code) in [Numpad7, Numpad8, Numpad9, Numpad4, Numpad5, Numpad6, Numpad1, Numpad2, Numpad3].into_iter().enumerate() {
        keys.push((code, one(block + (i % 3) as f32, 1.0 + (i / 3) as f32)));
    }
    keys.push((Numpad0, Rect::new(block, 4.0, block + 2.0, 5.0)));
    keys.push((NumpadAdd, Rect::new(block + 3.0, 1.0, block + 4.0, 3.0)));
    fixed.extend((0..4).map(|i| one(block + i as f32, 0.0)));
    fixed.extend([one(block + 2.0, 4.0), Rect::new(block + 3.0, 3.0, block + 4.0, 5.0)]);
    (keys, fixed)
}

/// The arrow keys lie between the letters and the numbers, and always fly.
const ARROWS: [(usize, f32, f32); 4] = [(UP, 16.5, 3.0), (LEFT, 15.5, 4.0), (DOWN, 16.5, 4.0), (RIGHT, 17.5, 4.0)];
const WIDE: f32 = 23.0;

fn shadow(size: f32) -> TextShadow {
    TextShadow { offset: Vec2::splat(size), color: Color::BLACK.with_alpha(0.8) }
}

fn round(radius: f32) -> BorderRadius {
    BorderRadius::all(px(radius))
}

fn column(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: px(gap), ..default() }
}

/// A drop of resin with a flat top, as large as its node.
fn resin(art: &Art, tint: Color) -> ImageNode {
    ImageNode { image: art.picture("cap"), color: tint, image_mode: NodeImageMode::Sliced(TextureSlicer { border: BorderRect::all(58.0), max_corner_scale: 1.0, ..default() }), ..default() }
}

/// Lit from inside: brighter than the colour that it has in the light.
fn glowing(hue: Color) -> Color {
    (LinearRgba::from(hue) * 2.2 + LinearRgba::gray(0.10)).with_alpha(1.0).into()
}

fn picture_of(action: usize) -> &'static str {
    match action {
        FIRE => "thorns",
        BOMB => "bomb",
        BREATH => "breath",
        SHIELD => "husk",
        _ => "way",
    }
}

/// The leaf points up, and is turned for the other ways.
fn turn_of(action: usize) -> UiTransform {
    UiTransform::from_rotation(Rot2::degrees(match action {
        RIGHT => 90.0,
        DOWN => 180.0,
        LEFT => -90.0,
        _ => 0.0,
    }))
}

fn image(art: &Art, picture: &str, size: f32, tint: Color) -> impl Bundle {
    (ImageNode::new(art.picture(picture)).with_color(tint), Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() })
}

fn show(mut commands: Commands, art: Res<Art>, settings: Res<Settings>, listening: Res<Listening>, pads: Query<&Gamepad>, window: Single<&Window, With<PrimaryWindow>>, scale: Res<UiScale>, mut desk: ResMut<Desk>, old: Query<Entity, With<Panel>>) {
    if !desk.dirty && !scale.is_changed() {
        return;
    }
    desk.dirty = false;
    old.iter().for_each(|e| commands.entity(e).despawn());
    let sony = bindings::sony(pads.iter());
    let wide = (window.width() / scale.0 * 0.94).min(WIDEST);
    // The interface stops shrinking at some point, and then the gaps have to.
    let tall = window.height() / scale.0;
    let tight = tall < TIGHT;
    let last = places(desk.page, &settings, desk.touch) - 1;
    let (head, word) = match desk.page {
        Page::All => ("SETTINGS", "Four chambers of one heart."),
        Page::Keys => ("KEYBOARD", "The bright keys are yours."),
        Page::Pad => ("CONTROLLER", if pads.is_empty() { "Connect one, and it moves with your hands." } else { "It moves with your hands." }),
        Page::Music => ("ALL THE MUSIC", "Every piece in the game."),
    };
    let lines = if desk.page == Page::All { lines(&settings, desk.touch) } else { vec![] };
    let hint = if desk.waiting {
        match desk.page {
            Page::Keys => "Press the new key, or ESC to leave it.".into(),
            _ if pads.is_empty() => "Connect a controller and press the new button, or ESC to leave it.".into(),
            _ => "Press the new button, or OPTIONS to leave it.".into(),
        }
    } else {
        match desk.page {
            _ if desk.at == last => String::new(),
            Page::All => lines[desk.at].hint.clone(),
            Page::Keys if desk.at == ACTIONS.len() => "W A S D, space, B, left shift and E.".into(),
            Page::Keys => "Choose it to press another key. The arrow keys always fly as well.".into(),
            Page::Pad if desk.at == 0 => settings.layout().1.into(),
            Page::Pad => "Choose it to press another button. Both sticks and the D-pad fly.".into(),
            Page::Music if settings.music == 0 => "The music is turned down to 0. Turn it up one page back.".into(),
            Page::Music if listening.0 == Some(audio::pieces()[desk.at].2) => "Choose it again to stop.".into(),
            Page::Music => "Choose a piece to hear it.".into(),
        }
    };

    commands
        .spawn((
            Panel,
            Node { position_type: PositionType::Absolute, width: percent(100), height: percent(100), align_items: AlignItems::Center, padding: UiRect::vertical(px(if tight { 10 } else { 30 })), ..column(0.0) },
            // Darker at the edges, so that what lies there stays readable.
            BackgroundGradient::from(RadialGradient::new(UiPosition::CENTER, RadialGradientShape::FarthestCorner, vec![ColorStop::percent(Color::BLACK.with_alpha(0.0), 0.0), ColorStop::percent(Color::BLACK.with_alpha(0.12), 45.0), ColorStop::percent(Color::BLACK.with_alpha(0.55), 100.0)])),
        ))
        .with_children(|root| {
            root.spawn((Grow(0, vec2(0.0, -160.0)), Node { align_items: AlignItems::Center, ..column(3.0) })).with_children(|h| {
                h.spawn((text(head, 50.0, IVORY, 13.0), shadow(3.0)));
                h.spawn((text(word, 15.0, HONEY, 0.0), shadow(1.0)));
            });
            root.spawn(Node { width: px(wide), flex_grow: 1.0, min_height: px(0), ..column(0.0) }).with_children(|body| match desk.page {
                Page::All => chambers(body, &art, &desk, &lines, tall),
                Page::Keys => pebbles(body, &art, &desk, &settings, wide),
                Page::Pad => handful(body, &art, &desk, &settings, sony),
                Page::Music => records(body, &art, &desk, listening.0, wide, tall),
            });
            // In words, only for what is under the cursor. The room for it stays, so that nothing jumps.
            root.spawn(Node { height: px(46), margin: UiRect::vertical(px(if tight { 5 } else { 14 })), ..default() }).with_children(|w| {
                if !hint.is_empty() {
                    w.spawn((Node { align_items: AlignItems::Center, padding: UiRect::axes(px(26), px(0)), border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(GLASS.with_alpha(0.86)), BorderColor::all(if desk.waiting { TEAL } else { LINE.with_alpha(0.22) })))
                        .with_children(|p| {
                            p.spawn((text(hint, 17.0, if desk.waiting { TEAL } else { IVORY }, 0.0), shadow(1.0)));
                        });
                }
            });
            root.spawn(Node { column_gap: px(18), ..default() }).with_children(|foot| {
                if desk.page == Page::Keys {
                    foot.spawn(way_out(ACTIONS.len(), "THE USUAL KEYS", desk.at == ACTIONS.len()));
                }
                foot.spawn(way_out(last, "DONE", desk.at == last));
            });
        });
}

fn way_out(at: usize, label: &str, on: bool) -> impl Bundle {
    (
        Row(at),
        Node { padding: UiRect::axes(px(34), px(11)), border: UiRect::all(px(if on { 2 } else { 1 })), border_radius: BorderRadius::MAX, ..default() },
        BackgroundColor(if on { Color::srgba(0.10, 0.42, 0.36, 0.95) } else { GLASS.with_alpha(0.86) }),
        BorderColor::all(if on { TEAL } else { LINE }),
        BoxShadow::new(TEAL.with_alpha(if on { 0.45 } else { 0.0 }), px(0), px(0), px(0), px(22)),
        children![text(label, 16.0, if on { IVORY } else { DIM }, 5.0)],
    )
}

/// Shaped like a leaf: two corners are round and two are not.
fn leaf(mirrored: bool) -> BorderRadius {
    if mirrored { BorderRadius::new(px(14), px(40), px(14), px(40)) } else { BorderRadius::new(px(40), px(14), px(40), px(14)) }
}

/// The first page: a leaf for each group of settings, two on each side of the heart.
fn chambers(body: &mut ChildSpawnerCommands, art: &Art, desk: &Desk, lines: &[Line], tall: f32) {
    let here = lines.get(desk.at).map(group_of);
    // Seven of them stand on the longer side, and everything else on the page needs 365.
    let high = ((tall - 365.0) / 7.0).clamp(38.0, 56.0);
    body.spawn(Node { width: percent(100), justify_content: JustifyContent::SpaceBetween, margin: UiRect::top(px(if tall < TIGHT { 14 } else { 62 })), ..default() }).with_children(|sides| {
        for side in 0..2 {
            sides.spawn(Node { width: percent(32), min_width: px(CARD), ..column(24.0) }).with_children(|pile| {
                for (g, (name, hue)) in GROUPS.into_iter().enumerate().skip(side * 2).take(2) {
                    let on = here == Some(g);
                    pile.spawn((
                        Grow(1 + g % 2, vec2(if side == 0 { -900.0 } else { 900.0 }, 0.0)),
                        Node { padding: UiRect::new(px(14), px(14), px(15), px(13)), border: UiRect::all(px(if on { 2 } else { 1 })), border_radius: leaf(side == 1), ..column(2.0) },
                        // Hides the end of the vessel, so that it seems to lead into the leaf.
                        BackgroundColor(GLASS.with_alpha(0.95)),
                        // Lit from where the heart is.
                        BackgroundGradient::from(RadialGradient::new(if side == 0 { UiPosition::RIGHT } else { UiPosition::LEFT }, RadialGradientShape::FarthestSide, vec![ColorStop::percent(hue.with_alpha(if on { 0.30 } else { 0.10 }), 0.0), ColorStop::percent(hue.with_alpha(0.0), 100.0)])),
                        BorderColor::all(hue.with_alpha(if on { 0.85 } else { 0.28 })),
                        BoxShadow::new(if on { hue.with_alpha(0.32) } else { Color::BLACK.with_alpha(0.4) }, px(0), px(0), px(0), px(if on { 30 } else { 12 })),
                    ))
                    .with_children(|c| {
                        c.spawn((text(name, 14.0, hue, 6.0), shadow(1.0), Node { margin: UiRect::new(px(20), px(0), px(0), px(5)), ..default() }));
                        for (i, line) in lines.iter().enumerate().filter(|(_, l)| l.section == name) {
                            setting(c, art, line, i, i == desk.at, hue, high);
                        }
                    });
                }
            });
        }
    });
}

fn setting(c: &mut ChildSpawnerCommands, art: &Art, line: &Line, at: usize, on: bool, hue: Color, high: f32) {
    let ink = if on { IVORY } else { IVORY.with_alpha(0.72) };
    c.spawn((
        Row(at),
        Node { height: px(high), padding: UiRect::horizontal(px(18)), align_items: AlignItems::Center, column_gap: px(14), border_radius: BorderRadius::MAX, ..default() },
        BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(hue.with_alpha(if on { 0.30 } else { 0.0 }), 0.0), ColorStop::percent(hue.with_alpha(0.0), 100.0)])),
    ))
    .with_children(|r| {
        let mut sign = r.spawn(image(art, line.sign, 31.0, if on { hue } else { hue.with_alpha(0.62) }));
        if on {
            sign.insert(Chosen);
        }
        // What would be too long for the line goes under its first word.
        let (name, rest) = line.label.split_once(' ').filter(|_| line.label.len() > 13).unwrap_or((line.label, ""));
        r.spawn(Node { flex_grow: 1.0, ..column(0.0) }).with_children(|l| {
            l.spawn((text(name, 16.0, ink, 1.5), TextLayout::no_wrap()));
            if !rest.is_empty() {
                l.spawn((text(rest, 11.0, ink, 0.0), TextLayout::no_wrap()));
            }
        });
        match &line.does {
            Does::Set(_, Dial::Scale { steps, none }, lit) => scale(r, art, at, *steps, *none, *lit, &line.value, on, hue),
            Does::Set(_, Dial::Names(names), is) => choice(r, at, names, *is, hue, 0.3),
            Does::Set(_, Dial::Switch, is) => {
                let on = *is == 1;
                r.spawn(text(line.value.clone(), 14.0, if on { hue } else { DIM }, 2.0));
                // A pod with a seed in it, which rolls to the other end.
                r.spawn((
                    Spot(at, 1 - *is),
                    Node { width: px(72), height: px(34), padding: UiRect::all(px(3)), border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, justify_content: if on { JustifyContent::FlexEnd } else { JustifyContent::FlexStart }, ..default() },
                    BackgroundColor(if on { hue.with_alpha(0.38) } else { Color::BLACK.with_alpha(0.5) }),
                    BorderColor::all(hue.with_alpha(if on { 0.9 } else { 0.35 })),
                    BoxShadow::new(hue.with_alpha(if on { 0.5 } else { 0.0 }), px(0), px(0), px(0), px(14)),
                    children![(Drop(at, 0), image(art, "bead", 26.0, if on { glowing(hue) } else { Color::srgb(0.46, 0.42, 0.36) }))],
                ));
            }
            Does::Open(_) => {
                r.spawn((
                    Node { height: px(36), align_items: AlignItems::Center, column_gap: px(10), padding: UiRect::new(px(18), px(12), px(0), px(0)), border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, ..default() },
                    BackgroundColor(hue.with_alpha(if on { 0.30 } else { 0.08 })),
                    BorderColor::all(hue.with_alpha(if on { 0.9 } else { 0.35 })),
                    children![text(line.value.clone(), 14.0, if on { IVORY } else { hue }, 2.0), image(art, "sign_go", 17.0, if on { IVORY } else { hue })],
                ));
            }
        }
    });
}

/// Drops of resin on a string. They grow along it, and as many shine as the setting is high.
fn scale(r: &mut ChildSpawnerCommands, art: &Art, at: usize, steps: usize, none: bool, lit: usize, value: &str, on: bool, hue: Color) {
    r.spawn(Node { align_items: AlignItems::Center, height: percent(100), ..default() }).with_children(|s| {
        s.spawn((Node { position_type: PositionType::Absolute, left: px(8), right: px(8), top: percent(50), margin: UiRect::top(px(-1)), height: px(2), ..default() }, BackgroundGradient::from(LinearGradient::to_right(vec![ColorStop::percent(hue.with_alpha(0.15), 0.0), ColorStop::percent(hue.with_alpha(0.55), 100.0)]))));
        if none {
            s.spawn((
                Spot(at, 0),
                Node { width: px(20), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
                children![(Node { width: px(9), height: px(9), border: UiRect::all(px(2)), border_radius: BorderRadius::MAX, ..default() }, BorderColor::all(hue.with_alpha(if lit == 0 { 1.0 } else { 0.4 })), BackgroundColor(GLASS))],
            ));
        }
        let least = if none { 12.0 } else { 16.0 };
        for n in 1..=steps {
            let size = least + 11.0 * n as f32 / steps as f32;
            let shines = n <= lit;
            s.spawn((Spot(at, n), Node { width: px(size + if none { 1.0 } else { 5.0 }), height: percent(100), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() })).with_child((
                Drop(at, n),
                ImageNode::new(art.picture("bead")).with_color(if shines { glowing(hue) } else { Color::srgb(0.27, 0.25, 0.22) }),
                Node { width: px(size), height: px(size), border_radius: BorderRadius::MAX, ..default() },
                BoxShadow::new(hue.with_alpha(if shines { 0.55 } else { 0.0 }), px(0), px(0), px(0), px(9)),
            ));
        }
    });
    r.spawn(Node { width: px(if none { 30 } else { 48 }), justify_content: JustifyContent::FlexEnd, ..default() }).with_child(text(value, 16.0, if on { IVORY } else { hue }, 0.0));
}

/// A few names side by side, and the one that counts is lit.
fn choice(r: &mut ChildSpawnerCommands, at: usize, names: &[&str], is: usize, hue: Color, edge: f32) {
    r.spawn((Node { height: px(38), padding: UiRect::all(px(3)), column_gap: px(3), border: UiRect::all(px(1)), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(Color::BLACK.with_alpha(0.45)), BorderColor::all(hue.with_alpha(edge)))).with_children(|row| {
        for (i, name) in names.iter().enumerate() {
            let on = i == is;
            row.spawn((
                Spot(at, i),
                Node { align_items: AlignItems::Center, padding: UiRect::horizontal(px(15)), border_radius: BorderRadius::MAX, ..default() },
                BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(hue.with_alpha(if on { 0.62 } else { 0.0 }), 0.0), ColorStop::percent(hue.with_alpha(if on { 1.0 } else { 0.0 }), 100.0)])),
                BoxShadow::new(hue.with_alpha(if on { 0.45 } else { 0.0 }), px(0), px(0), px(0), px(12)),
                children![text(name.to_uppercase(), 13.0, if on { INK } else { DIM }, 1.0)],
            ));
        }
    });
}

/// A card for an action: its picture, its name, and what sets it off.
fn action(row: &mut ChildSpawnerCommands, art: &Art, desk: &Desk, at: usize, action: usize, key: String, delay: usize) {
    let (on, hue) = (at == desk.at, hue_of(action));
    row.spawn((
        Row(at),
        Grow(delay, vec2(0.0, 620.0)),
        Node { flex_grow: 1.0, flex_basis: px(0), min_width: px(0), height: px(92), padding: UiRect::new(px(14), px(14), px(0), px(0)), column_gap: px(10), align_items: AlignItems::Center, border: UiRect::all(px(if on { 2 } else { 1 })), border_radius: leaf(at.is_multiple_of(2)), ..default() },
        BackgroundColor(GLASS.with_alpha(0.94)),
        BackgroundGradient::from(RadialGradient::new(UiPosition::LEFT, RadialGradientShape::FarthestSide, vec![ColorStop::percent(hue.with_alpha(if on { 0.38 } else { 0.12 }), 0.0), ColorStop::percent(hue.with_alpha(0.0), 90.0)])),
        BorderColor::all(hue.with_alpha(if on { 0.95 } else { 0.28 })),
        BoxShadow::new(if on { hue.with_alpha(0.40) } else { Color::BLACK.with_alpha(0.4) }, px(0), px(0), px(0), px(if on { 28 } else { 10 })),
    ))
    .with_children(|c| {
        c.spawn((turn_of(action), Node { width: px(64), height: px(64), flex_shrink: 0.0, ..default() })).with_children(|p| {
            let mut p = p.spawn(image(art, picture_of(action), 64.0, Color::WHITE));
            if on {
                p.insert(Chosen);
            }
        });
        c.spawn((text(ACTIONS[action], 16.0, if on { IVORY } else { IVORY.with_alpha(0.80) }, 1.5), Node { flex_grow: 1.0, flex_shrink: 1.0, ..default() }));
        let waits = on && desk.waiting;
        let long = key.chars().count() > 6;
        // The drop lies behind the name, because a picture does not grow with what it holds.
        c.spawn((
            Node { min_width: px(54), max_width: px(96), height: px(54), padding: UiRect::horizontal(px(if long { 11 } else { 17 })), align_items: AlignItems::Center, justify_content: JustifyContent::Center, flex_shrink: 0.0, ..default() },
            children![
                (resin(art, if waits { TEAL } else { hue }), Node { position_type: PositionType::Absolute, left: px(0), top: px(0), width: percent(100), height: percent(100), ..default() }),
                (text(if waits { "?".into() } else { key }, if long { 13.0 } else { 16.0 }, INK, 0.0), TextLayout::justify(Justify::Center)),
            ],
        ));
    });
}

/// The keyboard page: all the keys, and under them what they do.
fn pebbles(body: &mut ChildSpawnerCommands, art: &Art, desk: &Desk, settings: &Settings, wide: f32) {
    let unit = (wide / WIDE).min(61.0);
    let lie = |r: Rect| Node { position_type: PositionType::Absolute, left: px(r.min.x * unit + 2.0), top: px(r.min.y * unit + 2.0), width: px(r.width() * unit - 4.0), height: px(r.height() * unit - 4.0), align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() };
    let (keys, fixed) = keyboard();
    let small = unit * 0.60;
    let gap = || Node { flex_grow: 1.0, ..default() };
    body.spawn(gap());
    body.spawn((Grow(1, vec2(0.0, -700.0)), Node { width: px(WIDE * unit), height: px(5.0 * unit), margin: UiRect::horizontal(auto()), ..default() })).with_children(|board| {
        for r in fixed {
            board.spawn((resin(art, Color::srgb(0.15, 0.13, 0.11)), lie(r)));
        }
        // Those in use come last, so that their light falls on all the others.
        let (used, free): (Vec<_>, Vec<_>) = keys.into_iter().partition(|(code, _)| settings.keys.iter().any(|k| k.code == *code));
        for (code, r) in free.into_iter().chain(used) {
            let Some(does) = settings.keys.iter().position(|k| k.code == code) else {
                let tint = Color::srgb(0.37, 0.31, 0.25);
                let mut key = board.spawn((resin(art, tint), lie(r)));
                if desk.waiting {
                    key.insert(Free(tint));
                }
                continue;
            };
            let (on, hue) = (does == desk.at, hue_of(does));
            board.spawn((resin(art, hue), BoxShadow::new(hue.with_alpha(if on { 0.95 } else { 0.35 }), px(0), px(0), px(if on { 2 } else { 0 }), px(if on { 26 } else { 12 })), Node { border_radius: round(unit * 0.3), column_gap: px(8), ..lie(r) })).with_children(|k| {
                if on && desk.waiting {
                    return;
                }
                // A letter has room beside the picture, a longer name stands only on the card.
                let name = settings.keys[does].name();
                let letter = name.chars().count() == 1;
                k.spawn((image(art, picture_of(does), if letter { unit * 0.52 } else { small }, Color::WHITE), UiTransform { translation: if letter { Val2::px(unit * 0.12, unit * 0.10) } else { Val2::ZERO }, ..turn_of(does) }));
                if letter {
                    k.spawn((text(name, 15.0, INK, 0.0), Node { position_type: PositionType::Absolute, left: px(unit * 0.15), top: px(unit * 0.07), ..default() }));
                }
            });
        }
        for (does, x, y) in ARROWS {
            board.spawn((resin(art, Color::srgb(0.25, 0.33, 0.17)), lie(Rect::new(x, y, x + 1.0, y + 1.0)))).with_child((turn_of(does), image(art, "way", small, Color::WHITE.with_alpha(0.55))));
        }
    });
    body.spawn(gap());
    for (row, keys) in settings.keys.chunks(COLUMNS).enumerate() {
        body.spawn(Node { width: percent(100), column_gap: px(14), margin: UiRect::bottom(px(12)), ..default() }).with_children(|r| {
            for (i, key) in keys.iter().enumerate() {
                let i = row * COLUMNS + i;
                action(r, art, desk, i, i, key.name(), 2 + row);
            }
        });
    }
}

/// The controller page: the layouts above it and the four actions below.
fn handful(body: &mut ChildSpawnerCommands, art: &Art, desk: &Desk, settings: &Settings, sony: bool) {
    let on = desk.at == 0;
    body.spawn((Row(0), Grow(1, vec2(0.0, -400.0)), Node { margin: UiRect::new(auto(), auto(), px(20), px(0)), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(GLASS.with_alpha(0.80)), BoxShadow::new(HONEY.with_alpha(if on { 0.35 } else { 0.0 }), px(0), px(0), px(0), px(24)))).with_children(|r| {
        let (names, is) = settings.layouts();
        choice(r, 0, &names, is, HONEY, if on { 1.0 } else { 0.3 });
    });
    body.spawn(Node { flex_grow: 1.0, ..default() });
    body.spawn(Node { width: percent(100), column_gap: px(14), ..default() }).with_children(|r| {
        for (i, button) in settings.pad.into_iter().enumerate() {
            action(r, art, desk, 1 + i, FIRE + i, bindings::button_name(button, sony).into(), 2);
        }
    });
}

/// The picture of a piece, whether it is a round one that fills its frame, and the part of it that shows.
fn cover(name: &str) -> (String, bool, Option<Rect>) {
    match name {
        "music_title" => ("life".into(), false, None),
        // The middle of its card on the title screen.
        "music_title_bionic" => ("world_bionic".into(), true, Some(Rect::new(240.0, 0.0, 720.0, 480.0))),
        "music_shop" => ("hollow_grafter".into(), true, Some(Rect::new(225.0, 90.0, 625.0, 490.0))),
        "jingle_win" => ("nectar".into(), false, None),
        "jingle_over" => ("repair".into(), false, None),
        _ => (name.replacen("music", "tune", 1), true, None),
    }
}

/// How many lines a name takes where so many letters stand side by side.
fn folds(name: &str, letters: usize) -> usize {
    let (mut lines, mut used) = (1, 0);
    for word in name.split(' ').map(|w| w.chars().count()) {
        let whole = if used > 0 { used + 1 + word } else { word };
        (lines, used) = if used > 0 && whole > letters { (lines + 1, word) } else { (lines, whole) };
    }
    lines
}

/// How large the pictures on the music page can be. They share what the names leave, whose number of lines depends on the window.
fn medal(wide: f32, tall: f32) -> f32 {
    let (all, rows, room) = (audio::pieces(), audio::rows(), wide * SHELF / TUNES as f32);
    let letters = ((room - 4.0) / LETTER) as usize;
    let mut left = all.iter().map(|p| folds(&p.1, letters));
    let names: usize = rows.iter().map(|n| left.by_ref().take(*n).max().unwrap_or(1)).sum();
    // Title, hint, way out, headings and all the gaps in `show` and `records`, with some air where there is room for it.
    // Small windows need 24 of it, because every height is rounded up to whole pixels there.
    let rest = if tall < TIGHT { 325.0 } else { 465.0 };
    (room - 10.0).min((tall - rest - names as f32 * PRINT * 1.2) / rows.len() as f32).min(116.0)
}

/// The music page: the flower stands at the left, and beside it lie the pieces as round pictures.
fn records(body: &mut ChildSpawnerCommands, art: &Art, desk: &Desk, playing: Option<&str>, wide: f32, tall: f32) {
    let all = audio::pieces();
    let tight = tall < TIGHT;
    let across = medal(wide, tall).max(SMALLEST);
    let (above_it, below_it, between, under) = if tight { (3, 0, 4.0, 1.0) } else { (7, 2, 7.0, 4.0) };
    let (mut above, mut first) = ("", 0);
    body.spawn(Node { width: percent(SHELF * 100.0), margin: UiRect::new(auto(), px(0), px(if tight { 2 } else { 8 }), px(0)), ..column(if tight { 2.0 } else { 5.0 }) }).with_children(|shelf| {
        for (r, count) in audio::rows().into_iter().enumerate() {
            let (row, start) = (&all[first..first + count], first);
            first += count;
            let hue = SHELVES[r.min(SHELVES.len() - 1)];
            shelf.spawn((Grow(1 + r, vec2(1200.0, 0.0)), column(under))).with_children(|s| {
                // In front of the light of what is chosen below it.
                if row[0].0 != above {
                    above = row[0].0;
                    s.spawn((text(above, 14.0, hue, 5.0), shadow(1.0), ZIndex(1), Node { margin: UiRect::left(px(18)), ..default() }));
                }
                s.spawn(Node { width: percent(100), ..default() }).with_children(|line| {
                    for (c, (_, label, name)) in row.iter().enumerate() {
                        let at = start + c;
                        let (on, plays) = (at == desk.at, playing == Some(name));
                        line.spawn((Row(at), Node { width: percent(100.0 / TUNES as f32), align_items: AlignItems::Center, padding: UiRect::new(px(2), px(2), px(above_it), px(below_it)), ..column(between) })).with_children(|p| {
                            let edge = if plays { TEAL } else if on { HONEY } else { hue.with_alpha(0.35) };
                            let mut frame = p.spawn((
                                Node { width: px(across), height: px(across), border: UiRect::all(px(if on || plays { 3 } else { 2 })), border_radius: BorderRadius::MAX, align_items: AlignItems::Center, justify_content: JustifyContent::Center, ..default() },
                                BackgroundColor(GLASS),
                                BackgroundGradient::from(RadialGradient::new(UiPosition::CENTER, RadialGradientShape::ClosestSide, vec![ColorStop::percent(hue.with_alpha(0.35), 0.0), ColorStop::percent(hue.with_alpha(0.03), 100.0)])),
                                BorderColor::all(edge),
                                BoxShadow::new(if plays || on { edge.with_alpha(0.60) } else { Color::BLACK.with_alpha(0.5) }, px(0), px(0), px(0), px(if plays { 34 } else if on { 24 } else { 10 })),
                            ));
                            if on {
                                frame.insert(Chosen);
                            }
                            frame.with_children(|frame| {
                                let (picture, fills, rect) = cover(name);
                                let size = across * if fills { 0.90 } else { 0.78 };
                                let mut i = frame.spawn((
                                    ImageNode { image: art.picture(&picture), color: if on || plays { Color::WHITE } else { Color::srgb(0.80, 0.80, 0.80) }, rect, image_mode: NodeImageMode::Stretch, ..default() },
                                    Node { width: px(size), height: px(size), border_radius: if fills { BorderRadius::MAX } else { default() }, ..default() },
                                ));
                                if plays {
                                    i.insert(Turning);
                                }
                            });
                            p.spawn((text(label.clone(), PRINT, if plays { TEAL } else if on { IVORY } else { IVORY.with_alpha(0.80) }, 0.2), TextLayout::justify(Justify::Center), shadow(1.0)));
                        });
                    }
                });
            });
        }
    });
}

/// Cards grow in, what is chosen sways, and a wave runs along the scale that was just set.
fn liven(
    time: Res<Time>,
    desk: Res<Desk>,
    mut cards: Query<(&Grow, &mut UiTransform), (Without<Chosen>, Without<Turning>, Without<Drop>)>,
    mut chosen: Query<&mut UiTransform, (With<Chosen>, Without<Turning>, Without<Drop>)>,
    mut turning: Query<&mut UiTransform, (With<Turning>, Without<Drop>)>,
    mut drops: Query<(&Drop, &mut UiTransform)>,
    mut free: Query<(&Free, &mut ImageNode)>,
) {
    let t = time.elapsed_secs();
    for (Grow(n, from), mut u) in &mut cards {
        let k = ((desk.age - 0.07 * *n as f32) / 0.5).clamp(0.0, 1.0);
        let way = *from * (1.0 - k).powi(3);
        u.translation = Val2::px(way.x, way.y);
    }
    for mut u in &mut chosen {
        let turn = if desk.page == Page::Keys { 0.0 } else { 0.06 * (t * 1.9).sin() };
        u.scale = Vec2::splat(1.10 + 0.04 * (t * 3.0).sin());
        u.rotation = Rot2::radians(turn);
    }
    for mut u in &mut turning {
        u.rotation = Rot2::radians((t * 0.9) % TAU);
    }
    for (Drop(at, n), mut u) in &mut drops {
        let wave = desk.stir - 0.022 * *n as f32;
        let hop = if *at == desk.at && wave > 0.0 { 0.42 * (-wave * 9.0).exp() * (wave * 26.0).cos() } else { 0.0 };
        u.scale = Vec2::splat(1.0 + hop);
    }
    for (Free(tint), mut i) in &mut free {
        i.color = tint.mix(&TEAL, 0.24 + 0.20 * (t * 4.2).sin());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first page mixes settings with lines that open another page. Each setting has to stay with its own line.
    #[test]
    fn every_setting_and_every_page_has_a_line() {
        let s = Settings::default();
        let lines = lines(&s, false);
        let settings: Vec<_> = lines.iter().filter(|l| matches!(l.does, Does::Set(..))).map(|l| l.label).collect();
        assert_eq!(settings, s.rows().each_ref().map(|r| r.1));
        assert!(lines.iter().filter_map(|l| if let Does::Set(i, ..) = l.does { Some((i, l.label)) } else { None }).all(|(i, label)| s.rows()[i].1 == label));
        for page in [Page::Keys, Page::Pad, Page::Music] {
            assert_eq!(lines.iter().filter(|l| matches!(l.does, Does::Open(p) if p == page)).count(), 1);
        }
        let mut headings: Vec<_> = lines.iter().map(|l| l.section).collect();
        headings.dedup();
        assert_eq!(headings, GROUPS.map(|g| g.0), "no heading comes twice, and each has its chamber");
    }

    #[test]
    fn a_phone_is_offered_only_what_it_has() {
        let mut s = Settings::default();
        s.mouse = 0;
        let lines = lines(&s, true);
        for l in &lines {
            for word in ["WINDOW", "MOUSE", "KEY", "CONTROLLER", "ESC", "M SILENCES"] {
                assert!(!l.label.contains(word) && !l.hint.to_uppercase().contains(word), "{} says {word}", l.label);
            }
        }
        // Each line still changes its own setting, though the first one is gone.
        for (line, row) in [("GRAPHICS", 1), ("MUSIC", 3), ("GOD MODE", 7), ("TOUCH SENSITIVITY", 8)] {
            assert!(lines.iter().any(|l| l.label == line && matches!(l.does, Does::Set(r, ..) if r == row)), "{line}");
        }
        assert!(matches!(lines.last().unwrap().does, Does::Set(8, Dial::Scale { none: false, .. }, 1)), "a finger always flies");
        let mut headings: Vec<_> = lines.iter().map(|l| l.section).collect();
        headings.dedup();
        assert_eq!(headings, GROUPS.map(|g| g.0), "each chamber keeps something");
        assert_eq!(places(Page::All, &s, true), lines.len() + 1);
    }

    #[test]
    fn every_place_can_be_reached_and_left() {
        let s = Settings::default();
        let go = |up, down, left, right| Controls { up, down, left, right, ..default() };
        let ways = [go(true, false, false, false), go(false, true, false, false), go(false, false, true, false), go(false, false, false, true)];
        for page in [Page::All, Page::Keys, Page::Pad, Page::Music] {
            let n = places(page, &s, false);
            let mut seen = vec![0];
            let mut i = 0;
            while i < seen.len() {
                for w in &ways {
                    let to = walk(page, seen[i], n, w);
                    assert!(to < n, "{page:?}: {} leads to {to}", seen[i]);
                    if !seen.contains(&to) {
                        seen.push(to);
                    }
                }
                assert_eq!(walk(page, seen[i], n, &Controls::default()), seen[i]);
                i += 1;
            }
            assert_eq!(seen.len(), n, "{page:?}: only {seen:?}");
            // Down leads out from everywhere, without a detour.
            for from in 0..n {
                let steps = std::iter::successors(Some(from), |at| Some(walk(page, *at, n, &ways[1]))).take(n + 1).position(|at| at == n - 1 || page == Page::Keys && at == n - 2);
                assert!(steps.is_some_and(|k| page == Page::All || k <= SHELVES.len()), "{page:?}: {from} takes {steps:?} steps");
            }
        }
    }

    #[test]
    fn the_mouse_points_at_a_step_and_pulls_it_along() {
        let mut world = World::new();
        world.init_resource::<Time>();
        world.init_resource::<Controls>();
        world.init_resource::<Settings>();
        world.init_resource::<Listening>();
        world.init_resource::<Desk>();
        world.init_resource::<Fingers>();
        world.init_resource::<ButtonInput<MouseButton>>();
        world.init_resource::<NextState<Screen>>();
        world.init_resource::<Messages<KeyboardInput>>();
        world.init_resource::<Messages<bevy::window::CursorMoved>>();
        world.init_resource::<Messages<Sfx>>();
        let window = world.spawn((Window::default(), PrimaryWindow)).id();
        let place = |x: f32, y: f32, w: f32| (ComputedNode { size: vec2(w, 40.0), ..default() }, UiGlobalTransform::from_translation(vec2(x, y)));
        // The volume of the music is the fourth line, and each of its steps is 20 wide. Above it, the two displays.
        let music = lines(&Settings::default(), false).iter().position(|l| l.label == "MUSIC").unwrap();
        world.spawn((Row(music), place(300.0, 100.0, 600.0)));
        (0..=10).for_each(|n| {
            world.spawn((Spot(music, n), place(110.0 + 20.0 * n as f32, 100.0, 20.0)));
        });
        world.spawn((Row(0), place(300.0, 200.0, 600.0)));
        world.spawn((Spot(0, 0), place(150.0, 200.0, 100.0)));
        world.spawn((Spot(0, 1), place(250.0, 200.0, 100.0)));
        let work = world.register_system(work);
        let at = |world: &mut World, x: f64, y: f64, down: bool| {
            world.get_mut::<Window>(window).unwrap().set_physical_cursor_position(Some(bevy::math::dvec2(x, y)));
            let mut buttons = world.resource_mut::<ButtonInput<MouseButton>>();
            buttons.clear();
            if down { buttons.press(MouseButton::Left) } else { buttons.release(MouseButton::Left) }
            world.run_system(work).unwrap();
            world.resource_mut::<Desk>().dirty = false;
            *world.resource::<Settings>()
        };
        assert_eq!(at(&mut world, 175.0, 100.0, true).music, 3, "a click goes straight to the step");
        assert_eq!(world.resource::<Desk>().at, music);
        assert_eq!(at(&mut world, 295.0, 100.0, true).music, 9, "and holding on pulls it along");
        assert_eq!(at(&mut world, 105.0, 100.0, true).music, 0);
        let slipped = at(&mut world, 250.0, 200.0, true);
        assert_eq!((slipped.music, slipped.dial(0).1), (7, 0), "even off its line, and the other line stays as it is");
        assert_eq!(world.resource::<Desk>().at, music);
        assert_eq!(at(&mut world, 900.0, 300.0, true).music, 10);
        assert_eq!(at(&mut world, 1.0, 300.0, true).music, 0);
        assert_eq!(at(&mut world, 255.0, 100.0, false).music, 0, "until it is let go");
        assert_eq!(at(&mut world, 500.0, 100.0, true).music, 0, "a click beside the scale changes nothing");
        at(&mut world, 500.0, 100.0, false);
        let display = at(&mut world, 250.0, 200.0, true).dial(0).1;
        assert_eq!(display, 1, "a name is chosen where it stands");
        assert_eq!(at(&mut world, 150.0, 200.0, true).dial(0).1, 1, "and pulling does not choose another");
        assert_eq!(world.resource::<Desk>().at, 0);
        // The page has to be drawn again when a controller comes or goes.
        let draws = |world: &mut World| {
            world.resource_mut::<Desk>().dirty = false;
            world.run_system(work).unwrap();
            world.resource::<Desk>().dirty
        };
        world.get_mut::<Window>(window).unwrap().set_physical_cursor_position(None);
        world.resource_mut::<ButtonInput<MouseButton>>().reset_all();
        draws(&mut world);
        assert!(!draws(&mut world));
        let pad = world.spawn(Gamepad::default()).id();
        assert!(draws(&mut world), "plugged in");
        assert!(!draws(&mut world), "and only once");
        world.despawn(pad);
        assert!(draws(&mut world), "pulled out");
        assert!(!draws(&mut world));
    }

    #[test]
    fn every_key_has_its_place_on_the_keyboard() {
        let (keys, fixed) = keyboard();
        for code in bindings::KEYS {
            assert_eq!(keys.iter().filter(|k| k.0 == code).count(), 1, "{code:?}");
        }
        assert_eq!(keys.len(), bindings::KEYS.len());
        let all: Vec<_> = keys.iter().map(|k| k.1).chain(fixed).chain(ARROWS.map(|(_, x, y)| Rect::new(x, y, x + 1.0, y + 1.0))).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(a.min.x >= 0.0 && a.max.x <= WIDE && a.max.y <= 5.0, "{a:?}");
            assert!(all[..i].iter().all(|b| a.intersect(*b).is_empty()), "{a:?} lies on another key");
        }
    }

    #[test]
    fn every_button_has_a_berry() {
        for b in ["north", "south", "east", "west", "l1", "r1", "l2", "r2", "select", "l3_ring", "r3_ring"] {
            assert!(matches!(limb(&format!("key_{b}")), Some(Limb::Button(_))), "{b}");
        }
        assert_eq!(limb("key_l3"), Some(Limb::Stick(-1.0)));
        assert_eq!(limb("vein_2_11"), Some(Limb::Runner(2, 11)));
        assert_eq!(limb("body"), None);
        assert_eq!(limb("pulse_1.2_heart"), None);
    }

    #[test]
    fn the_names_of_the_music_leave_room_for_the_hint() {
        assert_eq!([20, 17, 12, 9].map(|n| folds("THE GRAFTER'S HOLLOW", n)), [1, 2, 3, 3]);
        // Windows of 600x338, 640x360, 1024x768, 16:9 and wider ones, in points of the interface.
        for (w, h) in [(1200.0, 676.0), (1280.0, 720.0), (1200.0, 900.0), (1600.0, 900.0), (2100.0, 900.0)] {
            let across = medal((w * 0.94f32).min(WIDEST), h);
            assert!(across >= SMALLEST, "{w}x{h}: only {across} are left for a picture");
        }
    }

    #[test]
    fn every_piece_has_a_cover() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/pictures");
        for (_, label, name) in audio::pieces() {
            assert!(dir.join(format!("{}.png", cover(name).0)).exists(), "{label} has no picture. A region gets its two from LANDS in tools/make_pictures.py.");
        }
        let (all, rows) = (audio::pieces(), audio::rows());
        assert!(rows.len() == SHELVES.len() && rows.iter().all(|n| (1..=TUNES).contains(n)) && rows.iter().sum::<usize>() == all.len(), "{rows:?}");
        for r in 0..rows.len() {
            let row = &all[rows[..r].iter().sum()..rows[..=r].iter().sum()];
            assert!(row.iter().all(|p| p.0 == row[0].0), "line {r} has pieces of two headings");
        }
    }
}
