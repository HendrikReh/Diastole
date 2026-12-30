//! Exercise the real loaders and replacement boundaries under a disposable profile.

use super::*;
use crate::{progress::{self, Progress}, scores::Scores, seed::Seed, settings::Settings, world::World as Campaign};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const SETTINGS: &str = "world = bionic\nship = burr\nspeed = 150\n";
const LIVING: &str = "650000\t8\t0\tASH\t+~\n91000\t2\t125\tREED\n";
const BIONIC: &str = "700000\t7\t100\tLEAF\t+^\n";

fn seed(dir: &Path) {
    for (name, text) in [("settings.txt", SETTINGS), ("scores.txt", LIVING), ("scores_bionic.txt", BIONIC)] {
        fs::write(dir.join(name), text).unwrap();
    }
}

fn history() -> Progress {
    let mut app = App::new();
    app.add_plugins(progress::plugin);
    app.world_mut().remove_resource().unwrap()
}

fn startup() -> (Settings, Scores, Scores, Progress) {
    (Settings::load(), Scores::load(false, Campaign::Living), Scores::load(false, Campaign::Bionic), history())
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fs::read_dir(dir).unwrap().map(|e| {
        let path = e.unwrap().path();
        let data = fs::read(&path).unwrap();
        (path, data)
    }).collect()
}

fn json_file(dir: &Path, name: &str) -> Value {
    serde_json::from_slice(&fs::read(dir.join(name)).unwrap()).unwrap()
}

#[test]
fn interrupted_profiles_converge_without_rewriting_on_restart() {
    // Five checkpoints each for the unversioned settings copy, backup, live settings and three JSON files.
    for stop in 0..30 {
        scratch_profile(|dir| {
            seed(dir);
            INTERRUPT.set(Some(stop));
            let _ = startup();
            assert_eq!(INTERRUPT.replace(None), Some(0));
            let (settings, living, bionic, p) = startup();
            assert_eq!((settings.world, settings.ship, settings.speed), (Campaign::Bionic, Seed::Burr, 150));
            assert_eq!((living.table.len(), bionic.table.len()), (2, 1));
            assert!(p.open(Campaign::Living, 4, false) && !p.open(Campaign::Living, 5, false));
            assert!(p.open(Campaign::Bionic, 5, false) && p.grown(Seed::Coconut));
            for (name, expected) in [("settings.txt.legacy", SETTINGS), ("scores.txt", LIVING), ("scores_bionic.txt", BIONIC)] {
                assert_eq!(fs::read_to_string(dir.join(name)).unwrap(), expected);
            }
            assert!(fs::read_to_string(dir.join("settings.txt")).unwrap().starts_with("version = 1\n"));
            let scores = json_file(dir, "scores.json");
            assert_eq!(scores["world"], "living");
            assert_eq!(scores["scores"][0], json!({"score":650000,"region":"trench","ship":"burr","old":false,"name":"ASH","speed":"mixed"}));
            assert_eq!(scores["scores"][1]["old"], true);
            assert_eq!(json_file(dir, "scores_bionic.json")["scores"][0]["region"], "freed");
            assert_eq!(json_file(dir, "regions.json")["finished"].as_array().unwrap().len(), 11);
            let before = snapshot(dir);
            let (again, a, b, _) = startup();
            assert_eq!((again, a.table, b.table), (settings, living.table, bionic.table));
            assert_eq!(snapshot(dir), before, "restart after checkpoint {stop}");
        });
    }
}

#[test]
fn explicit_history_even_if_empty_ends_score_recovery() {
    scratch_profile(|dir| {
        seed(dir);
        fs::write(dir.join("regions.txt"), "living =\nbionic =\n").unwrap();
        assert!(!history().grown(Seed::Dandelion));
        fs::write(dir.join("regions.txt"), "bionic = skin mind\n").unwrap();
        assert!(!history().grown(Seed::Coconut));
        assert_eq!(json_file(dir, "regions.json")["finished"], json!([]));
    });
    scratch_profile(|dir| {
        fs::write(dir.join("scores.txt"), "900000\t3\t100\tASH\n").unwrap();
        assert!(history().grown(Seed::Dandelion));
        fs::write(dir.join("scores.txt"), LIVING).unwrap();
        assert!(!history().grown(Seed::Burr));
    });
}

#[test]
fn future_versions_block_import_recovery_and_writes() {
    scratch_profile(|dir| {
        seed(dir);
        let _ = startup();
        for name in ["settings.txt", "scores.json", "scores_bionic.json", "regions.json"] {
            let path = dir.join(name);
            fs::copy(&path, path.with_added_extension("bak")).unwrap();
            let future = if name == "settings.txt" { "version = 99\ngod = on\n" } else { r#"{"version":99,"unrecognised":true}"# };
            fs::write(path, future).unwrap();
        }
        let before = snapshot(dir);
        let (settings, mut living, _, mut progress) = startup();
        assert!(!settings.god && !progress.grown(Seed::Coconut));
        assert!(living.table.iter().all(|e| e.name != "ASH"));
        settings.save();
        progress.finish(Campaign::Living, 1);
        let mut run = crate::play::Run::new(0);
        run.score = 800000;
        // A fresh table may still be shown for the session. Replacement must independently reject the future file.
        assert!(living.record(&run, false));
        assert_eq!(before, snapshot(dir));
    });
}

#[test]
fn valid_rows_survive_bad_values_and_do_not_change_world() {
    scratch_profile(|dir| {
        seed(dir);
        let _ = startup();
        let mut doc = json_file(dir, "scores.json");
        for (field, invalid) in [("score", json!(4294967296_u64)), ("speed", json!(0)), ("speed", json!(255)), ("ship", json!("unknown")),
            ("name", json!("ABCDEFGHIJK")), ("region", json!("engine")), ("old", json!("no"))] {
            let mut row = doc["scores"][0].clone();
            row[field] = invalid;
            doc["scores"].as_array_mut().unwrap().push(row);
        }
        fs::write(dir.join("scores.json"), pretty(doc.clone())).unwrap();
        fs::write(dir.join("scores_bionic.json"), pretty(doc)).unwrap();
        fs::write(dir.join("regions.json"), r#"{"version":1,"finished":[{"world":"living","region":"water"},{"world":"living","region":"mind"},null]}"#).unwrap();
        let (_, living, bionic, mut progress) = startup();
        assert_eq!(living.table.len(), 2);
        assert!(bionic.table.iter().all(|e| e.name != "ASH"));
        assert!(progress.grown(Seed::Burr) && !progress.grown(Seed::Coconut));
        progress.finish(Campaign::Bionic, 0);
        assert_eq!(json_file(dir, "regions.json")["finished"].as_array().unwrap().len(), 2);
        assert!(snapshot(dir).keys().any(|p| p.extension().is_some_and(|ext| ext == "damaged")));
    });
}

#[test]
fn corrupt_primary_is_repaired_once_and_kept_as_evidence() {
    scratch_profile(|dir| {
        seed(dir);
        let _ = startup();
        let path = dir.join("scores.json");
        let backup = path.with_added_extension("bak");
        fs::copy(&path, &backup).unwrap();
        fs::write(&path, b"{").unwrap();
        assert_eq!(startup().1.table.len(), 2);
        assert_eq!(fs::read(&path).unwrap(), fs::read(backup).unwrap());
        let before = snapshot(dir);
        assert!(before.values().any(|v| v == b"{"));
        let _ = startup();
        assert_eq!(before, snapshot(dir));
    });
}

#[test]
fn damaged_inputs_and_unknown_regions_never_grant_progress() {
    scratch_profile(|dir| {
        fs::write(dir.join("scores.txt"), "800000\t9\t100\tMIST\n730000\t7\t200\tTHE HEART\n600000\t7\t250\tRAIN\n410000\t3\t100\tPOD\n").unwrap();
        fs::write(dir.join("scores_bionic.txt"), "700000\t8\t100\tMIST\n300000\t7\t100\t\t+\n").unwrap();
        let (_, living, bionic, p) = startup();
        assert_eq!(living.table.len(), 2);
        assert_eq!(bionic.table.len(), 1);
        assert!(p.grown(Seed::Dandelion) && !p.grown(Seed::Burr) && !p.grown(Seed::Coconut));
        assert!(!p.open(Campaign::Bionic, 1, false));
    });
    scratch_profile(|dir| {
        seed(dir);
        fs::write(dir.join("regions.json"), b"{").unwrap();
        fs::write(dir.join("scores.json"), vec![b' '; LIMIT as usize + 1]).unwrap();
        let (_, mut scores, _, progress) = startup();
        assert!(!progress.grown(Seed::Dandelion));
        assert!(scores.table.iter().all(|e| e.name != "ASH"));
        let mut run = crate::play::Run::new(0);
        run.score = 800000;
        assert!(scores.record(&run, false));
        assert_eq!(fs::metadata(dir.join("scores.json")).unwrap().len(), LIMIT + 1);
        assert_eq!(fs::read(dir.join("regions.json")).unwrap(), b"{");
    });
}

#[test]
fn hand_written_settings_survive_rotation_and_future_backups_are_never_replaced() {
    scratch_profile(|dir| {
        seed(dir);
        let mut settings = Settings::load();
        for speed in [75, 100, 125] {
            settings.speed = speed;
            settings.save();
        }
        assert_eq!(fs::read_to_string(dir.join("settings.txt.legacy")).unwrap(), SETTINGS);
        let path = dir.join("settings.txt");
        fs::write(path.with_added_extension("bak"), "version = 999\n").unwrap();
        let before = snapshot(dir);
        settings.speed = 200;
        settings.save();
        assert_eq!(before, snapshot(dir));
        assert_eq!(Settings::load().speed, 125);
    });
}

#[test]
fn demos_leave_the_entire_legacy_profile_alone() {
    scratch_profile(|dir| {
        seed(dir);
        let before = snapshot(dir);
        let mut app = App::new();
        app.insert_resource(crate::Options { demo: true, ..default() })
            .add_plugins((crate::scores::plugin, progress::plugin));
        let p = app.world().resource::<Progress>();
        assert!(!p.grown(Seed::Dandelion));
        let scores = app.world().resource::<Scores>();
        assert!(scores.table.iter().all(|e| e.name != "ASH"));
        assert_eq!(snapshot(dir), before);
    });
}
