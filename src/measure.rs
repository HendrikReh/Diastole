//! Optional local timing markers. No systems or per-frame samples are installed during ordinary play.

use std::time::Instant;

use bevy::prelude::*;
use crate::{Screen, controls::Controls, play::{Player, Run}, simulation::Phase};

#[derive(Resource)]
struct Trial {
    start: Instant,
    frame: Instant,
    window: Instant,
    screen: Option<Screen>,
    region: Option<usize>,
    input: Option<(Instant, Vec3)>,
    responded: bool,
    updates: u32,
    total: f64,
    worst: f64,
}

pub fn install(app: &mut App, start: Instant) {
    if std::env::var("DIASTOLE_METRICS").as_deref() != Ok("1") {
        return;
    }
    app.insert_resource(Trial {
        start, frame: start, window: start, screen: None, region: None, input: None,
        responded: false, updates: 0, total: 0.0, worst: 0.0,
    })
        .add_systems(First, |mut trial: ResMut<Trial>| trial.frame = Instant::now())
        .add_systems(PreUpdate, sample.after(Phase::Input).run_if(in_state(Screen::Playing)))
        .add_systems(Update, response.after(Phase::Movement).before(Phase::Contacts).run_if(in_state(Screen::Playing)))
        .add_systems(Last, report);
}

fn sample(mut trial: ResMut<Trial>, controls: Res<Controls>, player: Query<&Transform, With<Player>>) {
    if !trial.responded && trial.input.is_none() && (controls.flight.dir != Vec2::ZERO || controls.flight.drag != Vec2::ZERO)
        && let Ok(t) = player.single()
    {
        trial.input = Some((Instant::now(), t.translation));
    }
}

fn response(mut trial: ResMut<Trial>, player: Query<&Transform, With<Player>>) {
    if let Some((at, before)) = trial.input.take() && let Ok(t) = player.single() && before != t.translation {
        info!("trial movement_ms {:.6}", at.elapsed().as_secs_f64() * 1000.0);
        trial.responded = true;
    }
}

fn report(mut trial: ResMut<Trial>, screen: Res<State<Screen>>, run: Option<Res<Run>>, player: Query<&Player>) {
    let now = Instant::now();
    let elapsed = now.duration_since(trial.start).as_secs_f64() * 1000.0;
    let current = *screen.get();
    if trial.screen != Some(current) {
        if trial.screen.is_none() {
            info!("trial first_update_ms {elapsed:.3}");
        }
        trial.screen = Some(current);
        trial.input = None;
        info!("trial screen {current:?} {elapsed:.3}");
    }
    if current == Screen::Playing && let Some(run) = run && player.single().is_ok() && trial.region != Some(run.level) {
        trial.region = Some(run.level);
        info!("trial playable {} {elapsed:.3}", run.level + 1);
    }
    let ms = now.duration_since(trial.frame).as_secs_f64() * 1000.0;
    trial.total += ms;
    trial.worst = trial.worst.max(ms);
    trial.updates += 1;
    if now.duration_since(trial.window).as_secs_f64() >= 1.0 {
        // Elapsed main-app work may include waiting. GPU and display intervals come from the separate HUD log.
        info!("trial update_ms {} {:.4} {:.4}", trial.updates, trial.total / f64::from(trial.updates), trial.worst);
        trial.window = now;
        trial.total = 0.0;
        trial.worst = 0.0;
        trial.updates = 0;
    }
}
