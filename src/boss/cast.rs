//! Each boss and its guardian share a set of limbs. Flight order has no part in choosing their models.

use super::*;

pub(super) struct Build {
    pub form: Form,
    pub core: &'static str,
    pub outer: &'static str,
    pub body: &'static [&'static str],
    pub guardian: &'static str,
    pub extra: &'static [&'static str],
    pub arms: Arms,
    pub hp: f32,
    pub shot: Ammo,
    pub names: (&'static str, &'static str, &'static str),
}

impl BossId {
    pub(super) fn definition(self) -> &'static Build {
        match self {
            Self::Sunmaw => &Build {
                names: ("CANOPY MATRON", "THE SUNMAW", "IT ATE THE LIGHT"),
                form: Form::Wheel, core: "mawcore", outer: "sac", body: &["sunmaw", "stinger"],
                guardian: "matron_jungle", extra: &[], hp: 1.0, shot: Ammo::Trap,
                arms: Arms { style: Style::Vine, link: "limb_vine", tip: Some("limb_trap"), guardian: (5, 4), boss: (8, 8) },
            },
            Self::PaleCap => &Build {
                names: ("BOG MATRON", "THE PALE CAP", "IT GROWS WHERE THE WOOD GAVE UP"),
                form: Form::Lidded, core: "capcore", outer: "puff", body: &["palecap", "lid", "lid"],
                guardian: "matron_swamp", extra: &[], hp: 0.72, shot: Ammo::Gill,
                arms: Arms { style: Style::Thread, link: "limb_thread", tip: Some("limb_cap"), guardian: (7, 4), boss: (11, 8) },
            },
            Self::Lotus => &Build {
                names: ("REEF MATRON", "THE DROWNED LOTUS", "THE REEF IS ITS GARDEN NOW"),
                form: Form::Wheel, core: "lotuscore", outer: "sac", body: &["lotus", "stinger"],
                guardian: "matron_water", extra: &[], hp: 1.25, shot: Ammo::Pearl,
                arms: Arms { style: Style::Tentacle, link: "limb_tentacle", tip: None, guardian: (6, 5), boss: (8, 15) },
            },
            Self::OldBones => &Build {
                names: ("DUNE MATRON", "OLD BONES", "IT NEVER LEARNED TO STAY DEAD"),
                form: Form::Striker, core: "bonecore", outer: "bonewrist", body: &["oldbones", "boneclaw", "boneclaw", "bonecrown", "bonearm", "bonearm"],
                guardian: "matron_desert", extra: &[], hp: 0.85, shot: Ammo::Bone,
                arms: Arms { style: Style::Bones, link: "limb_tail", tip: None, guardian: (3, 7), boss: (1, 46) },
            },
            Self::FrostBloom => &Build {
                names: ("RIDGE MATRON", "THE FROST BLOOM", "IT ONLY FLOWERS IN THE COLD"),
                form: Form::Lidded, core: "frostcore", outer: "puff", body: &["frostbloom", "lid_frost", "lid_frost"],
                guardian: "matron_mountain", extra: &[], hp: 1.05, shot: Ammo::Frost,
                arms: Arms { style: Style::Petals, link: "limb_frost", tip: None, guardian: (1, 9), boss: (2, 14) },
            },
            Self::LongChain => &Build {
                names: ("LANTERN JAW", "THE LONG CHAIN", "EVERY LINK OF IT IS ALIVE"),
                form: Form::Chain, core: "chainhead", outer: "bell", body: &["chainlight"],
                guardian: "matron_trench", extra: &["lantern"], hp: 0.95, shot: Ammo::Hoop,
                arms: Arms { style: Style::Stem, link: "limb_stem", tip: None, guardian: (6, 6), boss: (9, 19) },
            },
            Self::Heart => &Build {
                names: ("EMBER MATRON", "THE OVERGROWN HEART", "IT IS CHOKING ON ITSELF"),
                form: Form::Striker, core: "heartcore", outer: "sac", body: &["heart", "club", "club"],
                guardian: "matron_lava", extra: &[], hp: 0.90, shot: Ammo::Clot,
                arms: Arms { style: Style::Vessel, link: "limb_vessel", tip: None, guardian: (5, 5), boss: (9, 12) },
            },
            Self::Unblinking => &Build {
                names: ("PLATE WARDEN", "THE UNBLINKING", "IT HAS NOT LOOKED AWAY ONCE"),
                form: Form::Lidded, core: "eyecore", outer: "relay", body: &["unblinking", "lid_iris", "lid_iris"],
                guardian: "warden_skin", extra: &[], hp: 0.46, shot: Ammo::Glance,
                arms: Arms { style: Style::Vine, link: "limb_cable", tip: Some("limb_lens"), guardian: (5, 4), boss: (9, 9) },
            },
            Self::Siphon => &Build {
                names: ("VALVE WARDEN", "THE SIPHON", "IT DRINKS FOR EVERYONE"),
                form: Form::Wheel, core: "siphoncore", outer: "canister", body: &["siphon", "needle"],
                guardian: "warden_mains", extra: &[], hp: 1.05, shot: Ammo::Dose,
                arms: Arms { style: Style::Vessel, link: "limb_hose", tip: None, guardian: (5, 5), boss: (8, 12) },
            },
            Self::Midwife => &Build {
                names: ("CRADLE WARDEN", "THE MIDWIFE", "NOTHING BORN HERE IS NEW"),
                form: Form::Striker, core: "wombcore", outer: "knuckle", body: &["midwife", "forceps", "forceps"],
                guardian: "warden_cradle", extra: &[], hp: 0.73, shot: Ammo::Clamp,
                arms: Arms { style: Style::Strut, link: "limb_strut", tip: Some("limb_hook"), guardian: (4, 4), boss: (6, 9) },
            },
            Self::Millwheel => &Build {
                names: ("BONE WARDEN", "THE MILLWHEEL", "IT GRINDS WHAT DOES NOT FIT"),
                form: Form::Wheel, core: "millcore", outer: "ingot", body: &["millwheel", "hammer"],
                guardian: "warden_works", extra: &[], hp: 1.46, shot: Ammo::Cog,
                arms: Arms { style: Style::Petals, link: "limb_tooth", tip: None, guardian: (1, 9), boss: (2, 16) },
            },
            Self::Choir => &Build {
                names: ("MIND WARDEN", "THE CHOIR", "A THOUSAND MOUTHS, ONE WORD"),
                form: Form::Lidded, core: "choircore", outer: "mouthpiece", body: &["choir", "lid_mask", "lid_mask"],
                guardian: "warden_mind", extra: &[], hp: 1.05, shot: Ammo::Word,
                arms: Arms { style: Style::Thread, link: "limb_nerve", tip: Some("limb_plug"), guardian: (7, 4), boss: (13, 9) },
            },
            Self::Metronome => &Build {
                names: ("ENGINE WARDEN", "THE METRONOME", "IT DECIDES WHEN YOU BEAT"),
                form: Form::Striker, core: "enginecore", outer: "bob", body: &["metronome", "pendulum", "pendulum"],
                guardian: "warden_engine", extra: &[], hp: 1.0, shot: Ammo::Tick,
                arms: Arms { style: Style::Vessel, link: "limb_piston", tip: None, guardian: (5, 5), boss: (10, 12) },
            },
        }
    }

    pub(crate) fn shot(self) -> Ammo {
        self.definition().shot
    }

    #[cfg(test)]
    pub(crate) fn models(self) -> impl Iterator<Item = &'static str> {
        let b = self.definition();
        [b.guardian, b.core, b.outer, b.arms.link].into_iter().chain(b.arms.tip).chain(b.body.iter().chain(b.extra).copied())
    }
}
