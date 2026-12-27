//! Sound effects by name and a music deck that crossfades between tracks.

use std::collections::HashMap;

use bevy::{
    audio::{PlaybackMode, Volume},
    prelude::*,
};

use crate::{Clock, Options, Screen, boss::{self, Boss}, play::Run, scores::Scores, settings::Settings, voice::Speaking, world::World};

/// Plays `assets/audio/sfx_<name>.flac`.
#[derive(Message, Clone, Copy)]
pub struct Sfx(pub &'static str);

/// Effect names with their mix level and the shortest gap between repeats.
const EFFECTS: [(&str, f32, f32); 27] = [
    ("shot", 0.16, 0.05), ("lance", 0.30, 0.08), ("hornet", 0.26, 0.1), ("hit", 0.20, 0.04), ("thud", 0.28, 0.07),
    ("boom_small", 0.55, 0.05), ("boom_big", 0.80, 0.09), ("boom_boss", 0.85, 0.5), ("nectar", 0.26, 0.045), ("power", 0.50, 0.1),
    ("hurt", 0.65, 0.1), ("slow_in", 0.45, 0.1), ("slow_out", 0.40, 0.1), ("move", 0.35, 0.02), ("buy", 0.50, 0.05),
    ("deny", 0.35, 0.1), ("warning", 0.55, 0.5), ("heart", 0.60, 0.3),
    ("spit", 0.30, 0.06), ("roar", 0.85, 0.8), ("ray", 0.55, 0.5), ("hiss", 0.50, 0.3),
    ("shield_on", 0.42, 0.1), ("shield_off", 0.36, 0.1), ("dare", 0.30, 0.06),
    ("cut", 0.60, 0.1), ("turn", 0.55, 0.1),
];
/// What each region sounds like while it scrolls, and while its guardian or its boss is there.
const REGIONS: [(&str, &str); 6] = [
    ("music_jungle", "music_boss_jungle"), ("music_swamp", "music_boss_swamp"), ("music_water", "music_boss_water"),
    ("music_desert", "music_boss_desert"), ("music_mountain", "music_boss_mountain"), ("music_lava", "music_boss_lava"),
];
/// The same in the bionic world.
const BIONIC: [(&str, &str); 6] = [
    ("music_skin", "music_boss_skin"), ("music_mains", "music_boss_mains"), ("music_cradle", "music_boss_cradle"),
    ("music_works", "music_boss_works"), ("music_mind", "music_boss_mind"), ("music_engine", "music_boss_engine"),
];
const TRACKS: [&str; 5] = ["music_title", "music_title_bionic", "music_shop", "jingle_win", "jingle_over"];
const MUSIC: f32 = 0.55;
/// The volume setting at which the mix is as loud as it was made.
pub const USUAL: f32 = 8.0;

/// What the player listens to in the settings. It takes the place of the music that belongs to the game.
#[derive(Resource, Default)]
pub struct Listening(pub Option<&'static str>);

#[derive(Resource)]
struct Deck {
    clips: HashMap<&'static str, Handle<AudioSource>>,
    last: HashMap<&'static str, f32>,
    now: &'static str,
    /// What belongs to where the player is, and comes back after listening.
    place: &'static str,
    muted: bool,
    /// How far the music steps back, for the pause menu and the announcer.
    duck: f32,
}

/// A playing track and how loud it wants to be.
#[derive(Component)]
struct Track {
    name: &'static str,
    gain: f32,
}

pub fn plugin(app: &mut App) {
    app.add_message::<Sfx>().init_resource::<Listening>().add_systems(PreStartup, load).add_systems(Update, (choose, mix).chain()).add_systems(PostUpdate, effects);
}

fn regions(world: World) -> [(&'static str, &'static str); 6] {
    if world == World::Living { REGIONS } else { BIONIC }
}

/// Every piece of music there is.
fn music() -> impl Iterator<Item = &'static str> {
    TRACKS.into_iter().chain(World::ALL.into_iter().flat_map(regions).flat_map(|(calm, fight)| [calm, fight]))
}

/// The same for the settings: the heading it is listed under, what it is called there, and its name.
pub fn pieces() -> Vec<(&'static str, String, &'static str)> {
    let worlds = World::ALL.into_iter().zip([("REGIONS", "FIGHTS"), ("BIONIC REGIONS", "BIONIC FIGHTS")]).flat_map(|(world, (land, fight))| {
        let lands = world.levels().into_iter().zip(regions(world)).map(move |(l, (calm, _))| (land, l.title.to_uppercase(), calm));
        // A boss may be called like the region it lives in.
        let fights = regions(world).into_iter().enumerate().map(move |(i, (_, tune))| (fight, boss::name(world, i).into(), tune));
        lands.chain(fights).collect::<Vec<_>>()
    });
    let rest = TRACKS.into_iter().zip(["TITLE SCREEN", "TITLE, BIONIC", "THE GRAFTER'S HOLLOW", "BOSS BEATEN", "FALLEN"]).map(|(name, label)| ("OTHER", label.into(), name));
    worlds.chain(rest).collect()
}

fn load(mut commands: Commands, server: Res<AssetServer>, opts: Res<Options>) {
    let mut clips = HashMap::new();
    for (name, ..) in EFFECTS {
        clips.insert(name, server.load(format!("audio/sfx_{name}.flac")));
    }
    for name in music() {
        clips.insert(name, server.load(format!("audio/{name}.flac")));
    }
    commands.insert_resource(Deck { clips, last: HashMap::new(), now: "", place: "", muted: opts.mute, duck: 1.0 });
}

fn choose(mut commands: Commands, screen: Res<State<Screen>>, settings: Res<Settings>, run: Option<Res<Run>>, boss: Query<(), With<Boss>>, tracks: Query<&Track>, mut listening: ResMut<Listening>, mut deck: ResMut<Deck>) {
    deck.place = match screen.get() {
        Screen::Loading => return,
        Screen::Title | Screen::Scores => if settings.world == World::Living { "music_title" } else { "music_title_bionic" },
        Screen::Paused | Screen::Settings | Screen::About => deck.place,
        Screen::Gift | Screen::Shop => "music_shop",
        Screen::GameOver => "jingle_over",
        Screen::Victory => "jingle_win",
        Screen::Playing => match run {
            Some(r) if r.outro.is_some() => "jingle_win",
            Some(r) => {
                let (calm, fight) = regions(r.world)[r.level.min(5)];
                if boss.is_empty() { calm } else { fight }
            }
            None => return,
        },
    };
    // A jingle ends by itself, and with it the listening.
    if listening.0.is_some_and(|name| name == deck.now && tracks.iter().all(|t| t.name != name)) {
        listening.0 = None;
    }
    let want = listening.0.unwrap_or(deck.place);
    if deck.now == want {
        return;
    }
    deck.now = want;
    info!("music: {want}");
    // Still fading out: it only has to come back. A second copy would play out of step with it.
    if tracks.iter().any(|t| t.name == want) {
        return;
    }
    let looped = want.starts_with("music");
    commands.spawn((
        AudioPlayer(deck.clips[want].clone()),
        PlaybackSettings { mode: if looped { PlaybackMode::Loop } else { PlaybackMode::Despawn }, volume: Volume::Linear(0.0), ..default() },
        Track { name: want, gain: if looped { 0.0 } else { 1.0 } },
    ));
}

fn mix(
    mut commands: Commands,
    time: Res<Time>,
    clock: Res<Clock>,
    screen: Res<State<Screen>>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<Settings>,
    scores: Res<Scores>,
    talk: Query<(), With<Speaking>>,
    listening: Res<Listening>,
    mut deck: ResMut<Deck>,
    mut q: Query<(Entity, &mut Track, &mut AudioSink)>,
) {
    if keys.just_pressed(KeyCode::KeyM) && !scores.typing() {
        deck.muted = !deck.muted;
    }
    let duck = match screen.get() {
        Screen::Paused => 0.3,
        _ if !talk.is_empty() => 0.38,
        _ => 1.0,
    };
    deck.duck += (duck - deck.duck) * (1.0 - (-7.0 * time.delta_secs()).exp());
    for (e, mut t, mut sink) in &mut q {
        let on = t.name == deck.now;
        t.gain = (t.gain + time.delta_secs() * if on { 2.0 } else { -1.4 }).clamp(0.0, 1.0);
        if !on && t.gain <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        sink.set_volume(Volume::Linear(if deck.muted { 0.0 } else { MUSIC * t.gain * deck.duck * settings.music as f32 / USUAL }));
        // Slowed time drags the record down with it, and a fast game lifts it a little. A listener hears it as it was made.
        let lift = if listening.0.is_some() { 1.0 } else { 1.0 + 0.12 * (settings.pace() - 1.0) };
        sink.set_speed(lift * (0.62 + 0.38 * ((clock.scale - 0.35) / 0.65).clamp(0.0, 1.0)));
    }
}

fn effects(mut commands: Commands, time: Res<Time>, settings: Res<Settings>, talk: Query<(), With<Speaking>>, mut deck: ResMut<Deck>, mut msgs: MessageReader<Sfx>) {
    let now = time.elapsed_secs();
    let calm = if talk.is_empty() { 1.0 } else { 0.6 };
    for Sfx(name) in msgs.read().copied() {
        let Some((_, gain, gap)) = EFFECTS.iter().find(|e| e.0 == name).copied() else {
            warn!("unknown sound {name}");
            continue;
        };
        if deck.muted || deck.last.get(name).is_some_and(|t| now - t < gap) {
            continue;
        }
        deck.last.insert(name, now);
        commands.spawn((
            AudioPlayer(deck.clips[name].clone()),
            PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(gain * calm * settings.sound as f32 / USUAL), speed: 0.95 + 0.1 * fastrand::f32(), ..default() },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A missing file would only be a warning in the log and silence in the game.
    #[test]
    fn every_region_has_music_of_its_own_for_flight_and_fight() {
        let mut all: Vec<_> = music().collect();
        for name in &all {
            assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/audio/{name}.flac")).exists(), "{name} is missing: run tools/make_audio.py");
        }
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n, "two places share a piece of music");
        assert!(World::ALL.iter().all(|w| w.levels().len() == regions(*w).len()));
    }

    #[test]
    fn every_piece_of_music_can_be_heard_in_the_settings() {
        let listed = pieces();
        assert!(music().all(|name| listed.iter().filter(|p| p.2 == name).count() == 1), "{listed:?}");
        assert_eq!(listed.len(), music().count());
        assert!(listed.iter().enumerate().all(|(i, p)| listed[..i].iter().all(|q| q.1 != p.1)), "two pieces have one name");
    }
}
