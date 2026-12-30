//! Fly one campaign with the usual autopilot and flight systems, using a manual clock and no platform plugins.

#[cfg(test)]
mod campaigns;
#[cfg(test)]
mod timing;

use std::{hash::DefaultHasher, time::Duration};

use bevy::{prelude::*, state::app::StatesPlugin};

use crate::{
    Clock, Options, Screen,
    controls::{self, Controls},
    design::ITEMS,
    play::{self, LevelThing, Run, economy::Visit},
    progress::Progress,
    replay::{self, Choice, Frame, Header, Version},
    settings::Settings,
    simulation::{self, Phase},
};

// Match the film capture interval. This is a test input to the existing variable clock.
const FRAME: Duration = Duration::from_nanos(33_333_333);

fn flight(opts: Options) -> App {
    let mut settings = Settings::default();
    settings.world = opts.world.unwrap_or_default();
    settings.ship = opts.ship.unwrap_or_default();
    let progress = Progress::default();
    let run = Run::start(&opts, &settings, &progress, None);
    let mut app = App::new();
    app.add_plugins(StatesPlugin).insert_state(Screen::Playing)
        .insert_resource(opts).insert_resource(settings).insert_resource(progress).insert_resource(run)
        .init_resource::<Time>().init_resource::<Clock>().init_resource::<Controls>()
        .init_resource::<Decision>().add_plugins(simulation::plugin)
        .add_systems(PreUpdate, (
            controls::autopilot.in_set(Phase::Input).run_if(in_state(Screen::Playing)).run_if(|d: Res<Decision>| d.recorded.is_none()),
            crate::tick.after(Phase::Input),
        ))
        .add_systems(Update, (pause, gift.run_if(in_state(Screen::Gift)), shop.run_if(in_state(Screen::Shop))));
    app
}

#[derive(Resource, Default)]
struct Decision {
    recorded: Option<Choice>,
    applied: Choice,
    invalid: bool,
}

fn pause(input: Res<Controls>, screen: Res<State<Screen>>, mut next: ResMut<NextState<Screen>>) {
    if input.pause {
        match screen.get() {
            Screen::Playing => next.set(Screen::Paused),
            Screen::Paused => next.set(Screen::Playing),
            _ => {}
        }
    }
}

fn gift(mut run: ResMut<Run>, mut decision: ResMut<Decision>, mut next: ResMut<NextState<Screen>>) {
    let cards = run.gift_offer();
    // Advance the pilot stream on playback too. Only the recorded card decides which gift is taken.
    let pilot = run.automatic_gift(cards.len());
    let choice = decision.recorded.unwrap_or(if cards.is_empty() { Choice::None } else { Choice::Gift(pilot) });
    match choice {
        Choice::None if cards.is_empty() => {}
        Choice::Gift(i) if i < cards.len() => {
            run.take(cards[i]);
            info!("gift after region {}: {}", run.level + 1, cards[i].name());
        }
        _ => decision.invalid = true,
    }
    decision.applied = choice;
    next.set(Screen::Shop);
}

fn shop(mut run: ResMut<Run>, mut decision: ResMut<Decision>, mut commands: Commands, left: Query<Entity, With<LevelThing>>, mut next: ResMut<NextState<Screen>>) {
    let choice = decision.recorded.unwrap_or_else(|| run.next_purchase().map_or(Choice::Leave, Choice::Buy));
    match choice {
        Choice::Buy(i) if i < ITEMS.len() && run.buy(ITEMS[i], Visit::Stop, false).is_ok() => {
            info!("bought {} for region {}, {} nectar left", ITEMS[i].name(), run.level + 1, run.cash());
        }
        Choice::Leave => play::depart(&mut run, &mut commands, &left, &mut next),
        _ => decision.invalid = true,
    }
    decision.applied = choice;
}

fn advance_by(app: &mut App, dt: Duration, pause: bool, recorded: Option<&Frame>) -> Screen {
    let w = app.world_mut();
    w.resource_mut::<Time>().advance_by(dt);
    *w.resource_mut::<Decision>() = Decision { recorded: recorded.map(|f| f.choice), ..default() };
    *w.resource_mut::<Controls>() = Controls { pause, flight: recorded.map(|f| f.input).unwrap_or_default(), ..default() };
    app.update();
    *app.world().resource::<State<Screen>>().get()
}

#[cfg(test)]
fn advance(app: &mut App) -> Screen {
    advance_by(app, FRAME, false, None)
}

pub fn run(opts: Options) -> AppExit {
    match campaign(opts) {
        Ok(()) => AppExit::Success,
        Err(error) => {
            eprintln!("{error}");
            AppExit::from_code(1)
        }
    }
}

fn campaign(mut opts: Options) -> Result<(), String> {
    let mut playback = None;
    let mut recording = None;
    if let Some(path) = &opts.replay {
        let version = Version::current().map_err(|e| e.to_string())?;
        let (setup, frames) = replay::load(path, &version)?;
        opts = setup;
        playback = Some(frames);
    }
    if opts.shots.is_some() || opts.over.is_some() || opts.bursts || opts.press.iter().any(|(t, what)| !t.is_finite() || *t < 0.0 || what != "pause") {
        return Err("Omit --shots, --over and --bursts in headless mode. Only pause is supported in --press.".into());
    }
    if !opts.warp.is_finite() || opts.quit_after.is_some_and(|s| !s.is_finite() || s <= 0.0) {
        return Err("Choose a finite speed and a positive time limit.".into());
    }
    if opts.level >= opts.world.unwrap_or_default().regions() {
        return Err("No such region in this world.".into());
    }
    let seed = *opts.seed.get_or_insert_with(|| fastrand::u64(..));
    println!("flight seed {seed}");
    let limit = playback.as_ref().map_or_else(|| (opts.quit_after.unwrap_or(3600.0) * 30.0).ceil() as u32, |frames| frames.len() as u32);
    if let Some(path) = opts.record.take() {
        replay::path_ok(&path)?;
        if path.exists() || limit > replay::MAX_TICKS {
            return Err("Choose a new recording file and at most 3600 seconds.".into());
        }
        let header = Header::new(&opts, Version::current().map_err(|e| e.to_string())?);
        header.options()?;
        recording = Some((path, header, Vec::new()));
    }
    let mut presses = std::mem::take(&mut opts.press);
    presses.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut presses = presses.into_iter().peekable();
    let mut app = flight(opts);
    app.add_plugins(bevy::log::LogPlugin { filter: "diastole=info".into(), ..default() });
    let mut last = Screen::Loading;
    let mut history = DefaultHasher::new();
    for tick in 1..=limit {
        let recorded = playback.as_ref().map(|frames| &frames[tick as usize - 1]);
        let dt = recorded.map_or(FRAME, |f| Duration::from_nanos(f.nanos));
        let pause = recorded.map_or_else(|| presses.next_if(|(at, _)| *at <= tick as f32 * FRAME.as_secs_f32()).is_some(), |f| f.pause);
        let screen = advance_by(&mut app, dt, pause, recorded);
        if recorded.is_some() || recording.is_some() {
            let frame = observe(&mut app, &mut history, tick, screen != last, recorded)?;
            if let Some((_, _, frames)) = &mut recording {
                frames.push(frame);
            }
        }
        if screen != last || tick == limit {
            let run = app.world().resource::<Run>();
            println!("{tick} {} {} {screen:?} score={} ships={} nectar={} gifts={}", run.world().key(), run.level + 1, run.score, run.lives(), run.cash(), run.gifts.len());
            last = screen;
        }
        if matches!(screen, Screen::Victory | Screen::GameOver) {
            if playback.is_some() && tick != limit {
                return Err(format!("Unexpected commands after ending at tick {tick}."));
            }
            if let Some((path, header, frames)) = recording {
                replay::save(&path, &header, &frames)?;
            }
            return Ok(());
        }
    }
    Err(format!("Flight did not reach an ending within {limit} frames. Seed {seed}."))
}

fn observe(app: &mut App, history: &mut DefaultHasher, tick: u32, transition: bool, recorded: Option<&Frame>) -> Result<Frame, String> {
    let w = app.world_mut();
    let controls = w.resource::<Controls>();
    let decision = w.resource::<Decision>();
    if decision.invalid || decision.recorded.is_some_and(|choice| choice != decision.applied) {
        return Err(format!("Invalid menu command at tick {tick}."));
    }
    let mut frame = Frame {
        tick, nanos: w.resource::<Time>().delta().as_nanos() as u64, input: controls.flight,
        pause: controls.pause, choice: decision.applied, checkpoint: None,
    };
    replay::observe(history, &frame);
    if transition || tick.is_multiple_of(120) {
        frame.checkpoint = Some(replay::checkpoint(w, history));
    }
    if let Some(expected) = recorded && expected.checkpoint != frame.checkpoint {
        return Err(format!("First divergent checkpoint at tick {tick}, expected {:?}, got {:?}. Seed {}.", expected.checkpoint, frame.checkpoint, w.resource::<Run>().random.seed));
    }
    Ok(frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        art::Art, boss::Boss, design::{Cue, Loadout}, nerve::Corona,
        play::{Enemy, Player, Shot, tests::count}, scene::Theme, shield::Membrane, world::World,
    };

    fn automated(world: World) -> Options {
        Options { world: Some(world), seed: Some(44), demo: true, god: true, warp: 1.0, ..default() }
    }

    fn no_platform(app: &mut App) {
        assert!(app.get_sub_app(bevy::render::RenderApp).is_none());
        let w = app.world();
        assert!(!w.contains_resource::<Art>() && !w.contains_resource::<AssetServer>());
        assert!(!w.contains_resource::<Assets<Mesh>>() && !w.contains_resource::<Assets<Image>>());
        assert_eq!((count::<Window>(app), count::<Camera>(app), count::<AudioSink>(app)), (0, 0, 0));
        assert_eq!((count::<PointLight>(app), count::<Mesh3d>(app), count::<play::Hull>(app)), (0, 0, 0));
        let run = app.world().resource::<Run>();
        assert!(!run.counts() && !run.earnest());
    }

    #[derive(Debug, PartialEq)]
    struct Snapshot {
        ship: Vec3,
        health: f32,
        supplies: (u8, u8, u32, Loadout),
        region: (World, usize, usize),
        score: u32,
        enemies: Vec<(Vec3, f32, bool)>,
        shots: Vec<(Vec3, Vec2, bool)>,
    }

    fn snapshot(app: &mut App) -> Snapshot {
        let w = app.world_mut();
        let ship = w.query_filtered::<&Transform, With<Player>>().single(w).unwrap().translation;
        let mut enemies: Vec<_> = w.query::<(&Transform, &Enemy)>().iter(w).map(|(t, e)| (t.translation, e.hp, e.armored)).collect();
        let mut shots: Vec<_> = w.query::<(&Transform, &Shot)>().iter(w).map(|(t, s)| (t.translation, s.vel, s.foe)).collect();
        let by_position = |a: Vec3, b: Vec3| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)).then(a.z.total_cmp(&b.z));
        enemies.sort_by(|a, b| by_position(a.0, b.0));
        shots.sort_by(|a, b| by_position(a.0, b.0));
        let run = w.resource::<Run>();
        Snapshot {
            ship, health: run.hull, supplies: (run.lives(), run.bombs, run.cash(), run.loadout),
            region: (run.world(), run.level, run.next_row), score: run.score, enemies, shots,
        }
    }

    #[test]
    fn presentation_does_not_change_the_opening_of_a_fight() {
        for world in World::ALL {
            for at in [Cue::Guardian, Cue::Boss] {
                let opts = Options { at: Some(at), kit: 2, ..automated(world) };
                let mut bare = flight(opts.clone());
                let mut dressed = flight(opts);
                dressed.insert_resource(Art::for_tests()).insert_resource(Theme(world, 0))
                    .init_resource::<Assets<Membrane>>().init_resource::<Assets<Corona>>()
                    .add_plugins(play::presentation::plugin);
                for frame in 1..=30 {
                    assert_eq!(advance(&mut bare), advance(&mut dressed));
                    if matches!(frame, 1 | 10 | 30) {
                        assert_eq!(snapshot(&mut bare), snapshot(&mut dressed), "{world:?} {at:?} frame {frame}");
                    }
                }
                assert_eq!(count::<Boss>(&mut bare), 1);
                assert!(count::<Enemy>(&mut bare) > 0 && count::<Shot>(&mut bare) > 0);
                assert!(count::<Mesh3d>(&mut dressed) > 0 && count::<play::Hull>(&mut dressed) == 1);
                no_platform(&mut bare);
            }
        }
    }

    #[test]
    fn replay_applies_trades_pause_damage_and_variable_deltas_and_reports_the_first_difference() {
        for world in World::ALL {
            let opts = Options { seed: Some(51), god: false, bold: true, nectar: 900, at: Some(Cue::Shop), ..automated(world) };
            let mut original = flight(opts.clone());
            let mut copy = flight(opts.clone());
            let mut changed = flight(opts);
            let mut traces = [DefaultHasher::new(), DefaultHasher::new(), DefaultHasher::new()];
            let mut last = Screen::Loading;
            let (mut bought, mut paused, mut hurt) = (false, false, false);
            for tick in 1..=120 {
                let dt = Duration::from_millis(if tick % 2 == 0 { 20 } else { 40 });
                let pause = matches!(tick, 60 | 65);
                if tick == 80 {
                    for app in [&mut original, &mut copy, &mut changed] {
                        let w = app.world_mut();
                        w.query::<&mut Player>().single_mut(w).unwrap().invuln = 0.0;
                        assert!(!w.resource::<Run>().shield.on);
                        w.resource_mut::<simulation::Pending<play::HitPlayer>>().write(play::HitPlayer(1.0, Vec2::ZERO));
                    }
                }
                let screen = advance_by(&mut original, dt, pause, None);
                let frame = observe(&mut original, &mut traces[0], tick, screen != last, None).unwrap();
                paused |= screen == Screen::Paused;
                bought |= matches!(frame.choice, Choice::Buy(_));
                hurt |= original.world().resource::<Run>().hull < play::HULL;
                let mut recorded: Frame = serde_json::from_slice(&serde_json::to_vec(&frame).unwrap()).unwrap();
                for _ in 0..7 { fastrand::f32(); }
                let dt = Duration::from_nanos(recorded.nanos);
                assert_eq!(advance_by(&mut copy, dt, recorded.pause, Some(&recorded)), screen);
                assert_eq!(observe(&mut copy, &mut traces[1], tick, screen != last, Some(&recorded)).unwrap(), frame);
                if tick == 100 { recorded.input.fire = !recorded.input.fire }
                advance_by(&mut changed, dt, recorded.pause, Some(&recorded));
                let check = observe(&mut changed, &mut traces[2], tick, screen != last, Some(&recorded));
                if tick == 120 {
                    assert!(check.unwrap_err().contains("tick 120"));
                } else {
                    check.unwrap();
                }
                last = screen;
            }
            assert!(bought && paused && hurt && last == Screen::Playing, "{world:?} bought={bought} paused={paused} hurt={hurt} {last:?}");
        }
    }

    #[test]
    fn a_real_shop_trades_without_a_bench_or_input_device() {
        for world in World::ALL {
            let mut app = flight(Options { at: Some(Cue::Shop), nectar: 900, ..automated(world) });
            let mut visited = false;
            for _ in 0..120 {
                match advance(&mut app) {
                    Screen::Shop => visited = true,
                    Screen::Playing if visited => break,
                    _ => {}
                }
            }
            let run = app.world().resource::<Run>();
            assert!(visited && run.flying() && run.cash() < 900);
            assert_ne!(run.loadout, Loadout::default());
            assert_eq!(run.level, 0);
            assert_eq!(count::<Player>(&mut app), 1);
            no_platform(&mut app);
        }
    }

    #[test]
    #[ignore = "plays all thirteen regions in real flight systems"]
    fn both_campaigns_reach_victory_without_presentation() {
        for world in World::ALL {
            let mut app = flight(Options { warp: 3.0, ..automated(world) });
            let (mut fights, mut fighting, mut gifts, mut shops) = (0, false, 0, 0);
            let mut previous = Screen::Loading;
            for _ in 0..108_000 {
                let screen = advance(&mut app);
                let active = count::<Boss>(&mut app) != 0;
                fights += usize::from(active && !fighting);
                fighting = active;
                if screen != previous {
                    gifts += usize::from(screen == Screen::Gift);
                    shops += usize::from(screen == Screen::Shop);
                    previous = screen;
                }
                if matches!(screen, Screen::Victory | Screen::GameOver) {
                    break;
                }
            }
            let n = world.regions();
            assert_eq!((previous, fights, gifts, shops), (Screen::Victory, 2 * n, n - 1, 2 * n - 1), "{world:?}");
            let run = app.world().resource::<Run>();
            assert_eq!((run.gifts.len(), run.level), (n - 1, n - 1));
            assert_ne!(run.loadout, Loadout::default());
            no_platform(&mut app);
        }
    }
}
