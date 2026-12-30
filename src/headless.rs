//! Fly one campaign with the usual autopilot and flight systems, using a manual clock and no platform plugins.

use std::time::Duration;

use bevy::{prelude::*, state::app::StatesPlugin};

use crate::{
    Clock, Options, Screen,
    controls::{self, Controls},
    design::ITEMS,
    play::{self, LevelThing, Run, economy::Visit},
    progress::Progress,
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
        .add_plugins(simulation::plugin)
        .add_systems(PreUpdate, (
            (|mut input: ResMut<Controls>| *input = default(), controls::autopilot).chain().in_set(Phase::Input).run_if(in_state(Screen::Playing)),
            crate::tick.after(Phase::Input),
        ))
        .add_systems(Update, (gift.run_if(in_state(Screen::Gift)), shop.run_if(in_state(Screen::Shop))));
    app
}

fn gift(mut run: ResMut<Run>, mut next: ResMut<NextState<Screen>>) {
    let cards = run.gift_offer();
    if let Some(&gift) = cards.get(Run::automatic_gift(cards.len())) {
        run.take(gift);
        info!("gift after region {}: {}", run.level + 1, gift.name());
    }
    next.set(Screen::Shop);
}

fn shop(mut run: ResMut<Run>, mut commands: Commands, left: Query<Entity, With<LevelThing>>, mut next: ResMut<NextState<Screen>>) {
    if let Some(i) = run.next_purchase() {
        run.buy(ITEMS[i], Visit::Stop, false).expect("autopilot chose an available item");
        info!("bought {} for region {}, {} nectar left", ITEMS[i].name(), run.level + 1, run.cash());
    } else {
        play::depart(&mut run, &mut commands, &left, &mut next);
    }
}

fn advance(app: &mut App) -> Screen {
    app.world_mut().resource_mut::<Time>().advance_by(FRAME);
    app.update();
    *app.world().resource::<State<Screen>>().get()
}

pub fn run(opts: Options) -> AppExit {
    if opts.shots.is_some() || opts.over.is_some() || opts.bursts || !opts.press.is_empty() {
        eprintln!("--headless runs the autopilot only. Omit --shots, --over, --bursts and --press.");
        return AppExit::from_code(2);
    }
    if !opts.warp.is_finite() || opts.quit_after.is_some_and(|s| !s.is_finite() || s <= 0.0) {
        eprintln!("Choose a finite speed and a positive time limit.");
        return AppExit::from_code(2);
    }
    let limit = (opts.quit_after.unwrap_or(3600.0) * 30.0).ceil() as u32;
    if opts.level >= opts.world.unwrap_or_default().regions() {
        eprintln!("No such region in this world.");
        return AppExit::from_code(2);
    }
    let mut app = flight(opts);
    app.add_plugins(bevy::log::LogPlugin { filter: "diastole=info".into(), ..default() });
    let mut last = Screen::Loading;
    for frame in 1..=limit {
        let screen = advance(&mut app);
        if screen != last || frame == limit {
            let run = app.world().resource::<Run>();
            println!("{frame} {} {} {screen:?} score={} ships={} nectar={} gifts={}", run.world().key(), run.level + 1, run.score, run.lives(), run.cash(), run.gifts.len());
            last = screen;
        }
        if matches!(screen, Screen::Victory | Screen::GameOver) {
            return AppExit::Success;
        }
    }
    eprintln!("Flight did not reach an ending within {limit} frames.");
    AppExit::from_code(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        art::Art, boss::Boss, design::{Cue, Loadout}, nerve::Corona,
        play::{Enemy, Player, Shot, tests::count}, scene::Theme, shield::Membrane, world::World,
    };

    fn automated(world: World) -> Options {
        Options { world: Some(world), demo: true, god: true, warp: 1.0, ..default() }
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
