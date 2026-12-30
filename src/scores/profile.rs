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
