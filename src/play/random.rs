//! A flight owns its random choices. Global draws are reserved for decorations and sound.

use fastrand::Rng;

pub(crate) struct Streams {
    pub seed: u64,
    pub encounter: Rng,
    pub reward: Rng,
    pub gift: Rng,
    pub boss: Rng,
    pub pilot: Rng,
}

impl Streams {
    pub fn new(seed: u64) -> Self {
        // The stream order is part of the recording format.
        let mut root = Rng::with_seed(seed);
        Self { seed, encounter: root.fork(), reward: root.fork(), gift: root.fork(), boss: root.fork(), pilot: root.fork() }
    }

    pub fn state(&self) -> [u64; 5] {
        [&self.encounter, &self.reward, &self.gift, &self.boss, &self.pilot].map(Rng::get_seed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::Run;

    #[test]
    fn cosmetic_and_boss_draws_do_not_change_gifts_or_capsules() {
        let (mut a, mut b) = (Run::new(0), Run::new(0));
        for seed in [0, 1, 20261230, u64::MAX] {
            a.random = Streams::new(seed);
            b.random = Streams::new(seed);
            for _ in 0..50 {
                for _ in 0..17 {
                    fastrand::f32();
                    b.random.boss.f32();
                    b.random.encounter.f32();
                }
                assert_eq!(a.gift_offer(), b.gift_offer(), "seed {seed}");
                assert_eq!(a.random.reward.u8(..10), b.random.reward.u8(..10), "seed {seed}");
                assert_eq!(a.automatic_gift(3), b.automatic_gift(3), "seed {seed}");
            }
            assert_ne!(a.random.state(), b.random.state());
        }
    }
}
