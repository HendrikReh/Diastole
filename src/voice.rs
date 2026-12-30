//! The announcer: regions, guardians, bosses and every upgrade, said aloud.

use bevy::{
    audio::{PlaybackMode, Volume},
    prelude::*,
};

use crate::{
    Options,
    design::{Item, Loadout},
    settings::Settings,
    world::World,
};

/// Says `<name>.flac`, in the voice of the world the player is in. A new line cuts off the one before.
#[derive(Message, Clone, PartialEq, Debug)]
pub struct Say(pub String);

impl Say {
    /// Regions count from 0, as everywhere in the code, and from 1 when spoken.
    pub fn region(level: usize) -> Self {
        Say(format!("region_{}", level + 1))
    }
    pub fn guardian(level: usize) -> Self {
        Say(format!("guardian_{}", level + 1))
    }
    pub fn boss(level: usize) -> Self {
        Say(format!("boss_{}", level + 1))
    }

    /// What the ship has just gained.
    pub fn upgrade(item: Item, mut now: Loadout) -> Self {
        let name = format!("{item:?}").to_lowercase();
        Say(now.slot(item).map_or(name.clone(), |level| format!("{name}_{level}")))
    }
}

/// The living world has an announcer. In the bionic one the machine speaks, with everybody in it.
fn recording(world: World, line: &str) -> String {
    let who = if world == World::Living { "" } else { "unison/" };
    format!("audio/voice/{who}{line}.flac")
}

/// The line being spoken. The music steps back while there is one.
#[derive(Component)]
pub struct Speaking;

const LOUD: f32 = 0.85;

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, speak.in_set(crate::simulation::Phase::Feedback));
}

fn speak(mut commands: Commands, server: Res<AssetServer>, settings: Res<Settings>, opts: Res<Options>, mut lines: MessageReader<Say>, old: Query<Entity, With<Speaking>>) {
    let Some(Say(line)) = lines.read().last() else { return };
    if settings.voice == 0 || opts.mute {
        return;
    }
    old.iter().for_each(|e| commands.entity(e).despawn());
    commands.spawn((
        Speaking,
        AudioPlayer::new(server.load(recording(settings.world, line))),
        PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(LOUD * settings.voice as f32 / crate::audio::USUAL), ..default() },
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{design::{GIFTS, ITEMS}, seed::SEEDS};

    #[test]
    fn every_line_is_recorded() {
        let mut lines = vec![Say("world".into()), Say("air".into()), Say("shield".into()), Say("overheat".into())];
        lines.extend([Say("gift".into()), Say("ship".into())]);
        lines.extend(SEEDS.map(|s| Say(s.key().into())));
        lines.extend(GIFTS.map(|g| Say(g.key().into())));
        for item in ITEMS {
            let mut now = Loadout::default();
            if now.slot(item).is_none() {
                lines.push(Say::upgrade(item, now));
                continue;
            }
            while now.slot(item).is_some_and(|l| *l < item.max()) {
                *now.slot(item).unwrap() += 1;
                lines.push(Say::upgrade(item, now));
            }
        }
        let everywhere = lines.iter().cloned().flat_map(|l| World::ALL.map(|w| (l.clone(), w)));
        let there = World::ALL.into_iter().flat_map(|w| (0..w.regions()).flat_map(move |r| [Say::region(r), Say::guardian(r), Say::boss(r)].map(|l| (l, w))));
        for (Say(line), world) in everywhere.chain(there) {
            let path = format!("{}/assets/{}", env!("CARGO_MANIFEST_DIR"), recording(world, &line));
            assert!(std::path::Path::new(&path).exists(), "nobody says {line} in {}: run tools/make_voice.py", world.words().name);
        }
    }
}
