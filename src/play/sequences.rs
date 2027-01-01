//! Whole flights of made-up commands. Whatever comes after whatever, the rules of a flight have to hold.

use bevy::ecs::{system::RunSystemOnce, world::World as Game};
use proptest::{collection::vec, prelude::{Just, ProptestConfig, Strategy, any, prop_oneof}, proptest, sample::select};

use super::{combat::Injury, economy::{Refusal, Visit}, eligibility::Eligibility, lifecycle::{Destination, Encounter, Ship}, *};
use crate::{Options, design::{GIFTS, ITEMS}, settings::SPEEDS};

#[derive(Clone, Debug)]
enum Command {
    Buy(Item, Visit, bool),
    Sell(Item, Visit, bool),
    /// Something hits the ship. Without a number it is crushed.
    Hit(Option<f32>),
    Shield,
    Dare,
    Wait(f32),
    Points(u32),
    Nectar(u32),
    /// What a capsule can hold that is also for sale.
    Gun,
    Bomb,
    Gift(Gift),
    God(bool),
    Speed(u8),
    /// The way ends at a guardian, a boss or a shop.
    Meet(Encounter),
    Beat { guardian: bool },
    LeaveShop,
}

fn commands() -> impl Strategy<Value = Vec<Command>> {
    let visit = || prop_oneof![Just(Visit::Equip), Just(Visit::Stop)];
    // Free trades end a flight's right to a score, so they are rare. Otherwise hardly any flight would keep it for long.
    let free = || proptest::bool::weighted(0.05);
    let grafts: Vec<_> = ITEMS.into_iter().filter(|i| i.resale(i.max()).is_some()).collect();
    vec(prop_oneof![
        8 => (select(&ITEMS[..]), visit(), free()).prop_map(|(i, v, f)| Command::Buy(i, v, f)),
        8 => (prop_oneof![9 => select(grafts), 1 => select(&ITEMS[..])], visit(), free()).prop_map(|(i, v, f)| Command::Sell(i, v, f)),
        6 => prop_oneof![9 => (0.0..120.0f32).prop_map(Some), 1 => Just(None)].prop_map(Command::Hit),
        3 => Just(Command::Shield),
        2 => Just(Command::Dare),
        6 => (0.0..8.0f32).prop_map(Command::Wait),
        2 => (0..5000u32).prop_map(Command::Points),
        3 => (0..1500u32).prop_map(Command::Nectar),
        1 => Just(Command::Gun),
        1 => Just(Command::Bomb),
        1 => select(&GIFTS[..]).prop_map(Command::Gift),
        1 => proptest::bool::weighted(0.1).prop_map(Command::God),
        1 => select(&SPEEDS[..]).prop_map(Command::Speed),
        3 => prop_oneof![Just(Encounter::Guardian), Just(Encounter::Boss), Just(Encounter::Shop)].prop_map(Command::Meet),
        4 => any::<bool>().prop_map(|guardian| Command::Beat { guardian }),
        3 => Just(Command::LeaveShop),
    ], 1..300)
}

/// Everything a refused command has to leave alone.
#[derive(Debug, PartialEq)]
struct Belongings {
    cash: u32,
    stock: [u8; ITEMS.len()],
    paid: HashSet<(Item, u8)>,
    hull: f32,
    breath: f32,
    shield: Shield,
    score: u32,
    counts: bool,
    earnest: bool,
}

fn belongings(run: &Run) -> Belongings {
    Belongings { cash: run.cash, stock: ITEMS.map(|i| run.stock(i)), paid: run.paid.clone(), hull: run.hull, breath: run.breath, shield: run.shield, score: run.score, counts: run.counts(), earnest: run.earnest() }
}

/// What the player has in the purse and could have back for everything on the ship.
fn wealth(run: &Run) -> u32 {
    run.cash + run.paid.iter().map(|(item, level)| item.resale(*level).unwrap_or(0)).sum::<u32>()
}

fn sound(run: &Run) {
    let s = run.shield;
    assert!((0.0..=1.0).contains(&s.heat), "heat {}", s.heat);
    assert!(!(s.on && s.burst) && (!s.on || s.heat < 1.0), "{s:?}");
    assert!((0.0..=HULL).contains(&run.hull), "hull {}", run.hull);
    assert!((0.0..=run.breath_max()).contains(&run.breath), "breath {} of {}", run.breath, run.breath_max());
    assert!((1.0..=BOLDEST).contains(&run.nerve.worth), "nerve {}", run.nerve.worth);
    for item in ITEMS {
        assert!(run.stock(item) <= item.max(), "{item:?} {}", run.stock(item));
    }
    for (item, level) in &run.paid {
        assert!(*level > 0 && *level <= run.stock(*item), "a receipt for {item:?} {level}, which is not on the ship");
    }
    assert!(run.level < run.levels.len() && run.completed(true).end <= run.levels.len());
    assert!(!run.counts() || run.earnest());
}

struct Flight {
    game: Game,
    ship: Player,
    /// Guardians and bosses that were met and are still to be beaten.
    unbeaten: u32,
}

impl Flight {
    fn new(world: World, region: usize, cash: u32, eligibility: Eligibility) -> Self {
        let mut run = Run { cash, eligibility, began: region, ..Run::in_world(world, region) };
        assert!(run.launch());
        let mut game = Game::new();
        game.init_resource::<Settings>();
        game.init_resource::<Options>();
        game.insert_resource(run);
        Flight { game, ship: Player::default(), unbeaten: 0 }
    }

    fn run(&self) -> &Run {
        self.game.resource()
    }

    /// A trade that is refused changes nothing. One that is made changes the level and the purse, and never makes anybody richer.
    fn trade(&mut self, item: Item, visit: Visit, free: bool, buys: bool) {
        let mut run = self.game.resource_mut::<Run>();
        let (before, rich, offer) = (belongings(&run), wealth(&run), run.offer(item, free));
        let done = if buys { run.buy(item, visit, free).map(|()| offer.price) } else { run.sell(item, visit, free) };
        let after = belongings(&run);
        let amount = match done {
            Err(why) => {
                if let Refusal::Short(missing) = why {
                    assert_eq!(missing, offer.price - before.cash);
                }
                assert_eq!(after, before, "refused with {why:?}");
                return;
            }
            Ok(amount) => amount,
        };
        assert_eq!(after.cash, if buys { before.cash - amount } else { before.cash + amount });
        if item != Item::Repair {
            assert_eq!(after.stock[ITEMS.iter().position(|i| *i == item).unwrap()], if buys { offer.have + 1 } else { offer.have - 1 });
        }
        assert!(wealth(&run) <= rich, "{rich} became {}", wealth(&run));
        assert!(!free || (amount == 0 && !after.earnest), "what costs nothing counts for nothing");
        assert_eq!(after.score, before.score);
    }

    fn wait(&mut self, dt: f32) {
        self.ship.invuln = (self.ship.invuln - dt).max(0.0);
        let mut run = self.game.resource_mut::<Run>();
        run.nerve.fade(dt);
        run.tick_outro(dt);
        if run.flying() {
            let level = run.loadout.husk;
            run.shield.cool(dt, level);
        } else if run.replace_ship(dt) {
            self.ship = Player { invuln: 3.0, ..default() };
        }
    }

    fn hit(&mut self, damage: Option<f32>) {
        let mut run = self.game.resource_mut::<Run>();
        if !run.flying() {
            return;
        }
        let (before, lives) = (belongings(&run), run.lives());
        match run.injure(&mut self.ship, damage.unwrap_or(CRUSHED)) {
            Injury::Ignored => assert_eq!(belongings(&run), before),
            Injury::Shield => assert!(before.shield.on && run.hull == before.hull && damage.is_some()),
            Injury::Hull => assert!(run.flying() && run.hull > 0.0 && run.hull <= before.hull),
            Injury::Lost => assert!(!run.god && !run.flying() && run.hull == 0.0),
        }
        assert_eq!(run.lives(), lives - !run.flying() as u8, "one hit takes one ship at most");
    }

    /// The way goes on only when nothing blocks it.
    fn meet(&mut self, what: Encounter) {
        let mut run = self.game.resource_mut::<Run>();
        if run.encounter == Encounter::Scrolling {
            run.encounter = what;
            self.unbeaten = (what != Encounter::Shop) as u32;
        }
    }

    fn beat(&mut self, guardian: bool) {
        let mut run = self.game.resource_mut::<Run>();
        let score = run.score;
        let beaten = run.beaten(guardian);
        assert_eq!(beaten, run.score > score, "points if and only if something was beaten");
        assert!(!beaten || self.unbeaten == 1, "one reward for each fight");
        self.unbeaten -= beaten as u32;
    }

    fn leave_shop(&mut self) {
        let mut run = self.game.resource_mut::<Run>();
        let (to, level) = (run.destination(), run.level);
        assert_eq!(run.leave_shop(), to == Some(Destination::Gift));
        assert_eq!(run.level, level + (to == Some(Destination::Gift)) as usize);
        if run.launch() {
            self.ship = Player { invuln: 1.5, ..default() };
        }
    }

    fn obey(&mut self, command: Command) {
        match command {
            Command::Buy(item, visit, free) => self.trade(item, visit, free, true),
            Command::Sell(item, visit, free) => self.trade(item, visit, free, false),
            Command::Hit(damage) => self.hit(damage),
            Command::Shield => _ = self.game.resource_mut::<Run>().shield.toggle(),
            Command::Dare => self.game.resource_mut::<Run>().dare(),
            Command::Wait(dt) => self.wait(dt),
            Command::Points(n) => self.game.resource_mut::<Run>().earn(n),
            Command::Nectar(n) => self.game.resource_mut::<Run>().cash += n,
            Command::Gun => {
                let mut run = self.game.resource_mut::<Run>();
                run.loadout.thorns += (run.loadout.thorns < 3) as u8;
            }
            Command::Bomb => {
                let mut run = self.game.resource_mut::<Run>();
                run.bombs += (run.bombs < BOMB_MAX) as u8;
            }
            Command::Gift(gift) => {
                let mut run = self.game.resource_mut::<Run>();
                if !run.gifts.contains(&gift) {
                    run.take(gift);
                }
            }
            Command::God(on) => self.game.resource_mut::<Settings>().god = on,
            Command::Speed(speed) => self.game.resource_mut::<Settings>().speed = speed,
            Command::Meet(what) => self.meet(what),
            Command::Beat { guardian } => self.beat(guardian),
            Command::LeaveShop => self.leave_shop(),
        }
    }
}

proptest! {
    // Often enough that levels are sold back after they were paid for and last regions are finished, in about a second.
    #![proptest_config(ProptestConfig::with_cases(1000))]

    #[test]
    fn a_flight_keeps_its_rules_whatever_happens(world in select(&World::ALL[..]), region in 0..REGIONS, cash in 0..4000u32, start in select(&[Eligibility::Full, Eligibility::Full, Eligibility::ProgressOnly, Eligibility::Test, Eligibility::Demo][..]), commands in commands()) {
        let mut flight = Flight::new(world, region % world.regions(), cash, start);
        sound(flight.run());
        for command in commands {
            let run = flight.run();
            let (counted, earnest, score, done, lost) = (run.counts(), run.earnest(), run.score, run.completed(false).end, run.ship == Ship::Lost);
            flight.obey(command);
            flight.game.run_system_once(keep_pace).unwrap();
            let run = flight.run();
            sound(run);
            assert!(counted || !run.counts(), "a flight that has lost its right to a score never gets it back");
            assert!(earnest || !run.earnest(), "nor the one to open regions");
            assert!(!run.god || !run.earnest());
            assert!(run.score >= score);
            assert!((done..=done + 1).contains(&run.completed(false).end), "no region is finished twice, skipped or taken back");
            assert!(!lost || run.ship == Ship::Lost, "nobody comes back after the last ship");
        }
    }

    /// Straight at the shield, with numbers no enemy has.
    #[test]
    fn heat_stays_within_its_limits(steps in vec((any::<bool>(), prop_oneof![0.0..200.0f32, Just(f32::MAX), Just(f32::MIN_POSITIVE)], 0.0..30.0f32, any::<u8>()), 1..200)) {
        let mut s = Shield::default();
        for (switch, damage, rest, level) in steps {
            let (was, switched) = (s, switch && s.toggle());
            assert_eq!(switched, switch && !was.burst, "a burst shield cannot be switched on");
            let on = s.on;
            assert_eq!(s.takes(damage, level), on);
            assert!((0.0..=1.0).contains(&s.heat) && s.burst == (s.heat >= 1.0 || (was.burst && !on)), "{was:?} {s:?}");
            let hot = s;
            let back = s.cool(rest, level);
            assert!((0.0..=1.0).contains(&s.heat) && s.heat <= hot.heat && !(s.on && s.burst), "{hot:?} {s:?}");
            assert_eq!(back, hot.burst && !s.burst);
            assert!(!back || s.heat == 0.0, "it comes back cold");
        }
    }
}
