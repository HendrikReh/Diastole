//! Local headless flight recordings. Only explicit setup fields and logical commands may leave the simulation.

use std::{
    fs::File,
    hash::{DefaultHasher, Hash, Hasher},
    io::{Read, Write},
    path::Path,
};

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{
    Clock, Options, Screen, design::{Cue, GIFTS}, input::Intent, options::{PURSE, WARP},
    play::{Enemy, Pickup, Player, Run, Shot}, seed::Seed, world,
};

const FORMAT: u32 = 2;
// Arrival protection changes target selection and damage before a guardian is in position.
const SIMULATION: u32 = 2;
pub const MAX_TICKS: u32 = 108_000;
const MAX_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    format: u32,
    simulation: u32,
    platform: String,
    build: u64,
    content: u64,
}

impl Version {
    pub fn current() -> std::io::Result<Self> {
        // Compare the actual executable even in a dirty checkout. This is a compatibility check only.
        let mut build = DefaultHasher::new();
        let mut file = File::open(std::env::current_exe()?)?;
        let mut bytes = [0; 65536];
        loop {
            let n = file.read(&mut bytes)?;
            if n == 0 { break }
            build.write(&bytes[..n]);
        }
        let mut content = DefaultHasher::new();
        for w in world::World::ALL {
            format!("{:?}", w.levels()).hash(&mut content);
        }
        Ok(Self {
            format: FORMAT, simulation: SIMULATION,
            platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
            build: build.finish(), content: content.finish(),
        })
    }

    fn check(&self, expected: &Self) -> Result<(), String> {
        for (same, field) in [
            (self.format == expected.format, "format"), (self.simulation == expected.simulation, "simulation"),
            (self.platform == expected.platform, "platform"), (self.content == expected.content, "content"),
            (self.build == expected.build, "build"),
        ] {
            if !same {
                return Err(format!("Incompatible recording {field}."));
            }
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    version: Version,
    seed: u64,
    world: String,
    ship: String,
    region: String,
    kit: u8,
    nectar: u32,
    gifts: Vec<String>,
    at: Option<String>,
    god: bool,
    bold: bool,
    warp: f32,
}

impl Header {
    pub fn new(o: &Options, version: Version) -> Self {
        let world = o.world.unwrap_or_default();
        Self {
            version, seed: o.seed.expect("flight seed"), world: world.key().into(),
            ship: o.ship.unwrap_or_default().key().into(), region: world.land(o.level).into(), kit: o.kit, nectar: o.nectar,
            gifts: o.gifts.iter().map(|g| g.key().into()).collect(),
            at: o.at.map(|c| match c {
                Cue::Guardian => "guardian", Cue::Shop => "shop", Cue::Boss => "boss",
                Cue::Wave { .. } => unreachable!("not a starting cue"),
            }.into()),
            god: o.god, bold: o.bold, warp: o.warp,
        }
    }

    pub fn options(&self) -> Result<Options, String> {
        let world = world::World::parse(&self.world).ok_or("Unknown world.")?;
        let ship = Seed::parse(&self.ship).ok_or("Unknown ship.")?;
        let level = world.route().iter().position(|r| r.key == self.region).ok_or("Unknown region in this world.")?;
        if !WARP.contains(&self.warp)
            || self.gifts.len() > GIFTS.len() || self.nectar > PURSE
        {
            return Err("Invalid recording setup.".into());
        }
        let gifts = self.gifts.iter().map(|key| GIFTS.into_iter().find(|g| g.key() == key).ok_or("Unknown gift.")).collect::<Result<_, _>>()?;
        let at = match self.at.as_deref() {
            None => None, Some("guardian") => Some(Cue::Guardian), Some("shop") => Some(Cue::Shop),
            Some("boss") => Some(Cue::Boss), _ => return Err("Unknown starting cue.".into()),
        };
        Ok(Options {
            headless: true, demo: true, seed: Some(self.seed), world: Some(world), ship: Some(ship), level,
            kit: self.kit, nectar: self.nectar, gifts, at, god: self.god, bold: self.bold, warp: self.warp, ..default()
        })
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Choice {
    #[default]
    None,
    Gift(usize),
    Buy(usize),
    Leave,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub tick: u32,
    pub nanos: u64,
    pub input: Intent,
    pub pause: bool,
    pub choice: Choice,
    pub checkpoint: Option<u64>,
}

pub fn path_ok(path: &Path) -> Result<(), String> {
    if crate::storage::inside_profile(path) {
        return Err("Keep recordings outside the player profile.".into());
    }
    if path.extension().is_none_or(|ext| ext != "flight") {
        return Err("Choose a .flight file.".into());
    }
    Ok(())
}

pub fn save(path: &Path, header: &Header, frames: &[Frame]) -> Result<(), String> {
    path_ok(path)?;
    let mut bytes = Vec::new();
    serde_json::to_writer(&mut bytes, header).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    for frame in frames {
        serde_json::to_writer(&mut bytes, frame).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
    }
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Recording exceeds 32 MiB.".into());
    }
    File::create_new(path).and_then(|mut file| file.write_all(&bytes)).map_err(|e| format!("Cannot create recording: {e}"))
}

pub fn load(path: &Path, version: &Version) -> Result<(Options, Vec<Frame>), String> {
    path_ok(path)?;
    let mut text = String::new();
    if !path.is_file() {
        return Err("Expected a regular recording file.".into());
    }
    let file = File::open(path).map_err(|e| format!("Cannot open recording: {e}"))?;
    if !file.metadata().is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES) {
        return Err("Expected a regular recording up to 32 MiB.".into());
    }
    file.take(MAX_BYTES + 1).read_to_string(&mut text).map_err(|e| e.to_string())?;
    if text.len() as u64 > MAX_BYTES {
        return Err("Recording exceeds 32 MiB.".into());
    }
    decode(&text, version)
}

fn decode(text: &str, version: &Version) -> Result<(Options, Vec<Frame>), String> {
    let mut lines = text.lines();
    let header: Header = serde_json::from_str(lines.next().filter(|s| s.len() <= 4096).ok_or("Missing or oversized header.")?)
        .map_err(|e| format!("Invalid header: {e}"))?;
    header.version.check(version)?;
    let opts = header.options()?;
    let mut frames = Vec::new();
    for (i, line) in lines.enumerate() {
        let tick = i + 1;
        if tick > MAX_TICKS as usize || line.len() > 1024 {
            return Err(format!("Recording limit exceeded at tick {tick}."));
        }
        let frame: Frame = serde_json::from_str(line).map_err(|e| format!("Invalid command at tick {tick}: {e}"))?;
        if frame.tick as usize != tick || !(1..=1_000_000_000).contains(&frame.nanos)
            || !frame.input.dir.is_finite() || frame.input.dir.length_squared() > 1.001
            || !frame.input.drag.is_finite() || frame.input.drag.length_squared() > 1e8
        {
            return Err(format!("Invalid command at tick {tick}."));
        }
        frames.push(frame);
    }
    if frames.last().is_none_or(|f| f.checkpoint.is_none()) {
        return Err("Missing final checkpoint.".into());
    }
    Ok((opts, frames))
}

/// Include every command between checkpoints, even when a press had no effect.
pub fn observe(history: &mut DefaultHasher, frame: &Frame) {
    let i = frame.input;
    (frame.tick, frame.nanos, frame.pause, frame.choice).hash(history);
    (i.dir.to_array().map(f32::to_bits), i.drag.to_array().map(f32::to_bits), i.fire, i.bomb, i.slow, i.shield).hash(history);
}

pub fn checkpoint(w: &mut World, history: &DefaultHasher) -> u64 {
    let mut hash = history.clone();
    w.resource::<State<Screen>>().get().hash(&mut hash);
    let clock = w.resource::<Clock>();
    [clock.dt, clock.real, clock.t, clock.t_real, clock.scale, clock.hush].map(f32::to_bits).hash(&mut hash);
    clock.want_slow.hash(&mut hash);
    let run = w.resource::<Run>();
    (run.world().key(), run.seed().key(), run.level, run.next_row, run.score, run.kills, run.cash(), run.lives(), run.bombs).hash(&mut hash);
    (run.hull.to_bits(), run.breath.to_bits(), run.random.state()).hash(&mut hash);
    format!("{:?} {:?} {:?} {:?}", run.shield, run.nerve, run.loadout, run.gifts).hash(&mut hash);
    let xy = |t: &Transform| t.translation.truncate().to_array().map(f32::to_bits);
    for (t, p) in w.query::<(&Transform, &Player)>().iter(w) {
        (xy(t), p.vel.to_array().map(f32::to_bits), p.invuln.to_bits()).hash(&mut hash);
    }
    let mut enemies: Vec<_> = w.query::<(&Transform, &Enemy)>().iter(w).map(|(t, e)| (e.order, e.kind, xy(t), e.hp.to_bits(), e.armored)).collect();
    enemies.sort_unstable_by_key(|e| e.0);
    enemies.hash(&mut hash);
    let mut shots: Vec<_> = w.query::<(&Transform, &Shot)>().iter(w).map(|(t, s)| {
        (xy(t), s.vel.to_array().map(f32::to_bits), [s.damage, s.life, s.radius, s.splash].map(f32::to_bits), s.foe, s.homing)
    }).collect();
    shots.sort_unstable();
    shots.hash(&mut hash);
    let origin = w.query::<&crate::boss::Boss>().single(w).map_or(Vec2::ZERO, crate::boss::Boss::at);
    let mut beams: Vec<_> = w.query::<&crate::boss::Beam>().iter(w).map(|beam| beam.geometry(origin)).collect();
    beams.sort_unstable();
    beams.hash(&mut hash);
    let mut drops: Vec<_> = w.query::<(&Transform, &Pickup)>().iter(w).map(|(t, p)| (xy(t), *p)).collect();
    drops.sort_unstable();
    drops.hash(&mut hash);
    hash.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version() -> Version {
        Version { format: FORMAT, simulation: SIMULATION, platform: "local".into(), build: 19, content: 22 }
    }

    fn header() -> Header {
        Header::new(&Options {
            seed: Some(u64::MAX), level: 2, warp: 1.7, world: Some(world::World::Bionic), god: true, at: Some(Cue::Shop),
            gifts: vec![GIFTS[0]], nectar: 93, kit: 1, ..default()
        }, version())
    }

    fn frame() -> Frame {
        Frame {
            tick: 1, nanos: 16_666_667, input: Intent { dir: Vec2::from_angle(1.7), drag: vec2(-0.15, 2.4), shield: true, ..default() },
            pause: false, choice: Choice::None, checkpoint: Some(33),
        }
    }

    #[test]
    fn exact_commands_round_trip_and_bad_headers_or_ticks_fail_closed() {
        let header = serde_json::to_string(&header()).unwrap();
        let data = format!("{header}\n{}\n", serde_json::to_string(&frame()).unwrap());
        let (opts, frames) = decode(&data, &version()).unwrap();
        assert_eq!(frames, [frame()]);
        assert_eq!(serde_json::to_string(&Header::new(&opts, version())).unwrap(), header);
        for other in [
            Version { format: 0, ..version() }, Version { simulation: 0, ..version() },
            Version { platform: "other".into(), ..version() }, Version { build: 0, ..version() }, Version { content: 0, ..version() },
        ] {
            assert!(decode(&data, &other).is_err());
        }
        for bad in [
            header, data.replace("\"tick\":1", "\"tick\":2"), data.replace("16666667", "0"),
            data.replace("\"checkpoint\":33", "\"checkpoint\":null"), data.replace("\"region\":\"cradle\"", "\"region\":\"trench\""),
        ] {
            assert!(decode(&bad, &version()).is_err());
        }
    }

    #[test]
    fn recording_never_replaces_a_file_or_uses_a_profile() {
        crate::storage::scratch_profile(|dir| {
            assert!(path_ok(&dir.join("scores.txt")).is_err());
            assert!(path_ok(&dir.join("test.flight")).is_err());
            assert_eq!(dir.read_dir().unwrap().count(), 0);
            let path = dir.with_extension("flight");
            save(&path, &header(), &[frame()]).unwrap();
            assert!(save(&path, &header(), &[]).is_err());
            assert_eq!(load(&path, &version()).unwrap().1, [frame()]);
            std::fs::remove_file(path).unwrap();
        });
    }
}
