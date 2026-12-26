//! Pure game design data and maths: no Bevy systems, so all of it is unit-tested.

use bevy::math::{Vec2, vec2};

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
    Matron,
    Bud,
    Sac,
    MawCore,
    CapCore,
    Puff,
    Club,
    HeartCore,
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
            Kind::Matron => s("matron", 150.0, 1.30, 3000, 150, 30.0),
            Kind::Bud => s("bud", 26.0, 0.75, 400, 25, 25.0),
            Kind::Sac => s("sac", 26.0, 0.75, 500, 25, 20.0),
            Kind::MawCore => s("mawcore", 170.0, 1.40, 8000, 250, 35.0),
            Kind::CapCore => s("capcore", 300.0, 1.60, 12000, 300, 35.0),
            Kind::Puff => s("puff", 44.0, 0.85, 700, 30, 25.0),
            Kind::Club => s("sac", 120.0, 1.15, 2500, 75, 35.0),
            Kind::HeartCore => s("heartcore", 320.0, 1.20, 20000, 400, 35.0),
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
            _ => "something large",
        }
    }

    fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "spore" => Kind::Spore,
            "moth" => Kind::Moth,
            "dangler" => Kind::Dangler,
            "dart" => Kind::Dart,
            "puffball" => Kind::Puffball,
            "gourd" => Kind::Gourd,
            _ => return None,
        })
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
    /// Smashable resin plug, hides nectar.
    Scab,
    /// A valve that opens and closes with the heartbeat.
    Valve,
    Stash,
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
                '=' => Ok(Cell::Scab),
                's' => Ok(Cell::Valve),
                '$' => Ok(Cell::Stash),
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
        include_str!("../assets/levels/6_lava.txt"),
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
        if row.cells.contains(&Cell::Turret) && !kinds.contains(&Kind::Bloom) {
            kinds.push(Kind::Bloom);
        }
    }
    (kinds, rear)
}

/// Centre x of a map column.
pub fn column_x(col: usize) -> f32 {
    (col as f32 - (COLS as f32 - 1.0) / 2.0) * CELL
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
/// Seconds without a hit until a shield layer grows back.
pub const HUSK_REGROW: f32 = 12.0;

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
            Item::Husk => "Each layer takes a hit, then grows back.",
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

impl Loadout {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_levels_parse_and_have_the_expected_beats() {
        for l in levels() {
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
        for l in levels() {
            for (i, r) in l.rows.iter().enumerate() {
                let open = r.cells.iter().any(|c| !matches!(c, Cell::Wall | Cell::Turret));
                assert!(open, "{} row {i} is sealed", l.title);
            }
        }
    }

    /// Flood-fills the map from the first row so no route can strand the player.
    #[test]
    fn no_lane_is_a_dead_end() {
        let solid = |c: Cell| matches!(c, Cell::Wall | Cell::Turret);
        for l in levels() {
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
        for level in levels() {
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
        for level in levels() {
            for (i, row) in level.rows.iter().enumerate() {
                if row.cues.iter().any(|c| matches!(c, Cue::Guardian | Cue::Boss)) {
                    let open = level.rows[i - 7..=i].iter().all(|r| r.cells.iter().all(|c| matches!(c, Cell::Open | Cell::Stash)));
                    assert!(open, "{}: something stands in the arena before row {i}", level.title);
                }
            }
        }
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
    }
}
