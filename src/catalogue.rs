//! Region identity, authored data and flight order. Numeric score codes and asset slots outlive the order.

use crate::{design::Ammo, world::World};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegionId {
    Canopy, Wood, Reef, Desert, Ridge, Trench, Lava,
    Skin, Mains, Cradles, Works, Mind, Engine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BossId {
    Sunmaw, PaleCap, Lotus, OldBones, FrostBloom, LongChain, Heart,
    Unblinking, Siphon, Midwife, Millwheel, Choir, Metronome,
}

#[derive(Clone, Copy)]
pub struct Region {
    pub id: RegionId,
    pub key: &'static str,
    pub place: u8,
    /// Original zero-based position in recorded lines, effects and legacy progress.
    pub slot: usize,
    pub boss: BossId,
    pub text: &'static str,
    pub about: &'static str,
    pub walls: &'static [&'static str],
    pub gun: &'static str,
    pub shot: Ammo,
    pub drop: &'static str,
    pub covers: [&'static str; 2],
    pub music: (&'static str, &'static str),
}

// The generators use the same land key for each of these files. Keep the names static even on the spawn path.
macro_rules! region {
    ($id:ident, $key:literal, $place:literal, $slot:literal, $boss:ident, $shot:ident, [$($wall:literal),+], $file:literal, $about:literal) => {
        Region {
            id: RegionId::$id, key: $key, place: $place, slot: $slot, boss: BossId::$boss, shot: Ammo::$shot,
            text: include_str!(concat!("../assets/levels/", $file)), about: $about,
            walls: &[$(concat!("wall_", $key, "_", stringify!($wall))),+], gun: concat!("gun_", $key),
            drop: concat!("drop_", $key), covers: [concat!("tune_", $key), concat!("tune_boss_", $key)],
            music: (concat!("music_", $key), concat!("music_boss_", $key)),
        }
    };
}

pub const LIVING: [Region; 7] = [
    region!(Canopy, "jungle", 1, 0, Sunmaw, Thorn, [0, 1], "1_jungle.txt",
        "Ferns and lianas above a floor nobody has seen."),
    region!(Wood, "swamp", 2, 1, PaleCap, Toadstool, [0, 1], "2_swamp.txt",
        "Black water, and round pads that are older than the trees."),
    region!(Reef, "water", 3, 2, Lotus, Jelly, [0, 1], "3_water.txt",
        "Coral as far as you can see. The world breathes here."),
    region!(Desert, "desert", 4, 3, OldBones, Fang, [0, 1, 2, 3], "4_desert.txt",
        "Whatever lived here was large. Some of it still moves."),
    region!(Ridge, "mountain", 5, 4, FrostBloom, Icicle, [0, 1], "5_mountains.txt",
        "Snow on the walls and clouds right below you."),
    region!(Trench, "trench", 8, 5, LongChain, Fry, [0, 1], "6_trench.txt",
        "No daylight has ever come down here. Bring your own."),
    region!(Lava, "lava", 6, 6, Heart, Cinder, [0, 1], "7_lava.txt",
        "The crust is thin. The heart is close."),
];

pub const BIONIC: [Region; 6] = [
    region!(Skin, "skin", 1, 0, Unblinking, Rivet, [0, 1], "bionic/1_skin.txt",
        "Plates as far as you can see. The skin between them still feels."),
    region!(Mains, "mains", 2, 1, Siphon, Coolant, [0, 1], "bionic/2_mains.txt",
        "Pipes as wide as rivers, and all of them carry the same red."),
    region!(Cradles, "cradle", 3, 2, Midwife, Larva, [0, 1], "bionic/3_cradles.txt",
        "Rows of glass. Everything in them is asleep."),
    region!(Works, "works", 4, 3, Millwheel, Slag, [0, 1], "bionic/4_works.txt",
        "What does not fit is melted down here, day and night."),
    region!(Mind, "mind", 5, 4, Choir, Glyph, [0, 1], "bionic/5_mind.txt",
        "It thinks with everybody who came before you. Fly quietly."),
    region!(Engine, "engine", 6, 5, Metronome, Tooth, [0, 1], "bionic/6_engine.txt",
        "Every beat in this world is made here. You can end that."),
];

impl World {
    pub fn route(self) -> &'static [Region] {
        match self {
            Self::Living => &LIVING,
            Self::Bionic => &BIONIC,
        }
    }

    pub fn region(self, index: usize) -> &'static Region {
        &self.route()[index]
    }

    pub fn by_place(self, place: u8) -> Option<&'static Region> {
        self.route().iter().find(|r| r.place == place)
    }
}
