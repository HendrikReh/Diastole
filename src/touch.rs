//! Fingers on a screen: one flies the ship, the others press the buttons drawn for them, and in menus a finger is the mouse.

use bevy::{
    ecs::system::NonSendMarker,
    input::{
        mouse::MouseButtonInput,
        touch::{TouchInput, TouchPhase},
    },
    prelude::*,
    window::{AppLifecycle, PrimaryWindow},
    winit::WINIT_WINDOWS,
};

use crate::{
    Options, Screen,
    art::Art,
    play::Run,
    scene::{CAM_Z, view},
    scores::Scores,
    settings::Settings,
    ui::{GLASS, HONEY, IVORY, LINE, RUBY, TEAL, text},
};

/// How many times as far as the finger the ship flies, at sensitivity 5. A thumb is short and must not cover the ship.
const REACH: f32 = 1.5;
/// Points between the edge of the screen and the buttons where nothing is cut out of it.
const EDGE: f32 = 16.0;
/// What the camera takes away on both sides of an iPhone lying on its side, for trying that out on a Mac.
const NOTCH: f32 = 62.0;
/// Fingers are thick: this far beside a button still counts.
const SLACK: f32 = 7.0;

/// What is drawn on the screen for a finger to press.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pad {
    /// Works as long as it is held.
    Breath,
    Bomb,
    Shield,
    Pause,
    Back,
}

impl Pad {
    /// The middle and the radius of a button in points. They stand above each other beside the field, clear of the camera.
    fn spot(self, size: Vec2, margin: f32) -> (Vec2, f32) {
        let r = match self {
            Pad::Breath => 32.0,
            Pad::Bomb | Pad::Shield => 27.0,
            Pad::Pause | Pad::Back => 22.0,
        };
        let y = match self {
            Pad::Breath => size.y - 78.0,
            Pad::Bomb => size.y - 150.0,
            Pad::Shield => size.y - 218.0,
            Pad::Pause | Pad::Back => 30.0,
        };
        // Seen from the thumb they form one column, so their middles line up.
        let side = margin + 32.0;
        (vec2(if self == Pad::Back { side } else { size.x - side }, y), r)
    }

    fn at(point: Vec2, pads: &[Pad], size: Vec2, margin: f32) -> Option<Pad> {
        let far = |p: &Pad| {
            let (middle, r) = p.spot(size, margin);
            middle.distance(point) - r
        };
        pads.iter().copied().filter(|p| far(p) < SLACK).min_by(|a, b| far(a).total_cmp(&far(b)))
    }
}

/// The buttons that a screen needs because nothing else on it does the same.
fn pads(screen: Screen, run: Option<&Run>) -> &'static [Pad] {
    match screen {
        Screen::Playing if run.is_some_and(|r| r.demo()) => &[Pad::Pause],
        Screen::Playing => &[Pad::Breath, Pad::Bomb, Pad::Shield, Pad::Pause],
        Screen::Ships => &[Pad::Back],
        _ => &[],
    }
}

/// What a finger does is settled when it goes down.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Does {
    Fly,
    Point,
    Press(Pad),
    /// The screen it went down on is gone.
    Nothing,
}

struct Held {
    id: u64,
    at: Vec2,
    does: Does,
}

/// What the finger does with the button of the mouse it stands for.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Button {
    Down,
    Up,
    /// Down and up again.
    Click,
}

#[derive(Resource, Default)]
pub struct Fingers {
    /// Whether the player has a screen to touch: on an iPhone, or with `--touch`.
    pub on: bool,
    /// Points to keep free on the left and on the right.
    pub margin: f32,
    held: Vec<Held>,
    /// Where the finger points in a menu, in points.
    at: Option<Vec2>,
    pub moved: bool,
    /// How far the ship is asked to move in this frame, in units of the world.
    pub pull: Vec2,
    tapped: Vec<Pad>,
}

impl Fingers {
    /// Where the mouse is, in pixels, or the finger that stands for it.
    pub fn pointer(&self, window: &Window) -> Option<Vec2> {
        if self.on { self.at.map(|p| p * window.scale_factor()) } else { window.physical_cursor_position() }
    }

    pub fn tapped(&self, pad: Pad) -> bool {
        self.tapped.contains(&pad)
    }

    pub fn holds(&self, pad: Pad) -> bool {
        self.held.iter().any(|h| h.does == Does::Press(pad))
    }

    /// The ship fires as long as a finger flies it.
    pub fn flies(&self) -> bool {
        self.held.iter().any(|h| h.does == Does::Fly)
    }

    pub fn flight(&self) -> crate::input::Intent {
        crate::input::Intent {
            drag: self.pull, fire: self.flies(), slow: self.holds(Pad::Breath),
            bomb: self.tapped(Pad::Bomb), shield: self.tapped(Pad::Shield), ..default()
        }
    }

    fn point(&mut self, at: Vec2) {
        self.at = Some(at);
        self.moved = true;
    }

    /// Follows one finger, and says what becomes of the mouse button. `way` is how far it moved to fly.
    fn follow(&mut self, phase: TouchPhase, id: u64, at: Vec2, size: Vec2, pads: &[Pad], screen: Screen, way: &mut Vec2) -> Option<Button> {
        // Cards are read before they are taken, so a finger only counts when it lifts. The scales of the settings are pulled.
        // In all other menus the cursor follows the finger, and lifting it chooses: the lines are thinner than a finger.
        let cards = matches!(screen, Screen::Shop | Screen::Gift | Screen::Ships);
        let pulls = screen == Screen::Settings;
        let old = self.held.iter().position(|h| h.id == id);
        match phase {
            TouchPhase::Started => {
                if let Some(i) = old {
                    self.held.remove(i);
                }
                let does = match Pad::at(at, pads, size, self.margin) {
                    Some(pad) => {
                        self.tapped.push(pad);
                        Does::Press(pad)
                    }
                    None if screen == Screen::Playing => Does::Fly,
                    None => Does::Point,
                };
                self.held.push(Held { id, at, does });
                if does == Does::Point && !cards {
                    self.point(at);
                    return pulls.then_some(Button::Down);
                }
            }
            TouchPhase::Moved => {
                // Of two thumbs, the one that came first flies.
                let first = self.held.iter().position(|h| h.does == Does::Fly);
                let i = old?;
                let by = at - self.held[i].at;
                self.held[i].at = at;
                match self.held[i].does {
                    // Whoever cannot wait has a thumb on the screen before the flight begins.
                    Does::Nothing if screen == Screen::Playing && first.is_none() => self.held[i].does = Does::Fly,
                    Does::Fly if first == Some(i) => *way += by,
                    Does::Point if !cards => self.point(at),
                    _ => {}
                }
            }
            TouchPhase::Ended | TouchPhase::Canceled => {
                let held = self.held.remove(old?);
                if held.does == Does::Point {
                    if phase == TouchPhase::Canceled {
                        return pulls.then_some(Button::Up);
                    }
                    self.point(at);
                    return Some(if pulls { Button::Up } else { Button::Click });
                }
            }
        }
        None
    }
}

pub fn plugin(app: &mut App) {
    let on = cfg!(target_os = "ios") || app.world().get_resource::<Options>().is_some_and(|o| o.touch);
    app.insert_resource(Fingers { on, margin: if on { NOTCH } else { 0.0 }, ..default() });
    if on {
        app.add_systems(PreUpdate, (pretend, feel).chain().after(bevy::input::InputSystems).before(crate::controls::read)).add_systems(Update, (margins, keyboard, rest, draw, lay).chain());
    }
}

/// On a Mac the mouse is the finger, unless the game plays by itself: then it belongs to somebody who is working.
fn pretend(opts: Res<Options>, mut buttons: MessageReader<MouseButtonInput>, window: Single<(Entity, &Window)>, mut clicks: ResMut<ButtonInput<MouseButton>>, mut touch: MessageWriter<TouchInput>, mut was: Local<Option<Vec2>>) {
    if opts.unattended() {
        clicks.reset(MouseButton::Left);
        buttons.clear();
        return;
    }
    let (window, w) = *window;
    let mut tell = |phase, position| {
        touch.write(TouchInput { phase, position, window, force: None, id: 0 });
    };
    for b in buttons.read().filter(|b| b.button == MouseButton::Left) {
        clicks.reset(MouseButton::Left);
        if b.state.is_pressed() {
            *was = w.cursor_position();
            was.iter().for_each(|at| tell(TouchPhase::Started, *at));
        } else if let Some(at) = was.take() {
            tell(TouchPhase::Ended, at);
        }
    }
    if let (Some(at), Some(now)) = (*was, w.cursor_position())
        && at != now
    {
        *was = Some(now);
        tell(TouchPhase::Moved, now);
    }
}

fn feel(
    mut touches: MessageReader<TouchInput>,
    window: Single<&Window>,
    screen: Res<State<Screen>>,
    run: Option<Res<Run>>,
    settings: Res<Settings>,
    mut clicks: ResMut<ButtonInput<MouseButton>>,
    mut fingers: ResMut<Fingers>,
    mut was: Local<Screen>,
) {
    let screen = *screen.get();
    fingers.moved = false;
    fingers.tapped.clear();
    if *was != screen {
        *was = screen;
        fingers.held.iter_mut().for_each(|h| h.does = Does::Nothing);
        fingers.at = None;
        clicks.release(MouseButton::Left);
    }
    let size = window.size();
    let pads = pads(screen, run.as_deref());
    let mut way = Vec2::ZERO;
    for t in touches.read() {
        match fingers.follow(t.phase, t.id, t.position, size, pads, screen, &mut way) {
            Some(Button::Down) => clicks.press(MouseButton::Left),
            Some(Button::Up) => clicks.release(MouseButton::Left),
            Some(Button::Click) => {
                clicks.press(MouseButton::Left);
                clicks.release(MouseButton::Left);
            }
            None => {}
        }
    }
    let unit = 2.0 * view(size.x / size.y.max(1.0), CAM_Z).y / size.y.max(1.0);
    fingers.pull = way * vec2(1.0, -1.0) * unit * REACH * settings.mouse.max(1) as f32 / 5.0;
}

/// A finger for test runs: `tap@437x200`, or `down@`, `move@` and `up@` for one that stays.
pub fn script(what: &str, window: Entity) -> Option<Vec<TouchInput>> {
    let (verb, at) = what.split_once('@')?;
    let (x, y) = at.split_once('x')?;
    let position = Some(vec2(x.parse().ok()?, y.parse().ok()?)).filter(|p| p.is_finite())?;
    let (id, phases): (u64, &[TouchPhase]) = match verb {
        "tap" => (2, &[TouchPhase::Started, TouchPhase::Ended]),
        "down" => (1, &[TouchPhase::Started]),
        "move" => (1, &[TouchPhase::Moved]),
        "up" => (1, &[TouchPhase::Ended]),
        _ => return None,
    };
    Some(phases.iter().map(|&phase| TouchInput { phase, position, window, force: None, id }).collect())
}

/// iOS knows what the camera and the round corners leave free, but only once the window has turned on its side.
fn margins(window: Single<Entity, With<PrimaryWindow>>, mut fingers: ResMut<Fingers>, _main: NonSendMarker) {
    if !cfg!(target_os = "ios") {
        return;
    }
    let free = WINIT_WINDOWS.with_borrow(|all| {
        let w = all.get_window(*window)?;
        let (left, inner, outer) = (w.inner_position().ok()?.x as f32, w.inner_size().width as f32, w.outer_size().width as f32);
        Some(left.max(outer - left - inner) / w.scale_factor() as f32)
    });
    let margin = free.unwrap_or(0.0).max(EDGE);
    if fingers.margin != margin {
        info!("margins: {margin} points");
        fingers.margin = margin;
    }
}

/// The keyboard of the phone comes up while a flight gets its name.
fn keyboard(scores: Res<Scores>, mut window: Single<&mut Window, With<PrimaryWindow>>) {
    if cfg!(target_os = "ios") && window.ime_enabled != scores.typing() {
        window.ime_enabled = scores.typing();
    }
}

/// A call or the home screen interrupts the flight. Not every one of these arrives before the game stands still, but then
/// the next one does before it goes on.
fn rest(mut life: MessageReader<AppLifecycle>, screen: Res<State<Screen>>, mut next: ResMut<NextState<Screen>>) {
    let away = life.read().filter(|l| matches!(l, AppLifecycle::WillSuspend | AppLifecycle::Suspended | AppLifecycle::WillResume)).count() > 0;
    if away && *screen.get() == Screen::Playing {
        next.set(Screen::Paused);
    }
}

/// How many bombs are left, on their button.
#[derive(Component)]
struct Count;

fn draw(mut commands: Commands, art: Option<Res<Art>>, opts: Res<Options>, screen: Res<State<Screen>>, run: Option<Res<Run>>, old: Query<(Entity, &Pad)>) {
    let Some(art) = art else { return };
    let want = if opts.bare { &[] } else { pads(*screen.get(), run.as_deref()) };
    if old.iter().len() == want.len() && old.iter().all(|(_, p)| want.contains(p)) {
        return;
    }
    old.iter().for_each(|(e, _)| commands.entity(e).despawn());
    for pad in want {
        let mut button = commands.spawn((
            *pad,
            GlobalZIndex(4),
            Node { position_type: PositionType::Absolute, border: UiRect::all(px(2)), border_radius: BorderRadius::MAX, align_items: AlignItems::Center, justify_content: JustifyContent::Center, column_gap: percent(12), ..default() },
            BackgroundColor(GLASS),
            BorderColor::all(LINE),
        ));
        button.with_children(|b| match pad {
            Pad::Pause => {
                for _ in 0..2 {
                    b.spawn((Node { width: percent(11), height: percent(38), border_radius: BorderRadius::MAX, ..default() }, BackgroundColor(IVORY)));
                }
            }
            Pad::Back => {
                b.spawn(text("<", 26.0, IVORY, 0.0));
            }
            _ => {
                let picture = match pad {
                    Pad::Breath => "breath",
                    Pad::Bomb => "bomb",
                    _ => "husk",
                };
                b.spawn((ImageNode::new(art.picture(picture)), Node { width: percent(78), height: percent(78), ..default() }));
                if *pad == Pad::Bomb {
                    b.spawn((Count, text("", 15.0, IVORY, 0.0), Node { position_type: PositionType::Absolute, right: percent(8), bottom: percent(2), ..default() }));
                }
            }
        });
    }
}

/// Puts the buttons where the thumb is and shows what they can do.
fn lay(window: Single<&Window>, scale: Res<UiScale>, fingers: Res<Fingers>, run: Option<Res<Run>>, mut pads: Query<(&Pad, &mut Node, &mut BorderColor, &mut BackgroundColor)>, mut count: Query<&mut Text, With<Count>>) {
    for (pad, mut node, mut rim, mut back) in &mut pads {
        let (middle, r) = pad.spot(window.size(), fingers.margin);
        let (corner, wide) = ((middle - r) / scale.0, px(2.0 * r / scale.0));
        if (node.left, node.top, node.width) != (px(corner.x), px(corner.y), wide) {
            (node.left, node.top, node.width, node.height) = (px(corner.x), px(corner.y), wide, wide);
        }
        let color = match (pad, run.as_deref()) {
            (Pad::Breath, Some(r)) => if r.breath > 0.3 { TEAL } else { RUBY },
            (Pad::Bomb, Some(r)) => if r.bombs > 0 { HONEY } else { LINE },
            (Pad::Shield, Some(r)) => if r.shield.burst { RUBY } else if r.shield.on { TEAL } else { LINE },
            _ => LINE,
        };
        rim.set_if_neq(BorderColor::all(color));
        back.set_if_neq(BackgroundColor(if fingers.holds(*pad) { color.with_alpha(0.45) } else { GLASS.with_alpha(0.5) }));
    }
    if let (Ok(mut t), Some(run)) = (count.single_mut(), run) {
        t.set_if_neq(Text(run.bombs.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONE: Vec2 = vec2(874.0, 402.0);
    const FLIGHT: [Pad; 4] = [Pad::Breath, Pad::Bomb, Pad::Shield, Pad::Pause];

    fn phone() -> Fingers {
        Fingers { on: true, margin: NOTCH, ..default() }
    }

    #[test]
    fn buttons_are_large_enough_and_apart_on_every_iphone() {
        // From the smallest screen that still runs this iOS to the largest, with what the camera takes away.
        for (w, h, margin) in [(667.0, 375.0, EDGE), (812.0, 375.0, 50.0), (852.0, 393.0, 59.0), (874.0, 402.0, 62.0), (956.0, 440.0, 62.0)] {
            let size = vec2(w, h);
            for (i, a) in FLIGHT.iter().enumerate() {
                let (at, r) = a.spot(size, margin);
                assert!(r >= 22.0, "{a:?} is smaller than a fingertip");
                assert!(at.x + r <= w - margin + 0.1 && at.y - r >= 0.0 && at.y + r <= h, "{a:?} leaves the screen of {size}");
                for b in &FLIGHT[i + 1..] {
                    let (there, s) = b.spot(size, margin);
                    assert!(at.distance(there) > r + s + 6.0, "{a:?} touches {b:?} on {size}");
                }
            }
        }
    }

    #[test]
    fn one_finger_flies_while_another_holds_a_button() {
        let (mut f, mut way) = (phone(), Vec2::ZERO);
        let (breath, _) = Pad::Breath.spot(PHONE, NOTCH);
        let mut go = |f: &mut Fingers, phase, id, at| f.follow(phase, id, at, PHONE, &FLIGHT, Screen::Playing, &mut way);
        go(&mut f, TouchPhase::Started, 1, vec2(200.0, 300.0));
        go(&mut f, TouchPhase::Started, 2, breath);
        assert!(f.flies() && f.holds(Pad::Breath) && f.tapped(Pad::Breath));
        assert_eq!(f.flight(), crate::input::Intent { fire: true, slow: true, ..default() });
        go(&mut f, TouchPhase::Moved, 1, vec2(230.0, 290.0));
        // The thumb on the button trembles, and a third finger rests on the screen. Neither moves the ship.
        go(&mut f, TouchPhase::Moved, 2, breath + 5.0);
        go(&mut f, TouchPhase::Started, 3, vec2(500.0, 300.0));
        go(&mut f, TouchPhase::Moved, 3, vec2(400.0, 300.0));
        go(&mut f, TouchPhase::Ended, 2, breath);
        assert!(f.flies() && !f.holds(Pad::Breath));
        assert_eq!(way, vec2(30.0, -10.0));
    }

    #[test]
    fn a_finger_that_was_there_before_the_flight_takes_the_ship() {
        let (mut f, mut way) = (phone(), Vec2::ZERO);
        f.held.push(Held { id: 1, at: vec2(200.0, 300.0), does: Does::Nothing });
        f.follow(TouchPhase::Moved, 1, vec2(210.0, 300.0), PHONE, &FLIGHT, Screen::Shop, &mut way);
        assert!(!f.flies());
        f.follow(TouchPhase::Moved, 1, vec2(220.0, 300.0), PHONE, &FLIGHT, Screen::Playing, &mut way);
        f.follow(TouchPhase::Moved, 1, vec2(235.0, 300.0), PHONE, &FLIGHT, Screen::Playing, &mut way);
        assert!(f.flies());
        assert_eq!(way, vec2(15.0, 0.0));
    }

    #[test]
    fn lifting_a_finger_chooses_in_menus() {
        let (mut f, mut way) = (phone(), Vec2::ZERO);
        let mut go = |f: &mut Fingers, phase, y: f32, screen| f.follow(phase, 1, vec2(437.0, y), PHONE, &[], screen, &mut way);
        assert_eq!(go(&mut f, TouchPhase::Started, 250.0, Screen::Title), None);
        assert_eq!(f.at, Some(vec2(437.0, 250.0)), "the cursor shows where the finger is");
        assert_eq!(go(&mut f, TouchPhase::Moved, 270.0, Screen::Title), None);
        assert_eq!(go(&mut f, TouchPhase::Ended, 270.0, Screen::Title), Some(Button::Click));
        // A scale in the settings is taken hold of and pulled.
        assert_eq!(go(&mut f, TouchPhase::Started, 100.0, Screen::Settings), Some(Button::Down));
        assert_eq!(go(&mut f, TouchPhase::Ended, 100.0, Screen::Settings), Some(Button::Up));
        // A card does not notice a finger before it lifts.
        f.at = None;
        assert_eq!(go(&mut f, TouchPhase::Started, 100.0, Screen::Shop), None);
        assert_eq!(f.at, None);
        assert_eq!(go(&mut f, TouchPhase::Ended, 100.0, Screen::Shop), Some(Button::Click));
        // A call takes the finger away. That chooses nothing.
        go(&mut f, TouchPhase::Started, 100.0, Screen::Title);
        assert_eq!(go(&mut f, TouchPhase::Canceled, 100.0, Screen::Title), None);
    }

    #[test]
    fn test_runs_can_touch() {
        let tap = script("tap@437x200.5", Entity::PLACEHOLDER).unwrap();
        assert_eq!(tap.len(), 2);
        assert_eq!(tap[0].position, vec2(437.0, 200.5));
        assert!(script("accept", Entity::PLACEHOLDER).is_none() && script("tap@here", Entity::PLACEHOLDER).is_none());
    }
}
