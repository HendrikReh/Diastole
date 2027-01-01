//! Sound effects by name and a music deck that crossfades between tracks.

use std::{collections::HashMap, sync::LazyLock};

use bevy::{
    audio::{Decodable, PlaybackMode, Source, Volume},
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, block_on},
};

use crate::{Clock, Options, Screen, boss::{self, Boss}, chance, play::Run, scene::Theme, scores::Scores, settings::Settings, shop::Halted, voice::Speaking, world::World};

/// Plays `assets/audio/sfx_<name>.flac`.
#[derive(Message, Clone, Copy)]
pub struct Sfx(pub &'static str);

/// Effect names with their mix level and the shortest gap between repeats.
const EFFECTS: [(&str, f32, f32); 31] = [
    ("shot", 0.16, 0.05), ("lance", 0.30, 0.08), ("hornet", 0.26, 0.1), ("hit", 0.20, 0.04), ("thud", 0.28, 0.07),
    ("boom_small", 0.55, 0.05), ("boom_big", 0.80, 0.09), ("boom_boss", 0.85, 0.5), ("nectar", 0.26, 0.045), ("power", 0.50, 0.1),
    ("hurt", 0.65, 0.1), ("slow_in", 0.45, 0.1), ("slow_out", 0.40, 0.1), ("move", 0.35, 0.02), ("buy", 0.50, 0.05),
    ("deny", 0.35, 0.1), ("warning", 0.55, 0.5), ("heart", 0.60, 0.3),
    ("spit", 0.30, 0.06), ("roar", 0.85, 0.8), ("ray", 0.55, 0.5), ("hiss", 0.50, 0.3),
    ("shield_on", 0.42, 0.1), ("shield_off", 0.36, 0.1), ("dare", 0.30, 0.06),
    ("cut", 0.60, 0.1), ("turn", 0.55, 0.1), ("wreck_small", 0.55, 0.05), ("wreck_big", 0.80, 0.09), ("wreck_boss", 0.85, 0.5),
    ("hook", 0.34, 0.09),
];
const TRACKS: [&str; 5] = ["music_title", "music_title_bionic", "music_shop", "jingle_win", "jingle_over"];
const MUSIC: f32 = 0.55;
/// The volume setting at which the mix is as loud as it was made.
pub const USUAL: f32 = 8.0;

/// What the player listens to in the settings. It takes the place of the music that belongs to the game.
#[derive(Resource, Default)]
pub struct Listening(pub Option<&'static str>);

/// From the lowest to the highest notes, for whatever dances to the music.
pub const BANDS: usize = 32;
/// Moments in a second of a listened piece.
const MOMENTS: f32 = 40.0;
type Moments = Vec<[f32; BANDS]>;

/// What the music does right now: how strong each band is, from 0 to 1, and how far the piece has come.
#[derive(Resource, Default)]
pub struct Heard {
    pub bands: [f32; BANDS],
    pub way: f32,
    /// Pieces that somebody has listened to closely, and the one that is being listened to.
    known: HashMap<&'static str, Moments>,
    busy: Option<(&'static str, Task<Moments>)>,
}

impl Heard {
    pub fn loudness(&self) -> f32 {
        self.bands.iter().sum::<f32>() / BANDS as f32
    }
}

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
    app.init_resource::<Listening>().init_resource::<Heard>().add_systems(PreStartup, load).add_systems(Update, ((choose, mix).chain(), hear.run_if(in_state(Screen::Settings).and_then(|o: Res<Options>| o.steady.is_empty())))).add_systems(PostUpdate, effects.in_set(crate::simulation::Phase::Feedback));
}

/// Every piece of music there is.
fn music() -> impl Iterator<Item = &'static str> {
    TRACKS.into_iter().chain(World::ALL.into_iter().flat_map(World::route).flat_map(|r| [r.music.0, r.music.1]))
}

type Piece = (&'static str, String, &'static str);

/// The same for the settings, first the regions of a world and then its fights: the heading it is listed under, what it is called there, and its name.
pub fn pieces() -> &'static [Piece] {
    // The levels are compiled into the game. Opening the music page a second time cannot change their titles.
    static LIST: LazyLock<Vec<Piece>> = LazyLock::new(catalogue);
    &LIST
}

fn catalogue() -> Vec<Piece> {
    let worlds = World::ALL.into_iter().flat_map(|world| {
        let head = world.words().name;
        let lands = world.levels().into_iter().zip(world.route()).map(move |(l, r)| (head, l.title.to_uppercase(), r.music.0));
        // A boss may be called like the region it lives in.
        let fights = world.route().iter().enumerate().map(move |(i, r)| (head, boss::name(world, i).into(), r.music.1));
        lands.chain(fights)
    });
    let rest = TRACKS.into_iter().zip(["TITLE SCREEN", "TITLE, BIONIC", "THE GRAFTER'S HOLLOW", "BOSS BEATEN", "FALLEN"]).map(|(name, label)| ("OTHER", label.into(), name));
    worlds.chain(rest).collect()
}

/// How many of them stand in each line there: a world's regions, its fights, and the rest.
pub fn rows() -> [usize; 5] {
    let [living, bionic] = World::ALL.map(World::regions);
    [living, living, bionic, bionic, TRACKS.len()]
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

fn choose(mut commands: Commands, screen: Res<State<Screen>>, halted: Res<Halted>, settings: Res<Settings>, theme: Res<Theme>, run: Option<Res<Run>>, boss: Query<(), With<Boss>>, tracks: Query<&Track>, mut listening: ResMut<Listening>, mut deck: ResMut<Deck>) {
    deck.place = match screen.get() {
        Screen::Loading => return,
        Screen::Title | Screen::Scores | Screen::Ships => if settings.world == World::Living { "music_title" } else { "music_title_bionic" },
        Screen::Regions => theme.0.region(theme.1).music.0,
        Screen::Paused | Screen::Settings | Screen::About => deck.place,
        Screen::Shop if halted.0 => deck.place,
        Screen::Gift | Screen::Shop => "music_shop",
        Screen::GameOver => "jingle_over",
        Screen::Victory => "jingle_win",
        Screen::Playing => match run {
            Some(r) if r.cleared() => "jingle_win",
            Some(r) => {
                let (calm, fight) = r.world().region(r.level).music;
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

/// Every piece is listened to once, in the background, and then followed by where it is.
fn hear(time: Res<Time>, deck: Res<Deck>, settings: Res<Settings>, clips: Res<Assets<AudioSource>>, tracks: Query<(&Track, &AudioSink)>, mut heard: ResMut<Heard>) {
    let heard = &mut *heard;
    if let Some((name, task)) = heard.busy.take() {
        if task.is_finished() {
            heard.known.insert(name, block_on(task));
        } else {
            heard.busy = Some((name, task));
        }
    }
    let mut now = [0.0; BANDS];
    if let Some((t, sink)) = tracks.iter().find(|(t, _)| t.name == deck.now) {
        if let Some(m) = heard.known.get(t.name).filter(|m| !m.is_empty()) {
            let at = (sink.position().as_secs_f32() * MOMENTS) as usize % m.len();
            heard.way = at as f32 / m.len() as f32;
            // Whoever has turned the music off sees that it is off.
            now = m[at].map(|b| if settings.music == 0 { 0.0 } else { b * t.gain });
        } else if heard.busy.is_none() && let Some(clip) = clips.get(&deck.clips[t.name]).cloned() {
            heard.busy = Some((t.name, AsyncComputeTaskPool::get().spawn(async move { listen(&clip) })));
        }
    }
    // Up at once and down slowly, as the eye likes it.
    let fall = (-5.0 * time.delta_secs()).exp();
    for (b, new) in heard.bands.iter_mut().zip(now) {
        *b = (*b * fall).max(new);
    }
}

/// Sends a piece through a row of filters, each for its own part of the scale.
fn listen(clip: &AudioSource) -> Moments {
    let sound = clip.decoder();
    let (channels, rate) = (sound.channels().get() as usize, sound.sample_rate().get() as f32);
    let all: Vec<f32> = sound.collect();
    let mono: Vec<f32> = all.chunks(channels).map(|c| c.iter().sum::<f32>() / channels as f32).collect();
    let step = (rate / MOMENTS) as usize;
    let mut out = vec![[0.0; BANDS]; mono.len() / step];
    let mut loudest: f32 = 0.0;
    let mut tops = [0.0; BANDS];
    for (b, top) in tops.iter_mut().enumerate() {
        // A band-pass of two poles, from a deep bass to the shimmer of a cymbal.
        let w = std::f32::consts::TAU * 45.0 * (9000.0_f32 / 45.0).powf(b as f32 / (BANDS - 1) as f32) / rate;
        let a = w.sin() / 8.0;
        let (gain, c1, c2) = (a / (1.0 + a), 2.0 * w.cos() / (1.0 + a), (a - 1.0) / (1.0 + a));
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for (moment, part) in out.iter_mut().zip(mono.chunks(step)) {
            let mut power = 0.0;
            for x in part {
                let y = gain * (x - x2) + c1 * y1 + c2 * y2;
                (x2, x1, y2, y1) = (x1, *x, y1, y);
                power += y * y;
            }
            moment[b] = (power / step as f32).sqrt();
        }
        let mut sorted: Vec<f32> = out.iter().map(|m| m[b]).collect();
        sorted.sort_by(f32::total_cmp);
        *top = sorted.get(sorted.len() * 97 / 100).copied().unwrap_or(0.0);
        loudest = loudest.max(*top);
    }
    // High notes are weaker than low ones, so each band is measured by its own best. One with next to nothing in it stays low.
    for m in &mut out {
        for (v, top) in m.iter_mut().zip(tops) {
            *v = (*v / top.max(loudest * 0.02).max(1e-6)).min(1.0);
        }
    }
    out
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
            PlaybackSettings { mode: PlaybackMode::Despawn, volume: Volume::Linear(gain * calm * settings.sound as f32 / USUAL), speed: 0.95 + 0.1 * chance::f32(), ..default() },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A missing file would only be a warning in the log and silence in the game.
    #[test]
    fn every_region_has_music_of_its_own_for_flight_and_fight() {
        for (effect, ..) in EFFECTS {
            assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/audio/sfx_{effect}.flac")).is_file(), "{effect}");
        }
        let mut all: Vec<_> = music().collect();
        for name in &all {
            assert!(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("assets/audio/{name}.flac")).exists(), "{name} is missing: run tools/make_audio.py");
        }
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n, "two places share a piece of music");
        assert!(World::ALL.iter().all(|w| w.levels().len() == w.route().len()));
    }

    #[test]
    fn the_ear_follows_a_piece_from_start_to_end() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/audio/jingle_win.flac");
        let heard = listen(&AudioSource { bytes: std::fs::read(path).unwrap().into() });
        let seconds = heard.len() as f32 / MOMENTS;
        assert!((5.0..8.0).contains(&seconds), "{seconds} seconds");
        assert!(heard.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
        assert!((0..BANDS).all(|b| heard.iter().any(|m| m[b] > 0.1)), "a band that never moves");
    }

    #[test]
    fn music_browsing_reuses_the_same_tracks_in_flight_then_fight_order() {
        let all = pieces();
        let mut start = 0;
        for world in World::ALL {
            for (i, (region, level)) in world.route().iter().zip(world.levels()).enumerate() {
                let name = world.words().name;
                assert_eq!(all[start + i], (name, level.title.to_uppercase(), region.music.0));
                assert_eq!(all[start + world.regions() + i], (name, boss::name(world, i).into(), region.music.1));
            }
            start += 2 * world.regions();
        }
        for i in 0..1000 {
            let at = i % all.len();
            assert!(std::ptr::eq(&all[at], &pieces()[at]));
        }
    }

    #[test]
    fn every_piece_of_music_can_be_heard_in_the_settings() {
        let listed = pieces();
        assert!(music().all(|name| listed.iter().filter(|p| p.2 == name).count() == 1), "{listed:?}");
        assert_eq!(listed.len(), music().count());
        assert!(listed.iter().enumerate().all(|(i, p)| listed[..i].iter().all(|q| q.1 != p.1)), "two pieces have one name");
    }
}
