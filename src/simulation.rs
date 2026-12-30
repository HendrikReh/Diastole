//! One flight schedule for the window and for unattended simulation.

use bevy::prelude::*;
use crate::{Screen, boss::{self, BossDown, SpawnBoss}, play::{self, HitPlayer, Killed}, unison::{self, Cut}};

/// Only the window plugin installs this resource. Optional scenery can be omitted entirely.
#[derive(Resource)]
pub struct Rendered;

/// A name or palette entry is enough to describe an actor before the presentation plugin sees it.
#[derive(Component)]
pub enum Appearance {
    Model(&'static str),
    Shot(crate::design::Ammo),
    Bolt(crate::art::Glow),
    Beam(crate::art::Glow),
}

#[derive(Resource, Default)]
pub struct Shake(pub f32);

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    Input,
    Commands,
    Movement,
    Contacts,
    Damage,
    Deaths,
    Encounters,
    Progression,
    Feedback,
}

/// Gameplay has a single consumer for each queue. In particular, beams can hit after this tick's damage pass.
/// Draining also rejects the remaining hits when the player dies. Pausing never ages them out.
#[derive(Resource)]
pub struct Pending<T>(Vec<T>);

impl<T> Default for Pending<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Pending<T> {
    #[cfg(test)]
    pub(crate) fn first(&self) -> Option<&T> {
        self.0.first()
    }

    pub fn write(&mut self, value: T) {
        self.0.push(value);
    }

    pub fn drain(&mut self) -> std::vec::Drain<'_, T> {
        self.0.drain(..)
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

pub fn plugin(app: &mut App) {
    use Phase::*;
    app.init_resource::<Shake>()
        .add_message::<crate::audio::Sfx>().add_message::<crate::voice::Say>()
        .add_message::<crate::fx::Boom>().add_message::<crate::fx::Toast>()
        .init_resource::<Pending<HitPlayer>>()
        .init_resource::<Pending<Killed>>()
        .init_resource::<Pending<Cut>>()
        .init_resource::<Pending<SpawnBoss>>()
        .init_resource::<Pending<BossDown>>()
        .configure_sets(Update, (Commands, Movement, Contacts, Damage, Deaths, Encounters).chain())
        .configure_sets(PostUpdate, (Progression, Feedback).chain())
        .add_systems(OnExit(Screen::Regions), |mut previews: ResMut<Pending<SpawnBoss>>| previews.clear())
        .add_plugins((crate::input::plugin, play::plugin, boss::plugin, unison::plugin));
}

#[cfg(test)]
mod tests {
    use super::*;
    use Phase::{Commands as CommandPhase, Contacts, Damage, Deaths, Encounters, Feedback, Movement, Progression};

    #[test]
    fn rules_do_not_open_devices_or_load_assets() {
        for (name, source) in [
            ("combat", include_str!("play/combat.rs")), ("play", include_str!("play.rs")), ("arms", include_str!("arms.rs")), ("boss", include_str!("boss.rs")),
            ("cast", include_str!("boss/cast.rs")), ("matron", include_str!("boss/matron.rs")),
            ("wheel", include_str!("boss/wheel.rs")),
            ("lidded", include_str!("boss/lidded.rs")),
            ("chain", include_str!("boss/chain.rs")),
            ("striker", include_str!("boss/striker.rs")),
            ("lifecycle", include_str!("play/lifecycle.rs")), ("eligibility", include_str!("play/eligibility.rs")),
            ("economy", include_str!("play/economy.rs")), ("headless", include_str!("headless.rs")),
        ] {
            let source = source.split("\n#[cfg(test)]").next().unwrap();
            for forbidden in ["Res<Art>", "AssetServer", "Assets<", "Handle<", "Mesh3d", "AudioPlayer", "DefaultPlugins", "WindowPlugin", "Settings::load(", "std::fs"] {
                assert!(!source.contains(forbidden), "{name} uses {forbidden}");
            }
        }
    }

    #[derive(Component)]
    struct Moved;

    #[test]
    fn phases_publish_deferred_changes_before_their_consumers() {
        #[derive(Resource, Default)]
        struct Trace(Vec<Phase>);

        let mut app = play::tests::flight(0);
        app.init_resource::<Trace>().add_systems(Update, (
            (|mut trace: ResMut<Trace>| trace.0.push(Deaths)).in_set(Deaths),
            (|mut trace: ResMut<Trace>| trace.0.push(Encounters)).in_set(Encounters),
            (|mut trace: ResMut<Trace>| trace.0.push(Damage)).in_set(Damage),
            (|mut trace: ResMut<Trace>, moved: Query<&Moved>| {
                assert_eq!(moved.iter().count(), 1);
                trace.0.push(Contacts);
            }).in_set(Contacts),
            (|mut commands: Commands, mut trace: ResMut<Trace>| {
                commands.spawn(Moved);
                trace.0.push(Movement);
            }).in_set(Movement),
            (|mut trace: ResMut<Trace>| trace.0.push(CommandPhase)).in_set(CommandPhase),
        )).add_systems(PostUpdate, (
            (|mut trace: ResMut<Trace>| trace.0.push(Feedback)).in_set(Feedback),
            (|mut trace: ResMut<Trace>| trace.0.push(Progression)).in_set(Progression),
        ));
        app.update();
        assert_eq!(app.world().resource::<Trace>().0, [CommandPhase, Movement, Contacts, Damage, Deaths, Encounters, Progression, Feedback]);
    }
}
