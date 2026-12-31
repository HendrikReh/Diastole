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

/// Over 36 minutes at 60 Hz. Longer trials keep the latest window and the maximum over the entire trial.
const WINDOW: usize = 131_072;

#[derive(Default)]
pub struct Frames {
    times: Vec<f32>,
    next: usize,
    worst: f32,
    finished: bool,
}

impl Frames {
    pub fn record(&mut self, age: f32, end: f32, ms: f32) -> Option<[f32; 3]> {
        // iOS keeps drawing after AppExit. Report once, then leave the buffer empty.
        if self.finished {
            return None;
        }
        if age > 5.0 {
            self.worst = self.worst.max(ms);
            if self.times.len() < WINDOW {
                self.times.push(ms);
            } else {
                self.times[self.next] = ms;
                self.next = (self.next + 1) % WINDOW;
            }
        }
        if age <= end {
            return None;
        }
        self.finished = true;
        let mut times = std::mem::take(&mut self.times);
        times.sort_unstable_by(f32::total_cmp);
        let at = |percent: usize| times.get(times.len() * percent / 100).copied().unwrap_or(0.0);
        Some([at(50), at(99), self.worst])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_trial_finishes_once_even_during_warmup() {
        let mut frames = Frames::default();
        assert_eq!(frames.record(3.0, 2.0, 800.0), Some([0.0; 3]));
        assert_eq!(frames.record(6.0, 2.0, 20.0), None);
        assert_eq!(frames.times.capacity(), 0);
    }

    #[test]
    fn the_slowest_frame_survives_the_percentile_window() {
        let mut frames = Frames::default();
        frames.record(5.0, 3600.0, 900.0);
        frames.record(6.0, 3600.0, 600.0);
        for i in 0..WINDOW {
            frames.record(7.0 + i as f32 * 0.016, 3600.0, if i % 50 == 0 { 33.0 } else { 16.0 });
        }
        assert_eq!(frames.times.len(), WINDOW);
        assert_eq!(frames.record(3601.0, 3600.0, 16.0), Some([16.0, 33.0, 600.0]));
        assert_eq!(frames.times.capacity(), 0);
    }
}
