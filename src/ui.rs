//! HUD, title, menus, settings, About and end screens, and the pieces every screen is made of.

use bevy::{
    clipboard::Clipboard,
    ecs::system::SystemParam,
    input::keyboard::{Key, KeyboardInput},
    prelude::*,
    render::renderer::RenderAdapterInfo,
    text::LetterSpacing,
    ui::UiGlobalTransform,
    window::CursorMoved,
};

use crate::{
    Clock, Options, Screen, about,
    art::Art,
    audio::{self, Listening, Sfx},
    bindings::{self, ACTIONS, BOMB, BREATH, Bind, FIRE, SHIELD},
    boss::{Boss, Piece},
    controls::Controls,
    design::*,
    fx::Toast,
    gift,
    nerve::kick,
    play::{Enemy, HULL, LevelThing, Run},
    scores::{self, Scores},
    settings::Settings,
    voice::Say,
    world::World,
};

pub const IVORY: Color = Color::srgb(0.94, 0.90, 0.80);
pub const DIM: Color = Color::srgba(0.94, 0.90, 0.80, 0.55);
pub const HONEY: Color = Color::srgb(0.98, 0.74, 0.34);
pub const TEAL: Color = Color::srgb(0.30, 0.92, 0.80);
pub const RUBY: Color = Color::srgb(1.0, 0.30, 0.28);
pub const ORCHID: Color = Color::srgb(0.86, 0.50, 1.0);
pub const GLASS: Color = Color::srgba(0.025, 0.035, 0.03, 0.93);
pub const LINE: Color = Color::srgba(0.98, 0.74, 0.34, 0.35);

#[derive(Component)]
struct Hud;
#[derive(Component, Clone, Copy, PartialEq)]
enum Readout {
    Score,
    Nerve,
    Cash,
    Kit,
    Shield,
    BossName,
}
#[derive(Component, Clone, Copy, PartialEq)]
enum Gauge {
    /// How much heat the shield can still take.
    Shield,
    Hull,
    Breath,
    Boss,
    /// Where the boss gets furious.
    Mark,
}
#[derive(Component)]
struct BossPanel;
#[derive(Component)]
struct Callout(f32);
#[derive(Component)]
pub struct Panel;
#[derive(Component)]
pub struct Blink;
/// Shade over the land beside the play field.
#[derive(Component)]
struct Flank;
/// A line of a menu, by number.
#[derive(Component)]
pub struct Row(pub usize);

/// The menu on screen: where the cursor is and how many lines there are.
#[derive(Resource, Default)]
struct Menu {
    row: usize,
    rows: usize,
}

/// The mouse over the lines of a menu.
#[derive(SystemParam)]
pub struct Mouse<'w, 's> {
    window: Single<'w, 's, &'static Window>,
    rows: Query<'w, 's, (&'static Row, &'static ComputedNode, &'static UiGlobalTransform)>,
    buttons: Res<'w, ButtonInput<MouseButton>>,
    moved: MessageReader<'w, 's, CursorMoved>,
}

impl Mouse<'_, '_> {
    /// The line under the pointer, and whether it was just clicked. A mouse at rest
    /// says nothing, so it does not fight the keys.
    pub fn row(&mut self) -> Option<(usize, bool)> {
        let click = self.buttons.just_pressed(MouseButton::Left);
        if self.moved.read().count() == 0 && !click {
            return None;
        }
        let at = self.window.physical_cursor_position()?;
        self.rows.iter().find(|(_, n, t)| n.contains_point(**t, at)).map(|(r, ..)| (r.0, click))
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Menu>()
        .init_resource::<Pages>()
        .add_systems(Startup, loading_text)
        .add_systems(OnExit(Screen::Loading), clear::<Panel>)
        .add_systems(OnEnter(Screen::Title), (clear::<LevelThing>, clear::<Hud>, title).chain())
        .add_systems(OnExit(Screen::Title), clear::<Panel>)
        .add_systems(OnEnter(Screen::Playing), hud)
        // These fill the window with something of their own.
        .add_systems(OnEnter(Screen::Gift), clear::<Hud>)
        .add_systems(OnEnter(Screen::Shop), clear::<Hud>)
        .add_systems(OnEnter(Screen::Scores), clear::<Hud>)
        .add_systems(OnEnter(Screen::Paused), pause_panel)
        .add_systems(OnExit(Screen::Paused), clear::<Panel>)
        .add_systems(OnEnter(Screen::Settings), open_settings)
        .add_systems(OnExit(Screen::Settings), clear::<Panel>)
        .add_systems(OnEnter(Screen::About), about_panel)
        .add_systems(OnExit(Screen::About), clear::<Panel>)
        .add_systems(OnEnter(Screen::GameOver), ending)
        .add_systems(OnEnter(Screen::Victory), ending)
        .add_systems(OnExit(Screen::GameOver), clear::<Panel>)
        .add_systems(OnExit(Screen::Victory), clear::<Panel>)
        .add_systems(
            Update,
            (
                (choose_world, title_input).chain().run_if(in_state(Screen::Title)),
                ending_input.run_if(in_state(Screen::GameOver).or_else(in_state(Screen::Victory))),
                pause,
                settings_input.run_if(in_state(Screen::Settings)),
                about_input.run_if(in_state(Screen::About)),
                (menu_cursor, flanks, title_help, pause_when_away),
                (readouts, gauges).run_if(resource_exists::<Run>),
                callouts,
                blink,
            ),
        );
}

pub fn clear<T: Component>(mut commands: Commands, q: Query<Entity, With<T>>) {
    q.iter().for_each(|e| commands.entity(e).try_despawn());
}

pub fn text(s: impl Into<String>, size: f32, color: Color, spacing: f32) -> impl Bundle {
    (Text::new(s), TextFont { font_size: FontSize::Px(size), ..default() }, TextColor(color), LetterSpacing::Px(spacing))
}

/// Keeps numbers readable over sand and snow.
fn shade() -> TextShadow {
    TextShadow { offset: Vec2::splat(2.0), color: Color::BLACK.with_alpha(0.7) }
}

fn overlay(justify: JustifyContent) -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: justify,
        ..default()
    }
}

fn card(width: f32) -> impl Bundle {
    (
        Node {
            width: px(width),
            max_width: percent(94),
            padding: UiRect::all(px(22)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(14)),
            flex_direction: FlexDirection::Column,
            row_gap: px(5),
            ..default()
        },
        BackgroundColor(GLASS),
        BorderColor::all(LINE),
    )
}

fn loading_text(mut commands: Commands) {
    commands.spawn((Panel, overlay(JustifyContent::Center), children![text("SPROUTING", 16.0, DIM, 8.0)]));
}

// --- title ------------------------------------------------------------------

const TITLE: [&str; 6] = ["FLY", "DEMO", "HIGH SCORES", "SETTINGS", "ABOUT", "QUIT"];

fn title(mut commands: Commands, opts: Res<Options>, art: Res<Art>, settings: Res<Settings>, mut scores: ResMut<Scores>, mut theme: ResMut<crate::scene::Theme>) {
    commands.remove_resource::<Run>();
    commands.insert_resource(Menu { row: 0, rows: TITLE.len() });
    dress_title(&mut commands, &opts, &art, settings.world, &mut scores, &mut theme);
}

/// Everything on the title screen belongs to the chosen world: the land, the ship, the name, and who is ahead.
fn dress_title(commands: &mut Commands, opts: &Options, art: &Art, world: World, scores: &mut Scores, theme: &mut ResMut<crate::scene::Theme>) {
    theme.set_if_neq(crate::scene::Theme(world, 0));
    scores.turn_to(world);
    commands.spawn((Panel, art.model(world.logo()), Transform::from_xyz(0.0, 6.2, 1.0).with_scale(Vec3::splat(0.98))));
    commands.spawn((Panel, art.model(world.ship()), Transform::from_xyz(0.0, 0.1, 3.0).with_scale(Vec3::splat(2.35)), Showpiece));
    if opts.bare {
        return;
    }
    commands.spawn((
        Panel,
        overlay(JustifyContent::FlexEnd),
        BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(Color::BLACK.with_alpha(0.0), 60.0), ColorStop::percent(Color::BLACK.with_alpha(0.82), 100.0)])),
        children![
            menu(&TITLE, 20.0),
            (text(scores.table.first().map_or(String::new(), |e| format!("{}   {}", e.name, group(e.score))), 14.0, HONEY, 4.0), Node { margin: UiRect::vertical(px(8)), ..default() }),
            (Help, text("", 14.0, IVORY, 0.0), TextLayout::justify(Justify::Center), Node { margin: UiRect::bottom(px(18)), ..default() }),
        ],
    ));
    for w in World::ALL {
        commands.spawn((Panel, gate(art, w, w == world)));
    }
}

/// The way into a world: the living one on the left of the ship, the bionic one on the right.
#[derive(Component)]
struct Gate(World);

fn gate(art: &Art, world: World, on: bool) -> impl Bundle {
    let left = world == World::Living;
    let clear = if on { 1.0 } else { 0.42 };
    let side = percent(5.5);
    (
        Gate(world),
        Node {
            position_type: PositionType::Absolute,
            left: if left { side } else { auto() },
            right: if left { auto() } else { side },
            top: percent(36),
            width: percent(25),
            padding: UiRect::all(px(10)),
            border: UiRect::all(px(if on { 2 } else { 1 })),
            border_radius: BorderRadius::all(px(if left { 26 } else { 4 })),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(7),
            ..default()
        },
        BackgroundColor(GLASS.with_alpha(if on { 0.86 } else { 0.60 })),
        BorderColor::all(if on { HONEY } else { LINE }),
        children![
            (ImageNode::new(art.picture(if left { "world_living" } else { "world_bionic" })).with_color(Color::WHITE.with_alpha(clear)), Node { width: percent(100), aspect_ratio: Some(2.0), border_radius: BorderRadius::all(px(if left { 18 } else { 2 })), ..default() }),
            (text(world.words().name, 20.0, if on { HONEY } else { IVORY.with_alpha(clear) }, 4.0), Node { margin: UiRect::top(px(4)), ..default() }),
            (text(world.words().about, 14.0, IVORY.with_alpha(if on { 0.86 } else { 0.5 }), 0.0), TextLayout::justify(Justify::Center)),
            (text(if on { "YOU FLY HERE" } else if left { "LEFT" } else { "RIGHT" }, 11.0, if on { TEAL } else { DIM }, 3.0), Node { margin: UiRect::bottom(px(4)), ..default() }),
        ],
    )
}

/// Left and right, or a click, choose the world. The cursor stays where it is in the menu.
fn choose_world(
    mut commands: Commands,
    input: Res<Controls>,
    opts: Res<Options>,
    art: Res<Art>,
    window: Single<&Window>,
    clicks: Res<ButtonInput<MouseButton>>,
    gates: Query<(&Gate, &ComputedNode, &UiGlobalTransform)>,
    old: Query<Entity, With<Panel>>,
    mut settings: ResMut<Settings>,
    mut scores: ResMut<Scores>,
    mut theme: ResMut<crate::scene::Theme>,
    mut sfx: MessageWriter<Sfx>,
    mut say: MessageWriter<Say>,
) {
    // The autopilot flies where --world sent it, whoever leans on a key.
    if opts.demo {
        return;
    }
    let clicked = clicks.just_pressed(MouseButton::Left).then(|| window.physical_cursor_position()).flatten().and_then(|at| gates.iter().find(|(_, n, t)| n.contains_point(**t, at)).map(|(g, ..)| g.0));
    let world = match clicked {
        Some(w) => w,
        None if input.left => World::Living,
        None if input.right => World::Bionic,
        None => return,
    };
    if world == settings.world {
        return;
    }
    settings.world = world;
    settings.save();
    old.iter().for_each(|e| commands.entity(e).despawn());
    dress_title(&mut commands, &opts, &art, world, &mut scores, &mut theme);
    sfx.write(Sfx("turn"));
    say.write(Say("world".into()));
}

#[derive(Component)]
struct Showpiece;
#[derive(Component)]
struct Help;

/// The keys or, once one is connected, the buttons of the controller.
fn title_help(settings: Res<Settings>, pads: Query<&Gamepad>, mut q: Query<&mut Text, With<Help>>) {
    let Ok(mut t) = q.single_mut() else { return };
    let [fire, bomb, breath, shield] = if pads.is_empty() {
        [FIRE, BOMB, BREATH, SHIELD].map(|a| settings.keys[a].name())
    } else {
        settings.pad.map(|b| bindings::button_name(b, bindings::sony(pads.iter())).to_string())
    };
    let (fly, pause) = if pads.is_empty() { ("ARROWS OR MOUSE", "ESC") } else { ("STICK", "OPTIONS") };
    t.set_if_neq(Text(format!("{fly} fly    {fire} fire, hold it for rapid fire\n{bomb} bomb    {breath} hold breath    {shield} shield on and off    {pause} pause")));
}

fn pause_when_away(window: Single<&Window>, opts: Res<Options>, run: Option<Res<Run>>, screen: Res<State<Screen>>, mut next: ResMut<NextState<Screen>>) {
    // Whoever watches the demo may do something else meanwhile.
    if !window.focused && *screen.get() == Screen::Playing && !opts.unattended() && !run.is_some_and(|r| r.demo) {
        next.set(Screen::Paused);
    }
}

fn title_input(
    mut commands: Commands,
    input: Res<Controls>,
    opts: Res<Options>,
    settings: Res<Settings>,
    time: Res<Time>,
    mut ship: Query<&mut Transform, With<Showpiece>>,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
    mut since: Local<f32>,
    mut menu: ResMut<Menu>,
    mut mouse: Mouse,
    mut exit: MessageWriter<AppExit>,
) {
    let t = time.elapsed_secs();
    for mut s in &mut ship {
        s.rotation = Quat::from_euler(EulerRot::XYZ, -0.35 + 0.08 * (t * 0.7).sin(), 0.55 * (t * 0.5).sin(), 0.06 * (t * 0.9).sin());
        // Clear of the menu. Without one it stays where the icon is cut out.
        s.translation.y = if opts.bare { -0.6 } else { -0.2 } + 0.25 * (t * 1.1).sin();
    }
    *since += time.delta_secs();
    let auto = opts.demo && *since > 3.0;
    match menu.choose(&input, &mut mouse, &mut sfx).or(auto.then_some(0)) {
        Some(row @ 0..=1) => {
            *since = 0.0;
            sfx.write(Sfx("buy"));
            let mut run = Run::with_options(&opts, settings.world);
            run.demo = row == 1;
            commands.insert_resource(run);
            next.set(Screen::Playing);
        }
        Some(2) => next.set(Screen::Scores),
        Some(3) => next.set(Screen::Settings),
        Some(4) => next.set(Screen::About),
        Some(_) => {
            exit.write(AppExit::Success);
        }
        None => {}
    }
}

// --- menus --------------------------------------------------------------------

impl Menu {
    /// Moves the cursor and returns the line that was chosen, if any.
    fn choose(&mut self, input: &Controls, mouse: &mut Mouse, sfx: &mut MessageWriter<Sfx>) -> Option<usize> {
        let was = self.row;
        if input.up || input.down {
            self.row = (self.row + if input.down { 1 } else { self.rows - 1 }) % self.rows;
        }
        let point = mouse.row();
        if let Some((row, _)) = point {
            self.row = row;
        }
        if self.row != was {
            sfx.write(Sfx("move"));
        }
        (input.accept || point.is_some_and(|(_, click)| click)).then_some(self.row)
    }
}

fn menu(lines: &[&str], size: f32) -> impl Bundle {
    let lines: Vec<_> = lines.iter().map(|l| l.to_string()).enumerate().collect();
    (
        Node { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(2), ..default() },
        Children::spawn(SpawnIter(lines.into_iter().map(move |(i, l)| {
            (
                Row(i),
                Node { min_width: px(260), padding: UiRect::axes(px(18), px(6)), border_radius: BorderRadius::all(px(8)), justify_content: JustifyContent::Center, ..default() },
                BackgroundColor(Color::NONE),
                children![text(l, size, DIM, 6.0)],
            )
        }))),
    )
}

/// Shows where the cursor is. The Grafter's Hollow and the gifts draw their own.
fn menu_cursor(menu: Res<Menu>, screen: Res<State<Screen>>, mut rows: Query<(&Row, &mut BackgroundColor, &Children)>, mut words: Query<&mut TextColor>) {
    if matches!(screen.get(), Screen::Shop | Screen::Gift) {
        return;
    }
    for (row, mut back, kids) in &mut rows {
        let on = row.0 == menu.row;
        back.set_if_neq(BackgroundColor(if on { Color::srgba(0.98, 0.74, 0.34, 0.16) } else { Color::NONE }));
        if let Some(mut c) = kids.first().and_then(|k| words.get_mut(*k).ok()) {
            c.set_if_neq(TextColor(if on { IVORY } else { DIM }));
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Page {
    #[default]
    All,
    Keys,
    Pad,
    Music,
}

/// The settings screen: which page it shows, and whether it waits for a key to assign.
#[derive(Resource, Default)]
struct Pages {
    page: Page,
    waiting: bool,
    dirty: bool,
}

struct Line {
    section: &'static str,
    label: String,
    value: String,
    hint: String,
    /// The page behind this line. The others on the first page are settings, in the order of `Settings::rows`.
    opens: Option<Page>,
}

fn setting_lines(page: Page, s: &Settings, sony: bool, playing: Option<&str>) -> Vec<Line> {
    let line = |section, label: &str, value: String, hint: &str| Line { section, label: label.into(), value, hint: hint.into(), opens: None };
    let door = |section, label: &str, value: &str, hint: &str, to| Line { opens: Some(to), ..line(section, label, value.into(), hint) };
    match page {
        Page::All => {
            let mut all: Vec<_> = s.rows().into_iter().map(|(section, label, value, hint)| line(section, label, format!("<  {value}  >"), &hint)).collect();
            let sound = all.iter().rposition(|l| l.section == "SOUND").map_or(0, |i| i + 1);
            all.insert(sound, door("SOUND", "ALL THE MUSIC", "LISTEN", "Every piece in the game, whenever you like.", Page::Music));
            all.push(door("CONTROLS", "KEYBOARD", "CHANGE", "Choose your own keys.", Page::Keys));
            all.push(door("CONTROLS", "CONTROLLER", s.layout().0, "Choose a layout, or your own buttons. Made for the PS5 controller.", Page::Pad));
            all
        }
        Page::Music => audio::pieces()
            .into_iter()
            .map(|(section, label, name)| {
                let on = playing == Some(name);
                let hint = if s.music == 0 { "The music is turned down to 0. Turn it up one page back." } else if on { "Choose it again to stop." } else { "Choose a piece to hear it." };
                line(section, &label, if on { "PLAYING".into() } else { String::new() }, hint)
            })
            .collect(),
        Page::Keys => ACTIONS
            .iter()
            .zip(&s.keys)
            .map(|(a, k)| line("KEYBOARD", a, k.name(), "The arrow keys always fly as well."))
            .chain([line("", "BACK TO THE USUAL KEYS", String::new(), "W A S D, space, B, left shift and E.")])
            .collect(),
        Page::Pad => [line("CONTROLLER", "LAYOUT", format!("<  {}  >", s.layout().0), s.layout().1)]
            .into_iter()
            .chain(ACTIONS[FIRE..].iter().zip(s.pad).map(|(a, b)| line("BUTTONS", a, bindings::button_name(b, sony).into(), "Choose it to press another button. Both sticks and the D-pad fly.")))
            .collect(),
    }
}

/// Where the columns of a page begin. Only the music needs more than one: one for each world, and one for the rest.
fn columns(page: Page, lines: &[Line]) -> Vec<usize> {
    let more = |head: &str| lines.iter().position(|l| l.section == head).filter(|_| page == Page::Music);
    [Some(0), more("BIONIC REGIONS"), more("OTHER")].into_iter().flatten().collect()
}

fn open_settings(mut pages: ResMut<Pages>, mut menu: ResMut<Menu>) {
    *pages = Pages { dirty: true, ..default() };
    menu.row = 0;
}

fn settings_input(
    mut commands: Commands,
    input: Res<Controls>,
    mut typed: MessageReader<KeyboardInput>,
    pads: Query<&Gamepad>,
    run: Option<Res<Run>>,
    old: Query<Entity, With<Panel>>,
    mut pages: ResMut<Pages>,
    mut settings: ResMut<Settings>,
    mut listening: ResMut<Listening>,
    mut menu: ResMut<Menu>,
    mut mouse: Mouse,
    mut next: ResMut<NextState<Screen>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let sony = bindings::sony(pads.iter());
    // A jingle may have come to its end.
    pages.dirty |= listening.is_changed();
    let presses: Vec<_> = typed.read().filter(|k| k.state.is_pressed() && !k.repeat).cloned().collect();
    if pages.waiting {
        let row = menu.row;
        let mut done = input.pause;
        if pages.page == Page::Keys {
            if let Some(k) = presses.iter().find(|k| bindings::assignable(k.key_code)) {
                // What is printed on the key, which depends on the country.
                let mark = if let Key::Character(c) = &k.logical_key { c.chars().next().filter(|c| c.is_alphanumeric()) } else { None };
                bindings::assign(&mut settings.keys, row, Bind { code: k.key_code, mark }, |a, b| a.code == b.code);
                done = true;
            }
        } else if let Some(b) = pads.iter().flat_map(|p| p.get_just_pressed()).find(|b| bindings::button_name(**b, sony) != "?") {
            // The layout is on the line above the buttons.
            settings.set_button(row - 1, *b);
            done = true;
        }
        if done {
            settings.save();
            sfx.write(Sfx("buy"));
            pages.waiting = false;
            pages.dirty = true;
        }
    } else {
        let was = menu.row;
        let picked = menu.choose(&input, &mut mouse, &mut sfx);
        let last = menu.rows - 1;
        pages.dirty |= menu.row != was;
        if !pages.dirty && (input.pause || input.back || picked == Some(last)) {
            if pages.page == Page::All {
                next.set(if run.is_some() { Screen::Paused } else { Screen::Title });
                return;
            }
            let left = std::mem::take(&mut pages.page);
            menu.row = setting_lines(Page::All, &settings, sony, None).iter().position(|l| l.opens == Some(left)).unwrap_or(0);
            listening.0 = None;
            pages.dirty = true;
        } else if menu.row < last {
            let row = menu.row;
            let by = input.right as i32 - input.left as i32 + picked.is_some() as i32;
            match pages.page {
                Page::All if by != 0 => {
                    let lines = setting_lines(Page::All, &settings, sony, None);
                    if let Some(to) = lines[row].opens {
                        if picked.is_some() {
                            pages.page = to;
                            pages.dirty = true;
                            menu.row = 0;
                        }
                    } else {
                        settings.step(lines[..row].iter().filter(|l| l.opens.is_none()).count(), by.signum());
                        settings.save();
                        sfx.write(Sfx("nectar"));
                        pages.dirty = true;
                    }
                }
                Page::Pad if row == 0 => {
                    if by != 0 {
                        settings.step_layout(by.signum());
                        settings.save();
                        sfx.write(Sfx("nectar"));
                        pages.dirty = true;
                    }
                }
                Page::Music if picked.is_some() => {
                    let name = audio::pieces()[row].2;
                    listening.0 = (listening.0 != Some(name)).then_some(name);
                    pages.dirty = true;
                }
                // Left and right go to the same line of the next column.
                Page::Music if by != 0 => {
                    let starts = columns(Page::Music, &setting_lines(Page::Music, &settings, sony, None));
                    let here = starts.iter().rposition(|s| *s <= row).unwrap_or(0);
                    if let Some(to) = here.checked_add_signed(by.signum() as isize).and_then(|c| starts.get(c)) {
                        menu.row = (to + row - starts[here]).min(last - 1);
                        sfx.write(Sfx("move"));
                        pages.dirty = true;
                    }
                }
                Page::Keys | Page::Pad if picked.is_some() => {
                    if pages.page == Page::Pad || row + 1 < last {
                        pages.waiting = true;
                    } else {
                        settings.keys = bindings::default_keys();
                        settings.save();
                    }
                    sfx.write(Sfx("nectar"));
                    pages.dirty = true;
                }
                _ => {}
            }
        }
    }
    if !pages.dirty {
        return;
    }
    pages.dirty = false;
    old.iter().for_each(|e| commands.entity(e).despawn());
    let lines = setting_lines(pages.page, &settings, sony, listening.0);
    menu.rows = lines.len() + 1;
    let hint = if pages.waiting {
        if pages.page == Page::Keys { "Press the new key, or ESC to leave it." } else { "Press the new button, or OPTIONS to leave it." }
    } else {
        lines.get(menu.row).map_or("", |l| &l.hint)
    };
    commands.spawn((Panel, overlay(JustifyContent::Center), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)))).with_children(|root| {
        let starts = columns(pages.page, &lines);
        root.spawn(card(if starts.len() > 1 { 1120.0 } else { 520.0 })).with_children(|c| {
            let (head, high) = if pages.page == Page::Music { ("ALL THE MUSIC", 5) } else { ("SETTINGS", 8) };
            c.spawn(text(head, 24.0, IVORY, 7.0));
            let line = || Node { padding: UiRect::axes(px(12), px(high)), border_radius: BorderRadius::all(px(8)), justify_content: JustifyContent::SpaceBetween, ..default() };
            c.spawn(Node { column_gap: px(18), ..default() }).with_children(|table| {
                for (n, &start) in starts.iter().enumerate() {
                    let end = starts.get(n + 1).copied().unwrap_or(lines.len());
                    table.spawn(Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, flex_basis: px(0), row_gap: px(5), ..default() }).with_children(|c| {
                        let mut above = "";
                        for (i, l) in lines.iter().enumerate().take(end).skip(start) {
                            if l.section != above {
                                above = l.section;
                                c.spawn((text(l.section, 11.0, HONEY, 4.0), Node { margin: UiRect::new(px(12), px(0), px(11), px(1)), ..default() }));
                            }
                            let value = if pages.waiting && i == menu.row { "...".into() } else { l.value.clone() };
                            c.spawn((Row(i), line(), BackgroundColor(Color::NONE))).with_children(|r| {
                                r.spawn(text(l.label.clone(), 15.0, DIM, 2.0));
                                r.spawn(text(value, 15.0, HONEY, 1.0));
                            });
                        }
                    });
                }
            });
            c.spawn((Row(lines.len()), Node { justify_content: JustifyContent::Center, margin: UiRect::top(px(6)), ..line() }, BackgroundColor(Color::NONE), children![text("DONE", 15.0, DIM, 5.0)]));
            c.spawn((text(hint, 13.0, TEAL, 0.0), Node { margin: UiRect::top(px(8)), ..default() }));
        });
    });
}

// --- about --------------------------------------------------------------------

const COPY: &str = "COPY FOR A BUG REPORT";

/// Under the buttons of the About dialog.
#[derive(Component)]
struct Told;

fn about_panel(mut commands: Commands, art: Res<Art>, graphics: Option<Res<RenderAdapterInfo>>) {
    commands.insert_resource(Menu { row: 0, rows: 2 });
    commands.spawn((Panel, overlay(JustifyContent::Center), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)))).with_children(|root| {
        root.spawn(card(680.0)).insert(BackgroundColor(GLASS.with_alpha(0.97))).with_children(|c| {
            c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|head| {
                head.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), flex_shrink: 1.0, ..default() }).with_children(|t| {
                    t.spawn(text("DIASTOLE", 46.0, IVORY, 12.0));
                    t.spawn(text(format!("VERSION {}", about::VERSION), 15.0, HONEY, 3.0));
                    t.spawn((text(about::TAGLINE, 15.0, IVORY, 0.0), Node { margin: UiRect::top(px(8)), ..default() }));
                });
                head.spawn((ImageNode::new(art.picture("life")), Node { width: px(150), height: px(150), flex_shrink: 0.0, ..default() }));
            });
            c.spawn((Node { height: px(1), margin: UiRect::vertical(px(8)), ..default() }, BackgroundColor(LINE)));
            for (label, value) in about::facts(graphics.as_deref()) {
                c.spawn(Node { padding: UiRect::vertical(px(3)), column_gap: px(16), ..default() }).with_children(|r| {
                    r.spawn((text(label, 12.0, DIM, 2.0), Node { width: px(110), flex_shrink: 0.0, ..default() }));
                    r.spawn(text(value, 14.0, IVORY, 0.0));
                });
            }
            c.spawn((Node { height: px(1), margin: UiRect::vertical(px(8)), ..default() }, BackgroundColor(LINE)));
            // The font has no copyright sign.
            c.spawn(text(about::COPYRIGHT.replace('©', "Copyright"), 14.0, IVORY, 0.0));
            c.spawn(text(about::LICENCE, 12.0, IVORY, 0.0));
            c.spawn(text(about::THANKS, 12.0, DIM, 0.0));
            c.spawn(Node { justify_content: JustifyContent::Center, column_gap: px(14), margin: UiRect::top(px(16)), ..default() }).with_children(|r| {
                for (i, label) in ["DONE", COPY].into_iter().enumerate() {
                    r.spawn((
                        Row(i),
                        Node { padding: UiRect::axes(px(26), px(10)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(10)), ..default() },
                        BackgroundColor(Color::NONE),
                        BorderColor::all(LINE),
                        children![text(label, 15.0, DIM, 2.0)],
                    ));
                }
            });
            c.spawn((Told, text(" ", 13.0, TEAL, 0.0), Node { align_self: AlignSelf::Center, margin: UiRect::top(px(4)), ..default() }));
        });
    });
}

fn about_input(
    input: Res<Controls>,
    settings: Res<Settings>,
    graphics: Option<Res<RenderAdapterInfo>>,
    window: Single<&Window>,
    pads: Query<&Name, With<Gamepad>>,
    mut clipboard: ResMut<Clipboard>,
    mut told: Single<&mut Text, With<Told>>,
    mut menu: ResMut<Menu>,
    mut mouse: Mouse,
    mut sfx: MessageWriter<Sfx>,
    mut next: ResMut<NextState<Screen>>,
) {
    // The buttons lie side by side.
    let go = Controls { up: input.up || input.left, down: input.down || input.right, ..*input };
    match menu.choose(&go, &mut mouse, &mut sfx) {
        Some(1) => {
            let pads: Vec<String> = pads.iter().map(|n| n.to_string()).collect();
            let size = (window.physical_width(), window.physical_height());
            let done = clipboard.set_text(about::report(graphics.as_deref(), size, &settings, &pads));
            told.0 = if done.is_ok() { "Copied. Now paste it into your report." } else { "The clipboard would not take it." }.into();
            sfx.write(Sfx(if done.is_ok() { "buy" } else { "deny" }));
        }
        Some(_) => next.set(Screen::Title),
        None if input.pause || input.back => next.set(Screen::Title),
        None => {}
    }
}

// --- HUD ----------------------------------------------------------------------

fn gauge(kind: Gauge, label: impl Bundle, color: Color, width: Val) -> impl Bundle {
    (
        Node { flex_direction: FlexDirection::Column, row_gap: px(4), width, ..default() },
        children![
            label,
            (
                Node { width: percent(100), height: px(7), border_radius: BorderRadius::MAX, ..default() },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
                BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.6), px(0), px(1), px(0), px(6)),
                children![(
                    kind,
                    Node { width: percent(100), height: percent(100), border_radius: BorderRadius::MAX, ..default() },
                    BackgroundColor(color),
                )],
            ),
        ],
    )
}

fn label(s: &str) -> impl Bundle {
    text(s, 10.0, DIM, 3.0)
}

/// The boss's bar, with a notch where its last phase begins.
fn boss_gauge() -> impl Bundle {
    (
        Node { width: percent(100), height: px(9), border_radius: BorderRadius::MAX, ..default() },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.55)),
        BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.6), px(0), px(1), px(0), px(6)),
        children![
            (Gauge::Boss, Node { width: percent(100), height: percent(100), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(RUBY)),
            (Gauge::Mark, Node { position_type: PositionType::Absolute, width: px(3), height: px(15), top: px(-3), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(IVORY)),
        ],
    )
}

fn hud(mut commands: Commands, opts: Res<Options>, art: Res<Art>, run: Res<Run>, old: Query<(), With<Hud>>) {
    if !old.is_empty() || opts.bare {
        return;
    }
    let row = |edge: UiRect| Node {
        position_type: PositionType::Absolute,
        left: px(22),
        right: px(22),
        top: edge.top,
        bottom: edge.bottom,
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::FlexEnd,
        ..default()
    };
    // Beside the field the land lies in shade, so that everybody can see where the field ends.
    for left in [true, false] {
        let stops = vec![ColorStop::percent(Color::BLACK.with_alpha(0.0), 0.0), ColorStop::percent(Color::BLACK.with_alpha(0.36), 30.0), ColorStop::percent(Color::BLACK.with_alpha(0.62), 100.0)];
        commands.spawn((
            Hud,
            Flank,
            GlobalZIndex(-1),
            Node { position_type: PositionType::Absolute, top: px(0), bottom: px(0), left: if left { px(0) } else { auto() }, right: if left { auto() } else { px(0) }, ..default() },
            BackgroundGradient::from(LinearGradient::new(if left { LinearGradient::TO_LEFT } else { LinearGradient::TO_RIGHT }, stops)),
        ));
    }
    commands.spawn((
        Hud,
        Node { align_items: AlignItems::FlexStart, ..row(UiRect { top: px(16), bottom: auto(), ..default() }) },
        children![
            (
                Node { align_items: AlignItems::FlexEnd, column_gap: px(26), ..default() },
                children![(Readout::Score, text("0", 24.0, IVORY, 2.0), shade()), (Readout::Nerve, text("", 28.0, ORCHID, 0.0), shade(), UiTransform::IDENTITY)],
            ),
            (
                Node { flex_direction: FlexDirection::Column, align_items: AlignItems::FlexEnd, row_gap: px(8), ..default() },
                children![(Readout::Cash, text("0", 18.0, HONEY, 1.0)), gift::worn(&art, &run, 46.0)],
            ),
        ],
    ));
    commands.spawn((
        Hud,
        row(UiRect { top: auto(), bottom: px(18), ..default() }),
        children![
            (
                Node { flex_direction: FlexDirection::Column, row_gap: px(9), width: percent(16), ..default() },
                children![(Readout::Kit, text("", 13.0, IVORY, 1.0)), gauge(Gauge::Shield, (Readout::Shield, label("SHIELD")), TEAL, percent(100)), gauge(Gauge::Hull, label("LIFE"), HONEY, percent(100))],
            ),
            gauge(Gauge::Breath, label("BREATH"), TEAL, percent(16)),
        ],
    ));
    commands.spawn((
        Hud,
        BossPanel,
        Visibility::Hidden,
        Node { position_type: PositionType::Absolute, top: px(18), left: percent(30), right: percent(30), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, row_gap: px(5), ..default() },
        children![(Readout::BossName, text("", 13.0, IVORY, 5.0)), boss_gauge()],
    ));
}

fn flanks(window: Single<&Window>, mut q: Query<&mut Node, With<Flank>>) {
    let seen = HALF_H * window.width() / window.height().max(1.0);
    let w = percent(((1.0 - (HALF_W + 0.4) / seen) * 50.0).max(0.0));
    for mut n in &mut q {
        if n.width != w {
            n.width = w;
        }
    }
}

pub fn group(n: u32) -> String {
    let s = n.to_string();
    s.char_indices().flat_map(|(i, c)| ((s.len() - i).is_multiple_of(3) && i > 0).then_some(' ').into_iter().chain([c])).collect()
}

fn readouts(run: Res<Run>, settings: Res<Settings>, boss: Query<&Boss>, mut q: Query<(&Readout, &mut Text, Option<&mut UiTransform>)>) {
    for (r, mut t, size) in &mut q {
        // Only what a point is worth moves: it jumps with every near miss.
        if *r == Readout::Nerve
            && let Some(mut u) = size
        {
            u.scale = Vec2::splat(1.0 + 0.15 * run.nerve.glow() + 0.35 * kick(&run));
        }
        let s = match r {
            Readout::Score => {
                let pace = if run.pace == 1.0 { String::new() } else { format!("   SPEED x{}", run.pace) };
                // The setting, so that `--god` stays out of the project page's pictures.
                format!("{}{pace}{}", group(run.score), if run.demo { "   DEMO" } else if settings.god { "   GOD MODE" } else { "" })
            }
            Readout::Nerve => if run.nerve.worth > 1.05 { format!("x{:.1}", run.nerve.worth) } else { String::new() },
            Readout::Cash => format!("{} NECTAR", group(run.cash)),
            Readout::Kit => format!("LIVES {}   BOMBS {}", run.lives, run.bombs),
            Readout::Shield => match run.shield {
                Shield { on: true, .. } => "SHIELD",
                Shield { burst: true, .. } => "SHIELD BURST",
                Shield { heat: 0.0, .. } => "SHIELD OFF",
                _ => "SHIELD OFF, COOLING",
            }
            .into(),
            Readout::BossName => boss.single().map_or(String::new(), |b| b.name.into()),
        };
        if t.0 != s {
            t.0 = s;
        }
    }
}

fn gauges(
    run: Res<Run>,
    clock: Res<Clock>,
    boss: Query<&Boss>,
    pieces: Query<&Enemy, With<Piece>>,
    mut panel: Query<&mut Visibility, With<BossPanel>>,
    mut q: Query<(&Gauge, &mut Node, &mut BackgroundColor)>,
) {
    let boss = boss.single().ok();
    panel.iter_mut().for_each(|mut v| {
        v.set_if_neq(if boss.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    });
    for (g, mut n, mut c) in &mut q {
        let k = match g {
            Gauge::Hull => run.hull / HULL,
            Gauge::Shield => 1.0 - run.shield.heat,
            Gauge::Breath => run.breath / run.breath_max(),
            Gauge::Mark => {
                let mark = boss.map_or(0.0, |b| b.mark);
                n.left = percent(mark * 100.0);
                n.display = if mark > 0.0 { Display::Flex } else { Display::None };
                continue;
            }
            Gauge::Boss => boss.map_or(0.0, |b| pieces.iter().map(|e| e.hp.max(0.0)).sum::<f32>() / b.hp0),
        };
        n.width = percent(k.clamp(0.0, 1.0) * 100.0);
        if *g == Gauge::Shield {
            // The colour of the skin around the ship, faint while it is off, blinking until a burst one is back.
            let (s, tint) = (run.shield, shield_tint(run.shield.heat));
            c.0 = Color::linear_rgba(tint.x, tint.y, tint.z, if s.on { 1.0 } else if s.burst { 0.60 + 0.30 * (clock.t_real * 6.0).sin() } else { 0.55 });
        }
        if *g == Gauge::Hull {
            c.0 = if k < 0.35 { if (clock.t_real * 9.0).sin() > 0.0 { RUBY } else { HONEY } } else { HONEY };
        }
    }
}

fn callouts(mut commands: Commands, time: Res<Time>, opts: Res<Options>, mut msgs: MessageReader<Toast>, mut q: Query<(Entity, &mut Callout, &mut TextColor, &mut Node)>) {
    for (e, mut c, mut col, mut n) in &mut q {
        c.0 -= time.delta_secs();
        col.0.set_alpha((c.0 * 2.0).clamp(0.0, 1.0));
        n.top = percent(n.top.resolve_percent() - 1.6 * time.delta_secs());
        if c.0 <= 0.0 {
            commands.entity(e).despawn();
        }
    }
    // Several at once line up instead of overprinting.
    let busy = q.iter().filter(|(_, c, ..)| c.0 > 0.7).count();
    for (line, t) in (busy..).zip(msgs.read()).filter(|_| !opts.bare) {
        let (size, top, life) = if t.big { (27.0, 36.0, 2.6) } else { (15.0, 58.0 + 2.6 * (line % 5) as f32, 1.5) };
        commands.spawn((
            LevelThing,
            Callout(life),
            text(t.text.clone(), size, if t.big { IVORY } else { HONEY }, if t.big { 7.0 } else { 4.0 }),
            TextLayout::justify(Justify::Center),
            TextShadow { offset: Vec2::splat(2.0), color: Color::srgba(0.0, 0.0, 0.0, 0.8) },
            Node { position_type: PositionType::Absolute, top: percent(top), width: percent(100), justify_content: JustifyContent::Center, ..default() },
        ));
    }
}

trait ResolvePercent {
    fn resolve_percent(&self) -> f32;
}
impl ResolvePercent for Val {
    fn resolve_percent(&self) -> f32 {
        if let Val::Percent(p) = self { *p } else { 0.0 }
    }
}

fn blink(time: Res<Time>, mut q: Query<&mut TextColor, With<Blink>>) {
    for mut c in &mut q {
        c.0.set_alpha(0.65 + 0.35 * (time.elapsed_secs() * 3.4).sin());
    }
}

// --- pause and endings -----------------------------------------------------------------

fn pause(input: Res<Controls>, screen: Res<State<Screen>>, run: Option<Res<Run>>, scores: Res<Scores>, mut menu: ResMut<Menu>, mut mouse: Mouse, mut sfx: MessageWriter<Sfx>, mut next: ResMut<NextState<Screen>>) {
    match screen.get() {
        Screen::Playing if input.pause => next.set(Screen::Paused),
        Screen::Paused if input.pause => next.set(Screen::Playing),
        Screen::Paused => match menu.choose(&input, &mut mouse, &mut sfx) {
            Some(0) => next.set(Screen::Playing),
            Some(1) => next.set(Screen::Settings),
            // A good flight gets its place even when it is given up.
            Some(_) => next.set(if run.is_some_and(|r| r.counts() && scores.place(r.score).is_some()) { Screen::GameOver } else { Screen::Title }),
            None => {}
        },
        _ => {}
    }
}

fn pause_panel(mut commands: Commands, art: Res<Art>, run: Option<Res<Run>>) {
    let leave = if run.as_ref().is_some_and(|r| r.demo) { "END THE DEMO" } else { "GIVE UP" };
    commands.insert_resource(Menu { row: 0, rows: 3 });
    commands.spawn((
        Panel,
        overlay(JustifyContent::Center),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
        children![(card(340.0), children![(text("PAUSED", 26.0, IVORY, 8.0), Node { align_self: AlignSelf::Center, margin: UiRect::bottom(px(10)), ..default() }), menu(&["RESUME", "SETTINGS", leave], 16.0)])],
    )).with_children(|p| {
        let Some(run) = run.filter(|r| !r.gifts.is_empty()) else { return };
        gift::medallions(p, &art, &run);
    });
}

fn ending(mut commands: Commands, run: Res<Run>, screen: Res<State<Screen>>, scores: Res<Scores>) {
    let won = *screen.get() == Screen::Victory;
    let words = run.world.words();
    let place = match scores.place(run.score) {
        _ if run.demo => "The computer flew, so this flight is not entered in the high scores.".into(),
        _ if !run.counts() => "This flight had god mode, so it is not entered in the high scores.".into(),
        Some(i) => format!("PLACE {} IN THE HIGH SCORES", i + 1),
        None => format!("{} {}", run.kills, words.cleared),
    };
    let (head, line) = if won { words.won } else { words.lost };
    commands.spawn((
        Panel,
        overlay(JustifyContent::Center),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
        children![(
            card(640.0),
            children![
                text(head, 30.0, if won { TEAL } else { RUBY }, 6.0),
                text(line, 13.0, DIM, 0.0),
                (text(format!("SCORE {}", group(run.score)), 20.0, HONEY, 1.0), Node { margin: UiRect::top(px(12)), ..default() }),
                text(place, 13.0, IVORY, 0.0),
                (Blink, text("ENTER, CLICK OR CROSS TO GO ON", 13.0, IVORY, 3.0), Node { margin: UiRect::top(px(14)), ..default() }),
            ],
        )],
    ));
}

fn ending_input(input: Res<Controls>, clicks: Res<ButtonInput<MouseButton>>, opts: Res<Options>, time: Res<Time>, run: Res<Run>, screen: Res<State<Screen>>, mut scores: ResMut<Scores>, mut since: Local<f32>, mut next: ResMut<NextState<Screen>>) {
    *since += time.delta_secs();
    if ((input.accept || clicks.just_pressed(MouseButton::Left)) && *since > 0.8) || (run.watching(&opts) && *since > 6.0) {
        *since = 0.0;
        let (score, region, speed) = scores::flight(&run, *screen.get() == Screen::Victory);
        next.set(if run.counts() && scores.enter(score, region, speed) { Screen::Scores } else { Screen::Title });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first page mixes settings with lines that open another page. Each setting has to stay with its own line.
    #[test]
    fn every_setting_and_every_page_has_a_line() {
        let s = Settings::default();
        let lines = setting_lines(Page::All, &s, false, None);
        let settings: Vec<_> = lines.iter().filter(|l| l.opens.is_none()).map(|l| l.label.as_str()).collect();
        assert_eq!(settings, s.rows().each_ref().map(|r| r.1));
        for page in [Page::Keys, Page::Pad, Page::Music] {
            assert_eq!(lines.iter().filter(|l| l.opens == Some(page)).count(), 1);
        }
        let mut headings: Vec<_> = lines.iter().map(|l| l.section).collect();
        headings.dedup();
        assert_eq!(headings, ["DISPLAY", "SOUND", "DIFFICULTY", "CONTROLS"], "no heading comes twice");
        assert_eq!(columns(Page::All, &lines), [0]);
        assert_eq!(columns(Page::Music, &setting_lines(Page::Music, &s, false, None)), [0, 12, 24], "each world has a column of twelve");
    }
}
