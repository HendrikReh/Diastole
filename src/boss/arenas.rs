//! Exercise each family on a fixed clock, including the poses used in Regions.

use std::hash::{DefaultHasher, Hash, Hasher};
use super::*;

#[test]
fn arena_traces() {
    for world in World::ALL {
        for level in 0..world.regions() {
            for (guardian, preview) in [(true, false), (false, false), (false, true)] {
                let mut app = App::new();
                let mut settings = crate::settings::Settings::default();
                settings.world = world;
                let opts = crate::Options { level, seed: Some(44), ..default() };
                app.insert_resource(Run::start(&opts, &settings, &default(), None))
                    .insert_resource(Clock { dt: 1.0 / 30.0, ..default() }).insert_resource(Rendered)
                    .init_resource::<Pending<HitPlayer>>().init_resource::<Pending<SpawnBoss>>().init_resource::<Shake>()
                    .add_message::<Say>().add_message::<Sfx>().add_message::<Boom>().add_message::<Toast>()
                    .add_systems(Update, (spawn, direct, reach).chain());
                let w = app.world_mut();
                let show = preview.then(|| w.spawn_empty().id());
                if !preview {
                    w.spawn((Player::default(), Transform::from_xyz(2.0, -8.0, 0.0)));
                }
                w.resource_mut::<Pending<SpawnBoss>>().write(SpawnBoss { guardian, level, grit: 1.0, show });
                let mut hash = DefaultHasher::new();
                let mut shots = 0;
                for tick in 0..540 {
                    app.update();
                    let w = app.world_mut();
                    let b = w.query::<&Boss>().single(w).unwrap();
                    assert_eq!((b.world, b.level, b.guardian(), b.tame), (world, level, guardian, preview));
                    (b.beat, b.greats, b.cd.to_bits(), b.lit.to_bits(), b.spark.to_bits()).hash(&mut hash);
                    if b.age <= b.entrance() {
                        assert!(w.query_filtered::<&Enemy, With<Piece>>().iter(w).all(|e| e.armored && e.radius < 0.0));
                    }
                    if preview {
                        assert!(w.resource::<Messages<Sfx>>().is_empty() && w.resource::<Messages<Toast>>().is_empty());
                        assert!(w.resource::<Messages<Say>>().is_empty() && w.resource::<Messages<Boom>>().is_empty());
                    }
                    let mut fired = vec![];
                    for (id, t, s) in w.query::<(Entity, &Transform, &Shot)>().iter(w) {
                        (tick, t.translation.to_array().map(f32::to_bits), s.vel.to_array().map(f32::to_bits)).hash(&mut hash);
                        fired.push(id);
                    }
                    shots += fired.len();
                    for id in fired {
                        w.despawn(id);
                    }
                    if tick % 5 == 0 {
                        for (t, enemy) in w.query_filtered::<(&Transform, Option<&Enemy>), Or<(With<Piece>, With<Prop>, With<Link>)>>().iter(w) {
                            assert!(t.translation.is_finite() && t.rotation.is_finite() && t.scale.is_finite());
                            t.to_matrix().to_cols_array().map(f32::to_bits).hash(&mut hash);
                            enemy.map(|e| (e.armored, e.radius.to_bits())).hash(&mut hash);
                        }
                    }
                    // Exercise the exposed core and fury without depending on the pilot's aim.
                    if !preview && tick == 270 {
                        let outer: Vec<_> = w.query::<(Entity, &Piece)>().iter(w).filter(|(_, p)| !p.core).map(|(id, _)| id).collect();
                        for id in outer {
                            w.despawn(id);
                        }
                    }
                    if !preview && tick == 390 {
                        let mut core = w.query_filtered::<&mut Enemy, With<Piece>>().single_mut(w).unwrap();
                        core.hp = core.max * 0.1;
                    }
                }
                assert_eq!(shots == 0, preview, "{world:?} {level} {guardian}");
                println!("arena {world:?} {level} guardian={guardian} preview={preview} shots={shots} trace={:016x}", hash.finish());
            }
        }
    }
}
