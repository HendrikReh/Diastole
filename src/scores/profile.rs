//! Each world owns its table. Only the original text reader interprets ship signs and historical numbers.

use super::*;
use crate::{settings::SPEEDS, storage::{Quality, Source, VERSION}};
use serde_json::{Value, json};

const BEST: Save = Save::new("best.txt", |s| storage::quality([s.trim().parse::<u32>().is_ok()]));

fn file(world: World) -> Save {
    match world {
        World::Living => Save::new("scores.json", |s| check(World::Living, s)),
        World::Bionic => Save::new("scores_bionic.json", |s| check(World::Bionic, s)),
    }
}

pub(super) fn load(world: World) -> Option<Vec<Entry>> {
    let text = file(world).import(|| legacy(world).map(|rows| encode(world, &rows)))?;
    decode(world, &text).ok().map(|(rows, _)| rows)
}

pub(super) fn save(world: World, rows: &[Entry]) {
    file(world).write(&encode(world, rows));
}

fn encode(world: World, rows: &[Entry]) -> String {
    let scores: Vec<_> = rows.iter().map(|e| {
        let region = if e.region == FREED { "freed" } else { world.by_place(e.region).expect("known score region").key };
        let speed = if e.speed == 0 { json!("mixed") } else { json!(e.speed) };
        json!({"name": e.name, "score": e.score, "region": region, "speed": speed, "ship": e.ship.key(), "old": e.old})
    }).collect();
    storage::pretty(json!({"version": VERSION, "world": world.key(), "scores": scores}))
}

fn entry(world: World, row: &Value) -> Option<Entry> {
    let name = row.get("name")?.as_str()?;
    // A score is saved before its name has been entered, so an empty name is valid.
    if name.len() > LONGEST || !name.chars().all(|c| WHEEL.contains(c)) {
        return None;
    }
    let score = u32::try_from(row.get("score")?.as_u64()?).ok()?;
    let region = match row.get("region")?.as_str()? {
        "freed" => FREED,
        key => world.route().iter().find(|r| r.key == key)?.place,
    };
    let speed = match row.get("speed")? {
        Value::String(s) if s == "mixed" => 0,
        v => u8::try_from(v.as_u64()?).ok().filter(|s| SPEEDS.contains(s))?,
    };
    let ship = Seed::parse(row.get("ship")?.as_str()?)?;
    let old = row.get("old")?.as_bool()?;
    (score > 0).then(|| Entry { name: name.into(), score, region, speed, ship, old })
}

fn check(world: World, text: &str) -> Quality {
    decode(world, text).map_or_else(|q| q, |(_, q)| q)
}

fn decode(world: World, text: &str) -> Result<(Vec<Entry>, Quality), Quality> {
    let doc = storage::document(text)?;
    if doc.get("world").and_then(Value::as_str) != Some(world.key()) {
        return Err(Quality::Unsupported);
    }
    let rows = doc["scores"].as_array().ok_or(Quality::Broken)?;
    let table = ranked(rows.iter().filter_map(|row| entry(world, row))).ok_or(Quality::Broken)?;
    let quality = if table.len() == rows.len() { Quality::Good } else { Quality::Partial };
    Ok((table, quality))
}

fn ranked(rows: impl Iterator<Item = Entry>) -> Option<Vec<Entry>> {
    let mut table: Vec<_> = rows.collect();
    table.sort_by_key(|e| std::cmp::Reverse(e.score));
    table.truncate(PLACES);
    (!table.is_empty()).then_some(table)
}

pub(super) fn legacy(world: World) -> Option<Vec<Entry>> {
    let old = match world {
        World::Living => Save::new("scores.txt", |s| legacy_quality(World::Living, s)),
        World::Bionic => Save::new("scores_bionic.txt", |s| legacy_quality(World::Bionic, s)),
    };
    match old.legacy() {
        Source::Present(text) => parse_legacy(world, &text),
        Source::Missing if world == World::Living => {
            let Source::Present(text) = BEST.legacy() else { return None };
            let score = text.trim().parse().ok()?;
            let mut rows = defaults(world);
            rows.push(Entry { name: "YOU".into(), score, region: 1, speed: 100, ship: Seed::default(), old: true });
            ranked(rows.into_iter())
        }
        _ => None,
    }
}

fn legacy_quality(world: World, text: &str) -> Quality {
    storage::quality(text.lines().map(|row| legacy_entry(world, row).is_some()))
}

pub(super) fn parse_legacy(world: World, text: &str) -> Option<Vec<Entry>> {
    ranked(text.lines().filter_map(|row| legacy_entry(world, row)))
}

fn legacy_entry(world: World, line: &str) -> Option<Entry> {
    let mut fields = line.split('\t');
    let score = fields.next()?.parse::<u32>().ok()?;
    let region = fields.next()?.parse().ok()?;
    let speed = fields.next()?.parse().ok()?;
    if score == 0 || (region != FREED && world.by_place(region).is_none()) || (speed != 0 && !SPEEDS.contains(&speed)) {
        return None;
    }
    let typed = fields.next()?;
    let signs = fields.next().unwrap_or("");
    if fields.next().is_some() || typed.len() > LONGEST || !typed.chars().all(|c| WHEEL.contains(c.to_ascii_uppercase())) {
        return None;
    }
    let name = typed.to_ascii_uppercase();
    let ship = SEEDS.into_iter().find(|s| sign(*s) == signs.strip_prefix(TODAY).unwrap_or(signs))?;
    let elder = ELDERS.iter().zip(ONCE).find(|(e, once)| world == World::Living && e.0 == name && (score == e.1 || score == *once)).map(|(e, _)| e.1);
    let old = !signs.contains(TODAY) && elder.is_none();
    Some(Entry { name, score: elder.unwrap_or(score), region, speed, ship, old })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::damage::{document, mostly, object};
    use proptest::{collection::vec, prelude::{Just, Strategy, any, prop_oneof}, proptest, sample::select};

    /// Names as the game keeps them, and some that it never writes.
    fn names() -> impl Strategy<Value = String> {
        prop_oneof![4 => "[A-Z0-9. -]{0,10}", 1 => "[A-Z]{9,13}", 1 => ".{0,12}", 1 => select(ELDERS.map(|e| e.0.to_string()).to_vec())]
    }

    fn rows(world: World) -> impl Strategy<Value = Value> {
        let regions: Vec<_> = world.route().iter().map(|r| r.key).chain(["freed"]).map(Value::from).collect();
        let speeds: Vec<_> = SPEEDS.into_iter().map(Value::from).chain(["mixed".into()]).collect();
        let score = prop_oneof![any::<u32>(), 1..2000u32].prop_map(Value::from);
        let ships = SEEDS.map(|s| Value::from(s.key())).to_vec();
        (mostly(names().prop_map(Value::from)), mostly(score), mostly(select(regions)), mostly(prop_oneof![9 => select(speeds), 1 => any::<u8>().prop_map(Value::from)]), mostly(select(ships)), mostly(any::<bool>().prop_map(Value::from)))
            .prop_map(|(name, score, region, speed, ship, old)| object([("name", name), ("score", score), ("region", region), ("speed", speed), ("ship", ship), ("old", old)]))
    }

    fn worlds() -> impl Strategy<Value = World> {
        select(&World::ALL[..])
    }

    /// Whatever a table holds, the game can show it, and it comes back from the disk as it was.
    fn sound(world: World, table: &[Entry]) {
        assert!(!table.is_empty() && table.len() <= PLACES && table.is_sorted_by(|a, b| a.score >= b.score), "{table:?}");
        for e in table {
            assert!(e.score > 0 && e.name.len() <= LONGEST && e.name.chars().all(|c| WHEEL.contains(c)), "{e:?}");
            assert!((e.speed == 0 || SPEEDS.contains(&e.speed)) && (e.region == FREED || world.by_place(e.region).is_some()), "{e:?}");
        }
        let (again, quality) = decode(world, &encode(world, table)).unwrap();
        assert_eq!((again.as_slice(), quality), (table, Quality::Good));
    }

    /// Fields of tables up to 0.3 in any order, mostly the right one.
    fn legacy_rows() -> impl Strategy<Value = String> {
        let numbers = || prop_oneof![9 => (0..12u32).prop_map(|n| n.to_string()), 1 => "-?[0-9]{0,12}"];
        let score = prop_oneof![4 => (0..500_000u32).prop_map(|n| n.to_string()), 1 => select(ONCE.map(|n| n.to_string()).to_vec()), 1 => ".{0,12}"];
        let speed = prop_oneof![9 => select(SPEEDS.map(|n| n.to_string()).to_vec()), 1 => Just("0".into()), 1 => numbers()];
        let signs = prop_oneof![Just(String::new()), "\\t\\+?[*~^]?", "\\t.{0,3}"];
        vec(prop_oneof![9 => (score, numbers(), speed, names(), signs).prop_map(|(score, region, speed, name, signs)| format!("{score}\t{region}\t{speed}\t{name}{signs}")), 1 => ".{0,30}"], 0..14)
            .prop_map(|rows| rows.join("\n"))
    }

    proptest! {
        #[test]
        fn a_damaged_table_keeps_exactly_its_sound_rows((world, text) in worlds().prop_flat_map(|w| (Just(w), document("scores", Just(w.key().into()), rows(w))))) {
            let result = decode(world, &text);
            if let Ok((table, quality)) = &result {
                sound(world, table);
                let doc: Value = serde_json::from_str(&text).unwrap();
                let mut good: Vec<_> = doc["scores"].as_array().unwrap().iter().filter_map(|row| entry(world, row)).collect();
                let all = good.len() == doc["scores"].as_array().unwrap().len();
                good.sort_by_key(|e| std::cmp::Reverse(e.score));
                good.truncate(PLACES);
                assert_eq!(&good, table);
                assert!(all || *quality == Quality::Partial);
            }
            assert!(decode(world.other(), &text).is_err(), "no table counts for the other world");
        }

        #[test]
        fn old_tables_come_over_whole_or_not_at_all(world in worlds(), text in legacy_rows()) {
            if let Some(table) = parse_legacy(world, &text) {
                sound(world, &table);
                assert!(table.len() <= text.lines().count());
            }
        }

        /// One flight after the other, named or not, with anything a keyboard, a phone or a controller can type.
        #[test]
        fn a_flight_takes_one_line_and_no_more(world in worlds(), flights in vec((prop_oneof![any::<u32>(), 0..5u32, Just(420_000)], any::<proptest::sample::Index>(), select(&SPEEDS[..]), select(&SEEDS[..]), proptest::option::of((prop_oneof![".{0,14}", "[a-zäöüßæñ -]{0,14}"], vec(-1..2i32, 0..6)))), 1..20)) {
            let mut s = Scores { world, table: defaults(world), naming: None, fresh: None, last: String::new(), keep: false, age: 0.0, dirty: false };
            for (score, region, speed, ship, name) in flights {
                let before = s.table.clone();
                let entered = s.enter((score, region.get(world.route()).place, speed, ship));
                assert_eq!(entered, score > before[PLACES - 1].score);
                if !entered {
                    assert_eq!(s.table, before);
                    continue;
                }
                let at = s.naming.unwrap();
                assert!(s.table[..at].iter().all(|e| e.score >= score) && s.table[at + 1..].iter().all(|e| e.score < score), "behind its equals");
                if let Some((typed, turns)) = name {
                    let mut name = String::new();
                    typed.chars().for_each(|c| write(&mut name, c));
                    turns.into_iter().for_each(|by| turn(&mut name, by));
                    s.finish(&name);
                }
                let mut others = s.table.clone();
                let new = others.remove(at);
                assert_eq!((others.as_slice(), new.score, new.old), (&before[..PLACES - 1], score, false));
                sound(world, &s.table);
            }
        }
    }
}
