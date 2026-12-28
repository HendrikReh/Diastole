//! Pure game design data and maths: no Bevy systems, so all of it is unit-tested.

use bevy::{
    math::{Vec2, Vec3, vec2, vec3},
    prelude::Component,
};

/// Half-extents of the playfield in world units. A 16:9 window shows 23.1 to each side.
pub const HALF_W: f32 = 22.0;
pub const HALF_H: f32 = 13.0;
/// Enemies further to the side than this hold their fire. There are enough of them for the
/// whole width, and all of them aiming at one ship would leave no gap.
pub const EARSHOT: f32 = 15.0;
/// Edge length of one map cell; a map row is [`COLS`] cells wide.
pub const CELL: f32 = 4.0;
pub const COLS: usize = 11;
/// World speed while the pilot holds its breath.
pub const SLOW: f32 = 0.35;

// --- regions ---------------------------------------------------------------

/// The regions in the order they are flown. What belongs to one of them asks by name, so that another can be put in between.
pub const JUNGLE: usize = 0;
pub const SWAMP: usize = 1;
pub const REEF: usize = 2;
pub const DESERT: usize = 3;
pub const RIDGE: usize = 4;
pub const TRENCH: usize = 5;
pub const LAVA: usize = 6;
pub const REGIONS: usize = LAVA + 1;

// --- enemies ---------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Spore,
    Moth,
    Dangler,
    Dart,
    Puffball,
    Gourd,
    Bloom,
    Spitter,
    Matron,
    Bud,
    Sac,
    MawCore,
    CapCore,
    Puff,
    Club,
    HeartCore,
    /// Hangs in the dark like nectar, and bites.
    Lure,
    Bell,
    ChainHead,
}

pub struct Stats {
    pub model: &'static str,
    pub hp: f32,
    pub radius: f32,
    pub score: u32,
    /// Nectar dropped on death, in currency.
    pub cash: u32,
    pub contact: f32,
}

impl Kind {
    pub fn stats(self) -> Stats {
        let s = |model, hp, radius, score, cash, contact| Stats { model, hp, radius, score, cash, contact };
        match self {
            Kind::Spore => s("spore", 2.0, 0.80, 50, 5, 15.0),
            Kind::Moth => s("moth", 3.0, 0.90, 80, 10, 15.0),
            Kind::Dangler => s("dangler", 9.0, 0.85, 150, 20, 25.0),
            Kind::Dart => s("dart", 4.0, 0.75, 120, 10, 25.0),
            Kind::Puffball => s("puffball", 8.0, 0.90, 160, 15, 20.0),
            Kind::Gourd => s("gourd", 26.0, 1.05, 300, 40, 35.0),
            Kind::Bloom => s("bloom", 10.0, 0.90, 200, 20, 15.0),
            Kind::Spitter => s("gun_jungle", 12.0, 1.0, 250, 20, 15.0),
            Kind::Matron => s("matron_jungle", 150.0, 1.30, 3000, 150, 30.0),
            Kind::Bud => s("bud", 26.0, 0.75, 400, 25, 25.0),
            Kind::Sac => s("sac", 26.0, 0.75, 500, 25, 20.0),
            Kind::MawCore => s("mawcore", 170.0, 1.40, 8000, 250, 35.0),
            Kind::CapCore => s("capcore", 300.0, 1.60, 12000, 300, 35.0),
            Kind::Puff => s("puff", 44.0, 0.85, 700, 30, 25.0),
            Kind::Club => s("sac", 120.0, 1.15, 2500, 75, 35.0),
            Kind::HeartCore => s("heartcore", 320.0, 1.20, 20000, 400, 35.0),
            Kind::Lure => s("lure", 9.0, 0.85, 250, 50, 25.0),
            Kind::Bell => s("bell", 17.0, 0.90, 600, 20, 25.0),
            Kind::ChainHead => s("chainhead", 290.0, 1.35, 16000, 350, 35.0),
        }
    }

    /// Name shown in the shop's forecast of the stretch ahead.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Spore => "spiked spores",
            Kind::Moth => "petal moths",
            Kind::Dangler => "danglers",
            Kind::Dart => "dart seeds",
            Kind::Puffball => "puffballs",
            Kind::Gourd => "armoured gourds",
            Kind::Bloom => "bloom turrets",
            Kind::Spitter => "spitters on the walls",
            Kind::Lure => "nectar that bites",
            _ => "something large",
        }
    }

    /// What it throws in a region. Every kind has its own, so that a shot tells where it came from.
    pub fn ammo(self, region: usize) -> Option<Ammo> {
        let region = region.min(REGIONS - 1);
        Some(match self {
            Kind::Moth => Ammo::Scale,
            Kind::Dangler => Ammo::Drop,
            Kind::Puffball => Ammo::Spore,
            Kind::Gourd => Ammo::Pip,
            Kind::Bloom => Ammo::Petal,
            Kind::Spitter => [Ammo::Thorn, Ammo::Toadstool, Ammo::Jelly, Ammo::Fang, Ammo::Icicle, Ammo::Fry, Ammo::Cinder][region],
            Kind::Matron => Ammo::Stamen(region),
            Kind::Bud => Ammo::Bud,
            Kind::MawCore | Kind::Sac => if region == JUNGLE { Ammo::Trap } else { Ammo::Pearl },
            Kind::CapCore | Kind::Puff => if region == SWAMP { Ammo::Gill } else { Ammo::Frost },
            Kind::HeartCore | Kind::Club => if region == DESERT { Ammo::Bone } else { Ammo::Clot },
            Kind::ChainHead | Kind::Bell => Ammo::Hoop,
            Kind::Spore | Kind::Dart | Kind::Lure => return None,
        })
    }

    /// Grows on an obstacle. Shots that strike the block hurt what grows on it.
    pub fn rooted(self) -> bool {
        matches!(self, Kind::Bloom | Kind::Spitter)
    }

    fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "spore" => Kind::Spore,
            "moth" => Kind::Moth,
            "dangler" => Kind::Dangler,
            "dart" => Kind::Dart,
            "puffball" => Kind::Puffball,
            "gourd" => Kind::Gourd,
            // The same behaviour in the bionic world, under the names it has there.
            "mite" => Kind::Spore,
            "wiremoth" => Kind::Moth,
            "suture" => Kind::Dangler,
            "lancet" => Kind::Dart,
            "node" => Kind::Puffball,
            "hauler" => Kind::Gourd,
            _ => return None,
        })
    }
}

/// What enemies throw: a small creature or a small machine that takes after whoever throws it. Each guardian has its own, and so its
/// region says which one it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Ammo {
    Scale,
    Drop,
    Spore,
    Pip,
    Petal,
    Thorn,
    Toadstool,
    Jelly,
    Fang,
    Icicle,
    Fry,
    Cinder,
    Stamen(usize),
    Bud,
    Trap,
    Gill,
    Pearl,
    Bone,
    Frost,
    Hoop,
    Clot,
    /// The heavy one that bursts.
    Seed,
    // From here on: what the machines of the bionic world throw.
    Filing,
    Stitch,
    Pulse,
    Slug,
    Arc,
    Rivet,
    Coolant,
    Larva,
    Slag,
    Glyph,
    Tooth,
    Lens(usize),
    Mote,
    Glance,
    Dose,
    Clamp,
    Cog,
    Word,
    Tick,
    /// Marks where the ship was, and bursts there.
    Echo,
}

impl Ammo {
    pub const MODELS: [&str; 28] = [
        "scale", "drop", "spore", "pip", "petal", "thorn", "toadstool", "jelly", "fang", "icicle", "fry", "cinder", "bud",
        "stamen_jungle", "stamen_swamp", "stamen_water", "stamen_desert", "stamen_mountain", "stamen_trench", "stamen_lava",
        "trap", "gill", "pearl", "bone", "frost", "hoop", "clot", "seed",
    ];
    /// Those of the bionic world. What is grey on them takes the light of the region.
    pub const MACHINES: [&str; 25] = [
        "filing", "stitch", "pulse", "slug", "arc", "rivet", "coolant", "larva", "slag", "glyph", "tooth", "mote",
        "lens_skin", "lens_mains", "lens_cradle", "lens_works", "lens_mind", "lens_engine",
        "glance", "dose", "clamp", "cog", "word", "tick", "echo",
    ];

    pub fn model(self) -> &'static str {
        match self {
            Ammo::Scale => "scale",
            Ammo::Drop => "drop",
            Ammo::Spore => "spore",
            Ammo::Pip => "pip",
            Ammo::Petal => "petal",
            Ammo::Thorn => "thorn",
            Ammo::Toadstool => "toadstool",
            Ammo::Jelly => "jelly",
            Ammo::Fang => "fang",
            Ammo::Icicle => "icicle",
            Ammo::Fry => "fry",
            Ammo::Cinder => "cinder",
            Ammo::Stamen(r) => ["stamen_jungle", "stamen_swamp", "stamen_water", "stamen_desert", "stamen_mountain", "stamen_trench", "stamen_lava"][r.min(REGIONS - 1)],
            Ammo::Bud => "bud",
            Ammo::Trap => "trap",
            Ammo::Gill => "gill",
            Ammo::Pearl => "pearl",
            Ammo::Bone => "bone",
            Ammo::Frost => "frost",
            Ammo::Hoop => "hoop",
            Ammo::Clot => "clot",
            Ammo::Seed => "seed",
            Ammo::Filing => "filing",
            Ammo::Stitch => "stitch",
            Ammo::Pulse => "pulse",
            Ammo::Slug => "slug",
            Ammo::Arc => "arc",
            Ammo::Rivet => "rivet",
            Ammo::Coolant => "coolant",
            Ammo::Larva => "larva",
            Ammo::Slag => "slag",
            Ammo::Glyph => "glyph",
            Ammo::Tooth => "tooth",
            Ammo::Lens(r) => ["lens_skin", "lens_mains", "lens_cradle", "lens_works", "lens_mind", "lens_engine"][r.min(5)],
            Ammo::Mote => "mote",
            Ammo::Glance => "glance",
            Ammo::Dose => "dose",
            Ammo::Clamp => "clamp",
            Ammo::Cog => "cog",
            Ammo::Word => "word",
            Ammo::Tick => "tick",
            Ammo::Echo => "echo",
        }
    }

    /// Turns per second, in radians, for what spins flat. The others point where they fly.
    pub fn spin(self) -> Option<f32> {
        match self {
            Ammo::Spore => Some(3.0),
            Ammo::Petal => Some(-7.0),
            Ammo::Gill => Some(1.4),
            Ammo::Pearl => Some(-2.6),
            Ammo::Frost => Some(-1.6),
            Ammo::Trap => Some(1.6),
            Ammo::Clot => Some(1.2),
            Ammo::Seed => Some(1.6),
            // Of the guardians, those that are round.
            Ammo::Stamen(SWAMP) => Some(1.0),
            Ammo::Stamen(DESERT) => Some(-6.5),
            Ammo::Stamen(TRENCH) => Some(1.0),
            Ammo::Stamen(LAVA) => Some(2.2),
            Ammo::Lens(_) => match self.model() {
                "lens_mains" => Some(3.0),
                "lens_works" => Some(7.5),
                "lens_engine" => Some(-5.0),
                _ => None,
            },
            Ammo::Pulse => Some(1.0),
            Ammo::Arc => Some(14.0),
            Ammo::Glyph => Some(-2.0),
            Ammo::Mote => Some(5.0),
            Ammo::Cog => Some(-4.0),
            Ammo::Echo => Some(-3.0),
            _ => None,
        }
    }

    /// How far one that points ahead rolls about its axis, and how fast. A moth flutters, a polyp drifts. It never turns over: its face is on top.
    pub fn rock(self) -> (f32, f32) {
        match self {
            Ammo::Scale => (0.9, 11.0),
            Ammo::Jelly | Ammo::Hoop => (0.45, 3.0),
            Ammo::Fry | Ammo::Bone => (0.6, 12.0),
            Ammo::Larva => (0.5, 9.0),
            Ammo::Filing | Ammo::Slug | Ammo::Rivet | Ammo::Dose | Ammo::Tick => (0.0, 0.0),
            Ammo::Word => (0.12, 3.0),
            _ => (0.4, 5.0),
        }
    }

    /// How much longer its body is than usual, `t` seconds on its way. It gets as much thinner. What is alive throbs all the time, and machines
    /// lie still and then twitch.
    pub fn throb(self, t: f32) -> f32 {
        if Self::MACHINES.contains(&self.model()) { 1.0 + 0.20 * ((t * 5.3).sin() * (t * 7.9).sin()).max(0.0).powi(4) } else { 1.0 + 0.10 * (t * 12.0).sin() }
    }
}

/// How a wave flies. Every path is a pure function of time, so a whole wave
/// traces the same line and the player can learn it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Path {
    Sine,
    Vee,
    Loop,
    Sweep,
    Rise,
    Fall,
    Stair,
    Swing,
    Dive,
}

impl Path {
    fn parse(s: &str) -> Option<Path> {
        Some(match s {
            "sine" => Path::Sine,
            "vee" => Path::Vee,
            "loop" => Path::Loop,
            "sweep" => Path::Sweep,
            "rise" => Path::Rise,
            "fall" => Path::Fall,
            "stair" => Path::Stair,
            "swing" => Path::Swing,
            "dive" => Path::Dive,
            _ => return None,
        })
    }

    /// Seconds between members of a wave.
    pub fn interval(self) -> f32 {
        match self {
            Path::Vee => 0.0,
            Path::Fall => 1.1,
            Path::Swing | Path::Stair => 0.9,
            Path::Dive => 0.6,
            _ => 0.36,
        }
    }

    /// Where member `i` of a wave aimed at `x` flies. Falling and diving ones come down side by side.
    pub fn lane(self, x: f32, i: u32) -> f32 {
        let spread = if matches!(self, Path::Fall | Path::Dive) { ((i * 7) % 5) as f32 * 5.0 - 10.0 } else { 0.0 };
        if spread == 0.0 { x } else { (x + spread).clamp(-HALF_W + 1.6, HALF_W - 1.6) }
    }

    /// Position and roll at `t` seconds for member `i` of a wave aimed at column `x0`.
    pub fn at(self, x0: f32, i: u32, t: f32) -> (Vec2, f32) {
        use std::f32::consts::{PI, TAU};
        const TOP: f32 = HALF_H + 2.0;
        let dir = if x0 < 0.0 { 1.0 } else { -1.0 };
        match self {
            Path::Sine => (vec2(x0 + 3.2 * (1.7 * t).sin(), TOP - 5.0 * t), 0.0),
            Path::Vee => {
                let rank = i.div_ceil(2) as f32;
                let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
                (vec2(x0 + side * rank * 1.8, TOP + rank * 1.3 - 4.4 * t), 0.0)
            }
            Path::Loop => {
                let (v, r, y1) = (8.0, 3.6, 3.0);
                let t1 = (TOP - y1) / v;
                let turn = TAU * r / v;
                if t < t1 {
                    (vec2(x0, TOP - v * t), 0.0)
                } else if t < t1 + turn {
                    let a = (t - t1) * v / r;
                    (vec2(x0 + dir * r * (1.0 - a.cos()), y1 - r * a.sin()), dir * a)
                } else {
                    (vec2(x0, y1 - v * (t - t1 - turn)), 0.0)
                }
            }
            Path::Sweep => {
                // Swoops from one upper corner to the other, over the whole width.
                let p = t / 6.0;
                (vec2(dir * (HALF_W + 3.0) * (2.0 * p - 1.0), 15.6 - 14.0 * (PI * p).sin()), dir * 0.8 * (PI * p).cos())
            }
            Path::Rise => (vec2(x0 + 1.8 * (2.1 * t).sin(), -TOP + 4.4 * t), PI),
            Path::Fall => (vec2(x0, TOP - 2.3 * t), 0.0),
            Path::Stair => {
                let (k, f) = ((t / 1.0).floor(), smooth(((t / 1.0).fract() * 2.0).min(1.0)));
                let zig = |k: f32| if (k as i32).rem_euclid(2) == 0 { 0.0 } else { 3.6 * dir };
                (vec2(x0 + zig(k) + (zig(k + 1.0) - zig(k)) * f, TOP - 2.7 * (k + f)), 0.0)
            }
            Path::Swing => {
                let a = 0.95 * (1.9 * t).sin();
                (vec2(x0, TOP + 4.0 - 2.4 * t) + Vec2::from_angle(a).rotate(vec2(0.0, -5.0)), a)
            }
            // Drops in and hovers; the enemy system then launches it at the player.
            Path::Dive => (vec2(x0, TOP - 8.0 * smooth((t / 1.3).min(1.0))), 0.0),
        }
    }
}

/// Smoothstep on 0..1.
pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// --- levels ----------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    Wave { kind: Kind, path: Path, count: u32, x: f32 },
    /// Mid-level guardian: scrolling holds until it falls.
    Guardian,
    Shop,
    Boss,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cell {
    Open,
    Wall,
    /// A wall with a bloom turret on it.
    Turret,
    /// A wall with a spitter on it, which aims at the ship.
    Gun,
    /// Smashable resin plug, hides nectar.
    Scab,
    /// A valve that opens and closes with the heartbeat.
    Valve,
    Stash,
    /// Open water, and something in it that looks like nectar.
    Lure,
}

impl Cell {
    /// Stops ships and shots, and stays.
    pub fn blocks(self) -> bool {
        matches!(self, Cell::Wall | Cell::Turret | Cell::Gun)
    }
}

/// The sides on which a block ends in the open, in quarter turns from the right. The edges of the screen are no sides.
pub fn open_sides(rows: &[Row], row: usize, col: usize) -> Vec<u8> {
    let open = |r: Option<usize>, c: Option<usize>| {
        r.and_then(|r| rows.get(r)).zip(c).and_then(|(r, c)| r.cells.get(c)).is_some_and(|c| !c.blocks())
    };
    let around = [(Some(row), Some(col + 1)), (Some(row + 1), Some(col)), (Some(row), col.checked_sub(1)), (row.checked_sub(1), Some(col))];
    (0..4).zip(around).filter(|(_, (r, c))| open(*r, *c)).map(|(side, _)| side).collect()
}

#[derive(Clone, Debug)]
pub struct Row {
    pub cells: [Cell; COLS],
    pub cues: Vec<Cue>,
}

#[derive(Clone, Debug)]
pub struct Level {
    pub title: String,
    pub speed: f32,
    pub rows: Vec<Row>,
}

/// Parses the text level format documented in `assets/levels/README.md`.
pub fn parse_level(src: &str) -> Result<Level, String> {
    let mut level = Level { title: String::new(), speed: 3.2, rows: vec![] };
    for (n, raw) in src.lines().enumerate() {
        let err = |m: &str| format!("line {}: {m}: {raw:?}", n + 1);
        let line = raw.split("//").next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(v) = line.strip_prefix("title:") {
            level.title = v.trim().into();
            continue;
        }
        if let Some(v) = line.strip_prefix("speed:") {
            level.speed = v.trim().parse().map_err(|_| err("bad speed"))?;
            continue;
        }
        let (map, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let cells: Vec<Cell> = map
            .chars()
            .map(|c| match c {
                '.' => Ok(Cell::Open),
                '#' => Ok(Cell::Wall),
                'b' => Ok(Cell::Turret),
                'c' => Ok(Cell::Gun),
                '=' => Ok(Cell::Scab),
                's' => Ok(Cell::Valve),
                '$' => Ok(Cell::Stash),
                '~' => Ok(Cell::Lure),
                _ => Err(err("unknown map symbol")),
            })
            .collect::<Result<_, _>>()?;
        let cells = cells.try_into().map_err(|_| err("a map row needs 11 cells"))?;
        let mut cues = vec![];
        for cue in rest.split(';').map(str::trim).filter(|c| !c.is_empty()) {
            let w: Vec<&str> = cue.split_whitespace().collect();
            cues.push(match w.as_slice() {
                ["guardian"] => Cue::Guardian,
                ["shop"] => Cue::Shop,
                ["boss"] => Cue::Boss,
                [kind, path, count, x] => Cue::Wave {
                    kind: Kind::parse(kind).ok_or_else(|| err("unknown enemy"))?,
                    path: Path::parse(path).ok_or_else(|| err("unknown path"))?,
                    count: count.parse().map_err(|_| err("bad count"))?,
                    x: x.parse().map_err(|_| err("bad column"))?,
                },
                _ => return Err(err("unknown cue")),
            });
        }
        level.rows.push(Row { cells, cues });
    }
    Ok(level)
}

pub fn levels() -> Vec<Level> {
    [
        include_str!("../assets/levels/1_jungle.txt"),
        include_str!("../assets/levels/2_swamp.txt"),
        include_str!("../assets/levels/3_water.txt"),
        include_str!("../assets/levels/4_desert.txt"),
        include_str!("../assets/levels/5_mountains.txt"),
        include_str!("../assets/levels/6_trench.txt"),
        include_str!("../assets/levels/7_lava.txt"),
    ]
    .iter()
    .map(|s| parse_level(s).expect("built-in levels are covered by tests"))
    .collect()
}

/// What the shop warns about: distinct enemies up to the next shop or boss,
/// and whether any of them attack from behind.
pub fn forecast(rows: &[Row]) -> (Vec<Kind>, bool) {
    let (mut kinds, mut rear) = (vec![], false);
    for row in rows {
        for cue in &row.cues {
            match *cue {
                Cue::Wave { kind, path, .. } => {
                    rear |= path == Path::Rise;
                    if !kinds.contains(&kind) {
                        kinds.push(kind);
                    }
                }
                Cue::Shop | Cue::Boss => return (kinds, rear),
                Cue::Guardian => {}
            }
        }
        for (cell, kind) in [(Cell::Turret, Kind::Bloom), (Cell::Gun, Kind::Spitter), (Cell::Lure, Kind::Lure)] {
            if row.cells.contains(&cell) && !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
    }
    (kinds, rear)
}

/// Centre x of a map column.
pub fn column_x(col: usize) -> f32 {
    (col as f32 - (COLS as f32 - 1.0) / 2.0) * CELL
}

// --- what grows on the obstacles ---------------------------------------------

/// How the spitters of a region shoot.
pub struct Spit {
    /// Seconds between two bursts.
    pub wait: f32,
    pub shots: u32,
    pub speed: f32,
}

/// A spitter swells for this long before it shoots and no longer turns: time to step aside.
pub const SPIT_TELL: f32 = 0.65;
/// Between the shots of one burst.
pub const SPIT_GAP: f32 = 0.17;
/// How fast a spitter turns, in radians per second.
pub const SPIT_TURN: f32 = 2.0;

pub fn spit(level: usize) -> Spit {
    let l = level as f32;
    // Three in a burst is as many as leave a pause before the next.
    Spit { wait: 3.2 - 0.2 * l, shots: (1 + level as u32 / 2).min(3), speed: 6.4 + 0.4 * l }
}

/// Spitters shoot at a ship below them, neither at point-blank range nor across the whole field.
pub fn may_spit(gun: Vec2, ship: Vec2) -> bool {
    gun.y < HALF_H - 0.5 && gun.y - ship.y > 2.0 && gun.distance(ship) > 5.0 && (gun.x - ship.x).abs() < EARSHOT
}

/// How far from the middle of a block a shot has to start to be clear of it.
pub fn clear_of_block(dir: Vec2) -> f32 {
    (CELL / 2.0 + 0.4) / dir.x.abs().max(dir.y.abs()).max(0.1)
}

// --- false nectar --------------------------------------------------------------

/// How close the ship comes before what holds a lure wakes up.
pub const LURE_NEAR: f32 = 4.6;
/// Seconds until its jaws are open. Up to then it follows the ship with its mouth.
pub const LURE_TELL: f32 = 0.6;
/// How far it snaps, and how fast.
pub const LURE_SNAP: f32 = 3.8;
pub const LURE_SPEED: f32 = 16.0;
/// Seconds until it hangs still again.
pub const LURE_REST: f32 = 2.0;

/// A lure that woke up `t` seconds ago: how far its jaws are open, from 0 to 1, and how far out it is.
pub fn lure(t: f32) -> (f32, f32) {
    let snap = t - LURE_TELL;
    let shut = LURE_SNAP / LURE_SPEED;
    if snap < 0.0 {
        return (smooth(t / LURE_TELL), 0.0);
    }
    let back = smooth((snap - shut - 0.3) / (LURE_REST - LURE_TELL - shut - 0.3));
    (1.0 - smooth((snap - shut * 0.6) / (shut * 0.6)), (snap * LURE_SPEED).min(LURE_SNAP) * (1.0 - back))
}

// --- the great attacks of the bosses -----------------------------------------

/// Below this share of its core's life a boss gets furious.
pub const FURY: f32 = 0.45;
/// Half the width of the gap in a tide.
pub const TIDE_GAP: f32 = 3.0;
/// Seconds between two walls of the tide, and how fast they come down.
pub const TIDE_EVERY: f32 = 1.35;
pub const TIDE_SPEED: f32 = 5.4;

/// The columns of a wall of shots across the whole field, with one gap around `gap`.
pub fn tide(gap: f32) -> Vec<f32> {
    let n = 29;
    (0..n).map(|i| (i as f32 / (n - 1) as f32 * 2.0 - 1.0) * (HALF_W - 0.3)).filter(|x| (x - gap).abs() > TIDE_GAP).collect()
}

/// Where the next gap opens: far enough to have to move, near enough to get there. `roll` is random, 0 to 1.
pub fn next_gap(gap: f32, roll: f32) -> f32 {
    let step = 4.0 + 5.0 * (roll * 2.0).fract();
    let edge = HALF_W - TIDE_GAP - 1.0;
    let to = gap + if roll < 0.5 { step } else { -step };
    if to.abs() > edge { gap - (to - gap) } else { to }.clamp(-edge, edge)
}

/// Seeds of frost that wait in a ring around the ship and then close in. Two neighbours are missing, `roll` says which.
pub fn cage(ship: Vec2, roll: f32) -> Vec<(Vec2, Vec2)> {
    let n = 14;
    let open = (roll * n as f32) as usize;
    (0..n)
        .filter(|i| *i != open % n && *i != (open + 1) % n)
        .map(|i| Vec2::from_angle(i as f32 / n as f32 * std::f32::consts::TAU))
        .map(|d| (ship + d * CAGE_R, -d))
        .filter(|(at, _)| at.x.abs() < HALF_W && at.y.abs() < HALF_H)
        .collect()
}
pub const CAGE_R: f32 = 8.0;

/// How far out a noose of lights is laid around the ship, and into how many places. Some of them stay empty.
pub const NOOSE_R: f32 = 8.6;
pub const NOOSE: usize = 20;
const NOOSE_OPEN: usize = 6;
/// Seconds until the last light of it is there, and it begins to tighten.
pub const NOOSE_TELL: f32 = 1.0;

/// The angles of its lights, in the order in which they appear. `roll` says where the opening is.
pub fn noose(roll: f32) -> Vec<f32> {
    (0..NOOSE - NOOSE_OPEN).map(|i| (roll + i as f32 / NOOSE as f32) * std::f32::consts::TAU).collect()
}

/// How far from its middle a noose is `t` seconds after it was laid, and how far it has turned. It runs together
/// and out again on the other side.
pub fn tighten(t: f32, pull: f32) -> (f32, f32) {
    (NOOSE_R - pull * (t - NOOSE_TELL).max(0.0), 0.5 * t)
}

/// How far a boss's ray is from hitting: the distance between the ship and a line that starts at `from`.
pub fn off_the_ray(from: Vec2, angle: f32, ship: Vec2) -> f32 {
    let (d, to) = (Vec2::from_angle(angle), ship - from);
    if to.dot(d) < 0.0 { to.length() } else { d.perp_dot(to).abs() }
}

// --- the ship and the shop ---------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Item {
    Thorns,
    Spines,
    Backthorn,
    Hornets,
    Lance,
    Burrs,
    Sap,
    Breath,
    Husk,
    Bomb,
    Repair,
    Life,
}

pub const ITEMS: [Item; 12] = [
    Item::Thorns, Item::Spines, Item::Backthorn, Item::Hornets, Item::Lance, Item::Burrs,
    Item::Bomb, Item::Husk, Item::Sap, Item::Breath, Item::Repair, Item::Life,
];

/// Most bombs a ship can carry.
pub const BOMB_MAX: u8 = 5;
pub const BOMB_REACH: f32 = 9.5;
pub const BOMB_DAMAGE: f32 = 45.0;
/// Seconds one laser burst lasts, and how often one comes.
pub const LASER_BURN: f32 = 0.55;

/// The shield every ship has, switched on and off at will. On, it takes whatever hits, and each hit heats it. Off, it
/// cools. Too hot, it bursts and stays off until it is cold.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shield {
    /// From 0 to 1.
    pub heat: f32,
    pub on: bool,
    pub burst: bool,
}

impl Default for Shield {
    fn default() -> Self {
        Self { heat: 0.0, on: true, burst: false }
    }
}

/// Damage that heats a cold shield all the way. An upgrade makes it stronger, and it cools faster as well.
pub fn shield_soak(level: u8) -> f32 {
    [34.0, 46.0, 58.0, 72.0][level.min(3) as usize]
}

/// Seconds from burst to cold.
pub fn shield_cooling(level: u8) -> f32 {
    [16.0, 12.0, 9.0, 6.5][level.min(3) as usize]
}

/// The colours a shield goes through from cold to bursting, evenly spaced: ice, dew, honey, ember, blood.
pub const SHIELD_TINTS: [Vec3; 5] = [vec3(0.04, 0.42, 1.0), vec3(0.05, 0.90, 0.62), vec3(1.0, 0.66, 0.07), vec3(1.0, 0.22, 0.015), vec3(1.0, 0.03, 0.01)];

pub fn shield_tint(heat: f32) -> Vec3 {
    let at = heat.clamp(0.0, 1.0) * (SHIELD_TINTS.len() - 1) as f32;
    let i = (at as usize).min(SHIELD_TINTS.len() - 2);
    SHIELD_TINTS[i].lerp(SHIELD_TINTS[i + 1], at - i as f32)
}

impl Shield {
    /// Switches it over, unless it has burst and is not cold yet.
    pub fn toggle(&mut self) -> bool {
        self.on ^= !self.burst;
        !self.burst
    }

    /// Whether it kept a hit from the ship. The one that makes it burst is still kept off.
    pub fn takes(&mut self, damage: f32, level: u8) -> bool {
        if !self.on {
            return false;
        }
        self.heat = (self.heat + damage / shield_soak(level)).min(1.0);
        self.burst = self.heat >= 1.0;
        self.on = !self.burst;
        true
    }

    /// Cools it while it is off, and says so at the moment a burst one can be used again.
    pub fn cool(&mut self, dt: f32, level: u8) -> bool {
        if self.on {
            return false;
        }
        self.heat = (self.heat - dt / shield_cooling(level)).max(0.0);
        let back = self.burst && self.heat == 0.0;
        self.burst &= !back;
        back
    }
}

/// What daring is worth. Shots that just miss the ship raise it, any hit ends it, and without them it fades.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nerve {
    /// What points are multiplied by, from 1 to [`BOLDEST`].
    pub worth: f32,
    /// Seconds since the last near miss.
    pub calm: f32,
}

pub const BOLDEST: f32 = 5.0;
/// What a near miss adds behind the shield. Without it, twice as much.
const THRILL: f32 = 0.25;
/// Seconds it lasts without a near miss, and what it then loses in a second.
const HOLDS: f32 = 5.0;
const FADES: f32 = 0.25;

impl Default for Nerve {
    fn default() -> Self {
        Self { worth: 1.0, calm: 0.0 }
    }
}

impl Nerve {
    /// `thrill` is what gifts make of it, usually 1.
    pub fn near_miss(&mut self, shielded: bool, thrill: f32) {
        self.worth = (self.worth + thrill * if shielded { THRILL } else { 2.0 * THRILL }).min(BOLDEST);
        self.calm = 0.0;
    }

    pub fn fade(&mut self, dt: f32) {
        self.calm += dt;
        if self.calm > HOLDS {
            self.worth = (self.worth - FADES * dt).max(1.0);
        }
    }

    /// The same from 0 to 1, for everything that shows it.
    pub fn glow(&self) -> f32 {
        (self.worth - 1.0) / (BOLDEST - 1.0)
    }
}

/// How far the ship can be hit from its middle. Much less than its wings.
pub const HEART: f32 = 0.42;
/// How close a shot has to come, from there to its own edge. That is about where the shield's skin is.
pub const HAIR: f32 = 1.4;

/// Follows one shot past the ship.
#[derive(Component, Clone, Copy, Debug)]
pub struct Pass {
    gap: f32,
    close: bool,
    over: bool,
}

impl Default for Pass {
    fn default() -> Self {
        Self { gap: f32::INFINITY, close: false, over: false }
    }
}

impl Pass {
    /// True once: when a shot that came close begins to move away. One that starts beside the ship and leaves was no danger.
    pub fn missed(&mut self, gap: f32) -> bool {
        let before = std::mem::replace(&mut self.gap, gap);
        self.close |= gap < before && before.is_finite() && gap < HAIR;
        let now = self.close && !self.over && gap > before;
        self.over |= now;
        now
    }
}

pub fn laser_cycle(level: u8) -> f32 {
    1.35 - 0.15 * level as f32
}

pub fn laser_dps(level: u8) -> f32 {
    12.0 + 9.0 * level as f32
}

impl Item {
    pub fn name(self) -> &'static str {
        match self {
            Item::Thorns => "Thorns",
            Item::Spines => "Fan Spines",
            Item::Backthorn => "Back Thorn",
            Item::Hornets => "Hornets",
            Item::Lance => "Sunlance",
            Item::Burrs => "Burrs",
            Item::Sap => "Quick Sap",
            Item::Breath => "Deeper Breath",
            Item::Husk => "Resin Husk",
            Item::Bomb => "Burst Pod",
            Item::Repair => "Regrowth",
            Item::Life => "Spare Seed",
        }
    }

    /// What it is in plain words, whatever the grafter calls it.
    pub fn role(self) -> &'static str {
        match self {
            Item::Thorns => "GUN",
            Item::Spines => "SPREAD",
            Item::Backthorn => "REAR GUN",
            Item::Hornets => "ROCKETS",
            Item::Lance => "LASER",
            Item::Burrs => "DRONES",
            Item::Bomb => "BOMB",
            Item::Husk => "SHIELD",
            Item::Sap => "ENGINE",
            Item::Breath => "SLOW TIME",
            Item::Repair => "REPAIR",
            Item::Life => "EXTRA LIFE",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Item::Thorns => "Your main shot. Grows more barbs.",
            Item::Spines => "Angled shots. Clear moths and wide waves.",
            Item::Backthorn => "Fires backwards, at whatever rises behind you.",
            Item::Hornets => "They seek and burst. Good on turrets and packs.",
            Item::Lance => "A burning beam through gourds and whole queues.",
            Item::Burrs => "They circle you, shoot along and stop shots.",
            Item::Sap => "Faster, sharper flight.",
            Item::Breath => "Slow time for longer.",
            Item::Husk => "Your shield takes more hits before it bursts, and cools faster.",
            Item::Bomb => "Clears every shot and hits all around.",
            Item::Repair => "Heals you completely.",
            Item::Life => "One more life.",
        }
    }

    pub fn max(self) -> u8 {
        match self {
            Item::Thorns => 4,
            Item::Spines | Item::Hornets | Item::Lance | Item::Sap | Item::Breath | Item::Husk => 3,
            Item::Backthorn | Item::Burrs => 2,
            Item::Repair => 1,
            Item::Life => 5,
            Item::Bomb => BOMB_MAX,
        }
    }

    /// Price of going from `level` to `level + 1`.
    pub fn price(self, level: u8) -> u32 {
        let base = match self {
            Item::Thorns => 180,
            Item::Spines => 160,
            Item::Backthorn => 90,
            Item::Hornets => 220,
            Item::Lance => 240,
            Item::Burrs => 260,
            Item::Sap => 110,
            Item::Breath => 120,
            Item::Husk => 150,
            Item::Bomb => 80,
            Item::Repair => 100,
            Item::Life => 400,
        };
        match self {
            Item::Life | Item::Repair | Item::Bomb => base,
            // Steep enough that no ship is fully grown before the last regions.
            _ => base + base * 6 / 5 * level as u32,
        }
    }

    /// Weapons and fittings can be traded back for half of what the last level cost.
    pub fn resale(self, level: u8) -> Option<u32> {
        let floor = if self == Item::Thorns { 1 } else { 0 };
        let sellable = !matches!(self, Item::Life | Item::Repair | Item::Bomb);
        (sellable && level > floor).then(|| self.price(level - 1) / 2)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Loadout {
    pub thorns: u8,
    pub spines: u8,
    pub tail: u8,
    pub hornets: u8,
    pub lance: u8,
    pub burrs: u8,
    pub sap: u8,
    pub breath: u8,
    pub husk: u8,
}

impl Default for Loadout {
    fn default() -> Self {
        Loadout { thorns: 1, spines: 0, tail: 0, hornets: 0, lance: 0, burrs: 0, sap: 0, breath: 0, husk: 0 }
    }
}

/// What a ship brings along when its flight begins in a later region: every graft at this level, as far as it goes. That is
/// about what a careful pilot has bought by then.
pub fn head_start(region: usize) -> u8 {
    region.div_ceil(2) as u8
}

impl Loadout {
    /// The first graft and nothing else, or every one at a level.
    pub fn at_level(level: u8) -> Self {
        let mut l = Loadout::default();
        for item in ITEMS {
            if let Some(slot) = l.slot(item) {
                *slot = (*slot).max(level.min(item.max()));
            }
        }
        l
    }

    pub fn slot(&mut self, item: Item) -> Option<&mut u8> {
        Some(match item {
            Item::Thorns => &mut self.thorns,
            Item::Spines => &mut self.spines,
            Item::Backthorn => &mut self.tail,
            Item::Hornets => &mut self.hornets,
            Item::Lance => &mut self.lance,
            Item::Burrs => &mut self.burrs,
            Item::Sap => &mut self.sap,
            Item::Breath => &mut self.breath,
            Item::Husk => &mut self.husk,
            Item::Bomb | Item::Repair | Item::Life => return None,
        })
    }

    /// How many drones circle the ship.
    pub fn drones(&self) -> u8 {
        self.burrs * 2
    }

    pub fn speed(&self) -> f32 {
        15.0 + 2.0 * self.sap as f32
    }

    /// Seconds of slowed time in a full breath.
    pub fn breath_max(&self) -> f32 {
        2.5 + 1.25 * self.breath as f32
    }

    /// Offsets and headings (radians from straight up) of one main-gun volley.
    pub fn thorn_volley(&self) -> Vec<(Vec2, f32)> {
        match self.thorns {
            0 | 1 => vec![(vec2(0.0, 1.6), 0.0)],
            2 => vec![(vec2(-0.2, 1.6), 0.0), (vec2(0.2, 1.6), 0.0)],
            3 => vec![(vec2(-0.38, 1.3), 0.0), (vec2(0.0, 1.7), 0.0), (vec2(0.38, 1.3), 0.0)],
            _ => vec![
                (vec2(-0.2, 1.6), 0.0), (vec2(0.2, 1.6), 0.0),
                (vec2(-0.6, 0.9), 0.07), (vec2(0.6, 0.9), -0.07),
            ],
        }
    }

    pub fn spine_volley(&self) -> Vec<(Vec2, f32)> {
        (0..self.spines)
            .flat_map(|i| {
                let a = 0.32 + 0.24 * i as f32;
                [(vec2(-0.75, 0.3), a), (vec2(0.75, 0.3), -a)]
            })
            .collect()
    }
}

// --- gifts ---------------------------------------------------------------------

/// What healed land offers. Each makes the ship better in one way and worse in another, until the flight ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gift {
    Bark,
    Bitter,
    Lungs,
    Blood,
    Nerves,
    Tooth,
    Bones,
    Snail,
    Spores,
}

pub const GIFTS: [Gift; 9] = [Gift::Bark, Gift::Bitter, Gift::Lungs, Gift::Blood, Gift::Nerves, Gift::Tooth, Gift::Bones, Gift::Snail, Gift::Spores];
/// How many there are to choose from.
pub const OFFER: usize = 3;

/// Everything gifts can change. All are factors, except `feast`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Nature {
    /// What a hit takes from the body.
    pub hurt: f32,
    /// How far from its middle the ship can be hit.
    pub size: f32,
    pub speed: f32,
    /// What the ship's weapons do, and how fast they fire.
    pub bite: f32,
    pub rate: f32,
    /// Length of a full breath, and how fast it comes back.
    pub breath: f32,
    pub refill: f32,
    /// How fast the shield cools, and how much a hit heats it.
    pub cooling: f32,
    pub heating: f32,
    /// What a near miss adds.
    pub thrill: f32,
    pub nectar: f32,
    pub points: f32,
    /// What healing drops do.
    pub salve: f32,
    /// Life for every kill.
    pub feast: f32,
    /// Speed of enemy shots.
    pub shots: f32,
}

impl Default for Nature {
    fn default() -> Self {
        Nature { hurt: 1.0, size: 1.0, speed: 1.0, bite: 1.0, rate: 1.0, breath: 1.0, refill: 1.0, cooling: 1.0, heating: 1.0, thrill: 1.0, nectar: 1.0, points: 1.0, salve: 1.0, feast: 0.0, shots: 1.0 }
    }
}

/// One thing that is no longer as usual: its sign, by how much, and whether that is good.
#[derive(Clone, PartialEq, Debug)]
pub struct Change {
    pub sign: &'static str,
    pub amount: String,
    pub good: bool,
}

impl Nature {
    /// What is better than usual, then what is worse.
    pub fn changes(&self) -> Vec<Change> {
        // The last column: whether more of it is good.
        let factors = [
            ("sign_hurt", self.hurt, false), ("sign_seed", self.size, false), ("sign_wing", self.speed, true), ("sign_thorn", self.bite, true), ("sign_volley", self.rate, true),
            ("sign_lungs", self.breath, true), ("sign_again", self.refill, true), ("sign_frost", self.cooling, true), ("sign_flame", self.heating, false), ("sign_comet", self.thrill, true),
            ("sign_flower", self.nectar, true), ("sign_star", self.points, true), ("sign_drop", self.salve, true), ("sign_spike", self.shots, false),
        ];
        let amount = |f: f32| if f == 2.0 { "x2".into() } else { format!("{:+.0}%", (f - 1.0) * 100.0) };
        let mut all: Vec<_> = factors.into_iter().filter(|(_, f, _)| *f != 1.0).map(|(sign, f, more)| Change { sign, amount: amount(f), good: (f > 1.0) == more }).collect();
        if self.feast > 0.0 {
            all.push(Change { sign: "sign_heart", amount: format!("+{}", self.feast), good: true });
        }
        all.sort_by_key(|c| !c.good);
        all
    }

    /// What gifts do to a ship that is as usual.
    pub fn of(gifts: &[Gift]) -> Self {
        Nature::default().with(gifts)
    }

    pub fn with(mut self, gifts: &[Gift]) -> Self {
        gifts.iter().for_each(|g| g.change(&mut self));
        self
    }
}

impl Gift {
    fn change(self, n: &mut Nature) {
        match self {
            Gift::Bark => (n.hurt, n.speed) = (n.hurt * 0.65, n.speed * 0.85),
            Gift::Bitter => (n.bite, n.hurt) = (n.bite * 1.35, n.hurt * 1.25),
            Gift::Lungs => (n.breath, n.refill) = (n.breath * 2.0, n.refill * 0.7),
            Gift::Blood => (n.cooling, n.rate) = (n.cooling * 2.0, n.rate * 0.85),
            Gift::Nerves => (n.thrill, n.heating) = (n.thrill * 2.0, n.heating * 1.5),
            Gift::Tooth => (n.nectar, n.salve) = (n.nectar * 1.5, n.salve * 0.5),
            Gift::Bones => (n.speed, n.size, n.hurt) = (n.speed * 1.2, n.size * 0.7, n.hurt * 1.35),
            Gift::Snail => (n.shots, n.points) = (n.shots * 0.8, n.points * 0.8),
            Gift::Spores => (n.feast, n.nectar) = (n.feast + 1.0, n.nectar * 0.8),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Gift::Bark => "Thick Bark",
            Gift::Bitter => "Bitter Thorns",
            Gift::Lungs => "Kelp Lungs",
            Gift::Blood => "Cold Blood",
            Gift::Nerves => "Bare Nerves",
            Gift::Tooth => "Sweet Tooth",
            Gift::Bones => "Hollow Bones",
            Gift::Snail => "Snail's Pulse",
            Gift::Spores => "Hungry Spores",
        }
    }

    /// Its picture, and how `--gifts` calls it.
    pub fn key(self) -> &'static str {
        match self {
            Gift::Bark => "bark",
            Gift::Bitter => "bitter",
            Gift::Lungs => "lungs",
            Gift::Blood => "blood",
            Gift::Nerves => "nerves",
            Gift::Tooth => "tooth",
            Gift::Bones => "bones",
            Gift::Snail => "snail",
            Gift::Spores => "spores",
        }
    }

    /// What it gives, and what it takes for that.
    pub fn terms(self) -> [&'static str; 2] {
        match self {
            Gift::Bark => ["Hits hurt a third less.", "You fly a little slower."],
            Gift::Bitter => ["Your weapons hit a third harder.", "Hits hurt you a quarter more."],
            Gift::Lungs => ["Your breath lasts twice as long.", "It comes back more slowly."],
            Gift::Blood => ["Your shield cools twice as fast.", "Your weapons fire a little slower."],
            Gift::Nerves => ["Near misses count double.", "Your shield heats up faster."],
            Gift::Tooth => ["Nectar pays half as much again.", "Healing drops do half."],
            Gift::Bones => ["You are faster and harder to hit.", "Hits hurt a third more."],
            Gift::Snail => ["Enemy shots fly a fifth slower.", "All points count a fifth less."],
            Gift::Spores => ["Every kill heals you a little.", "Nectar pays a fifth less."],
        }
    }

    /// Different gifts the ship does not have yet. `roll` picks a number below the one it is given.
    pub fn offer(have: &[Gift], mut roll: impl FnMut(usize) -> usize) -> Vec<Gift> {
        let mut left: Vec<_> = GIFTS.into_iter().filter(|g| !have.contains(g)).collect();
        (0..OFFER.min(left.len())).map(|_| left.remove(roll(left.len()))).collect()
    }
}

// --- geometry ----------------------------------------------------------------

/// Shortest push that moves a circle out of a box, or `None` if they are apart.
pub const SHIP_R: f32 = 0.72;

/// Pushes the ship out of solid boxes (centre and half size) and keeps it on the screen, `floor` being the
/// lowest it may go. The second value says that there was no way out: it is caught between the
/// scenery and the edge of the screen, or between two walls.
pub fn squeeze(mut at: Vec2, floor: f32, boxes: &[(Vec2, Vec2)]) -> (Vec2, bool) {
    for _ in 0..2 {
        for (center, half) in boxes {
            at += circle_vs_box(at, SHIP_R, *center, *half).unwrap_or(Vec2::ZERO);
        }
    }
    at = at.clamp(vec2(-HALF_W + 0.9, floor), vec2(HALF_W - 0.9, HALF_H - 1.5));
    (at, caught(at, boxes))
}

/// Deep enough in a box that a mere touch does not count.
pub fn caught(at: Vec2, boxes: &[(Vec2, Vec2)]) -> bool {
    boxes.iter().any(|(center, half)| circle_vs_box(at, SHIP_R * 0.8, *center, *half).is_some())
}

pub fn circle_vs_box(p: Vec2, r: f32, center: Vec2, half: Vec2) -> Option<Vec2> {
    let d = p - center;
    let q = d.clamp(-half, half);
    let gap = d - q;
    if gap != Vec2::ZERO {
        let len = gap.length();
        return (len < r).then(|| gap / len * (r - len));
    }
    // Centre is inside the box: leave through the nearest face.
    let out = half - d.abs();
    Some(if out.x < out.y { vec2(d.x.signum() * (out.x + r), 0.0) } else { vec2(0.0, d.y.signum() * (out.y + r)) })
}

/// Does the straight line from `a` to `b` cross a box?
pub fn line_crosses_box(a: Vec2, b: Vec2, center: Vec2, half: Vec2) -> bool {
    let (from, way) = (a - center, b - a);
    let (mut near, mut far) = (0.0_f32, 1.0_f32);
    for i in 0..2 {
        if way[i].abs() < 1e-5 {
            if from[i].abs() > half[i] {
                return false;
            }
            continue;
        }
        let (t0, t1) = ((-half[i] - from[i]) / way[i], (half[i] - from[i]) / way[i]);
        near = near.max(t0.min(t1));
        far = far.min(t0.max(t1));
    }
    near <= far
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

    /// The rules for levels hold in both worlds.
    fn all_levels() -> Vec<Level> {
        World::ALL.into_iter().flat_map(World::levels).collect()
    }

    /// Stops ships and shots.
    fn is_block(c: Cell) -> bool {
        c.blocks()
    }

    /// In the dark a wall is only seen where it ends.
    #[test]
    fn walls_know_where_they_end() {
        let l = parse_level("...........\n.##........\n.#$........").unwrap();
        assert_eq!(open_sides(&l.rows, 1, 1), [2, 3]);
        assert_eq!(open_sides(&l.rows, 1, 2), [0, 1, 3]);
        let edge = parse_level("#=........#").unwrap();
        assert_eq!((open_sides(&edge.rows, 0, 0), open_sides(&edge.rows, 0, 10)), (vec![0], vec![2]));
    }

    #[test]
    fn a_near_miss_counts_once() {
        let count = |gaps: &[f32]| {
            let mut p = Pass::default();
            gaps.iter().filter(|g| p.missed(**g)).count()
        };
        assert_eq!(count(&[3.0, 1.2, 0.4, 0.2, 0.6, 2.0]), 1, "past the wing");
        assert_eq!(count(&[3.0, 0.4, 0.6, 0.3, 0.7, 0.2, 0.9]), 1, "hovering around the ship");
        assert_eq!(count(&[3.0, HAIR + 0.2, HAIR + 0.1, HAIR + 0.2]), 0, "too far away");
        assert_eq!(count(&[0.3, 0.6, 1.5]), 0, "fired beside the ship and gone");
        assert_eq!(count(&[3.0, 0.4, 0.1]), 0, "still on its way, may hit");
        assert_eq!(count(&[3.0, 0.4, 0.4, 0.4]), 0, "waiting");
    }

    #[test]
    fn daring_grows_twice_as_fast_without_the_shield() {
        let after = |n: u32, shielded| {
            let mut v = Nerve::default();
            (0..n).for_each(|_| v.near_miss(shielded, 1.0));
            v.worth
        };
        assert!((after(5, false) - 1.0 - 2.0 * (after(5, true) - 1.0)).abs() < 1e-4);
        assert_eq!((after(0, true), after(500, false), after(500, true)), (1.0, BOLDEST, BOLDEST));
    }

    #[test]
    fn daring_lasts_a_while_and_then_fades() {
        let mut v = Nerve { worth: BOLDEST, calm: 0.0 };
        (0..49).for_each(|_| v.fade(0.1));
        assert_eq!(v.worth, BOLDEST);
        (0..40).for_each(|_| v.fade(0.1));
        assert!(v.worth < BOLDEST && v.worth > 3.0, "slowly, not at once: {}", v.worth);
        (0..300).for_each(|_| v.fade(0.1));
        assert_eq!((v.worth, v.glow()), (1.0, 0.0));
    }

    #[test]
    fn built_in_levels_parse_and_have_the_expected_beats() {
        for l in all_levels() {
            let cues: Vec<Cue> = l.rows.iter().flat_map(|r| r.cues.clone()).collect();
            let at = |c: Cue| cues.iter().position(|x| *x == c);
            assert!(!l.title.is_empty());
            assert!(at(Cue::Guardian) < at(Cue::Shop), "{}: guardian comes before the shop", l.title);
            assert_eq!(cues.last(), Some(&Cue::Boss), "{}: ends on its boss", l.title);
            assert_eq!(cues.iter().filter(|c| **c == Cue::Boss).count(), 1);
        }
    }

    #[test]
    fn every_row_can_be_passed() {
        for l in all_levels() {
            for (i, r) in l.rows.iter().enumerate() {
                let open = r.cells.iter().any(|c| !is_block(*c));
                assert!(open, "{} row {i} is sealed", l.title);
            }
        }
    }

    /// Flood-fills the map from the first row so no route can strand the player.
    #[test]
    fn no_lane_is_a_dead_end() {
        let solid = is_block;
        for l in all_levels() {
            for (i, w) in l.rows.windows(2).enumerate() {
                for c in 0..COLS {
                    if solid(w[0].cells[c]) {
                        continue;
                    }
                    // Slide sideways along the current row until some cell opens upward.
                    let run = |step: isize| {
                        let mut k = c as isize;
                        while (0..COLS as isize).contains(&k) && !solid(w[0].cells[k as usize]) {
                            if !solid(w[1].cells[k as usize]) {
                                return true;
                            }
                            k += step;
                        }
                        false
                    };
                    assert!(run(1) || run(-1), "{} row {i} column {c} is a dead end", l.title);
                }
            }
        }
    }

    #[test]
    fn parser_reports_the_line() {
        let e = parse_level("title: x\n...........\n..?........").unwrap_err();
        assert!(e.starts_with("line 3"), "{e}");
        assert!(parse_level(".....").is_err());
        assert!(parse_level("........... spore sideways 3 0").is_err());
    }

    #[test]
    fn paths_start_off_screen_and_enter_the_field() {
        use Path::*;
        for p in [Sine, Vee, Loop, Sweep, Rise, Fall, Stair, Swing, Dive] {
            for x0 in [-18.0, 0.0, 18.0] {
                let (a, _) = p.at(x0, 0, 0.0);
                assert!(a.y.abs() > HALF_H + 0.9, "{p:?} pops in at {a}");
                let seen = (0..200).any(|i| {
                    let (q, _) = p.at(x0, 0, i as f32 * 0.05);
                    q.x.abs() < HALF_W && q.y.abs() < HALF_H
                });
                assert!(seen, "{p:?} never enters");
            }
        }
    }

    #[test]
    fn paths_are_continuous() {
        use Path::*;
        for p in [Sine, Vee, Loop, Sweep, Rise, Fall, Stair, Swing, Dive] {
            for i in 0..1000 {
                let t = i as f32 * 0.01;
                let step = p.at(-4.0, 1, t).0.distance(p.at(-4.0, 1, t + 0.01).0);
                assert!(step < 0.4, "{p:?} jumps {step} at {t}");
            }
        }
    }

    /// The field is wide, and none of it is there for decoration.
    #[test]
    fn levels_use_the_whole_width() {
        for level in all_levels() {
            for c in 0..COLS {
                assert!(level.rows.iter().any(|r| r.cells[c] != Cell::Open), "{}: nothing ever stands in column {c}", level.title);
            }
            let from: Vec<f32> = level.rows.iter().flat_map(|r| &r.cues).filter_map(|c| if let Cue::Wave { x, .. } = c { Some(*x) } else { None }).collect();
            assert!(from.iter().all(|x| x.abs() < HALF_W - 1.0), "{}: a wave flies outside the field", level.title);
            for (side, count) in [("left", from.iter().filter(|x| **x < -8.0).count()), ("right", from.iter().filter(|x| **x > 8.0).count()), ("middle", from.iter().filter(|x| x.abs() < 8.0).count())] {
                assert!(count >= 4, "{}: only {count} waves on the {side}", level.title);
            }
        }
    }

    /// Nobody should have to fight a boss through a wall.
    #[test]
    fn arenas_are_open() {
        for level in all_levels() {
            for (i, row) in level.rows.iter().enumerate() {
                if row.cues.iter().any(|c| matches!(c, Cue::Guardian | Cue::Boss)) {
                    let open = level.rows[i - 7..=i].iter().all(|r| r.cells.iter().all(|c| matches!(c, Cell::Open | Cell::Stash)));
                    assert!(open, "{}: something stands in the arena before row {i}", level.title);
                }
            }
        }
    }

    #[test]
    fn the_shield_heats_up_and_cools_down() {
        for level in 0..=3 {
            let mut s = Shield::default();
            // The shot that makes it burst is still kept off, the next one gets through.
            let shots = 1 + (0..20).take_while(|_| s.takes(12.0, level) && !s.burst).count();
            assert_eq!(shots, [3, 4, 5, 6][level as usize], "every upgrade takes one more ordinary shot");
            assert!(s.burst && !s.takes(12.0, level), "a burst shield keeps nothing off");
            let mut t = 0.0;
            while !s.cool(0.05, level) {
                assert!(!s.toggle() && !s.on, "not before it is cold");
                t += 0.05;
            }
            assert!((t - shield_cooling(level)).abs() < 0.2, "level {level} took {t}");
            assert!(s.toggle() && s.takes(12.0, level) && s.heat < 0.5, "back to full strength");
        }
        assert!((1..=3).all(|l| shield_cooling(l) < shield_cooling(l - 1) - 2.0), "every upgrade is felt");
    }

    #[test]
    fn the_shield_cools_only_while_it_is_off() {
        let mut s = Shield::default();
        assert!(s.on && s.takes(12.0, 0), "a new ship has it on");
        let hot = s.heat;
        assert!(!s.cool(5.0, 0) && s.heat == hot, "on, it stays as hot as it is");
        assert!(s.toggle() && !s.takes(12.0, 0), "off, it keeps nothing off");
        s.cool(1.0, 0);
        assert!(s.heat < hot && s.heat > 0.0);
        assert!(s.toggle() && s.on && s.takes(1.0, 0), "it can be used again at any time while it has not burst");
    }

    #[test]
    fn the_shield_shows_its_heat() {
        let (cold, hot) = (shield_tint(0.0), shield_tint(1.0));
        assert!(cold.z > cold.x && hot.x > hot.z, "blue is cold and red is hot");
        // Every hit from an ordinary shot can be seen.
        assert!((0..=2).all(|i| shield_tint(i as f32 * 0.35).distance(shield_tint((i + 1) as f32 * 0.35)) > 0.25));
    }

    #[test]
    fn every_enemy_throws_something_of_its_own() {
        use std::collections::HashMap;
        // Parts of one boss share what they throw. Everything else must be told apart.
        let shooters = |big: &[Kind], region: usize| {
            let big = big[region];
            [Kind::Moth, Kind::Dangler, Kind::Puffball, Kind::Gourd, Kind::Bloom, Kind::Spitter, Kind::Matron, Kind::Bud, big]
        };
        let mut seen: HashMap<&str, (World, Kind, usize)> = HashMap::new();
        for world in World::ALL {
            // The Long Chain has nobody like it in the bionic world.
            let mut big = vec![Kind::MawCore, Kind::CapCore, Kind::MawCore, Kind::HeartCore, Kind::CapCore, Kind::ChainHead, Kind::HeartCore];
            big.retain(|k| world == World::Living || *k != Kind::ChainHead);
            let last = world.regions() - 1;
            for region in 0..=last {
                for kind in shooters(&big, region) {
                    let ammo = world.ammo(kind, region).unwrap_or_else(|| panic!("{kind:?} throws nothing"));
                    assert!(if world == World::Living { Ammo::MODELS.contains(&ammo.model()) } else { Ammo::MACHINES.contains(&ammo.model()) });
                    // The common ones come in every region, and stay the same.
                    let common = world.ammo(kind, 0).map(Ammo::model) == world.ammo(kind, last).map(Ammo::model);
                    let who = (world, kind, if common { 0 } else { region });
                    assert_eq!(*seen.entry(ammo.model()).or_insert(who), who, "{ammo:?} is thrown by two");
                }
            }
        }
    }

    /// They move like living things, but never so much that one looks larger than what it hits with.
    #[test]
    fn shots_throb_a_little() {
        for ammo in [Ammo::Spore, Ammo::Drop, Ammo::Filing, Ammo::Word] {
            let all: Vec<f32> = (0..900).map(|i| ammo.throb(i as f32 / 100.0)).collect();
            assert!(all.iter().all(|k| (0.85..=1.25).contains(k)) && all.iter().any(|k| (k - 1.0).abs() > 0.05), "{ammo:?}");
        }
    }

    /// What shoots from an obstacle has to be within reach of a straight shot, and there must not be too much of it.
    #[test]
    fn guns_are_fair() {
        let gun = |c: &Cell| matches!(c, Cell::Turret | Cell::Gun);
        for world in World::ALL {
            let mut before = 0;
            for level in world.levels() {
                for (i, row) in level.rows.iter().enumerate() {
                    for c in (0..COLS).filter(|c| gun(&row.cells[*c])) {
                        assert!(matches!(level.rows[i - 1].cells[c], Cell::Open | Cell::Stash), "{} row {i} column {c}: no shot reaches this gun", level.title);
                    }
                    let seen: usize = level.rows[i.saturating_sub(5)..=i].iter().map(|r| r.cells.iter().filter(|c| gun(c)).count()).sum();
                    assert!(seen <= 6, "{} row {i}: {seen} guns on one screen", level.title);
                }
                let spitters = level.rows.iter().flat_map(|r| r.cells).filter(|c| *c == Cell::Gun).count();
                assert!(spitters >= before.max(6), "{}: only {spitters} spitters, fewer than before", level.title);
                before = spitters;
            }
        }
    }

    /// Whoever sees a spitter swell can get out of the way, even with the slowest ship.
    #[test]
    fn spitters_leave_time_to_step_aside() {
        for level in 0..REGIONS {
            let s = spit(level);
            let time = SPIT_TELL + (5.0 - CELL / 2.0) / s.speed;
            assert!(time * Loadout::default().speed() > 4.0 * SHIP_R, "region {level}");
            assert!(s.wait > SPIT_TELL + s.shots as f32 * SPIT_GAP + 0.8, "region {level}: no pause between bursts");
        }
        assert!(may_spit(vec2(0.0, 8.0), vec2(3.0, -5.0)));
        for (gun, ship) in [(vec2(0.0, -8.0), vec2(0.0, -5.0)), (vec2(0.0, -2.0), vec2(1.0, -5.0)), (vec2(-18.0, 5.0), vec2(10.0, -8.0)), (vec2(0.0, 14.0), vec2(0.0, 0.0))] {
            assert!(!may_spit(gun, ship), "{gun} shoots at {ship}");
        }
    }

    /// False nectar is a trap, but one that can be seen through and escaped from.
    #[test]
    fn lures_can_be_escaped() {
        let bite = LURE_SNAP + Kind::Lure.stats().radius + SHIP_R;
        assert!(1.0 + LURE_TELL * Loadout::default().speed() > bite, "the slowest ship gets away even from close by");
        assert!(LURE_NEAR < bite, "it only wakes up for what it can reach");
        assert_eq!((lure(0.0), lure(LURE_REST)), ((0.0, 0.0), (0.0, 0.0)));
        assert!(lure(LURE_TELL * 0.99).0 > 0.99 && lure(LURE_TELL + LURE_SNAP / LURE_SPEED).1 > LURE_SNAP * 0.99);
        assert!((0..200).all(|i| (lure(i as f32 * 0.01).1 - lure((i + 1) as f32 * 0.01).1).abs() < 0.2), "it jumps");
        for (region, level) in levels().iter().enumerate() {
            let lures = level.rows.iter().flat_map(|r| r.cells).filter(|c| *c == Cell::Lure).count();
            assert!(if World::Living.dark(region) { lures >= 12 } else { lures == 0 }, "{}: {lures} lures", level.title);
            for (i, row) in level.rows.iter().enumerate().filter(|(_, r)| r.cells.contains(&Cell::Lure)) {
                assert!(row.cells.iter().any(|c| matches!(c, Cell::Open | Cell::Stash)), "{} row {i}: no way past the lure", level.title);
            }
        }
    }

    /// In 0.1.0 every shot of a turret ended in the block that the turret stood on.
    #[test]
    fn shots_start_clear_of_the_block() {
        for i in 0..64 {
            let d = Vec2::from_angle(i as f32 / 64.0 * std::f32::consts::TAU);
            assert!(circle_vs_box(d * clear_of_block(d), 0.2, Vec2::ZERO, Vec2::splat(CELL / 2.0)).is_none(), "{d}");
        }
    }

    #[test]
    fn great_attacks_leave_a_way_out() {
        let mut gap = 0.0;
        for i in 0..200 {
            let row = tide(gap);
            assert!(row.windows(2).all(|w| w[1] - w[0] < 2.0 || (w[0] < gap && w[1] > gap)), "a second gap at {gap}");
            assert!(!row.iter().any(|x| (x - gap).abs() < TIDE_GAP), "the gap at {gap} is closed");
            let next = next_gap(gap, (i as f32 * 0.618).fract());
            assert!(next.abs() + TIDE_GAP <= HALF_W, "{next} is outside the field");
            assert!((next - gap).abs() / Loadout::default().speed() < TIDE_EVERY * 0.75, "from {gap} to {next} is too far");
            gap = next;
        }
        let shots = cage(Vec2::ZERO, 0.4);
        assert_eq!(shots.len(), 12);
        let gaps = |i: usize| shots[i].0.distance(shots[(i + 1) % shots.len()].0);
        assert!((0..shots.len()).all(|i| gaps(i) > 2.0 * SHIP_R + 1.0));
        assert!((0..shots.len()).any(|i| gaps(i) > 7.0), "nowhere to run");
        for pull in [3.2, 4.4] {
            let lights = noose(0.3);
            assert_eq!(lights.len(), NOOSE - NOOSE_OPEN);
            // From the middle to the opening and through it, while it is still wide enough for the ship.
            let wide = |r: f32| 2.0 * r * (std::f32::consts::PI * (NOOSE_OPEN + 1) as f32 / NOOSE as f32).sin();
            let out = (0..400).map(|i| i as f32 * 0.02).take_while(|t| wide(tighten(*t, pull).0) > 2.0 * SHIP_R + 1.5).last().unwrap();
            assert!(out * Loadout::default().speed() > 1.5 * NOOSE_R, "only {out} s to get out at {pull}");
            assert!(tighten(6.0, pull).0 < 0.0, "it never lets go");
        }
        assert!(off_the_ray(Vec2::ZERO, 0.0, vec2(5.0, 2.0)) == 2.0 && off_the_ray(Vec2::ZERO, 0.0, vec2(-5.0, 0.0)) == 5.0);
    }

    #[test]
    fn walls_give_cover() {
        let block = |x, y| (vec2(x, y), Vec2::splat(2.0));
        let hit = |a, b, (c, h)| line_crosses_box(a, b, c, h);
        assert!(hit(vec2(0.0, 8.0), vec2(0.0, -8.0), block(0.0, 0.0)));
        assert!(hit(vec2(-6.0, 6.0), vec2(6.0, -6.0), block(1.0, 0.0)));
        assert!(!hit(vec2(0.0, 8.0), vec2(0.0, 3.0), block(0.0, 0.0)));
        assert!(!hit(vec2(-6.0, 6.0), vec2(6.0, 5.0), block(0.0, 0.0)));
    }

    #[test]
    fn economy_is_sane() {
        for item in ITEMS {
            for lv in 0..item.max() {
                assert!(item.price(lv) > 0);
                if let Some(back) = item.resale(lv + 1) {
                    assert!(back < item.price(lv), "{item:?} can be flipped for profit");
                }
            }
        }
        assert_eq!(Item::Thorns.resale(1), None, "the last gun cannot be sold");
        assert_eq!(Loadout::default().thorn_volley().len(), 1);
    }

    /// Every weapon must be worth more at each level than at the one before.
    #[test]
    fn upgrades_always_improve() {
        let mean = |lv| laser_dps(lv) * LASER_BURN / laser_cycle(lv);
        for lv in 1..Item::Lance.max() {
            assert!(mean(lv + 1) > mean(lv), "laser level {lv}");
            assert!(laser_cycle(lv + 1) > LASER_BURN, "the beam must go out between bursts");
        }
        for item in ITEMS {
            let mut l = Loadout::default();
            let Some(slot) = l.slot(item) else { continue };
            *slot = item.max();
            assert_ne!(l, Loadout::default(), "{item:?} changes nothing");
            assert!(!item.role().is_empty());
        }
    }

    #[test]
    fn boxes_push_circles_out() {
        let half = vec2(2.0, 2.0);
        assert_eq!(circle_vs_box(vec2(5.0, 0.0), 1.0, Vec2::ZERO, half), None);
        for p in [vec2(2.5, 0.3), vec2(1.9, 0.1), vec2(-0.2, -1.5), vec2(2.3, 2.3)] {
            let push = circle_vs_box(p, 1.0, Vec2::ZERO, half).expect("overlap");
            let again = circle_vs_box(p + push * 1.001, 1.0, Vec2::ZERO, half);
            assert!(again.is_none_or(|v| v.length() < 1e-2), "{p} still inside by {again:?}");
        }
    }

    #[test]
    fn scenery_catches_the_ship_only_where_it_cannot_give_way() {
        let floor = -HALF_H + 1.1;
        let block = |x: f32, y: f32| (vec2(x, y), Vec2::splat(CELL / 2.0));
        let (low, high) = (vec2(0.0, floor), vec2(0.0, HALF_H - 1.5));
        // A block presses the ship against the lower edge, another from below against the upper one.
        assert!(squeeze(low, floor, &[block(0.0, floor + 2.0)]).1);
        assert!(squeeze(high, floor, &[block(0.0, high.y - 2.0)]).1);
        // Against the side, and between two walls that close.
        assert!(squeeze(vec2(HALF_W - 0.9, 0.0), floor, &[block(HALF_W - 2.5, 0.0)]).1);
        assert!(squeeze(Vec2::ZERO, floor, &[block(-2.3, 0.0), block(2.3, 0.0)]).1);
        // In the open, or beside a block, it is only pushed.
        for at in [Vec2::ZERO, vec2(2.4, 0.3), vec2(-2.2, 1.0)] {
            let (to, caught) = squeeze(at, floor, &[block(0.0, 2.0)]);
            assert!(!caught, "{at} was caught at {to}");
        }
        assert!(!squeeze(vec2(2.5, floor), floor, &[block(0.0, floor + 2.0)]).1);
    }

    #[test]
    fn forecast_stops_at_the_next_shop() {
        let l = parse_level("........... spore sine 3 0\n..b........\n........... moth rise 2 0\n........... shop\n........... dart dive 2 0").unwrap();
        assert_eq!(forecast(&l.rows), (vec![Kind::Spore, Kind::Bloom, Kind::Moth], true));
        assert_eq!(forecast(&parse_level("..~........").unwrap().rows).0, [Kind::Lure]);
    }

    #[test]
    fn every_gift_has_its_price() {
        assert_eq!(Nature::default().changes(), []);
        let mut signs = std::collections::HashSet::new();
        for g in GIFTS {
            let changes = Nature::of(&[g]).changes();
            assert!(changes[0].good, "{g:?} gives nothing");
            assert!(!changes.last().unwrap().good, "{g:?} costs nothing");
            assert!(changes.len() <= 3, "{g:?} has too much to show");
            signs.extend(changes.iter().map(|c| c.sign));
        }
        assert_eq!(signs.len(), 15, "every sign is used");
    }

    #[test]
    fn signs_show_what_the_rules_do() {
        let shown = |g| Nature::of(&[g]).changes().into_iter().map(|c| format!("{} {}", c.sign, c.amount)).collect::<Vec<_>>();
        assert_eq!(shown(Gift::Bark), ["sign_hurt -35%", "sign_wing -15%"]);
        assert_eq!(shown(Gift::Nerves), ["sign_comet x2", "sign_flame +50%"]);
        assert_eq!(shown(Gift::Spores), ["sign_heart +1", "sign_flower -20%"]);
    }

    #[test]
    fn gifts_add_up_in_any_order() {
        let mut all = GIFTS;
        let n = Nature::of(&all);
        all.reverse();
        let m = Nature::of(&all);
        assert!((n.hurt - m.hurt).abs() < 1e-5 && (n.speed - m.speed).abs() < 1e-5 && (n.nectar - m.nectar).abs() < 1e-5);
        assert!((0.5..2.0).contains(&n.hurt) && (0.7..1.5).contains(&n.speed), "even all of them leave a ship that can be flown: {n:?}");
    }

    #[test]
    fn three_new_gifts_after_every_boss() {
        let mut have = vec![];
        for region in 1..levels().len() {
            let offer = Gift::offer(&have, |n| (region * 7) % n);
            assert_eq!(offer.len(), OFFER, "after region {region}");
            for (i, g) in offer.iter().enumerate() {
                assert!(!have.contains(g) && !offer[..i].contains(g), "{g:?} twice, after region {region}");
            }
            have.push(offer[region % OFFER]);
        }
    }

    #[test]
    fn what_a_gift_says_fits_its_card() {
        for g in GIFTS {
            assert!(g.name().len() <= 14 && g.terms().iter().all(|t| t.len() <= 34 && t.ends_with('.')), "{g:?}");
        }
    }
}
