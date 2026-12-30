//! Long-running reference flights. Inspect awards on either side of the real progression pass.

use super::*;
use crate::{boss::BossDown, play::Player, simulation::Pending, world::World};

#[derive(Resource, Default)]
struct Audit {
    fights: usize,
    shops: usize,
    expected_score: Option<u32>,
    last_row: Option<(usize, usize, Screen)>,
    held: f32,
    idle: f32,
    remaining: f32,
}

fn before(run: Res<Run>, down: Res<Pending<BossDown>>, mut audit: ResMut<Audit>) {
    if let Some(defeat) = down.first() {
        let level = audit.fights / 2;
        assert_eq!((run.level, defeat.guardian), (level, audit.fights.is_multiple_of(2)), "out-of-order defeat, seed {}", run.random.seed);
        let bonus = 1000 * (level as u32 + 1);
        audit.expected_score = Some(run.score + (bonus as f32 * run.pace() * run.nerve.worth * run.nature.points).round() as u32);
        audit.fights += 1;
    }
}

fn after(run: Res<Run>, clock: Res<Clock>, screen: Res<State<Screen>>, player: Query<&Player>, parts: Query<&play::Enemy, With<crate::boss::Piece>>, mut audit: ResMut<Audit>) {
    let seed = run.random.seed;
    if let Some(expected) = audit.expected_score.take() {
        assert_eq!(run.score, expected, "wrong award, seed {seed}");
    }
    let here = (run.level, run.next_row, *screen.get());
    if audit.last_row.replace(here) != Some(here) {
        audit.held = 0.0;
        audit.idle = 0.0;
        audit.remaining = f32::INFINITY;
    }
    // Arenas stop the map. Count actual damage, so a moving boss cannot hide a stuck pilot.
    let remaining: f32 = parts.iter().map(|p| p.hp.max(0.0)).sum();
    if remaining > 0.0 && remaining < audit.remaining {
        audit.remaining = remaining;
        audit.idle = 0.0;
    }
    audit.held += clock.real;
    audit.idle += clock.real;
    assert!(audit.idle < 180.0 && audit.held < 600.0, "stalled at {here:?}, seed {seed}, {remaining} hp, idle {} of {}s", audit.idle, audit.held);
    if *screen.get() == Screen::Playing && run.flying() {
        assert!(player.single().is_ok(), "missing or duplicate player at {here:?}, seed {seed}");
    }
}

#[test]
#[ignore = "two seeds, both worlds, assisted and ordinary pilots, plus command playback"]
fn campaign_matrix() {
    for world in World::ALL {
        for seed in [44, 71] {
            for (god, bold) in [(true, false), (false, false), (false, true)] {
                let opts = Options { demo: true, god, bold, seed: Some(seed), world: Some(world), warp: 3.0, ..default() };
                let case = format!("{} seed={seed} warp=3 kit=0 god={god} bold={bold}", world.key());
                let mut app = flight(opts.clone());
                app.init_resource::<Audit>().add_systems(PostUpdate, (
                    before.before(Phase::Progression), after.after(Phase::Progression),
                ));
                let mut copy = god.then(|| flight(opts));
                let mut histories = [DefaultHasher::new(), DefaultHasher::new()];
                let mut previous = Screen::Loading;
                for tick in 1..=replay::MAX_TICKS {
                    let screen = advance(&mut app);
                    let changed = previous != screen;
                    if let Some(copy) = &mut copy {
                        let frame = observe(&mut app, &mut histories[0], tick, changed, None).unwrap();
                        let dt = Duration::from_nanos(frame.nanos);
                        assert_eq!(advance_by(copy, dt, frame.pause, Some(&frame)), screen, "{case} tick {tick}");
                        observe(copy, &mut histories[1], tick, changed, Some(&frame)).unwrap();
                    }
                    if changed && screen == Screen::Shop {
                        let mut audit = app.world_mut().resource_mut::<Audit>();
                        audit.shops += 1;
                        assert_eq!(audit.shops, audit.fights, "{case} tick {tick}");
                    }
                    let audit = app.world().resource::<Audit>();
                    let run = app.world().resource::<Run>();
                    if screen == Screen::Gift {
                        assert_eq!(audit.fights, 2 * run.gifts.len(), "{case}");
                        assert_eq!(previous, Screen::Playing, "{case}");
                    }
                    previous = screen;
                    if matches!(screen, Screen::Victory | Screen::GameOver) {
                        let (best, misses) = run.daring();
                        println!("{case} {screen:?} ticks={tick} fights={} losses={} best={best:.2} near={misses} score={}", audit.fights, 3 - run.lives(), run.score);
                        if screen == Screen::Victory {
                            let n = world.regions();
                            assert_eq!((audit.fights, audit.shops, run.gifts.len(), run.level), (2 * n, 2 * n - 1, n - 1, n - 1), "{case}");
                        } else {
                            assert!(!god && run.lives() == 0, "{case}");
                        }
                        break;
                    }
                }
                assert!(matches!(previous, Screen::Victory | Screen::GameOver), "timeout {case}");
            }
        }
    }
}
