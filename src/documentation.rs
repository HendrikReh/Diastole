//! Compare the offline reference with the rules players actually use.

use std::{fmt::Write, fs, path::Path};
use crate::{HELP, bindings::*, design::{ITEMS, GIFTS, Item}, seed::SEEDS, settings::Settings, world::World};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn reference() -> String {
    let mut out = String::from("# Flight reference\n\n[How to play](../README.md#play) · [How to update this page](testing.md#verification-tiers)\n\n");
    out.push_str("## Keyboard defaults\n\nAction | Key\n--- | ---\n");
    for (action, key) in ACTIONS.into_iter().zip(default_keys()) {
        writeln!(out, "{action} | {}", key.name()).unwrap();
    }
    out.push_str("\n## Mac settings\n\nSection | Setting | Default\n--- | --- | ---\n");
    for (section, setting, value, _) in Settings::default().rows() {
        writeln!(out, "{section} | {setting} | {value}").unwrap();
    }
    out.push_str("\n## Grafter prices\n\nEach step gives the cost in nectar to reach that level. The starting gun comes with the ship. Repairs restore all health.\n\nGraft or supply | Key | Limit | Costs by level\n--- | --- | --- | ---\n");
    for item in ITEMS {
        let costs = (0..item.max()).map(|level| {
            if item == Item::Thorns && level == 0 { "included".into() } else { item.price(level).to_string() }
        }).collect::<Vec<_>>();
        writeln!(out, "{} | {} | {} | {}", item.name(), item.key(), item.max(), costs.join(", ")).unwrap();
    }
    out.push_str("\n## Ships and gifts\n\nKind | Key | Name\n--- | --- | ---\n");
    for ship in SEEDS {
        writeln!(out, "Ship | {} | {}", ship.key(), ship.name()).unwrap();
    }
    for gift in GIFTS {
        writeln!(out, "Gift | {} | {}", gift.key(), gift.name()).unwrap();
    }
    out.push_str("\n## Regions\n\nWorld | Number | Title\n--- | --- | ---\n");
    for world in World::ALL {
        for (i, level) in world.levels().iter().enumerate() {
            writeln!(out, "{} | {} | {}", world.key(), i + 1, level.title).unwrap();
        }
    }
    writeln!(out, "\n## Command line\n\n~~~text\n{}\n~~~", HELP.trim_end()).unwrap();
    out
}

fn compare(actual: &str, expected: &str) -> Result<(), String> {
    let mut lines = actual.split('\n');
    let mut heading = "";
    let mut fields = "";
    for (n, row) in expected.split('\n').enumerate() {
        if row.starts_with('#') {
            heading = row;
            fields = "";
        } else if fields.is_empty() && row.contains(" | ") {
            fields = row;
        }
        let found = lines.next().unwrap_or("<missing>");
        if found != row {
            let column = row.split(" | ").zip(found.split(" | ")).position(|(a, b)| a != b);
            let field = column.and_then(|i| fields.split(" | ").nth(i)).unwrap_or("line");
            return Err(format!("docs/reference.md line {} {heading} {field} expected {row:?}, found {found:?}", n + 1));
        }
    }
    if lines.next().is_some() { return Err("docs/reference.md has extra lines".into()); }
    Ok(())
}

#[test]
fn flight_reference() {
    let page = fs::read_to_string(Path::new(ROOT).join("docs/reference.md")).unwrap();
    compare(&page, &reference()).unwrap();
}

#[test]
fn price_drift_names_the_field() {
    let page = reference();
    let price = Item::Spines.price(0);
    let changed = page.replacen(&format!(" | {price},"), " | wrong,", 1);
    let error = compare(&changed, &page).unwrap_err();
    assert!(error.contains("Costs by level") && error.contains("wrong,"));
}

#[test]
#[ignore = "Explicitly regenerate the reference after changes to content or options"]
fn write_reference() {
    if std::env::var("DIASTOLE_WRITE_REFERENCE").as_deref() != Ok("1") {
        return;
    }
    fs::write(Path::new(ROOT).join("docs/reference.md"), reference()).unwrap();
}

#[test]
fn player_controls_match_the_defaults() {
    let help = include_str!("../pages/help.html").to_uppercase();
    let readme = include_str!("../README.md").to_uppercase();
    let keys = default_keys().map(|key| key.name());
    let movement = format!("ARROW KEYS OR {}, {}, {}, {}", keys[UP], keys[LEFT], keys[DOWN], keys[RIGHT]);
    for (label, key) in ["FLY", "FIRE", "BOMB", "HOLD YOUR BREATH", "SHIELD"].into_iter()
        .zip([&movement, &keys[FIRE], &keys[BOMB], &keys[BREATH], &keys[SHIELD]]) {
        assert!(help.contains(&format!(">{key}</TH><TD>{label}")), "help key for {label} should be {key}");
        assert!(readme.lines().any(|line| line.starts_with(&format!("| {label}")) && line.split('|').nth(2).unwrap().trim() == key),
            "README key for {label} should be {key}");
    }
    for (layout, buttons, _) in LAYOUTS {
        let cells = buttons.map(|button| match button_name(button, true) {
            "CROSS" => "✕", "CIRCLE" => "○", "TRIANGLE" => "△", "SQUARE" => "□", other => other,
        });
        assert!(readme.contains(&format!("| {layout} | {} |", cells.join(" | "))), "README layout {layout} should have {cells:?}");
        assert!(help.contains(&format!(">{layout}</TH><TD>{}</TD></TR>", cells.join("</TD><TD>"))), "help layout {layout} should have {cells:?}");
    }
}
