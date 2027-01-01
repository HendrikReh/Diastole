//! One input snapshot per frame from keyboard, gamepad or the autopilot.

use bevy::{
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
        mouse::AccumulatedMouseMotion,
        touch::TouchInput,
    },
    prelude::*,
    window::{CursorGrabMode, CursorOptions},
};

use crate::{
    Options, Screen, input::Intent,
    bindings::{BOMB, BREATH, Bind, DOWN, FIRE, LEFT, RIGHT, SHIELD, UP},
    boss::{Beam, Boss},
    design::{COLS, HALF_H, HALF_W, circle_vs_box, column_x},
    play::{Enemy, Pickup, Player, Run, Shot, Solid},
    settings::Settings,
    touch::{self, Fingers, Pad},
};

#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct Controls {
    pub flight: Intent,
    // Menu edges, true for one frame.
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub accept: bool,
    pub sell: bool,
    pub back: bool,
    pub pause: bool,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Controls>()
        .add_systems(Update, (hold_cursor, announce))
        .add_systems(PreUpdate, (read.after(bevy::input::InputSystems), autopilot.run_if(in_state(Screen::Playing).and_then(|o: Res<Options>, run: Option<Res<Run>>| run.is_some_and(|r| r.watching(&o))))).chain().in_set(crate::simulation::Phase::Input));
}

/// World units per point the mouse moves, at sensitivity 5.
const MOUSE_REACH: f32 = 0.032;

pub fn read(
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    clicks: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    settings: Res<Settings>,
    screen: Res<State<Screen>>,
    run: Option<Res<Run>>,
    time: Res<Time<Real>>,
    opts: Res<Options>,
    mut pending: Local<Option<Vec<(f32, String)>>>,
    mut out: ResMut<Controls>,
    mut tilt: Local<Vec2>,
    window: Single<Entity, With<Window>>,
    mut typed: MessageWriter<KeyboardInput>,
    fingers: Res<Fingers>,
    mut touched: MessageWriter<TouchInput>,
) {
    use KeyCode::*;
    let hit = |k: &[KeyCode]| keys.any_just_pressed(k.iter().copied());
    let key = |action: usize| settings.keys[action].code;
    // The arrows always fly, next to the keys the player has chosen.
    let axis = |neg: [KeyCode; 2], pos: [KeyCode; 2]| keys.any_pressed(pos) as i8 as f32 - keys.any_pressed(neg) as i8 as f32;
    let mut c = Controls {
        flight: Intent {
            dir: vec2(axis([ArrowLeft, key(LEFT)], [ArrowRight, key(RIGHT)]), axis([ArrowDown, key(DOWN)], [ArrowUp, key(UP)])),
            fire: keys.pressed(key(FIRE)),
            slow: keys.pressed(key(BREATH)),
            bomb: keys.just_pressed(key(BOMB)),
            shield: keys.just_pressed(key(SHIELD)),
            ..default()
        },
        up: hit(&[ArrowUp, key(UP)]),
        down: hit(&[ArrowDown, key(DOWN)]),
        left: hit(&[ArrowLeft, key(LEFT)]),
        right: hit(&[ArrowRight, key(RIGHT)]),
        accept: hit(&[Enter, NumpadEnter, Space]),
        sell: hit(&[Backspace]),
        back: hit(&[Tab]),
        pause: hit(&[Escape]),
    };
    if settings.mouse > 0 && !run.is_some_and(|r| r.demo()) && *screen.get() == Screen::Playing && !opts.unattended() && !fingers.on {
        c.flight.drag = motion.delta * vec2(1.0, -1.0) * MOUSE_REACH * settings.mouse as f32 / 5.0;
        c.flight.fire |= clicks.pressed(MouseButton::Left);
        c.flight.slow |= clicks.pressed(MouseButton::Right);
        c.flight.bomb |= clicks.just_pressed(MouseButton::Middle);
        c.flight.shield |= clicks.any_just_pressed([MouseButton::Back, MouseButton::Forward]);
    }
    if fingers.on {
        let touch = fingers.flight();
        c.flight.drag = touch.drag;
        c.flight.fire |= touch.fire;
        c.flight.slow |= touch.slow;
        c.flight.bomb |= touch.bomb;
        c.flight.shield |= touch.shield;
        c.pause |= fingers.tapped(Pad::Pause);
        c.back |= fingers.tapped(Pad::Back);
    }
    let mut lean = Vec2::ZERO;
    for p in &pads {
        use GamepadButton::*;
        // Either stick flies, for the hand that has no buttons to press.
        let stick = [p.left_stick(), p.right_stick()].into_iter().find(|s| s.length() > 0.18).unwrap_or_default();
        if stick != Vec2::ZERO {
            c.flight.dir = stick;
            lean = stick;
        } else if p.dpad() != Vec2::ZERO {
            c.flight.dir = p.dpad();
        }
        let [fire, bomb, breath, shield] = settings.pad;
        c.flight.fire |= p.pressed(fire);
        c.flight.bomb |= p.just_pressed(bomb);
        c.flight.slow |= p.pressed(breath);
        c.flight.shield |= p.just_pressed(shield);
        c.up |= p.just_pressed(DPadUp);
        c.down |= p.just_pressed(DPadDown);
        c.left |= p.just_pressed(DPadLeft);
        c.right |= p.just_pressed(DPadRight);
        c.accept |= p.just_pressed(South);
        c.sell |= p.just_pressed(West);
        c.back |= p.just_pressed(East);
        c.pause |= p.just_pressed(Start);
    }
    // A push of the stick is one step in a menu.
    const PUSH: f32 = 0.6;
    c.up |= lean.y > PUSH && tilt.y <= PUSH;
    c.down |= lean.y < -PUSH && tilt.y >= -PUSH;
    c.right |= lean.x > PUSH && tilt.x <= PUSH;
    c.left |= lean.x < -PUSH && tilt.x >= -PUSH;
    *tilt = lean;
    let now = time.elapsed_secs();
    // Keep the script on Options so its last press cannot start a ranked flight.
    pending.get_or_insert_with(|| opts.press.clone()).retain(|(at, what)| {
        // While the models still load, nobody would hear it.
        if *at > now || *screen.get() == Screen::Loading {
            return true;
        }
        if !press(&mut c, what) {
            if let Some(finger) = touch::script(what, *window) {
                touched.write_batch(finger);
            } else if let Some(k) = Bind::read(what) {
                // Any other key goes in where the real ones do, to try out assigning it.
                typed.write(KeyboardInput { key_code: k.code, logical_key: Key::Dead(None), state: ButtonState::Pressed, text: None, repeat: false, window: *window });
            }
        }
        false
    });
    *out = c;
}

/// What a script can press by its meaning, whatever key has it.
fn press(c: &mut Controls, what: &str) -> bool {
    *match what {
        "up" => &mut c.up,
        "down" => &mut c.down,
        "left" => &mut c.left,
        "right" => &mut c.right,
        "accept" => &mut c.accept,
        "sell" => &mut c.sell,
        "back" => &mut c.back,
        "pause" => &mut c.pause,
        "bomb" => &mut c.flight.bomb,
        "shield" => &mut c.flight.shield,
        _ => return false,
    } = true;
    true
}

/// Whether `--press` knows this: a meaning, a finger or a key.
pub fn pressable(what: &str) -> bool {
    press(&mut Controls::default(), what) || touch::script(what, Entity::PLACEHOLDER).is_some() || Bind::read(what).is_some()
}

/// Plays the game for the demo and for unattended test runs: scores a
/// handful of nearby positions by danger, line of fire and loot.
pub(crate) fn autopilot(
    mut out: ResMut<Controls>,
    opts: Res<Options>,
    run: Res<Run>,
    player: Query<&Transform, With<Player>>,
    shots: Query<(&Transform, &Shot)>,
    enemies: Query<(&Transform, &Enemy)>,
    solids: Query<(&Transform, &Solid)>,
    loot: Query<&Transform, With<Pickup>>,
    beams: Query<&Beam>,
    boss: Query<&Boss>,
) {
    let out = &mut out.flight;
    *out = default();
    let Ok(t) = player.single() else { return };
    let source = boss.single().map_or(Vec2::ZERO, Boss::at);
    let me = t.translation.truncate();
    let speed = run.speed();
    let blocked = |p: Vec2| {
        solids.iter().any(|(st, s)| s.active && circle_vs_box(p, 0.8, st.translation.truncate(), s.half).is_some())
    };
    // Which column stays open for longest ahead of us?
    let clear = |col: usize| {
        let x = column_x(col);
        (0..12).take_while(|i| !blocked(vec2(x, me.y + 1.0 + *i as f32 * 1.6))).count() as f32
    };
    let lane = (0..COLS)
        .max_by(|a, b| (clear(*a) - (column_x(*a) - me.x).abs() * 0.12).total_cmp(&(clear(*b) - (column_x(*b) - me.x).abs() * 0.12)))
        .map_or(0.0, column_x);
    let tight = (0..12).any(|i| blocked(vec2(me.x, me.y + 1.0 + i as f32)));

    // Every candidate must add its floating-point penalties in the same order.
    let mut threats: Vec<_> = shots.iter().filter(|(_, s)| s.foe).collect();
    threats.sort_unstable_by(|a, b| crate::play::trajectory(*a, *b));
    let mut bodies: Vec<_> = enemies.iter().collect();
    bodies.sort_unstable_by_key(|(_, e)| e.order);
    let mut rays: Vec<_> = beams.iter().collect();
    rays.sort_unstable_by_key(|r| r.geometry(source));
    let score = |dir: Vec2| {
        let mut s = 0.0;
        for step in [0.12, 0.28, 0.5] {
            let p = me + dir * speed * step;
            if p.x.abs() > HALF_W - 1.0 || p.y < -HALF_H + 1.2 || p.y > 2.0 {
                s -= 14.0;
            }
            if blocked(p) {
                s -= 26.0;
            }
            for (st, sh) in &threats {
                let d = (st.translation.truncate() + sh.vel * step).distance(p);
                s -= 30.0 * (if opts.bold { 1.05 } else { 1.7 } - d).max(0.0);
                s += if opts.bold { 4.0 * (1.0 - (d - 1.4).abs() * 0.8).max(0.0) } else { 0.0 };
            }
            for gap in rays.iter().filter_map(|b| b.gap(source, p)) {
                s -= 24.0 * (1.9 - gap).max(0.0);
            }
            for (et, e) in &bodies {
                let d = et.translation.truncate().distance(p) - e.radius;
                s -= 18.0 * (2.4 - d).max(0.0);
            }
        }
        let p = me + dir * speed * 0.3;
        let aim = enemies
            .iter()
            .filter(|(et, e)| !e.armored && et.translation.y > p.y + 1.0 && et.translation.y < HALF_H)
            .map(|(et, _)| (et.translation.x - p.x).abs())
            .fold(26.0, f32::min);
        let treat = loot
            .iter()
            .filter(|l| l.translation.y < 5.0 && l.translation.y > -HALF_H + 1.0)
            .map(|l| l.translation.truncate().distance(p))
            .fold(20.0, f32::min);
        s -= aim * 0.55 + treat * 0.5 + (p.y + 7.5).abs() * 0.35;
        if tight {
            s -= (p.x - lane).abs() * 4.0;
        }
        s
    };
    let best = (0..16)
        .map(|i| Vec2::from_angle(i as f32 / 16.0 * std::f32::consts::TAU))
        .chain([Vec2::ZERO])
        .max_by(|a, b| score(*a).total_cmp(&score(*b)))
        .unwrap_or_default();
    let near = threats.iter().filter(|(st, _)| st.translation.truncate().distance(me) < 3.4).count();
    out.dir = best;
    out.fire = true;
    out.slow = near >= 3 && run.breath > 0.4;
    // Bombs are for being cornered.
    out.bomb = near >= 5 && run.bombs > 0;
    // The shield cools while nothing comes this way.
    let s = run.shield;
    let calm = !threats.iter().any(|(st, _)| st.translation.truncate().distance(me) < 7.0);
    out.shield = if opts.bold { s.on } else if s.on { calm && s.heat > 0.3 } else { !s.burst && (s.heat == 0.0 || !calm) };
}

/// In flight the mouse belongs to the ship. In menus it is a pointer again.
fn hold_cursor(settings: Res<Settings>, screen: Res<State<Screen>>, run: Option<Res<Run>>, opts: Res<Options>, fingers: Res<Fingers>, window: Single<(&Window, &mut CursorOptions)>) {
    let (window, mut cursor) = window.into_inner();
    let hold = settings.mouse > 0 && !run.is_some_and(|r| r.demo()) && window.focused && *screen.get() == Screen::Playing && !opts.unattended() && !fingers.on;
    let mode = if hold { CursorGrabMode::Locked } else { CursorGrabMode::None };
    if cursor.grab_mode != mode {
        cursor.grab_mode = mode;
        cursor.visible = !hold;
    }
}

fn announce(new: Query<&Name, Added<Gamepad>>) {
    new.iter().for_each(|n| info!("controller: {n}"));
}
