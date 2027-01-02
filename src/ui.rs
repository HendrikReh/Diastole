//! HUD, title, menus, About and end screens, and the pieces every screen is made of.

#[cfg(not(target_os = "ios"))]
use bevy::clipboard::Clipboard;
use bevy::{
    ecs::system::{NonSendMarker, SystemParam},
    prelude::*,
    render::renderer::RenderAdapterInfo,
    text::LetterSpacing,
    ui::UiGlobalTransform,
    window::CursorMoved,
};

use crate::{
    Clock, Options, Screen, about,
    art::Art,
    audio::Sfx,
    bindings::{self, BOMB, BREATH, FIRE, SHIELD},
    boss::{Boss, Piece},
    controls::Controls,
    design::*,
    fx::Toast,
    gift,
    nerve::kick,
    play::{Enemy, HULL, LevelThing, Run},
    progress::Progress,
    regions,
    scores::Scores,
    seed::Seed,
    settings::Settings,
    touch::Fingers,
    shop::Halted,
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
    Fps,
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
/// An announcement: for how many more seconds it shows, and how large its letters are.
#[derive(Component)]
struct Callout {
    left: f32,
    size: f32,
}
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

/// How many points beside a line a finger still means it.
const THICK: f32 = 16.0;

/// The mouse over the lines of a menu.
#[derive(SystemParam)]
pub struct Mouse<'w, 's> {
    window: Single<'w, 's, &'static Window>,
    rows: Query<'w, 's, (&'static Row, &'static ComputedNode, &'static UiGlobalTransform)>,
    buttons: Res<'w, ButtonInput<MouseButton>>,
    moved: MessageReader<'w, 's, CursorMoved>,
    fingers: Res<'w, Fingers>,
}

impl Mouse<'_, '_> {
    /// The line under the pointer, and whether it was just clicked. A mouse at rest
    /// says nothing, so it does not fight the keys.
    pub fn row(&mut self) -> Option<(usize, bool)> {
        let click = self.buttons.just_pressed(MouseButton::Left);
        let moved = self.moved.read().count() > 0 && !self.fingers.on || self.fingers.moved;
        if !moved && !click {
            return None;
        }
        let at = self.fingers.pointer(&self.window)?;
        if !self.fingers.on {
            return self.rows.iter().find(|(_, n, t)| n.contains_point(**t, at)).map(|(r, ..)| (r.0, click));
        }
        // On a phone some lines are thinner than a finger, so the nearest one is meant.
        let far = |n: &ComputedNode, t: &UiGlobalTransform| ((at - t.translation).abs() - n.size() / 2.0).max(Vec2::ZERO).length();
        let (gap, row) = self.rows.iter().map(|(r, n, t)| (far(n, t), r.0)).min_by(|a, b| a.0.total_cmp(&b.0))?;
        (gap < THICK * self.window.scale_factor()).then_some((row, click))
    }

    /// A trade button next to a card must be pressed inside its border, even on a small screen.
    pub fn tapped(&self, node: &ComputedNode, transform: &UiGlobalTransform) -> bool {
        self.fingers.on && self.buttons.just_pressed(MouseButton::Left)
            && self.fingers.pointer(&self.window).is_some_and(|p| node.contains_point(*transform, p))
    }

    pub fn touch(&self) -> bool {
        self.fingers.on
    }

    /// The same where the first lines are cards, which say what they do only once they are chosen. A finger cannot hover, so
    /// its first tap is for reading and the second one takes the card.
    pub fn card(&mut self, was: usize, cards: usize) -> Option<(usize, bool)> {
        let hovers = !self.fingers.on;
        self.row().map(|(at, click)| (at, click && (hovers || at == was || at >= cards)))
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Menu>()
        .add_systems(Startup, loading_text)
        .add_systems(OnExit(Screen::Loading), clear::<Panel>)
        .add_systems(OnEnter(Screen::Title), (clear::<LevelThing>, clear::<Hud>, title).chain())
        .add_systems(OnExit(Screen::Title), clear::<Panel>)
        .add_systems(OnEnter(Screen::Regions), (clear::<LevelThing>, clear::<Hud>))
        .add_systems(OnEnter(Screen::Playing), hud)
        // These fill the window with something of their own.
        .add_systems(OnEnter(Screen::Gift), clear::<Hud>)
        .add_systems(OnEnter(Screen::Shop), (clear::<Hud>, clear::<Callout>))
        .add_systems(OnEnter(Screen::Scores), clear::<Hud>)
        // The shop clears away what a flight shows, and may be left for the pause menu.
        .add_systems(OnEnter(Screen::Paused), (hud, pause_panel))
        .add_systems(OnExit(Screen::Paused), clear::<Panel>)
        // A flight waits behind the settings, and what it shows comes back with it.
        .add_systems(OnEnter(Screen::Settings), |mut hud: Query<&mut Visibility, Or<(With<Hud>, With<Callout>)>>| hud.iter_mut().for_each(|mut v| *v = Visibility::Hidden))
        .add_systems(OnExit(Screen::Settings), |mut hud: Query<&mut Visibility, Or<(With<Hud>, With<Callout>)>>| hud.iter_mut().for_each(|mut v| *v = Visibility::Inherited))
        .add_systems(OnEnter(Screen::About), about_panel)
        .add_systems(OnExit(Screen::About), clear::<Panel>)
        .add_systems(OnEnter(Screen::GameOver), clear::<Hud>)
        .add_systems(OnEnter(Screen::Victory), clear::<Hud>)
        .add_systems(
            Update,
            (
                (choose_world, title_input).chain().run_if(in_state(Screen::Title)),
                pause,
                about_input.run_if(in_state(Screen::About)),
                (menu_cursor, flanks, make_way, title_help, pause_when_away),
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

#[derive(Component)]
pub(crate) struct LoadingLabel;

fn loading_text(mut commands: Commands) {
    commands.spawn((Panel, overlay(JustifyContent::Center), children![(LoadingLabel, text("SPROUTING", 16.0, DIM, 8.0))]));
}

// --- title ------------------------------------------------------------------

const TITLE: [&str; 8] = ["FLY", "REGIONS", "SHIP", "DEMO", "HIGH SCORES", "SETTINGS", "ABOUT", "QUIT"];

/// Nobody quits a program on an iPhone.
fn title_lines() -> &'static [&'static str] {
    if cfg!(target_os = "ios") { &TITLE[..TITLE.len() - 1] } else { &TITLE }
}

fn title(mut commands: Commands, opts: Res<Options>, art: Res<Art>, settings: Res<Settings>, progress: Res<Progress>, mut scores: ResMut<Scores>, mut theme: ResMut<crate::scene::Theme>) {
    commands.remove_resource::<Run>();
    commands.insert_resource(Menu { row: 0, rows: title_lines().len() });
    dress_title(&mut commands, &opts, &art, settings.world, settings.flies(&progress, &opts), &mut scores, &mut theme);
}

/// Everything on the title screen belongs to the chosen world: the land, the ship, the name, and who is ahead.
fn dress_title(commands: &mut Commands, opts: &Options, art: &Art, world: World, ship: Seed, scores: &mut Scores, theme: &mut ResMut<crate::scene::Theme>) {
    theme.set_if_neq(crate::scene::Theme(world, 0));
    scores.turn_to(world);
    commands.spawn((Panel, art.model(world.logo()), Transform::from_xyz(0.0, 6.2, 1.0).with_scale(Vec3::splat(0.98))));
    commands.spawn((Panel, art.model(ship.model(world)), Transform::from_xyz(0.0, 0.1, 3.0).with_scale(Vec3::splat(if opts.bare { 2.35 } else { 1.9 })), Showpiece));
    if opts.bare {
        return;
    }
    commands.spawn((
        Panel,
        overlay(JustifyContent::FlexEnd),
        BackgroundGradient::from(LinearGradient::to_bottom(vec![ColorStop::percent(Color::BLACK.with_alpha(0.0), 60.0), ColorStop::percent(Color::BLACK.with_alpha(0.82), 100.0)])),
        children![
            menu(title_lines(), 18.0),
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
            (text(if on { "YOU FLY HERE" } else if cfg!(target_os = "ios") { "TAP TO GO THERE" } else if left { "LEFT" } else { "RIGHT" }, 11.0, if on { TEAL } else { DIM }, 3.0), Node { margin: UiRect::bottom(px(4)), ..default() }),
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
    fingers: Res<Fingers>,
    clicks: Res<ButtonInput<MouseButton>>,
    gates: Query<(&Gate, &ComputedNode, &UiGlobalTransform)>,
    old: Query<Entity, With<Panel>>,
    progress: Res<Progress>,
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
    let clicked = clicks.just_pressed(MouseButton::Left).then(|| fingers.pointer(&window)).flatten().and_then(|at| gates.iter().find(|(_, n, t)| n.contains_point(**t, at)).map(|(g, ..)| g.0));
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
    dress_title(&mut commands, &opts, &art, world, settings.flies(&progress, &opts), &mut scores, &mut theme);
    sfx.write(Sfx("turn"));
    say.write(Say("world".into()));
}

#[derive(Component)]
struct Showpiece;
#[derive(Component)]
struct Help;

/// The keys or, once one is connected, the buttons of the controller.
fn title_help(settings: Res<Settings>, pads: Query<&Gamepad>, fingers: Res<Fingers>, mut q: Query<&mut Text, With<Help>>) {
    let Ok(mut t) = q.single_mut() else { return };
    if fingers.on && pads.is_empty() {
        t.set_if_neq(Text("DRAG anywhere to fly and fire\nBUTTONS on the right for breath, bomb and shield".into()));
        return;
    }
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
    if !window.focused && *screen.get() == Screen::Playing && !opts.unattended() && !run.is_some_and(|r| r.demo()) {
        next.set(Screen::Paused);
    }
}

fn title_input(
    mut commands: Commands,
    input: Res<Controls>,
    opts: Res<Options>,
    settings: Res<Settings>,
    progress: Res<Progress>,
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
        s.translation.y = if opts.bare { -0.6 } else { 1.0 } + 0.25 * (t * 1.1).sin();
    }
    *since += time.delta_secs();
    let auto = opts.demo && *since > 3.0;
    match menu.choose(&input, &mut mouse, &mut sfx).or(auto.then_some(0)) {
        Some(row @ (0 | 3)) => {
            *since = 0.0;
            sfx.write(Sfx("buy"));
            let mut run = Run::start(&opts, &settings, &progress, None);
            if row == 3 {
                run.demonstrate();
            }
            commands.insert_resource(run);
            next.set(match opts.over {
                None => Screen::Playing,
                Some(won) => if won { Screen::Victory } else { Screen::GameOver },
            });
        }
        Some(1) => next.set(Screen::Regions),
        Some(2) => next.set(Screen::Ships),
        Some(4) => next.set(Screen::Scores),
        Some(5) => next.set(Screen::Settings),
        Some(6) => next.set(Screen::About),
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
                Node { min_width: px(260), padding: UiRect::axes(px(18), px(4)), border_radius: BorderRadius::all(px(8)), justify_content: JustifyContent::Center, ..default() },
                BackgroundColor(Color::NONE),
                children![text(l, size, DIM, 6.0)],
            )
        }))),
    )
}

/// Shows where the cursor is. The Grafter's Hollow, the gifts, the ships, the settings and the regions draw their own.
fn menu_cursor(menu: Res<Menu>, screen: Res<State<Screen>>, mut rows: Query<(&Row, &mut BackgroundColor, &Children)>, mut words: Query<&mut TextColor>) {
    if matches!(screen.get(), Screen::Shop | Screen::Gift | Screen::Ships | Screen::Settings | Screen::Regions) {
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

// --- about --------------------------------------------------------------------

const REVIEW: &str = "REVIEW BUG REPORT";
/// What the About dialog can do, from left to right.
const DEEDS: [&str; 3] = ["DONE", REVIEW, "PRIVACY POLICY"];

#[derive(Component, Default)]
struct Report(Option<String>);

/// Under the buttons of the About dialog.
#[derive(Component)]
struct Told;

fn about_panel(mut commands: Commands, art: Res<Art>, graphics: Option<Res<RenderAdapterInfo>>) {
    commands.insert_resource(Menu { row: 0, rows: DEEDS.len() });
    commands.spawn((Panel, overlay(JustifyContent::Center), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)))).with_children(|root| {
        root.spawn(card(680.0)).insert(BackgroundColor(GLASS.with_alpha(0.97))).with_children(|c| {
            c.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }).with_children(|head| {
                head.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(6), flex_shrink: 1.0, ..default() }).with_children(|t| {
                    t.spawn(text("DIASTOLE", 46.0, IVORY, 12.0));
                    t.spawn(text(format!("VERSION {}", about::VERSION), 15.0, HONEY, 3.0));
                    t.spawn((text(about::tagline(), 15.0, IVORY, 0.0), Node { margin: UiRect::top(px(8)), ..default() }));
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
                for (i, label) in DEEDS.into_iter().enumerate() {
                    r.spawn((
                        Row(i),
                        Node { padding: UiRect::axes(px(26), px(10)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(10)), ..default() },
                        BackgroundColor(Color::NONE),
                        BorderColor::all(LINE),
                    )).with_children(|button| {
                        let mut title = button.spawn(text(label, 15.0, DIM, 2.0));
                        if i == 1 {
                            title.insert(Report::default());
                        }
                    });
                }
            });
            c.spawn((Told, text(" ", 13.0, TEAL, 0.0), TextLayout::justify(Justify::Center), Node { align_self: AlignSelf::Center, margin: UiRect::top(px(4)), ..default() }));
        });
    });
}

fn about_input(
    input: Res<Controls>,
    settings: Res<Settings>,
    window: Single<&Window>,
    pads: Query<(), With<Gamepad>>,
    report: Single<(&mut Text, &mut Report), Without<Told>>,
    #[cfg(not(target_os = "ios"))] mut clipboard: ResMut<Clipboard>,
    mut told: Single<&mut Text, With<Told>>,
    mut menu: ResMut<Menu>,
    mut mouse: Mouse,
    mut sfx: MessageWriter<Sfx>,
    mut next: ResMut<NextState<Screen>>,
    main: NonSendMarker,
) {
    // The buttons lie side by side.
    let go = Controls { up: input.up || input.left, down: input.down || input.right, ..*input };
    match menu.choose(&go, &mut mouse, &mut sfx) {
        Some(1) => {
            let (mut title, mut preview) = report.into_inner();
            let Some(words) = preview.0.take() else {
                let size = (window.physical_width(), window.physical_height());
                let words = about::report(size, settings.graphics, pads.iter().count());
                told.0.clone_from(&words);
                preview.0 = Some(words);
                title.0 = "COPY REPORT".into();
                return;
            };
            title.0 = REVIEW.into();
            #[cfg(target_os = "ios")]
            let done = crate::platform::copy(&words, &main);
            #[cfg(not(target_os = "ios"))]
            let done = clipboard.set_text(words).is_ok();
            told.0 = if done { "Copied. Now paste it into your report." } else { "The clipboard would not take it." }.into();
            sfx.write(Sfx(if done { "buy" } else { "deny" }));
        }
        Some(2) => {
            // Its line takes the place of the preview, and nobody should copy what they cannot see.
            let (mut title, mut preview) = report.into_inner();
            preview.0 = None;
            title.0 = REVIEW.into();
            let done = crate::platform::browse(about::POLICY, &main);
            told.0 = if done { "It opens in your browser.".into() } else { format!("Your browser would not open {}", about::POLICY.trim_start_matches("https://")) };
            sfx.write(Sfx(if done { "buy" } else { "deny" }));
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
        Clear(62.0),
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
        Clear(0.0),
        row(UiRect { top: auto(), bottom: px(18), ..default() }),
        children![
            (
                Node { flex_direction: FlexDirection::Column, row_gap: px(9), width: percent(16), ..default() },
                children![(Readout::Kit, text("", 13.0, IVORY, 1.0), TextLayout::no_wrap()), gauge(Gauge::Shield, (Readout::Shield, label("SHIELD")), TEAL, percent(100)), gauge(Gauge::Hull, label("LIFE"), HONEY, percent(100))],
            ),
            (
                Node { flex_direction: FlexDirection::Column, row_gap: px(9), width: percent(16), ..default() },
                children![(Readout::Fps, text("", 13.0, IVORY, 1.0)), gauge(Gauge::Breath, label("BREATH"), TEAL, percent(100))],
            ),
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

/// Keeps the edges of the display free on a phone, where the camera is cut out of one side, and so many points more on the
/// right for the button of the pause.
#[derive(Component)]
struct Clear(f32);

fn make_way(fingers: Res<Fingers>, scale: Res<UiScale>, mut q: Query<(&Clear, &mut Node)>) {
    if !fingers.on {
        return;
    }
    for (more, mut n) in &mut q {
        let (left, right) = (px(fingers.margin / scale.0), px((fingers.margin + more.0) / scale.0));
        if (n.left, n.right) != (left, right) {
            (n.left, n.right) = (left, right);
        }
    }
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

/// How many frames came in a second, counted anew every half second, so that the number can be read.
#[derive(Default)]
struct Rate {
    frames: u32,
    secs: f32,
    /// 0 until the first half second is over.
    fps: u32,
}

impl Rate {
    fn frame(&mut self, secs: f32) {
        self.frames += 1;
        self.secs += secs;
        if self.secs >= 0.5 {
            *self = Rate { fps: (self.frames as f32 / self.secs).round() as u32, ..default() };
        }
    }
}

fn readouts(time: Res<Time<Real>>, run: Res<Run>, settings: Res<Settings>, boss: Query<&Boss>, mut rate: Local<Rate>, mut q: Query<(&Readout, &mut Text, Option<&mut UiTransform>)>) {
    rate.frame(time.delta_secs());
    for (r, mut t, size) in &mut q {
        // Only what a point is worth moves: it jumps with every near miss.
        if *r == Readout::Nerve
            && let Some(mut u) = size
        {
            u.scale = Vec2::splat(1.0 + 0.15 * run.nerve.glow() + 0.35 * kick(&run));
        }
        let s = match r {
            Readout::Score => {
                let pace = if run.pace() == 1.0 { String::new() } else { format!("   SPEED x{}", run.pace()) };
                // The setting, so that `--god` stays out of the project page's pictures.
                format!("{}{pace}{}", group(run.score), if run.demo() { "   DEMO" } else if settings.god { "   GOD MODE" } else { "" })
            }
            Readout::Nerve => if run.nerve.worth > 1.05 { format!("x{:.1}", run.nerve.worth) } else { String::new() },
            Readout::Cash => format!("{} NECTAR", group(run.cash())),
            Readout::Kit => format!("LIVES {}   BOMBS {}", run.lives(), run.bombs),
            Readout::Shield => match run.shield {
                Shield { on: true, heat, .. } if heat >= 0.75 => "SHIELD HOT",
                Shield { on: true, .. } => "SHIELD",
                Shield { burst: true, .. } => "SHIELD BURST",
                Shield { heat: 0.0, .. } => "SHIELD OFF",
                _ => "SHIELD OFF, COOLING",
            }
            .into(),
            Readout::Fps => if settings.fps && rate.fps > 0 { format!("{} FPS", rate.fps) } else { String::new() },
            Readout::BossName => boss.single().map_or(String::new(), |b| b.name.into()),
        };
        if t.0 != s {
            t.0 = s;
        }
    }
}

fn gauges(
    screen: Res<State<Screen>>,
    run: Res<Run>,
    clock: Res<Clock>,
    boss: Query<&Boss>,
    pieces: Query<&Enemy, With<Piece>>,
    mut panel: Query<&mut Visibility, With<BossPanel>>,
    mut q: Query<(&Gauge, &mut Node, &mut BackgroundColor)>,
) {
    let boss = boss.single().ok();
    panel.iter_mut().for_each(|mut v| {
        // The settings hide it like all the rest, and a boss may be waiting behind them.
        v.set_if_neq(if boss.is_some() && *screen.get() != Screen::Settings { Visibility::Inherited } else { Visibility::Hidden });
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

/// Where a text this high can go: at `home`, or else as little below it as the others allow. `taken` has the top and the height of each of them.
fn free_line(home: f32, high: f32, taken: &[(f32, f32)]) -> f32 {
    let fits = |top: f32| taken.iter().all(|&(t, h)| top >= t + h || top + high <= t);
    taken.iter().map(|&(t, h)| t + h).filter(|&top| top > home).chain([home]).filter(|&top| fits(top)).min_by(f32::total_cmp).unwrap_or(home)
}

fn callouts(mut commands: Commands, time: Res<Time>, opts: Res<Options>, scale: Res<UiScale>, window: Single<&Window>, mut msgs: MessageReader<Toast>, mut q: Query<(Entity, &mut Callout, &mut TextColor, &mut Node)>) {
    // A line and the gap below it, in percent of the window. Letters are larger on a phone.
    let high = |size: f32| size * 1.56 * scale.0 / window.height().max(1.0) * 100.0;
    let mut taken = vec![];
    for (e, mut c, mut col, mut n) in &mut q {
        c.left -= time.delta_secs();
        col.0.set_alpha((c.left * 2.0).clamp(0.0, 1.0));
        let top = n.top.resolve_percent() - 1.6 * time.delta_secs();
        n.top = percent(top);
        if c.left > 0.0 {
            taken.push((top, high(c.size)));
        } else {
            commands.entity(e).despawn();
        }
    }
    // All of them rise equally fast, so whatever is clear of the others now stays clear of them.
    for t in msgs.read().filter(|_| !opts.bare) {
        let (size, home, left) = if t.big { (27.0, 36.0, 2.6) } else { (15.0, 58.0, 1.5) };
        let top = free_line(home, high(size), &taken);
        taken.push((top, high(size)));
        commands.spawn((
            LevelThing,
            Callout { left, size },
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

// --- pause -----------------------------------------------------------------------------

/// What the pause menu offers. There is nothing to equip while the ship is gone or a boss has just fallen, and the demo shops by itself.
fn offers(run: Option<&Run>) -> &'static [&'static str] {
    match run {
        Some(r) if r.demo() => &["RESUME", "SETTINGS", "END THE DEMO"],
        Some(r) if r.can_equip() => &["RESUME", "EQUIP", "SETTINGS", "GIVE UP"],
        _ => &["RESUME", "SETTINGS", "GIVE UP"],
    }
}

fn pause(input: Res<Controls>, screen: Res<State<Screen>>, run: Option<Res<Run>>, scores: Res<Scores>, mut halted: ResMut<Halted>, mut menu: ResMut<Menu>, mut mouse: Mouse, mut sfx: MessageWriter<Sfx>, mut next: ResMut<NextState<Screen>>) {
    match screen.get() {
        Screen::Playing if input.pause => next.set(Screen::Paused),
        Screen::Paused if input.pause => next.set(Screen::Playing),
        Screen::Paused => match menu.choose(&input, &mut mouse, &mut sfx).map(|i| offers(run.as_deref())[i]) {
            Some("RESUME") => next.set(Screen::Playing),
            Some("SETTINGS") => next.set(Screen::Settings),
            Some("EQUIP") => {
                halted.0 = true;
                next.set(Screen::Shop);
            }
            // A good flight gets its place even when it is given up.
            Some(_) => next.set(match run {
                Some(r) if r.cleared() && r.is_last() => Screen::Victory,
                Some(r) if scores.qualify(&r).is_some() => Screen::GameOver,
                Some(r) => regions::home(&r),
                None => Screen::Title,
            }),
            None => {}
        },
        _ => {}
    }
}

fn pause_panel(mut commands: Commands, art: Res<Art>, run: Option<Res<Run>>) {
    let offers = offers(run.as_deref());
    commands.insert_resource(Menu { row: 0, rows: offers.len() });
    commands.spawn((
        Panel,
        overlay(JustifyContent::Center),
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
        children![(card(340.0), children![(text("PAUSED", 26.0, IVORY, 8.0), Node { align_self: AlignSelf::Center, margin: UiRect::bottom(px(10)), ..default() }), menu(offers, 16.0)])],
    )).with_children(|p| {
        let Some(run) = run.filter(|r| !r.gifts.is_empty()) else { return };
        gift::medallions(p, &art, &run);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::{collection::vec, prelude::{Just, ProptestConfig, any, prop_oneof}, proptest, sample::select};

    #[test]
    fn defeat_survives_a_pause_on_the_same_tick() {
        use crate::{boss::BossDown, simulation::{Pending, Phase}, play::{Pickup, tests::{count, encounter, enter}}};
        for (guardian, level, end) in [(true, 0, Screen::Playing), (false, 1, Screen::Gift), (false, REGIONS - 1, Screen::Victory)] {
            for away in [false, true] {
                let mut app = encounter(level, guardian);
                app.init_resource::<Menu>().init_resource::<Halted>().init_resource::<Fingers>()
                    .insert_resource(Scores::load(true, World::Living)).init_resource::<ButtonInput<MouseButton>>()
                    .add_message::<CursorMoved>().add_systems(Update, (pause_when_away, pause));
                let window = app.world_mut().spawn(Window { focused: !away, ..default() }).id();
                app.world_mut().resource_mut::<Controls>().pause = !away;
                // Bosses fall after the death pass on the same tick as a pause or loss of focus.
                app.add_systems(Update, (move |mut down: ResMut<Pending<BossDown>>| {
                    for _ in 0..2 {
                        down.write(BossDown { guardian, pos: Vec2::Y * 7.0 });
                    }
                }).in_set(Phase::Encounters).run_if(run_once));
                app.update();
                app.world_mut().resource_mut::<Controls>().pause = false;
                app.world_mut().get_mut::<Window>(window).unwrap().focused = true;
                for _ in 0..5 {
                    app.update();
                }
                assert_eq!(*app.world().resource::<State<Screen>>().get(), Screen::Paused);
                assert_eq!(app.world().resource::<Run>().score, 1000 * (level as u32 + 1));
                enter(&mut app, Screen::Playing);
                if guardian {
                    assert!(app.world().resource::<Run>().can_equip());
                    assert_eq!(count::<Pickup>(&mut app), 2);
                } else {
                    assert!(app.world().resource::<Progress>().open(World::Living, level, false));
                    assert!(app.world().resource::<Run>().cleared());
                    for _ in 0..125 {
                        app.update();
                    }
                }
                assert_eq!(*app.world().resource::<State<Screen>>().get(), end);
            }
        }
    }

    #[test]
    fn only_a_ship_in_the_air_can_be_equipped() {
        use crate::play::tests::flight;
        let mut app = flight(0);
        let mut run = app.world_mut().resource_mut::<Run>();
        assert!(offers(Some(&run)).contains(&"EQUIP"));
        run.demonstrate();
        assert!(!offers(Some(&run)).contains(&"EQUIP"));
    }

    #[test]
    fn the_frame_rate_is_a_mean_over_half_a_second() {
        let mut r = Rate::default();
        (0..29).for_each(|_| r.frame(1.0 / 60.0));
        assert_eq!(r.fps, 0, "nothing to show yet");
        (0..2).for_each(|_| r.frame(1.0 / 60.0));
        assert_eq!(r.fps, 60);
        // One late frame shows, and is gone from the next number.
        (0..20).for_each(|_| r.frame(1.0 / 60.0));
        r.frame(0.25);
        assert!(r.fps < 40, "{}", r.fps);
        (0..31).for_each(|_| r.frame(1.0 / 60.0));
        assert_eq!(r.fps, 60);
    }

    /// Shows these announcements, each so many frames after the one before, and looks at every frame for two that cross.
    /// None of them may be missing.
    fn announce(height: f32, larger: f32, toasts: &[(usize, bool)]) {
        let mut app = App::new();
        app.init_resource::<Time>().init_resource::<Options>().insert_resource(UiScale(height / 900.0 * larger)).add_message::<Toast>().add_systems(Update, callouts);
        app.world_mut().spawn(Window { resolution: bevy::window::WindowResolution::new((height * 16.0 / 9.0) as u32, height as u32), ..default() });
        let frame = |app: &mut App| {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(1.0 / 60.0));
            app.update();
            let w = app.world_mut();
            let mut lines: Vec<(f32, f32)> = w.query::<(&Node, &TextFont)>().iter(w).map(|(n, f)| {
                let FontSize::Px(size) = f.font_size else { panic!("not in points") };
                // Bevy makes a line a fifth taller than its letters.
                (n.top.resolve_percent(), size * 1.2 * larger / 9.0)
            }).collect();
            lines.sort_by(|a, b| a.0.total_cmp(&b.0));
            assert!(lines.windows(2).all(|l| l[0].0 + l[0].1 <= l[1].0), "{lines:?} after {toasts:?}");
            lines.len()
        };
        for &(wait, big) in toasts {
            (0..wait).for_each(|_| _ = frame(&mut app));
            app.world_mut().write_message(Toast { text: "DONE".into(), big });
        }
        let together = 1 + toasts[1..].iter().rev().take_while(|t| t.0 == 0).count();
        assert!(frame(&mut app) >= together, "{toasts:?}");
        (0..160).for_each(|_| _ = frame(&mut app));
        assert_eq!(frame(&mut app), 0, "all of them go");
    }

    #[test]
    fn a_new_announcement_stays_clear_of_a_younger_one() {
        // The oldest is almost gone when the newest comes, and the one between them is still on its way up.
        announce(720.0, 1.0, &[(0, false), (30, false), (21, false)]);
    }

    #[test]
    fn announcements_go_back_to_the_first_line() {
        assert_eq!(free_line(58.0, 2.6, &[]), 58.0);
        assert_eq!(free_line(58.0, 2.6, &[(58.0, 2.6)]), 60.6);
        assert_eq!(free_line(58.0, 2.6, &[(60.7, 2.6)]), 58.0, "above a younger one");
        assert_eq!(free_line(58.0, 2.6, &[(57.0, 2.6), (61.0, 2.6)]), 61.0 + 2.6, "too narrow between the two");
    }

    proptest! {
        // Each case is a flight of up to twenty seconds.
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn announcements_never_cross(toasts in vec((prop_oneof![Just(0), 1..100usize], any::<bool>()), 1..12), height in select(vec![402.0, 720.0, 1080.0]), larger in select(vec![1.0, 1.9])) {
            announce(height, larger, &toasts);
        }
    }
}
