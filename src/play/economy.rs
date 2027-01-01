//! Shop rules for a flight. A refund belongs to the individual graft level the player paid for.

use super::{Destination, HULL, Item, Run, Shield};

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    Unavailable,
    Full,
    Short(u32),
    Missing,
    Permanent,
}

pub struct Offer {
    pub have: u8,
    pub full: bool,
    pub price: u32,
    pub refund: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visit {
    Equip,
    Stop,
}

impl Run {
    pub fn cash(&self) -> u32 {
        self.cash
    }

    pub fn lives(&self) -> u8 {
        self.lives
    }

    pub fn stock(&self, item: Item) -> u8 {
        let mut loadout = self.loadout;
        match item {
            Item::Bomb => self.bombs,
            Item::Repair => 0,
            Item::Life => self.lives,
            _ => *loadout.slot(item).expect("graft"),
        }
    }

    pub fn offer(&self, item: Item, free: bool) -> Offer {
        let have = self.stock(item);
        let full = if item == Item::Repair { self.hull >= HULL } else { have >= item.max() };
        let price = if free { 0 } else { item.price(have) };
        let refund = item.resale(have).map(|amount| if free || !self.paid.contains(&(item, have)) { 0 } else { amount });
        Offer { have, full, price, refund }
    }

    /// One decision per visit to the bench by the autopilot. The menu controls how long it waits.
    pub fn next_purchase(&self) -> Option<usize> {
        crate::design::ITEMS.iter().enumerate().filter_map(|(i, &item)| {
            let offer = self.offer(item, false);
            (item != Item::Life && !offer.full && offer.price <= self.cash).then_some((offer.price, i))
        }).min().map(|(_, i)| i)
    }

    fn check_visit(&self, visit: Visit) -> Result<(), Refusal> {
        match visit {
            Visit::Equip if self.can_equip() => Ok(()),
            Visit::Stop if matches!(self.destination(), Some(Destination::Gift | Destination::Shop)) => Ok(()),
            _ => Err(Refusal::Unavailable),
        }
    }

    pub fn buy(&mut self, item: Item, visit: Visit, free: bool) -> Result<(), Refusal> {
        self.check_visit(visit)?;
        let Offer { have, full, price, .. } = self.offer(item, free);
        if full {
            return Err(Refusal::Full);
        }
        if price > self.cash {
            return Err(Refusal::Short(price - self.cash));
        }
        if free {
            self.assisted();
        }
        self.cash -= price;
        let capacity = self.breath_max();
        match item {
            Item::Bomb => self.bombs += 1,
            Item::Repair => self.hull = HULL,
            Item::Life => self.lives += 1,
            _ => {
                *self.loadout.slot(item).expect("graft") += 1;
                if !free {
                    self.paid.insert((item, have + 1));
                }
            }
        }
        // A scheduled stop gives a rest. Equip only adds the capacity bought, preserving any spent breath and shield heat.
        if visit == Visit::Stop {
            self.breath = self.breath_max();
            if item == Item::Husk {
                self.shield = Shield::default();
            }
        } else if item == Item::Breath {
            self.breath += self.breath_max() - capacity;
        }
        Ok(())
    }

    pub fn sell(&mut self, item: Item, visit: Visit, free: bool) -> Result<u32, Refusal> {
        self.check_visit(visit)?;
        let Offer { have, refund, .. } = self.offer(item, free);
        let Some(back) = refund else {
            return Err(if have == 0 { Refusal::Missing } else { Refusal::Permanent });
        };
        let cash = self.cash.checked_add(back).ok_or(Refusal::Full)?;
        if free {
            self.assisted();
        }
        *self.loadout.slot(item).expect("sellable graft") -= 1;
        self.paid.remove(&(item, have));
        self.cash = cash;
        if item == Item::Breath {
            self.breath = self.breath.min(self.breath_max());
        }
        Ok(back)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{design::{ITEMS, Loadout}, play::lifecycle::Encounter};

    fn equipped(cash: u32) -> Run {
        let mut run = Run::new(0);
        run.cash = cash;
        assert!(run.launch());
        run
    }

    #[test]
    fn every_card_matches_its_price_capacity_and_refund() {
        for item in ITEMS {
            let mut run = equipped(0);
            run.hull = 40.0;
            let (before, price) = (run.stock(item), run.offer(item, false).price);
            assert_eq!(run.buy(item, Visit::Equip, false), Err(Refusal::Short(price)));
            assert_eq!((run.stock(item), run.cash, run.hull), (before, 0, 40.0));
            run.cash = 10_000;
            for _ in before..item.max() {
                let (cash, offer) = (run.cash, run.offer(item, false));
                assert!(!offer.full);
                assert_eq!(run.buy(item, Visit::Equip, false), Ok(()));
                assert_eq!(run.cash, cash - offer.price);
            }
            assert!(run.offer(item, false).full);
            let remaining = run.cash;
            assert_eq!(run.buy(item, Visit::Equip, false), Err(Refusal::Full));
            assert_eq!(run.cash, remaining);
            match item {
                Item::Bomb | Item::Life | Item::Repair => {
                    assert!(run.sell(item, Visit::Equip, false).is_err());
                    assert_eq!(run.cash, remaining);
                    assert_eq!(run.hull, if item == Item::Repair { HULL } else { 40.0 });
                }
                _ => {
                    for level in (before..item.max()).rev() {
                        let amount = item.price(level) / 2;
                        let cash = run.cash;
                        assert_eq!(run.offer(item, false).refund, Some(amount));
                        assert_eq!(run.sell(item, Visit::Equip, false), Ok(amount));
                        assert_eq!((run.cash, run.stock(item)), (cash + amount, level));
                    }
                    assert!(run.sell(item, Visit::Equip, false).is_err());
                    assert!(run.cash < 10_000 && run.paid.is_empty());
                }
            }
        }
    }

    #[test]
    fn paid_and_free_levels_keep_separate_receipts() {
        let mut run = equipped(2000);
        run.loadout = Loadout::at_level(1);
        assert_eq!(run.offer(Item::Spines, false).refund, Some(0));
        run.buy(Item::Spines, Visit::Equip, false).unwrap();
        run.buy(Item::Spines, Visit::Equip, true).unwrap();
        assert!(!run.counts() && !run.earnest());
        assert_eq!(run.sell(Item::Spines, Visit::Equip, false), Ok(0));
        assert_eq!(run.sell(Item::Spines, Visit::Equip, false), Ok(Item::Spines.price(1) / 2));
        assert_eq!(run.sell(Item::Spines, Visit::Equip, false), Ok(0));
        assert_eq!(run.cash, 2000 - Item::Spines.price(1) / 2);
        // Capsule levels have no receipt either, even when replacing a previously sold level.
        run.buy(Item::Thorns, Visit::Equip, false).unwrap();
        run.sell(Item::Thorns, Visit::Equip, false).unwrap();
        run.loadout.thorns += 1;
        assert_eq!(run.sell(Item::Thorns, Visit::Equip, false), Ok(0));
        assert!(run.paid.is_empty());
    }

    #[test]
    fn equip_preserves_damage_heat_and_spent_breath() {
        let mut run = equipped(1000);
        run.hull = 42.0;
        run.shield = Shield { heat: 0.8, burst: true, on: false };
        run.breath = 0.5;
        run.dare();
        let (heat, nerve, spent) = (run.shield, run.nerve, run.breath_max() - run.breath);
        run.buy(Item::Husk, Visit::Equip, false).unwrap();
        assert_eq!(run.breath, 0.5);
        run.buy(Item::Breath, Visit::Equip, false).unwrap();
        assert_eq!(run.breath_max() - run.breath, spent);
        run.breath = run.breath_max();
        run.sell(Item::Breath, Visit::Equip, false).unwrap();
        assert_eq!(run.breath, run.breath_max());
        assert_eq!((run.hull, run.shield, run.nerve), (42.0, heat, nerve));
        run.lose_ship();
        assert_eq!(run.buy(Item::Repair, Visit::Equip, true), Err(Refusal::Unavailable));
        assert_eq!(run.sell(Item::Husk, Visit::Equip, false), Err(Refusal::Unavailable));
    }

    #[test]
    fn only_a_scheduled_stop_gives_a_rest() {
        for encounter in [Encounter::Shop, Encounter::Cleared] {
            let mut run = equipped(1000);
            run.encounter = encounter;
            run.breath = 0.1;
            assert_eq!(run.buy(Item::Bomb, Visit::Equip, false), Err(Refusal::Unavailable));
            run.buy(Item::Bomb, Visit::Stop, false).unwrap();
            assert_eq!((run.bombs, run.breath), (3, run.breath_max()));
        }
    }
}
