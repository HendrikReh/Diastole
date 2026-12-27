//! The announcer: regions, guardians, bosses and every upgrade, said aloud.

use bevy::{
    audio::{PlaybackMode, Volume},
    prelude::*,
};

use crate::{
    Options,
    design::{Item, Loadout},
    settings::Settings,
};

/// Says `assets/audio/voice/<name>.flac`. A new line cuts off the one before.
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

/// The line being spoken. The music steps back while there is one.
#[derive(Component)]
pub struct Speaking;

const LOUD: f32 = 0.85;

pub fn plugin(app: &mut App) {
    app.add_message::<Say>().add_systems(PostUpdate, speak);
}

fn speak(mut commands: Commands, server: Res<AssetServer>, settings: Res<Settings>, opts: Res<Options>, mut lines: MessageReader<Say>, old: Query<Entity, With<Speaking>>) {
    let Some(Say(line)) = lines.read().last() else { return };
    if settings.voice == 0 || opts.mute {
        return;
    }
    old.iter().for_each(|e| commands.entity(e).despawn());
    commands.spawn((
        Speaking,
        AudioPlayer::new(server.load(format!("audio/voice/{line}.flac"))),
        PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(LOUD * settings.voice as f32 / crate::audio::USUAL), ..default() },
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::{GIFTS, ITEMS, levels};

    #[test]
    fn every_line_is_recorded() {
        let mut lines = vec![Say("air".into()), Say("shield".into()), Say("overheat".into())];
        for level in 0..levels().len() {
            lines.extend([Say::region(level), Say::guardian(level), Say::boss(level)]);
        }
        lines.push(Say("gift".into()));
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
        for Say(line) in lines {
            let path = format!("{}/assets/audio/voice/{line}.flac", env!("CARGO_MANIFEST_DIR"));
            assert!(std::path::Path::new(&path).exists(), "nobody says {line}: run tools/make_voice.py");
        }
    }
}
