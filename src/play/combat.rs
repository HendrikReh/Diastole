//! Resolve hits immediately so later weapons see earlier kills. Only the death pass pays out.

use super::*;

/// Continuous weapons pass the bite for this tick. A bomb ignores graft strength.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Attack {
    Direct(Weapon, f32),
    Splash(Weapon, f32),
    Laser(f32),
    Bomb,
    Drone(f32),
    Hook(f32),
    Ram(f32),
    Shock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Impact {
    Gone,
    Glance,
    Hit,
    Killed,
}

impl Impact {
    pub fn landed(self) -> bool {
        matches!(self, Self::Hit | Self::Killed)
    }
}

impl Attack {
    fn remaining(self, hp: f32) -> f32 {
        match self {
            Self::Direct(_, bite) | Self::Laser(bite) | Self::Drone(bite) | Self::Hook(bite) => hp - bite,
            Self::Splash(_, bite) => hp - 0.6 * bite,
            Self::Bomb => hp - BOMB_DAMAGE,
            Self::Ram(dt) => hp - 30.0 * dt,
            Self::Shock => hp * 0.5,
        }
    }

    fn flash(self, commands: &mut Commands, target: Entity) {
        let duration = match self {
            Self::Laser(_) => 0.04,
            Self::Direct(..) | Self::Splash(..) | Self::Hook(_) | Self::Drone(_) => 0.05,
            Self::Bomb | Self::Shock => 0.12,
            Self::Ram(_) => return,
        };
        // Presentation keeps the component through a dark interval. Damage never waits for it.
        commands.entity(target).insert_if_new(Flash(duration));
    }
}

impl Enemy {
    pub(super) fn resolve(&mut self, attack: Attack) -> Impact {
        if self.hp <= 0.0 {
            return Impact::Gone;
        }
        if self.armored {
            return Impact::Glance;
        }
        self.hp = attack.remaining(self.hp);
        if self.hp <= 0.0 {
            self.lethal = Some(attack);
            Impact::Killed
        } else {
            Impact::Hit
        }
    }

    pub(crate) fn strike(&mut self, commands: &mut Commands, target: Entity, attack: Attack) -> Impact {
        let result = self.resolve(attack);
        if result.landed() {
            attack.flash(commands, target);
        }
        result
    }
}

impl Scab {
    pub(crate) fn strike(&mut self, commands: &mut Commands, target: Entity, attack: Attack) {
        if self.0 <= 0.0 {
            return;
        }
        match attack {
            Attack::Bomb => self.0 = 0.0,
            Attack::Laser(_) | Attack::Direct(..) => {
                self.0 = attack.remaining(self.0);
                attack.flash(commands, target);
            }
            _ => {}
        }
    }
}

pub(crate) fn surface(world: World, plug: bool, valve: bool) -> Option<&'static burst::Make> {
    if plug { Some(burst::plug(world)) } else { valve.then(|| burst::valve(world)) }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Injury {
    Ignored,
    Shield,
    Hull,
    Lost,
}

impl Run {
    pub(super) fn injure(&mut self, player: &mut Player, damage: f32) -> Injury {
        let crushed = damage == CRUSHED;
        if (player.invuln > 0.0 && !crushed) || self.cleared() {
            return Injury::Ignored;
        }
        self.nerve = Nerve::default();
        if !crushed && self.shield.takes(damage * self.nature.heating, self.loadout.husk) {
            player.invuln = if self.shield.burst { 0.9 } else { JOLT };
            return Injury::Shield;
        }
        player.invuln = 0.9;
        if !self.god {
            self.hull = (self.hull - damage * self.nature.hurt).max(0.0);
        }
        if self.hull > 0.0 {
            Injury::Hull
        } else {
            self.lose_ship();
            Injury::Lost
        }
    }
}

/// Resin plugs give way, whatever wore them down, and spill what they held.
pub(super) fn crumble(mut commands: Commands, mut run: ResMut<Run>, q: Query<(Entity, &Transform, &Scab)>, mut boom: MessageWriter<Boom>) {
    let mut broken: Vec<_> = q.iter().filter(|(_, _, s)| s.0 <= 0.0).collect();
    broken.sort_unstable_by(|a, b| position(a.1.translation.truncate(), b.1.translation.truncate()));
    for (e, t, _) in broken {
        let at = t.translation.truncate();
        boom.write(Boom::large(at, 1.4, What::Made(burst::plug(run.world))).over(0.4));
        commands.entity(e).despawn();
        for _ in 0..3 {
            spawn_pickup(&mut commands, &mut run.random.reward, at, Pickup::Cash(10));
        }
    }
}

pub(super) fn take_hits(
    mut commands: Commands,
    mut hits: ResMut<Pending<HitPlayer>>,
    mut run: ResMut<Run>,
    mut q: Query<(Entity, &Transform, &mut Player)>,
    mut veil: Query<&mut Veil>,
    mut shake: ResMut<Shake>,
    mut boom: MessageWriter<Boom>,
    mut sfx: MessageWriter<Sfx>,
    mut toast: MessageWriter<Toast>,
    mut say: MessageWriter<Say>,
) {
    let Ok((e, t, mut p)) = q.single_mut() else {
        hits.clear();
        return;
    };
    let at = t.translation.truncate();
    for h in hits.drain() {
        let injury = run.injure(&mut p, h.0);
        if injury == Injury::Ignored {
            continue;
        }
        if injury == Injury::Shield {
            veil.iter_mut().for_each(|mut v| v.strike(h.1 - at));
            shake.0 = (shake.0 + 0.3).min(1.0);
            boom.write(Boom::small(at, What::Shield(h.1 - at, run.shield.heat)));
            sfx.write(Sfx("lance"));
            if run.shield.burst {
                boom.write(Boom::large(at, 1.3, What::Torn));
                toast.write(Toast::small("SHIELD OVERHEATED"));
                say.write(Say("overheat".into()));
                sfx.write(Sfx("hiss"));
            }
            continue;
        }
        shake.0 = (shake.0 + 0.6).min(1.0);
        sfx.write(Sfx("hurt"));
        boom.write(Boom::small(at, What::Hurt(h.1 - at)));
        if injury == Injury::Lost {
            boom.write(Boom::large(at, 3.0, What::Lost));
            shake.0 = 1.0;
            commands.entity(e).despawn();
            info!("ship lost in region {} at row {} of {}", run.level + 1, run.next_row, run.here().rows.len());
            break;
        }
    }
}

pub(super) fn bury_the_dead(
    mut commands: Commands,
    mut run: ResMut<Run>,
    q: Query<(Entity, &Transform, &Enemy, Option<&Flyer>, Option<&Tied>)>,
    rendered: Option<Res<Rendered>>,
    wicks: Query<(Entity, &ChildOf), With<Wick>>,
    mut killed: ResMut<Pending<Killed>>,
    mut cuts: ResMut<Pending<Cut>>,
    mut boom: MessageWriter<Boom>,
    mut shake: ResMut<Shake>,
) {
    let mut dead: Vec<_> = q.iter().filter_map(|row| row.2.lethal.map(|by| (row, by))).collect();
    dead.sort_unstable_by_key(|(row, _)| row.2.order);
    for ((e, t, en, flyer, tied), by) in dead {
        let (s, at) = (en.kind.stats(), t.translation.truncate());
        if let Some(t) = tied.filter(|t| t.keeper) {
            cuts.write(Cut(t.wave, at));
        }
        run.earn(s.score);
        run.kills += 1;
        if run.flying() {
            let feast = run.nature.feast;
            run.heal(feast);
        }
        killed.write(Killed { by, entity: e, kind: en.kind, pos: at });
        boom.write(Boom::dead(t.translation, en.kind, run.world, run.level));
        shake.0 = (shake.0 + s.hp * 0.012).min(0.9);
        let (big, small) = (s.cash / 25, s.cash % 25 / 5);
        (0..big).for_each(|_| spawn_pickup(&mut commands, &mut run.random.reward, at, Pickup::Cash(25)));
        (0..small).for_each(|_| spawn_pickup(&mut commands, &mut run.random.reward, at, Pickup::Cash(5)));
        if let Some(f) = flyer
            && let Some((left, total)) = run.waves.get_mut(&f.wave)
        {
            *left -= 1;
            // Clearing a whole formation earns a capsule.
            if *left == 0 && *total >= 4 {
                spawn_pickup(&mut commands, &mut run.random.reward, at, Pickup::Capsule);
            }
        }
        // Now and then the whole body falls out of the burst and down to the ground.
        if rendered.is_some() && flyer.is_some() && fastrand::u8(..5) < 2 {
            commands.entity(e).remove::<(Enemy, Flyer, Tied)>().insert(Fallen::new(Vec2::NEG_Y * 3.0));
            wicks.iter().filter(|(_, of)| of.parent() == e).for_each(|(w, _)| commands.entity(w).despawn());
        } else {
            commands.entity(e).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::tests::count;

    fn arena() -> App {
        let mut app = App::new();
        app.insert_resource(Run::new(0)).insert_resource(Clock { real: 0.01, dt: 0.01, ..default() })
            .init_resource::<Intent>().init_resource::<Shake>().init_resource::<Pending<Killed>>()
            .init_resource::<Pending<Cut>>().init_resource::<Pending<HitPlayer>>().add_message::<Boom>().add_message::<Sfx>();
        app
    }

    fn fire(app: &mut App, splash: f32) {
        app.world_mut().spawn((Transform::default(), Fired(Weapon::Hornet),
            Shot { vel: Vec2::Y, damage: 5.0, radius: 0.2, foe: false, homing: false, splash, life: 3.0 }));
    }

    #[test]
    fn armour_and_first_lethal_hit_apply_to_every_weapon() {
        for attack in [
            Attack::Direct(Weapon::Thorn, 4.0), Attack::Splash(Weapon::Hornet, 4.0), Attack::Laser(4.0),
            Attack::Bomb, Attack::Drone(4.0), Attack::Hook(4.0), Attack::Ram(0.1), Attack::Shock,
        ] {
            let mut app = arena();
            let mut enemy = app.world_mut().resource_mut::<Run>().enemy(Kind::Spore, 1.0);
            enemy.armored = true;
            assert_eq!(enemy.resolve(attack), Impact::Glance);
            assert_eq!(enemy.hp, enemy.max);
            enemy.armored = false;
            if attack == Attack::Shock {
                assert_eq!(enemy.resolve(attack), Impact::Hit);
                assert_eq!(enemy.hp, enemy.max * 0.5);
                continue;
            }
            assert_eq!(enemy.resolve(attack), Impact::Killed);
            assert_eq!(enemy.resolve(Attack::Bomb), Impact::Gone);
            app.world_mut().spawn((Transform::default(), enemy));
            app.add_systems(Update, bury_the_dead);
            app.update();
            app.update();
            let run = app.world().resource::<Run>();
            assert_eq!((run.kills, run.score), (1, Kind::Spore.stats().score));
            let kills: Vec<_> = app.world_mut().resource_mut::<Pending<Killed>>().drain().map(|k| k.by).collect();
            assert_eq!(kills, [attack]);
            assert_eq!(count::<Pickup>(&mut app), 1);
        }
    }

    #[test]
    fn splash_includes_the_centre_and_flashes_only_vulnerable_targets() {
        let mut app = arena();
        app.add_systems(Update, shots_vs_world);
        let ids = [0.0, 1.8, 2.0, 6.0].map(|x| {
            let mut enemy = app.world_mut().resource_mut::<Run>().enemy(Kind::Bloom, 1.0);
            enemy.armored = x == 2.0;
            app.world_mut().spawn((Transform::from_xyz(x, 0.0, 0.0), enemy)).id()
        });
        fire(&mut app, 2.5);
        app.update();
        assert_eq!(ids.map(|id| app.world().get::<Enemy>(id).unwrap().hp), [2.0, 7.0, 10.0, 10.0]);
        assert_eq!(ids.map(|id| app.world().get::<Flash>(id).is_some()), [true, true, false, false]);
    }

    #[test]
    fn orbiting_drones_and_extended_hooks_flash_even_without_random_sparks() {
        for hook in [false, true] {
            let mut app = arena();
            let mut run = Run::new(0);
            let enemy = run.enemy(Kind::Bud, 1.0);
            if hook {
                run.seed = Seed::Burr;
                app.world_mut().spawn((Barb { slot: 0, on: None, out: 1.0 }, Transform::default()));
            } else {
                run.loadout.burrs = 1;
            }
            app.insert_resource(run).add_systems(Update, (arms::drones, hooks).chain());
            app.world_mut().spawn((Player::default(), Transform::default()));
            let target = app.world_mut().spawn((Transform::from_xyz(2.35, 0.0, 0.0), enemy)).id();
            app.update();
            app.update();
            let hp = app.world().get::<Enemy>(target).unwrap().hp;
            let lost = if hook { 0.36 } else { 0.09 };
            assert!((Kind::Bud.stats().hp - hp - lost).abs() < 0.0001);
            assert!(app.world().get::<Flash>(target).is_some());
        }
    }

    #[test]
    fn a_blast_can_catch_a_newly_exposed_part_only_once() {
        let mut app = arena();
        app.add_systems(Update, (arms::throw_bomb, arms::blasts).chain());
        app.world_mut().spawn((Transform::default(), Player::default()));
        let mut enemy = app.world_mut().resource_mut::<Run>().enemy(Kind::Matron, 1.0);
        enemy.armored = true;
        let id = app.world_mut().spawn((Transform::from_xyz(0.0, 8.0, 0.0), enemy)).id();
        app.world_mut().resource_mut::<Clock>().real = 0.1;
        app.world_mut().resource_mut::<Intent>().bomb = true;
        app.update();
        app.world_mut().resource_mut::<Intent>().bomb = false;
        for _ in 0..5 {
            app.update();
        }
        let hp = Kind::Matron.stats().hp;
        assert_eq!(app.world().get::<Enemy>(id).unwrap().hp, hp);
        app.world_mut().get_mut::<Enemy>(id).unwrap().armored = false;
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(app.world().get::<Enemy>(id).unwrap().hp, hp - BOMB_DAMAGE);
    }

    #[test]
    fn beams_and_shots_share_valve_material_and_pass_through_open_valves() {
        for world in World::ALL {
            let mut app = arena();
            let mut run = Run::in_world(world, 0);
            run.loadout.lance = 1;
            app.insert_resource(run).add_systems(Update, (arms::laser, shots_vs_world).chain());
            app.world_mut().resource_mut::<Intent>().fire = true;
            app.world_mut().spawn((Player::default(), Transform::from_xyz(0.0, -5.0, 0.0)));
            let valve = app.world_mut().spawn((Solid { active: true, half: Vec2::ONE }, Valve(1.0), Transform::default())).id();
            let enemy = app.world_mut().resource_mut::<Run>().enemy(Kind::Bud, 1.0);
            let id = app.world_mut().spawn((Transform::from_xyz(0.0, 3.0, 0.0), enemy)).id();
            app.update();
            fire(&mut app, 0.0);
            app.update();
            let impacts: Vec<_> = app.world_mut().resource_mut::<Messages<Boom>>().drain().filter_map(|b| match b.what {
                What::Hit(by, _, _, Some(on)) if std::ptr::eq(on, burst::valve(world)) => Some(by),
                _ => None,
            }).collect();
            assert_eq!(impacts, [Weapon::Lance, Weapon::Hornet]);
            assert_eq!(count::<Shot>(&mut app), 0);
            assert_eq!(app.world().get::<Enemy>(id).unwrap().hp, Kind::Bud.stats().hp);
            app.world_mut().get_mut::<Solid>(valve).unwrap().active = false;
            fire(&mut app, 0.0);
            app.update();
            assert_eq!(count::<Shot>(&mut app), 1);
            let hp = app.world().get::<Enemy>(id).unwrap().hp;
            assert!(hp < Kind::Bud.stats().hp);
            app.world_mut().get_mut::<Flash>(id).unwrap().0 = -0.02;
            app.update();
            assert!(app.world().get::<Enemy>(id).unwrap().hp < hp);
            assert_eq!(app.world().get::<Flash>(id).unwrap().0, -0.02);
        }
    }

    #[test]
    fn two_shots_break_one_plug_and_drop_three_pickups() {
        let mut app = arena();
        app.add_systems(Update, (shots_vs_world, crumble).chain());
        app.world_mut().spawn((Solid { active: true, half: Vec2::ONE }, Transform::default(), Scab(4.0)));
        fire(&mut app, 0.0);
        fire(&mut app, 0.0);
        app.update();
        app.update();
        assert_eq!(count::<Scab>(&mut app), 0);
        assert_eq!(count::<Pickup>(&mut app), 3);
        assert_eq!(app.world().resource::<Run>().kills, 0);
    }

    #[test]
    fn the_bursting_shield_still_protects_but_crushing_bypasses_grace() {
        let mut run = Run::new(0);
        assert!(run.launch());
        let mut player = Player::default();
        assert_eq!(run.injure(&mut player, 1.0), Injury::Shield);
        assert_eq!(player.invuln, JOLT);
        assert_eq!(run.injure(&mut player, 100.0), Injury::Ignored);
        player.invuln = 0.0;
        assert_eq!(run.injure(&mut player, 100.0), Injury::Shield);
        assert!(run.shield.burst && player.invuln == 0.9 && run.hull == HULL);
        run.shield = Shield::default();
        assert_eq!(run.injure(&mut player, CRUSHED), Injury::Lost);
        assert_eq!((run.lives(), run.hull), (2, 0.0));
    }
}
