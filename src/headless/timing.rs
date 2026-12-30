//! Test-only comparison of variable flight updates with bounded 60 Hz updates and interpolated poses.

use std::{collections::HashMap, hint::black_box, time::Instant};

use super::*;
use crate::{design::{Cue, Kind}, input::{Buffer, Intent}, play::{Enemy, Player, Shot}, settings::SPEEDS, world::World as Campaign};

// Count nanoseconds times integer percent times Hz. One tick is exact even at 75% speed.
const TICK: u64 = 100 * 1_000_000_000;
const LIMIT: u64 = 4;
const BREAK: Duration = Duration::from_millis(250);

#[derive(Default)]
struct Budget {
    remainder: u64,
    dropped: u64,
    suspended: bool,
}

impl Budget {
    fn schedule(&mut self, elapsed: Duration, speed: u8, focused: bool) -> u64 {
        if !focused || elapsed >= BREAK {
            self.suspended = true;
            self.remainder = 0;
        }
        if self.suspended {
            return 0;
        }
        self.remainder += elapsed.as_nanos() as u64 * u64::from(speed) * 60;
        let due = self.remainder / TICK;
        self.remainder %= TICK;
        self.dropped += due.saturating_sub(LIMIT);
        due.min(LIMIT)
    }

    fn alpha(&self) -> f32 {
        self.remainder as f32 / TICK as f32
    }
}

type Actors = Or<(With<Player>, With<Enemy>, With<Shot>)>;

/// Keep the last two completed states. A newly spawned entity has no path from its predecessor.
#[derive(Default)]
struct Poses {
    previous: HashMap<Entity, Transform>,
    current: HashMap<Entity, Transform>,
}

impl Poses {
    fn capture(&mut self, world: &mut World) {
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
        self.current.extend(world.query_filtered::<(Entity, &Transform), Actors>().iter(world).map(|(e, t)| (e, *t)));
    }

    fn visual(&self, entity: Entity, alpha: f32) -> Option<Transform> {
        let now = self.current.get(&entity)?;
        let old = self.previous.get(&entity).unwrap_or(now);
        Some(Transform {
            translation: old.translation.lerp(now.translation, alpha),
            rotation: old.rotation.slerp(now.rotation, alpha),
            scale: old.scale.lerp(now.scale, alpha),
        })
    }
}

fn scenario(world: Campaign, speed: u8, at: Option<Cue>) -> App {
    let mut app = flight(Options {
        demo: true, god: true, seed: Some(44), world: Some(world), level: world.regions() - 1, at, warp: 1.0, ..default()
    });
    app.world_mut().resource_mut::<Settings>().speed = speed;
    app
}

fn command(input: Intent) -> Frame {
    Frame { tick: 0, nanos: 0, input, pause: false, choice: Choice::None, checkpoint: None }
}

#[derive(Default)]
struct Fixed {
    budget: Budget,
    inputs: Buffer,
    poses: Poses,
    steps: u64,
}

impl Fixed {
    fn frame(&mut self, app: &mut App, elapsed: Duration, input: Intent, focused: bool) -> u64 {
        let speed = app.world().resource::<Settings>().speed;
        let due = self.budget.schedule(elapsed, speed, focused);
        if self.budget.suspended {
            self.inputs = default();
            self.poses = default();
            return 0;
        }
        self.inputs.sample(input);
        // The game's tick system already applies speed. Supply the wall duration of one game tick.
        let dt = Duration::from_secs_f64(100.0 / (60.0 * f64::from(speed)));
        for i in 0..due {
            let frame = command(self.inputs.take());
            assert_eq!(advance_by(app, dt, false, Some(&frame)), Screen::Playing, "trace crossed a menu");
            self.steps += 1;
            if due - i <= 2 {
                self.poses.capture(app.world_mut());
            }
        }
        due
    }

    fn resume(&mut self) {
        self.budget.suspended = false;
    }
}

const DISPLAY: Duration = Duration::from_nanos(16_666_667);

#[test]
fn every_speed_keeps_game_time_and_bounds_catch_up_after_stalls() {
    for speed in SPEEDS {
        let mut budget = Budget::default();
        let ticks: u64 = (0..60).map(|_| budget.schedule(DISPLAY, speed, true)).sum();
        assert_eq!(ticks, 60 * u64::from(speed) / 100);
        assert_eq!(budget.dropped, 0);
        let due = budget.schedule(Duration::from_millis(200), speed, true);
        assert_eq!(due, LIMIT);
        assert_eq!(budget.dropped, ticks / 5 - LIMIT);
        assert_eq!(budget.schedule(Duration::ZERO, speed, true), 0);
        assert_eq!(budget.schedule(BREAK, speed, true), 0);
        assert!(budget.suspended);
        assert_eq!(budget.schedule(DISPLAY, speed, true), 0);
    }
}

#[test]
fn a_press_between_updates_is_consumed_once_on_the_next_tick() {
    let mut app = scenario(Campaign::Bionic, 100, None);
    let mut fixed = Fixed::default();
    fixed.frame(&mut app, DISPLAY, default(), true);
    let half = Duration::from_nanos(8_333_334);
    let start = app.world().resource::<Run>().bombs;
    assert_eq!(fixed.frame(&mut app, half, Intent { bomb: true, drag: Vec2::X, ..default() }, true), 0);
    assert_eq!(fixed.frame(&mut app, half, Intent { drag: Vec2::Y, ..default() }, true), 1);
    assert_eq!(app.world().resource::<Intent>().drag, Vec2::ONE);
    assert_eq!(fixed.frame(&mut app, DISPLAY, default(), true), 1);
    assert_eq!(app.world().resource::<Run>().bombs, start - 1);
    assert_eq!(*app.world().resource::<Intent>(), Intent::default());
}

#[test]
fn breath_hush_and_presses_survive_substeps_but_focus_debt_does_not() {
    let mut app = scenario(Campaign::Living, 200, None);
    let mut fixed = Fixed::default();
    let hold = Intent { slow: true, fire: true, ..default() };
    fixed.frame(&mut app, DISPLAY, hold, true);
    let bombs = app.world().resource::<Run>().bombs;
    assert_eq!(fixed.frame(&mut app, Duration::from_millis(100), Intent { bomb: true, ..hold }, true), LIMIT);
    assert_eq!(app.world().resource::<Run>().bombs, bombs - 1);
    let c = app.world().resource::<Clock>();
    assert!(c.want_slow && c.dt < c.real && (c.real - 1.0 / 60.0).abs() < 1e-7);
    app.world_mut().resource_mut::<Clock>().hush = 1.5;
    let before = replay::checkpoint(app.world_mut(), &DefaultHasher::new());
    fixed.frame(&mut app, Duration::from_millis(2), Intent { bomb: true, ..default() }, true);
    fixed.frame(&mut app, DISPLAY, hold, false);
    fixed.frame(&mut app, Duration::from_secs(12), hold, true);
    assert_eq!(replay::checkpoint(app.world_mut(), &DefaultHasher::new()), before);
    fixed.resume();
    assert_eq!(fixed.frame(&mut app, DISPLAY, default(), true), 2);
    assert_eq!(app.world().resource::<Run>().bombs, bombs - 1);
    let c = app.world().resource::<Clock>();
    assert!((c.hush - (1.5 - 2.0 / 60.0)).abs() < 1e-6 && c.dt < c.real);
}

#[test]
fn interpolation_is_visual_only_and_never_blends_a_replacement_ship() {
    let mut world = World::new();
    let mut poses = Poses::default();
    let e = world.spawn((Player::default(), Transform::default())).id();
    poses.capture(&mut world);
    let now = Transform::from_xyz(8.0, 0.0, 0.0).with_scale(Vec3::splat(2.0)).with_rotation(Quat::from_rotation_z(1.0));
    *world.get_mut::<Transform>(e).unwrap() = now;
    poses.capture(&mut world);
    let visual = poses.visual(e, 0.25).unwrap();
    assert_eq!((visual.translation.x, visual.scale.x), (2.0, 1.25));
    assert!(visual.rotation.abs_diff_eq(Quat::from_rotation_z(0.25), 1e-5));
    assert_eq!(world.get::<Transform>(e).unwrap(), &now);
    world.despawn(e);
    let replacement = world.spawn((Player::default(), Transform::default())).id();
    poses.capture(&mut world);
    assert!(poses.visual(e, 0.5).is_none());
    assert_eq!(poses.visual(replacement, 0.5).unwrap(), Transform::default());
}

fn grazing_hits(fixed: bool) -> Vec<bool> {
    let mut app = scenario(Campaign::Living, 150, None);
    let w = app.world_mut();
    let targets: Vec<_> = (0..12).map(|i| {
        let x = -17.0 + i as f32 * 3.0;
        let enemy = w.resource_mut::<Run>().enemy(Kind::Spore, 1.0);
        let id = w.spawn((enemy, Transform::from_xyz(x, 0.0, 0.0))).id();
        let shot = Shot { vel: Vec2::Y * 30.0, damage: 1.0, radius: 0.22, foe: false, homing: false, splash: 0.0, life: 3.0 };
        w.spawn((shot, Transform::from_xyz(x + i as f32 * 0.1, -0.75, 0.0)));
        id
    }).collect();
    let elapsed = Duration::from_nanos(33_333_334);
    if fixed {
        assert_eq!(Fixed::default().frame(&mut app, elapsed, default(), true), 3);
    } else {
        advance_by(&mut app, elapsed, false, Some(&command(default())));
    }
    targets.iter().map(|&id| app.world().get::<Enemy>(id).is_some_and(|e| e.hp < e.max)).collect()
}

#[test]
fn compare_thorns_with_a_swept_circle_at_thirty_frames_per_second() {
    // All twelve segments cross y=0. Only lateral separation matters to the exact swept result.
    let errors = |fixed| grazing_hits(fixed).iter().enumerate().filter(|(i, hit)| **hit != (*i as f32 * 0.1 <= 0.8 + 0.22)).count();
    let (variable, bounded) = (errors(false), errors(true));
    println!("grazing errors of 12: variable={variable} fixed={bounded}");
    assert_eq!((variable, bounded), (4, 1));
}

#[test]
fn first_direction_change_reaches_simulation_and_visual_pose_separately() {
    for speed in SPEEDS {
        let mut variable = scenario(Campaign::Living, speed, None);
        for _ in 0..120 {
            advance_by(&mut variable, DISPLAY, false, Some(&command(default())));
        }
        let w = variable.world_mut();
        let player = w.query_filtered::<Entity, With<Player>>().single(w).unwrap();
        let x = w.get::<Transform>(player).unwrap().translation.x;
        advance_by(&mut variable, DISPLAY, false, Some(&command(Intent { dir: Vec2::X, ..default() })));
        assert!(variable.world().get::<Transform>(player).unwrap().translation.x > x + 0.001);

        let mut app = scenario(Campaign::Living, speed, None);
        let mut fixed = Fixed::default();
        for _ in 0..120 {
            fixed.frame(&mut app, DISPLAY, default(), true);
        }
        let world = app.world_mut();
        let id = world.query_filtered::<Entity, With<Player>>().single(world).unwrap();
        let start = world.get::<Transform>(id).unwrap().translation.x;
        let (mut moved, mut visible) = (None, None);
        for n in 1..=4 {
            fixed.frame(&mut app, DISPLAY, Intent { dir: Vec2::X, ..default() }, true);
            if app.world().get::<Transform>(id).unwrap().translation.x > start + 0.001 {
                moved.get_or_insert(n);
            }
            if fixed.poses.visual(id, fixed.budget.alpha()).unwrap().translation.x > start + 0.001 {
                visible.get_or_insert(n);
            }
        }
        let expected = match speed {
            75 => (2, 2),
            100 => (1, 2),
            _ => (1, 1),
        };
        println!("speed={speed} first movement update={} first interpolated pose={}", moved.unwrap(), visible.unwrap());
        assert_eq!((moved.unwrap(), visible.unwrap()), expected);
    }
}

fn record(world: Campaign, speed: u8, elapsed: Duration, count: u32) -> Vec<Frame> {
    let mut app = scenario(world, speed, Some(Cue::Boss));
    let mut history = DefaultHasher::new();
    (1..=count).map(|tick| {
        assert_eq!(advance_by(&mut app, elapsed, false, None), Screen::Playing);
        observe(&mut app, &mut history, tick, tick == 1, None).unwrap()
    }).collect()
}

#[derive(Default)]
struct ResultRow {
    costs: Vec<u128>,
    ticks: u64,
    states: Vec<(u32, u64)>,
    score: u32,
    shots: usize,
}

fn replay_trace(world: Campaign, speed: u8, trace: &[Frame], bounded: bool) -> ResultRow {
    let mut app = scenario(world, speed, Some(Cue::Boss));
    let mut history = DefaultHasher::new();
    let mut fixed = Fixed::default();
    let mut row = ResultRow::default();
    for frame in trace {
        let dt = Duration::from_nanos(frame.nanos);
        let start = Instant::now();
        if bounded {
            row.ticks += fixed.frame(&mut app, dt, frame.input, true);
            for &id in fixed.poses.current.keys() {
                black_box(fixed.poses.visual(id, fixed.budget.alpha()));
            }
        } else {
            assert_eq!(advance_by(&mut app, dt, false, Some(frame)), Screen::Playing);
            row.ticks += 1;
        }
        let elapsed = start.elapsed().as_nanos();
        if frame.tick > 30 {
            row.costs.push(elapsed);
        }
        // Check the reference replay before comparing the candidate. Keep hashing outside the measured interval.
        if !bounded {
            observe(&mut app, &mut history, frame.tick, frame.tick == 1, Some(frame)).unwrap();
        }
        if frame.checkpoint.is_some() || frame.tick == trace.len() as u32 {
            row.states.push((frame.tick, replay::checkpoint(app.world_mut(), &DefaultHasher::new())));
        }
    }
    let w = app.world_mut();
    row.score = w.resource::<Run>().score;
    row.shots = w.query::<&Shot>().iter(w).count();
    row.costs.sort_unstable();
    row
}

#[test]
fn same_tick_input_matches_the_reference_but_a_different_cadence_can_change_play() {
    for world in Campaign::ALL {
        let trace = record(world, 100, DISPLAY, 120);
        let reference = replay_trace(world, 100, &trace, false);
        assert_eq!(reference.states, replay_trace(world, 100, &trace, true).states);
        let trace = record(world, 100, Duration::from_nanos(33_333_334), 120);
        let reference = replay_trace(world, 100, &trace, false);
        let fixed = replay_trace(world, 100, &trace, true);
        assert_eq!(fixed.ticks, 240);
        assert_ne!(reference.states.last(), fixed.states.last());
    }
}

#[test]
#[ignore = "local timing trial, run without competing builds"]
fn compare_flight_timing() {
    for world in Campaign::ALL {
        for speed in SPEEDS {
            let trace = record(world, speed, DISPLAY, 360);
            for round in 1..=3 {
                let mut results = [ResultRow::default(), ResultRow::default()];
                for bounded in [round == 2, round != 2] {
                    results[usize::from(bounded)] = replay_trace(world, speed, &trace, bounded);
                }
                let [variable, fixed] = &results;
                let first = variable.states.iter().zip(&fixed.states).find(|(a, b)| a != b).map_or(0, |(a, _)| a.0);
                assert_eq!(fixed.ticks, 360 * u64::from(speed) / 100);
                if speed == 100 {
                    assert_eq!(first, 0);
                }
                for (mode, r) in ["variable", "fixed"].into_iter().zip(&results) {
                    let n = r.costs.len();
                    println!("trial world={} speed={speed} round={round} mode={mode} ticks={} first_difference={first} score={} shots={} median_ns={} p99_ns={} max_ns={}",
                        world.key(), r.ticks, r.score, r.shots, r.costs[n / 2], r.costs[(99 * n).div_ceil(100) - 1], r.costs[n - 1]);
                }
            }
        }
    }
}
