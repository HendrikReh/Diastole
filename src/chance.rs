//! Chance that only decides how something looks or sounds. What matters for a flight comes from the `Streams` of its `Run`.
//!
//! `fastrand` offers the same for every thread, but Bevy's threads draw from that one too while they look for work, as often as it happens to
//! take them. So nobody could repeat what this game drew from it.

use std::{cell::RefCell, ops::RangeBounds};

use fastrand::Rng;

thread_local!(static CHANCE: RefCell<Rng> = RefCell::new(Rng::new()));

/// From here on this thread draws the same again for the same `seed`.
pub fn seed(seed: u64) {
    CHANCE.with_borrow_mut(|r| r.seed(seed));
}

/// From 0 up to 1, without 1.
pub fn f32() -> f32 {
    CHANCE.with_borrow_mut(Rng::f32)
}

pub fn bool() -> bool {
    CHANCE.with_borrow_mut(Rng::bool)
}

pub fn u8(range: impl RangeBounds<u8>) -> u8 {
    CHANCE.with_borrow_mut(|r| r.u8(range))
}

pub fn u32(range: impl RangeBounds<u32>) -> u32 {
    CHANCE.with_borrow_mut(|r| r.u32(range))
}

pub fn usize(range: impl RangeBounds<usize>) -> usize {
    CHANCE.with_borrow_mut(|r| r.usize(range))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seed_repeats_whatever_else_draws_from_fastrand() {
        let draw = |others: usize| {
            seed(44);
            (0..20).map(|_| {
                (0..others).for_each(|_| _ = fastrand::f32());
                (f32(), bool(), u8(..4), u32(..128), usize(..1000))
            }).collect::<Vec<_>>()
        };
        assert_eq!(draw(0), draw(3));
    }

    /// One draw from the generator that Bevy shares, and no two pictures of the same moment are alike.
    #[test]
    fn nothing_else_draws_from_the_shared_generator() {
        fn look(folder: &std::path::Path) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    look(&path);
                } else if path.extension().is_some_and(|e| e == "rs") && path.file_name().is_some_and(|n| n != "chance.rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    for draw in ["f32(", "bool(", "u8(", "u32(", "usize(", "seed(", "shuffle(", "choice("] {
                        assert!(!text.contains(&format!("{}::{draw}", "fastrand")), "{}: use crate::chance for {draw})", path.display());
                    }
                }
            }
        }
        look(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"));
    }
}
