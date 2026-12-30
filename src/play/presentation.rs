//! Attach art to live actors. No simulation system waits for a mesh, scene or material.

use super::*;
use bevy::light::NotShadowCaster;
use crate::{art::Art, scene::Theme};

pub fn plugin(app: &mut App) {
    app.insert_resource(Rendered)
        .add_observer(attach)
        .add_observer(launch)
        .add_observer(charge)
        .add_observer(jaws)
        .add_observer(wick)
        .add_observer(volley)
        .add_systems(Update, (shield::glow, dress_ship).chain().after(shield::switch).before(scroll).run_if(in_state(Screen::Playing)))
        .add_systems(Update, nerve::shine.after(take_hits).before(bury_the_dead).run_if(in_state(Screen::Playing)))
        .add_systems(PostUpdate, flash.in_set(Phase::Feedback))
        .add_plugins(unison::presentation);
}

fn attach(added: On<Add<Appearance>>, mut commands: Commands, appearances: Query<&Appearance>, art: Res<Art>) {
    let mut entity = commands.entity(added.entity);
    match appearances.get(added.entity).unwrap() {
        Appearance::Model(name) => { entity.insert(art.model(name)); }
        Appearance::Named(name) => { entity.insert(art.model(name)); }
        Appearance::Shot(ammo) => { entity.insert((NotShadowCaster, art.foe(*ammo))); }
        Appearance::Bolt(glow) => { entity.insert((NotShadowCaster, Mesh3d(art.bolt.clone()), art.glow(*glow))); }
        Appearance::Beam(glow) => { entity.insert((NotShadowCaster, Mesh3d(art.ray.clone()), art.glow(*glow))); }
    }
}

fn launch(added: On<Add<Player>>, mut commands: Commands, run: Res<Run>, art: Res<Art>, mut theme: ResMut<Theme>) {
    theme.set_if_neq(Theme(run.world, run.level));
    commands.entity(added.entity).insert(Visibility::default()).with_children(|p| {
        p.spawn((Lantern, PointLight { color: Color::srgb(1.0, 0.72, 0.42), intensity: 160_000.0, range: 9.0, ..default() }, Transform::from_xyz(0.0, 0.6, 2.4)));
        p.spawn(shield::veil(&art));
        p.spawn(shield::shine());
        p.spawn(nerve::halo(&art));
        p.spawn((Hull, art.model(run.seed.model(run.world)), Transform::default())).with_children(|h| {
            for (item, model) in [
                (Item::Spines, "mount_spines"),
                (Item::Backthorn, "mount_tail"),
                (Item::Hornets, "mount_hornets"),
                (Item::Lance, "mount_lance"),
            ] {
                h.spawn((Mount(item), art.model(model), fitted(run.seed, item), Visibility::Hidden));
            }
        });
    });
}

fn charge(added: On<Add<Spitter>>, mut commands: Commands, art: Res<Art>, run: Res<Run>) {
    let ammo = run.world.ammo(Kind::Spitter, run.level).unwrap_or(Ammo::Thorn);
    let at = Transform::from_xyz(0.0, -1.75, 0.95).with_rotation(Quat::from_rotation_z(std::f32::consts::PI)).with_scale(Vec3::ZERO);
    commands.entity(added.entity).with_child((Charge, NotShadowCaster, art.foe(ammo), at));
}

fn jaws(added: On<Add<Lure>>, mut commands: Commands, art: Res<Art>) {
    for (side, model) in [(-1.0, "lurejaw_left"), (1.0, "lurejaw_right")] {
        commands.entity(added.entity).with_child((Jaw(side), art.model(model), Transform::from_xyz(0.0, 1.15, LURE_DEEP)));
    }
}

fn wick(added: On<Add<Flyer>>, mut commands: Commands, run: Res<Run>) {
    if run.dark() {
        commands.entity(added.entity).with_child((Wick, PointLight { color: Color::srgb(0.55, 0.85, 1.0), intensity: 420_000.0, range: 7.0, ..default() }, Transform::from_xyz(0.0, 0.0, 2.6)));
    }
}

fn volley(added: On<Add<LitVolley>>, mut commands: Commands) {
    commands.entity(added.entity).with_child((PointLight { color: Color::srgb(1.0, 0.66, 0.32), intensity: 1_600_000.0, range: 15.0, ..default() }, Transform::from_xyz(0.0, 0.0, 3.0)));
}

/// Shows what has been bought, and post-hit flicker.
fn dress_ship(
    run: Res<Run>,
    clock: Res<Clock>,
    player: Query<&Player>,
    mut mounts: Query<(&Mount, &mut Visibility), Without<Hull>>,
    mut hull: Query<&mut Visibility, With<Hull>>,
    mut lantern: Query<(&mut PointLight, &mut Transform), With<Lantern>>,
) {
    for (mut l, mut t) in &mut lantern {
        // Held higher, it reaches the walls around and not only the ship.
        let (power, range, high) = if run.dark() { (LANTERN, 36.0, 9.0) } else { (160_000.0, 9.0, 2.4) };
        if l.range != range {
            (l.intensity, l.range, t.translation.z) = (power, range, high);
        }
    }
    let show = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
    for (m, mut v) in &mut mounts {
        v.set_if_neq(show(run.stock(m.0) > 0));
    }
    let blink = player.single().is_ok_and(|p| p.invuln > JOLT) && (clock.t_real * 14.0).sin() < -0.2;
    hull.iter_mut().for_each(|mut v| {
        v.set_if_neq(show(!blink));
    });
}

#[derive(Component)]
struct TrueMaterial(Handle<StandardMaterial>);

fn flash(
    mut commands: Commands,
    time: Res<Time>,
    art: Res<Art>,
    // What has fallen stays dark.
    mut roots: Query<(Entity, &mut Flash), Without<Fallen>>,
    children: Query<&Children>,
    mut mats: Query<(&mut MeshMaterial3d<StandardMaterial>, Option<&TrueMaterial>)>,
) {
    for (root, mut f) in &mut roots {
        f.0 -= time.delta_secs();
        let over = f.0 <= 0.0;
        for e in children.iter_descendants(root) {
            let Ok((mut m, orig)) = mats.get_mut(e) else { continue };
            match (over, orig) {
                (true, Some(o)) => {
                    m.0 = o.0.clone();
                    commands.entity(e).try_remove::<TrueMaterial>();
                }
                (false, None) => {
                    commands.entity(e).try_insert(TrueMaterial(m.0.clone()));
                    m.0 = art.flash.clone();
                }
                _ => {}
            }
        }
        if f.0 <= -0.09 {
            commands.entity(root).try_remove::<Flash>();
        }
    }
}
