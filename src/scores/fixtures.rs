//! Synthetic historical profiles, kept independent of the current writers and the player's files.

use super::*;

fn profile(files: &[(&str, &str)], check: impl Fn(Scores, Scores, Settings)) {
    storage::scratch_profile(|dir| {
        for (name, text) in files {
            std::fs::write(dir.join(name), text).unwrap();
        }
        for _ in 0..3 {
            check(Scores::load(false, World::Living), Scores::load(false, World::Bionic), Settings::load());
            for (name, original) in files {
                if *name != "settings.txt" {
                    assert_eq!(std::fs::read_to_string(dir.join(name)).unwrap(), *original);
                }
            }
        }
    });
}

#[test]
fn before_tables() {
    profile(&[("best.txt", "510000\n")], |living, bionic, _| {
        let best = &living.table[0];
        assert_eq!((best.name.as_str(), best.score, best.old), ("YOU", 510000, true));
        assert_eq!((living.furthest(), bionic.furthest()), (0, 0));
        assert!(bionic.table.iter().all(|e| e.name != "YOU"));
    });
}

#[test]
fn v01_and_v02_have_four_columns_and_no_ship_signs() {
    for (scores, speed, finished) in [("550100\t6\t125\tASH\n", 125, 6), ("600000\t7\t100\tLEAF\n", 100, 7)] {
        profile(&[("settings.txt", "graphics = fast\nmusic = 4\nspeed = 125\n"), ("scores.txt", scores)], |living, bionic, settings| {
            assert_eq!((settings.world, settings.ship, settings.speed, settings.music), (World::Living, Seed::Samara, 125, 4));
            let e = &living.table[0];
            assert_eq!((e.old, e.ship, e.speed), (true, Seed::Samara, speed));
            assert_eq!((living.furthest(), bionic.furthest()), (finished, 0));
        });
    }
}

#[test]
fn v03_has_two_tables_and_a_separate_history() {
    profile(&[
        ("settings.txt", "world = bionic\nship = burr\nspeed = 150\n"),
        ("regions.txt", "living = lava\nbionic = cradle\n"),
        ("scores.txt", "730000\t8\t0\tASH\t+*\n620000\t2\t100\tPOD\t+~\n"),
        ("scores_bionic.txt", "580000\t7\t150\tASH\t+^\n"),
    ], |living, bionic, settings| {
        assert_eq!((settings.world, settings.ship, settings.speed), (World::Bionic, Seed::Burr, 150));
        assert_eq!((living.furthest(), bionic.furthest()), (5, 6));
        assert_eq!(living.table[0].speed, 0);
        let ships: Vec<_> = living.table.iter().chain(&bionic.table).map(|e| (e.ship, e.old)).collect();
        assert_eq!(ships, [(Seed::Dandelion, false), (Seed::Burr, false), (Seed::Coconut, false)]);
    });
}

#[test]
fn ambiguous_names_stay_in_the_recorded_table() {
    profile(&[("scores_bionic.txt", "900000\t7\t100\tTHE HEART\t+\n")], |living, bionic, _| {
        assert_eq!(bionic.table[0].score, 900000);
        assert_eq!((living.furthest(), bionic.furthest()), (0, 0));
    });
}

#[test]
fn damaged_and_unrecognised_inputs() {
    let corrupt = "garbage\n";
    let partial = "620000\t3\t100\tEMBER\n150000\t6\n";
    let future = r#"{"version":999,"scores":[]}"#;
    assert!(parse(corrupt).is_none());
    assert!(parse(future).is_none());
    profile(&[("scores.txt", partial), ("scores_bionic.txt", corrupt), ("settings.txt", "music = loud\nspeed = 150\n")], |living, bionic, settings| {
        assert_eq!((living.table.len(), living.furthest(), bionic.furthest()), (1, 2, 0));
        assert_eq!((settings.speed, settings.music), (150, Settings::default().music));
    });
}
