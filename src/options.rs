//! The options for test runs. All of them are checked here, before the game starts or opens a file of the player.

use std::{fmt::Display, ops::RangeInclusive, path::PathBuf, str::FromStr};

use bevy::prelude::*;

use crate::{controls, design::{Cue, GIFTS, Gift, Item}, seed::Seed, settings::Graphics, steady, world::World};

/// The most nectar to start with. The other half of the number is for what the flight finds.
pub const PURSE: u32 = u32::MAX / 2;
/// The slowest and the fastest that time can run.
pub const WARP: RangeInclusive<f32> = 0.1..=8.0;
/// Seconds of a day. The clocks of a test run count in `f32`, which after some days no longer notices a single frame.
const DAY: f32 = 86_400.0;
/// Pixels along one side of the window. A hot phone paints only half of them, and Metal makes no larger picture.
const SIDE: RangeInclusive<u32> = 64..=16_384;

/// Command-line options, mostly for unattended test runs.
#[derive(Resource, Clone, Debug, Default)]
pub struct Options {
    pub headless: bool,
    pub record: Option<PathBuf>,
    pub replay: Option<PathBuf>,
    pub seed: Option<u64>,
    /// Let the autopilot play.
    pub demo: bool,
    /// The autopilot takes risks: it flies close past shots, without the shield.
    pub bold: bool,
    pub god: bool,
    pub mute: bool,
    /// The world to start in, instead of the one the player chose last.
    pub world: Option<World>,
    /// The same for the ship. It need not have grown yet.
    pub ship: Option<Seed>,
    pub level: usize,
    pub shots: Option<PathBuf>,
    pub every: f32,
    pub quit_after: Option<f32>,
    pub warp: f32,
    /// Start with every graft at this level.
    pub kit: u8,
    /// Show everything that can burst on the title screen.
    pub bursts: bool,
    /// Gifts to start with.
    pub gifts: Vec<Gift>,
    /// Nectar to start with.
    pub nectar: u32,
    /// Skip ahead to this cue of the first level.
    pub at: Option<Cue>,
    /// Skip the flight altogether: it was won, or lost in the first level.
    pub over: Option<bool>,
    pub size: Option<(u32, u32)>,
    /// Take pictures at these seconds of a run that is the same to the pixel every time, and end with the last one.
    pub steady: Vec<f32>,
    /// Instead of the setting.
    pub graphics: Option<Graphics>,
    pub uncapped: bool,
    /// No interface, for pictures.
    pub bare: bool,
    /// The mouse is a finger, to try out on a Mac what an iPhone does.
    pub touch: bool,
    /// Draw as a phone does that gets hot after so many seconds.
    pub hot: Option<f32>,
    /// Presses to make at set times, for walking through menus unattended.
    pub press: Vec<(f32, String)>,
}

impl Options {
    /// Nobody is at the keys, so leave their mouse alone and carry on in the background.
    pub fn unattended(&self) -> bool {
        self.demo || !self.steady.is_empty() || !self.press.is_empty() || self.quit_after.is_some()
    }

    /// The worlds have different numbers of regions. Without `--world` the settings of the player say which one it is.
    pub fn fits(&self, world: World) -> Result<(), String> {
        let (level, regions) = (self.level + 1, world.regions());
        if level > regions { Err(format!("--level {level}: the {} world has {regions} regions", world.key())) } else { Ok(()) }
    }
}

pub const HELP: &str = "DIASTOLE
  --record <file>     record a headless flight to a new .flight file. Use --press 1:pause,2:pause to pause and resume
  --replay <file>     check a .flight file with this same binary, without other options
  --seed <number>     use a repeatable flight seed with --demo or --headless
  --headless          fly one automated campaign without a display, sound, assets or player files
  --demo              let the autopilot play
  --bold              the autopilot flies close past shots and without the shield, for points
  --world <name>      living or bionic, instead of the last one chosen
  --ship <name>       samara, dandelion, burr or coconut, instead of the last one chosen
  --level <1-7>       start on a level. The bionic world has 6
  --god               take no hull damage
  --mute              start silent
  --shots <dir>       save screenshots
  --every <seconds>   screenshot interval (default 5); 0 films every frame at 30 a second
  --steady <list>     take the pictures at these seconds instead, such as 4,12.5, and exit. Every run draws the same, shows no window
                      and leaves a note beside each picture
  --bare              hide the interface
  --bursts            show every kind of hit and explosion, on the title screen
  --quit-after <s>    exit after this many seconds, 0.1 or more
  --warp <x>          run the simulation x times faster, 0.1 to 8
  --kit <0-4>         start with every graft at this level
  --gifts <list>      start with these gifts, such as bark,nerves
  --nectar <n>        start with this much nectar
  --at <cue>          skip to the guardian, shop or boss
  --over <end>        skip to the screen after a flight that was lost or won
  --size <w>x<h>      window size, instead of the display setting
  --press <list>      press these at these seconds, such as 2:down,3:accept
  --touch             the mouse is a finger, as on an iPhone. Goes with --size 1748x804, the iPhone lying on its side.
                      In --press, tap@437x200 taps there, and down@, move@ and up@ move a finger that stays
  --hot <seconds>     draw as an iPhone that gets hot after this many seconds. Goes with --touch
  --graphics <name>   auto, high or fast, instead of the setting
  --uncapped          do not wait for the display, to measure speed
  --help              show this list";

/// Why no game starts.
#[derive(Debug, PartialEq)]
pub enum Stop {
    /// The list of options was all that was wanted.
    Help,
    Wrong(String),
}

impl From<String> for Stop {
    fn from(why: String) -> Self {
        Stop::Wrong(why)
    }
}

/// A number within its limits. A whole one takes no fraction, and what is not finite lies within no limits.
fn number<T: FromStr + PartialOrd + Display>(option: &str, value: &str, limits: RangeInclusive<T>, kind: &str) -> Result<T, String> {
    let n = value.parse().ok().filter(|n| limits.contains(n));
    n.ok_or_else(|| format!("{option} {value}: expected a {kind} from {} to {}", limits.start(), limits.end()))
}

fn whole<T: FromStr + PartialOrd + Display>(option: &str, value: &str, limits: RangeInclusive<T>) -> Result<T, String> {
    number(option, value, limits, "whole number")
}

fn decimal(option: &str, value: &str, limits: RangeInclusive<f32>) -> Result<f32, String> {
    number(option, value, limits, "number")
}

/// Options that come twice count as they came last, which `tools/measure.py` relies on. Only presses add up.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Options, Stop> {
    let mut o = Options { every: 5.0, warp: 1.0, ..default() };
    let mut args = args.into_iter();
    let mut count = 0;
    while let Some(a) = args.next() {
        count += 1;
        let mut value = || args.next().filter(|v| !v.starts_with("--")).ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--help" | "-h" => return Err(Stop::Help),
            "--record" | "--replay" => {
                (o.headless, o.demo) = (true, true);
                let path = Some(value()?.into());
                if a == "--record" {
                    o.record = path;
                } else {
                    o.replay = path;
                }
            }
            "--headless" => (o.headless, o.demo) = (true, true),
            "--seed" => o.seed = Some(whole(&a, &value()?, 0..=u64::MAX)?),
            "--demo" => o.demo = true,
            "--bold" => (o.demo, o.bold) = (true, true),
            "--god" => o.god = true,
            "--mute" => o.mute = true,
            "--world" => {
                let v = value()?;
                o.world = Some(World::parse(&v).ok_or(format!("unknown world {v}"))?);
            }
            "--ship" => {
                let v = value()?;
                o.ship = Some(Seed::parse(&v).ok_or(format!("unknown ship {v}"))?);
            }
            "--level" => {
                let most = World::ALL.map(World::regions).into_iter().max().unwrap_or(1);
                o.level = whole(&a, &value()?, 1..=most)? - 1;
            }
            "--shots" => o.shots = Some(value()?.into()),
            "--every" => o.every = decimal(&a, &value()?, 0.0..=DAY)?,
            "--quit-after" => o.quit_after = Some(decimal(&a, &value()?, 0.1..=DAY)?),
            "--warp" => o.warp = decimal(&a, &value()?, WARP)?,
            "--uncapped" => o.uncapped = true,
            "--bare" => o.bare = true,
            "--touch" => o.touch = true,
            "--hot" => o.hot = Some(decimal(&a, &value()?, 0.0..=DAY)?),
            "--bursts" => o.bursts = true,
            "--steady" => {
                o.steady = value()?.split(',').map(|at| decimal(&a, at, 0.0..=DAY)).collect::<Result<_, _>>()?;
                if !o.steady.is_sorted_by(|a, b| a < b) {
                    return Err(format!("{a}: expected every second to be later than the one before").into());
                }
            }
            "--graphics" => {
                o.graphics = Some(match value()?.as_str() {
                    "auto" => Graphics::Auto,
                    "high" => Graphics::High,
                    "fast" => Graphics::Fast,
                    v => return Err(format!("unknown graphics {v}").into()),
                })
            }
            "--size" => {
                let v = value()?;
                let (w, h) = v.split_once('x').ok_or(format!("{a} {v}: expected a width and a height, such as 1280x720"))?;
                o.size = Some((whole(&format!("{a} {v}, width"), w, SIDE)?, whole(&format!("{a} {v}, height"), h, SIDE)?));
            }
            "--press" => {
                for step in value()?.split(',') {
                    let (at, what) = step.split_once(':').ok_or(format!("{a} {step}: expected seconds and a press, such as 2:down"))?;
                    if !controls::pressable(what) {
                        return Err(format!("{a} {step}: cannot press {what}").into());
                    }
                    o.press.push((decimal(&format!("{a} {step}, seconds"), at, 0.0..=DAY)?, what.into()));
                }
            }
            "--kit" => o.kit = whole(&a, &value()?, 0..=Item::Thorns.max())?,
            "--gifts" => {
                for name in value()?.split(',') {
                    o.gifts.push(GIFTS.into_iter().find(|g| g.key() == name).ok_or(format!("unknown gift {name}"))?);
                }
            }
            "--nectar" => o.nectar = whole(&a, &value()?, 0..=PURSE)?,
            "--at" => {
                o.at = Some(match value()?.as_str() {
                    "guardian" => Cue::Guardian,
                    "shop" => Cue::Shop,
                    "boss" => Cue::Boss,
                    v => return Err(format!("unknown cue {v}").into()),
                })
            }
            "--over" => {
                o.over = Some(match value()?.as_str() {
                    "won" => true,
                    "lost" => false,
                    v => return Err(format!("unknown end {v}").into()),
                })
            }
            _ => return Err(format!("unknown option {a}. --help lists them all").into()),
        }
    }
    if o.replay.is_some() && count > 1 {
        return Err("Use --replay with a file and no other options.".to_string().into());
    }
    if o.seed.is_some() && !o.demo && o.steady.is_empty() {
        return Err("--seed needs --demo, --headless or --steady".to_string().into());
    }
    if !o.steady.is_empty() {
        if o.shots.is_none() {
            return Err("--steady needs --shots: it shows no window".to_string().into());
        }
        if o.quit_after.is_some() {
            return Err("--steady ends with its last picture, and its frames say nothing about speed: omit --quit-after".to_string().into());
        }
        o.seed.get_or_insert(steady::SEED);
    }
    // The demo reads no settings and flies in the living world.
    if let Some(world) = o.world.or(o.demo.then(World::default)) {
        o.fits(world)?;
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(line: &str) -> Result<Options, Stop> {
        parse(line.split(' ').filter(|a| !a.is_empty()).map(String::from))
    }

    #[test]
    fn whatever_is_out_of_its_limits_is_refused_by_name() {
        let numbers = [
            ("--level", "0 8 -1 1.5 2.0 nan inf x 99999999999999999999"),
            ("--kit", "5 -1 2.5 nan 256"),
            ("--nectar", "-1 0.5 inf 2147483648 4294967296"),
            ("--seed", "-1 0.5 18446744073709551616 x"),
            ("--every", "-1 nan inf -inf 1e40 86401 x"),
            ("--quit-after", "0 -5 nan inf 1e40 86401"),
            ("--warp", "0 -1 nan inf 0.05 8.5"),
            ("--hot", "-1 nan inf"),
            ("--steady", "-1 nan x 4,3 4,4 4, 86401"),
            ("--size", "1280 1280x 0x0 1280x0 63x64 -1280x720 1280.5x720 16385x720 1280x720x2 nanxnan 4294967296x720"),
            ("--press", "down 2 :down -1:down nan:down inf:down 2: 2:dwn 2:tap 2:tap@437 2:tap@nanx200 2:poke@4x2 2:down,3 2:down,,3:up"),
        ];
        for (option, values) in numbers {
            for value in values.split(' ') {
                match read(&format!("--demo {option} {value}")).err() {
                    Some(Stop::Wrong(why)) => assert!(why.starts_with(option), "{option} {value}: {why}"),
                    other => panic!("{option} {value}: {other:?}"),
                }
            }
        }
        for line in ["--world moon", "--ship rock", "--gifts bark,stone", "--at tea", "--over drawn", "--seed 44", "--steady 4", "--shots s --steady 4 --quit-after 9", "--graphics best", "--replay a.flight --god", "--fly", "4"] {
            assert!(matches!(read(line), Err(Stop::Wrong(_))), "{line}");
        }
    }

    #[test]
    fn a_missing_value_does_not_swallow_the_next_option() {
        for option in ["--level", "--kit", "--shots", "--record", "--replay", "--press", "--size", "--gifts", "--world"] {
            for line in [option.to_string(), format!("{option} --demo")] {
                assert_eq!(read(&line).err(), Some(Stop::Wrong(format!("{option} needs a value"))), "{line}");
            }
        }
    }

    #[test]
    fn every_world_has_its_own_last_region() {
        for world in World::ALL {
            let last = world.regions();
            assert_eq!(read(&format!("--world {} --level {last}", world.key())).unwrap().level, last - 1);
        }
        for line in ["--world bionic --level 7", "--level 7 --world bionic", "--headless --level 7 --world bionic"] {
            assert_eq!(read(line).err(), Some(Stop::Wrong("--level 7: the bionic world has 6 regions".into())), "{line}");
        }
        // Nobody has said which world. The demo flies in the living one, and otherwise the settings of the player decide.
        assert_eq!(read("--demo --level 7").unwrap().level, 6);
        let open = read("--level 7").unwrap();
        assert!(open.fits(World::Living).is_ok() && open.fits(World::Bionic).is_err());
    }

    #[test]
    fn the_limits_themselves_are_allowed() {
        let o = read("--every 0 --quit-after 0.1 --warp 0.1 --hot 0 --kit 0 --nectar 0 --size 64x64 --press 0:down").unwrap();
        assert_eq!((o.every, o.quit_after, o.warp, o.hot), (0.0, Some(0.1), 0.1, Some(0.0)));
        assert_eq!((o.kit, o.nectar, o.size), (0, 0, Some((64, 64))));
        let o = read("--demo --every 86400 --quit-after 86400 --warp 8 --kit 4 --nectar 2147483647 --size 16384x16384 --seed 18446744073709551615").unwrap();
        assert_eq!((o.warp, o.kit, o.nectar, o.seed), (8.0, 4, PURSE, Some(u64::MAX)));
        let o = read("").unwrap();
        assert_eq!((o.every, o.warp, o.level, o.demo, o.unattended()), (5.0, 1.0, 0, false, false));
    }

    /// The commands of `tools` and of the documents. Whatever they rely on has to keep working.
    #[test]
    fn the_commands_of_the_tools_still_work() {
        for line in [
            "--mute --shots s --every 0 --demo --god --bare --level 7 --kit 2 --size 1280x720 --quit-after 32",
            "--mute --shots s --every 0.4 --demo --god --level 7 --at boss --kit 0 --quit-after 30",
            "--mute --shots s --every 1 --level 4 --at shop --kit 1 --nectar 1480 --press 2:accept,4:right,4.4:right,4.8:right,7:down --quit-after 9",
            "--size 3400x2000 --bare --press 60:down --quit-after 6",
            "--demo --god --mute --uncapped --size 1920x1080 --level 5 --seed 44 --size 1280x720 --quit-after 25",
            "--demo --god --mute --kit 2 --world bionic --level 6 --quit-after 40",
            "--record a.flight --world bionic --seed 44 --god --warp 3 --press 1:pause,2:pause",
            "--replay a.flight",
            "--headless --god --warp 3",
            "--touch --size 1748x804 --hot 9 --press 2:tap@437x258,3:down@10x10,3.5:move@20.5x10,4:up@20x10",
            "--level 4 --god --press 2:accept,11:bomb",
            "--god --over won --press 5:accept,10:KeyJ,11:shield,12:back,13:sell,14:Digit1",
            "--mute --shots s --steady 12,13.5 --graphics high --world bionic --seed 7",
            "--bold --ship burr --gifts bark,nerves --bursts",
        ] {
            assert!(read(line).is_ok(), "{line}: {:?}", read(line).err());
        }
        // The later size wins, and presses add up.
        assert_eq!(read("--size 1920x1080 --size 1280x720").unwrap().size, Some((1280, 720)));
        assert_eq!(read("--press 1:up --press 2:down,3:KeyJ").unwrap().press, [(1.0, "up".into()), (2.0, "down".into()), (3.0, "KeyJ".into())]);
    }

    #[test]
    fn help_is_no_mistake_and_names_the_limits() {
        for line in ["--help", "-h", "--demo --help", "--help --level 99"] {
            assert_eq!(read(line).err(), Some(Stop::Help), "{line}");
        }
        let most = World::ALL.map(World::regions).into_iter().max().unwrap();
        let line = |option: &str| HELP.lines().find(|l| l.trim_start().starts_with(option)).unwrap();
        assert!(line("--level").contains(&format!("<1-{most}>")) && line("--level").ends_with(&format!("bionic world has {}", World::Bionic.regions())));
        assert!(line("--kit").contains(&format!("<0-{}>", Item::Thorns.max())));
        assert!(line("--warp").ends_with(&format!("{} to {}", WARP.start(), WARP.end())));
    }
}
