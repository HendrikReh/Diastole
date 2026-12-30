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
    /// Recording numbers are one-based and stay with the land when the route changes.
    pub fn region(region: &crate::catalogue::Region) -> Self {
        Say(format!("region_{}", region.slot + 1))
    }
    pub fn guardian(region: &crate::catalogue::Region) -> Self {
        Say(format!("guardian_{}", region.slot + 1))
    }
    pub fn boss(region: &crate::catalogue::Region) -> Self {
        Say(format!("boss_{}", region.slot + 1))
    }

    /// What the ship has just gained.
    pub fn upgrade(item: Item, mut now: Loadout) -> Self {
        let name = item.key();
        Say(now.slot(item).map_or_else(|| name.to_owned(), |level| format!("{name}_{level}")))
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
        let there = World::ALL.into_iter().flat_map(|w| w.route().iter().flat_map(move |r| [Say::region(r), Say::guardian(r), Say::boss(r)].map(|l| (l, w))));
        for (Say(line), world) in everywhere.chain(there) {
            let path = format!("{}/assets/{}", env!("CARGO_MANIFEST_DIR"), recording(world, &line));
            assert!(std::path::Path::new(&path).exists(), "nobody says {line} in {}: run tools/make_voice.py", world.words().name);
        }
    }
}
